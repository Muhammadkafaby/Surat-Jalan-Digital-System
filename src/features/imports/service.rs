//! Port of `services/process-import-file.ts` + `services/import-purchase-order.ts`
//! + `services/create-delivery-note-code.ts`.
//! ponytail: Serializable isolation + 30s timeout approximated with sqlx
//! default isolation; upgrade to explicit Serializable if PG allows
//! `begin_with(PgTxOptions::default().isolation_level(...))` cheaply.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Row, Transaction};

use crate::features::imports::parser::parse_workbook_buffer;
use crate::features::imports::types::{
    DatabaseChanges, ImportFileResult, ImportIssue, ParsedImport, ImportPipelineError,
};
use crate::features::imports::validation::{
    sanitize_file_name, validate_file_descriptor, validate_workbook_signature,
    ImportFileDescriptor,
};
use crate::models::User;
use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct AuditActor {
    pub id: Option<String>,
    pub name: String,
    pub identifier: String,
    pub role: String,
}

pub fn actor_from_user(user: &User) -> AuditActor {
    AuditActor {
        id: Some(user.id.clone()),
        name: user.username.clone(),
        identifier: user.username.clone(),
        role: user.role.clone(),
    }
}

fn system_actor() -> AuditActor {
    AuditActor {
        id: None,
        name: "SYSTEM".into(),
        identifier: "SYSTEM".into(),
        role: "SYSTEM".into(),
    }
}

pub struct ImportFilePayload {
    pub buffer: Vec<u8>,
    pub name: String,
    pub mime_type: String,
    /// "preview" | "commit" (any other value behaves as preview, like TS).
    pub mode: String,
    pub actor: Option<AuditActor>,
}

/// TS `createStableDeliveryNoteCode`.
pub fn create_stable_delivery_note_code(
    company_code: &str,
    normalized_po_number: &str,
    normalized_branch_name: &str,
) -> String {
    let identity = format!(
        "{}\u{0}{}\u{0}{}",
        company_code.to_uppercase(),
        normalized_po_number,
        normalized_branch_name
    );
    let digest = hex::encode(Sha256::digest(identity.as_bytes()));
    format!("SJ-{}", digest[..16].to_uppercase())
}

fn sha256_hex(buffer: &[u8]) -> String {
    hex::encode(Sha256::digest(buffer))
}

fn file_extension(file_name: &str) -> String {
    match file_name.rfind('.') {
        Some(i) => file_name[i..].to_lowercase(),
        None => String::new(),
    }
}

fn issues_to_value(issues: &[ImportIssue]) -> Value {
    serde_json::to_value(issues).unwrap_or(Value::Null)
}

fn failed_result(file_name: String, errors: Vec<ImportIssue>, warnings: Vec<ImportIssue>) -> ImportFileResult {
    let mut r = ImportFileResult::failed(file_name);
    r.errors = errors;
    r.warnings = warnings;
    r
}

async fn record_failed_upload(
    pool: &PgPool,
    errors: &[ImportIssue],
    warnings: &[ImportIssue],
    file_hash: &str,
    file_name: &str,
    file_size: i64,
    mime_type: &str,
) {
    // TS swallows diagnostic-record failures so user response stays safe.
    let _ = sqlx::query(
        r#"INSERT INTO "Upload"
           ("id","originalFileName","fileHash","fileSize","mimeType",
            "importStatus","warnings","errors","createdAt","updatedAt")
           VALUES ($1,$2,$3,$4,$5,'FAILED',$6,$7,now(),now())"#,
    )
    .bind(cuid2::create_id())
    .bind(file_name)
    .bind(file_hash)
    .bind(file_size as i32)
    .bind(if mime_type.is_empty() { None } else { Some(mime_type) })
    .bind(issues_to_value(warnings))
    .bind(issues_to_value(errors))
    .execute(pool)
    .await;
}

struct ExistingNote {
    id: String,
    branch_name: String,
    original_branch_name: String,
    normalized_branch_name: String,
    recipient_company_name: String,
    items: Vec<ExistingItem>,
}

struct ExistingItem {
    normalized_product_name: String,
    original_product_name: String,
    display_product_name: String,
    source_quantity: String,
    quantity: String,
    sort_order: i32,
    is_manually_edited: bool,
}

fn has_item_changes(existing: &[ExistingItem], parsed: &crate::features::imports::types::ParsedDeliveryNote) -> bool {
    let mut by_name: std::collections::HashMap<&str, &ExistingItem> = std::collections::HashMap::new();
    for item in existing {
        if !item.normalized_product_name.contains("#manual-") {
            by_name.insert(item.normalized_product_name.as_str(), item);
        }
    }
    let imported_names: std::collections::HashSet<&str> = parsed
        .items
        .iter()
        .map(|i| i.normalized_product_name.as_str())
        .collect();
    let imported_changed = parsed.items.iter().any(|item| {
        let e = by_name.get(item.normalized_product_name.as_str());
        match e {
            Some(e) if e.is_manually_edited => false,
            Some(e) => {
                e.original_product_name != item.original_product_name
                    || e.display_product_name != item.display_product_name
                    || e.source_quantity != item.quantity
                    || e.quantity != item.quantity
                    || e.sort_order as i64 != item.sort_order
            }
            None => true,
        }
    });
    let removed = existing.iter().any(|item| {
        !item.is_manually_edited
            && !item.normalized_product_name.contains("#manual-")
            && !imported_names.contains(item.normalized_product_name.as_str())
    });
    imported_changed || removed
}

struct ImportPoResult {
    delivery_notes: i64,
    duplicate: bool,
    warnings: Vec<ImportIssue>,
    database_changes: DatabaseChanges,
    items: i64,
    purchase_orders: i64,
}

#[allow(clippy::too_many_arguments)]
async fn record_audit_event_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor: &AuditActor,
    upload_id: &str,
    po_number: &str,
    action: &str,
    after: Value,
    metadata: Value,
) -> Result<(), sqlx::Error> {
    // ponytail: no redaction pass (TS redactSensitiveData) — import metadata
    // carries no secrets; changedFields computed like po/shared.rs.
    let changed: Vec<String> = match &after {
        Value::Object(map) => map.keys().cloned().collect(),
        _ => Vec::new(),
    };
    sqlx::query(
        r#"INSERT INTO "AuditEvent"
           ("id","entityType","entityId","entityLabelSnapshot","action",
            "actorId","actorNameSnapshot","actorIdentifierSnapshot","actorRoleSnapshot",
            "occurredAt","source","requestId","batchId",
            "changedFields","beforeData","afterData","metadata")
           VALUES ($1,'IMPORT_JOB',$2,$3,$4,$5,$6,$7,$8,now(),'PO_IMPORT',NULL,NULL,$9,NULL,$10,$11)"#,
    )
    .bind(cuid2::create_id())
    .bind(upload_id)
    .bind(po_number)
    .bind(action)
    .bind(actor.id.as_deref())
    .bind(&actor.name)
    .bind(&actor.identifier)
    .bind(&actor.role)
    .bind(Value::Array(changed.into_iter().map(Value::String).collect::<Vec<_>>()))
    .bind(&after)
    .bind(&metadata)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn import_purchase_order(
    tx: &mut Transaction<'_, Postgres>,
    file_hash: &str,
    parsed: &ParsedImport,
    upload_id: &str,
    import_status: &str,
    actor: &AuditActor,
) -> Result<ImportPoResult, Box<dyn std::error::Error + Send + Sync>> {
    // Existing active PO + its notes/items (within tx).
    let po_row = sqlx::query(
        r#"SELECT id, "companyName" FROM "PurchaseOrder"
           WHERE "companyCode" = $1 AND "normalizedPoNumber" = $2 AND "deletedAt" IS NULL
           ORDER BY "createdAt" ASC LIMIT 1"#,
    )
    .bind(&parsed.company_code)
    .bind(&parsed.normalized_po_number)
    .fetch_optional(&mut **tx)
    .await?;

    if let Some(po) = &po_row {
        if import_status == "REIMPORT_AFTER_DELETE" || import_status == "NEW_FILE" {
            let existing_id: String = po.try_get("id")?;
            let notes = fetch_notes(tx, &existing_id).await?;
            let total_items: i64 = notes.iter().map(|n| n.items.len() as i64).sum();
            let warning = ImportIssue::new(
                "DUPLICATE_FILE",
                "File dan data PO yang sama baru saja terdeteksi masih tersedia.",
            );
            sqlx::query(
                r#"UPDATE "Upload" SET "importStatus"='DUPLICATE', "purchaseOrderCount"=1,
                   "deliveryNoteCount"=$2, "itemCount"=$3, "warnings"=$4, "updatedAt"=now()
                   WHERE id=$1"#,
            )
            .bind(upload_id)
            .bind(notes.len() as i32)
            .bind(total_items as i32)
            .bind(issues_to_value(&[warning.clone()]))
            .execute(&mut **tx)
            .await?;
            return Ok(ImportPoResult {
                delivery_notes: notes.len() as i64,
                duplicate: true,
                warnings: vec![warning],
                database_changes: DatabaseChanges::zero(),
                items: total_items,
                purchase_orders: 1,
            });
        }
    }

    let is_new_po = po_row.is_none();
    let (po_id, po_company_name): (String, String) = match &po_row {
        Some(row) => {
            let id: String = row.try_get("id")?;
            sqlx::query(r#"UPDATE "PurchaseOrder" SET "lastSourceUploadId"=$2, "updatedAt"=now() WHERE id=$1"#)
                .bind(&id)
                .bind(upload_id)
                .execute(&mut **tx)
                .await?;
            let name: String = row.try_get("companyName")?;
            (id, name)
        }
        None => {
            let id = cuid2::create_id();
            sqlx::query(
                r#"INSERT INTO "PurchaseOrder"
                   ("id","companyCode","companyName","poNumber","normalizedPoNumber","period","lastSourceUploadId","createdAt","updatedAt")
                   VALUES ($1,$2,$3,$4,$5,$6,$7,now(),now())"#,
            )
            .bind(&id)
            .bind(&parsed.company_code)
            .bind(&parsed.company_name)
            .bind(&parsed.po_number)
            .bind(&parsed.normalized_po_number)
            .bind(&parsed.period)
            .bind(upload_id)
            .execute(&mut **tx)
            .await?;
            (id, parsed.company_name.clone())
        }
    };

    let existing_notes: Vec<ExistingNote> = if is_new_po {
        Vec::new()
    } else {
        fetch_notes(tx, &po_id).await?
    };
    let mut existing_by_branch: std::collections::HashMap<String, ExistingNote> =
        std::collections::HashMap::new();
    for n in existing_notes {
        existing_by_branch.insert(n.normalized_branch_name.clone(), n);
    }
    let imported_branches: std::collections::HashSet<String> = parsed
        .delivery_notes
        .iter()
        .map(|n| n.normalized_branch_name.clone())
        .collect();

    let mut reimport_warnings: Vec<ImportIssue> = Vec::new();
    let mut dn_created: i64 = 0;
    let mut dn_updated: i64 = 0;
    let mut items_created: i64 = 0;
    let mut items_updated: i64 = 0;

    for parsed_note in &parsed.delivery_notes {
        let existing_note = existing_by_branch.get(&parsed_note.normalized_branch_name);
        let branch_manually_edited = existing_note
            .map(|e| e.branch_name != e.original_branch_name)
            .unwrap_or(false);
        let recipient_manually_edited = existing_note
            .map(|e| e.recipient_company_name != po_company_name)
            .unwrap_or(false);
        let note_fields_changed = existing_note.map(|e| {
            (!branch_manually_edited && e.branch_name != parsed_note.branch_name)
                || (!recipient_manually_edited
                    && e.recipient_company_name != po_company_name)
        }).unwrap_or(false);
        let items_changed = existing_note
            .map(|e| has_item_changes(&e.items, parsed_note))
            .unwrap_or(false);
        let content_changed = note_fields_changed || items_changed;
        if existing_note.is_none() {
            dn_created += 1;
        } else if content_changed {
            dn_updated += 1;
        }

        let delivery_note_id: String = match existing_note {
            Some(e) => {
                let new_branch = if branch_manually_edited {
                    e.branch_name.clone()
                } else {
                    parsed_note.branch_name.clone()
                };
                let new_recipient = if recipient_manually_edited {
                    e.recipient_company_name.clone()
                } else {
                    po_company_name.clone()
                };
                if content_changed {
                    sqlx::query(
                        r#"UPDATE "DeliveryNote" SET "branchName"=$2,"normalizedBranchName"=$3,
                           "originalBranchName"=$4,"printStatus"='NOT_PRINTED',"recipientCompanyName"=$5,"updatedAt"=now()
                           WHERE id=$1"#,
                    )
                    .bind(&e.id)
                    .bind(&new_branch)
                    .bind(&parsed_note.normalized_branch_name)
                    .bind(&parsed_note.original_branch_name)
                    .bind(&new_recipient)
                    .execute(&mut **tx)
                    .await?;
                } else {
                    sqlx::query(
                        r#"UPDATE "DeliveryNote" SET "branchName"=$2,"normalizedBranchName"=$3,
                           "originalBranchName"=$4,"recipientCompanyName"=$5,"updatedAt"=now()
                           WHERE id=$1"#,
                    )
                    .bind(&e.id)
                    .bind(&new_branch)
                    .bind(&parsed_note.normalized_branch_name)
                    .bind(&parsed_note.original_branch_name)
                    .bind(&new_recipient)
                    .execute(&mut **tx)
                    .await?;
                }
                e.id.clone()
            }
            None => {
                let id = cuid2::create_id();
                let code = create_stable_delivery_note_code(
                    &parsed.company_code,
                    &parsed.normalized_po_number,
                    &parsed_note.normalized_branch_name,
                );
                sqlx::query(
                    r#"INSERT INTO "DeliveryNote"
                       ("id","purchaseOrderId","uniqueCode","recipientCompanyName","originalBranchName","branchName","normalizedBranchName","createdAt","updatedAt")
                       VALUES ($1,$2,$3,$4,$5,$6,$7,now(),now())"#,
                )
                .bind(&id)
                .bind(&po_id)
                .bind(&code)
                .bind(&po_company_name)
                .bind(&parsed_note.original_branch_name)
                .bind(&parsed_note.branch_name)
                .bind(&parsed_note.normalized_branch_name)
                .execute(&mut **tx)
                .await?;
                id
            }
        };

        let imported_products: Vec<String> = parsed_note
            .items
            .iter()
            .map(|i| i.normalized_product_name.clone())
            .collect();
        let existing_items: std::collections::HashMap<String, ExistingItem> = existing_note
            .map(|e| {
                e.items
                    .iter()
                    .map(|i| (i.normalized_product_name.clone(), clone_item(i)))
                    .collect()
            })
            .unwrap_or_default();

        for item in &parsed_note.items {
            let qty: bigdecimal::BigDecimal = item.quantity.parse().map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
            let existing_item = existing_items.get(&item.normalized_product_name);
            match existing_item {
                None => items_created += 1,
                Some(e) => {
                    let changed = e.original_product_name != item.original_product_name
                        || (!e.is_manually_edited && e.display_product_name != item.display_product_name)
                        || e.source_quantity != item.quantity
                        || (!e.is_manually_edited && e.quantity != item.quantity)
                        || (!e.is_manually_edited && e.sort_order as i64 != item.sort_order);
                    if changed {
                        items_updated += 1;
                    }
                }
            }
            if let Some(e) = existing_item {
                let display = if e.is_manually_edited {
                    e.display_product_name.clone()
                } else {
                    item.display_product_name.clone()
                };
                let quantity_val = if e.is_manually_edited {
                    e.quantity.clone()
                } else {
                    item.quantity.clone()
                };
                let sort_order = if e.is_manually_edited {
                    e.sort_order
                } else {
                    item.sort_order as i32
                };
                let qty_db: bigdecimal::BigDecimal = quantity_val.parse().unwrap_or_else(|_| qty.clone());
                sqlx::query(
                    r#"UPDATE "DeliveryNoteItem" SET "originalProductName"=$3,"displayProductName"=$4,
                       "sourceQuantity"=$5,"quantity"=$6,"sortOrder"=$7,"updatedAt"=now()
                       WHERE "deliveryNoteId"=$1 AND "normalizedProductName"=$2"#,
                )
                .bind(&delivery_note_id)
                .bind(&item.normalized_product_name)
                .bind(&item.original_product_name)
                .bind(&display)
                .bind(qty.clone())
                .bind(qty_db)
                .bind(sort_order)
                .execute(&mut **tx)
                .await?;
            } else {
                sqlx::query(
                    r#"INSERT INTO "DeliveryNoteItem"
                       ("id","deliveryNoteId","originalProductName","displayProductName","normalizedProductName","sourceQuantity","quantity","sortOrder","isManuallyEdited","createdAt","updatedAt")
                       VALUES ($1,$2,$3,$4,$5,$6,$7,$8,false,now(),now())"#,
                )
                .bind(cuid2::create_id())
                .bind(&delivery_note_id)
                .bind(&item.original_product_name)
                .bind(&item.display_product_name)
                .bind(&item.normalized_product_name)
                .bind(qty.clone())
                .bind(qty)
                .bind(item.sort_order as i32)
                .execute(&mut **tx)
                .await?;
            }
        }
        // deleteMany removed items (manual-edited preserved)
        sqlx::query(
            r#"DELETE FROM "DeliveryNoteItem"
               WHERE "deliveryNoteId"=$1 AND NOT ("normalizedProductName" = ANY($2)) AND "isManuallyEdited"=false"#,
        )
        .bind(&delivery_note_id)
        .bind(&imported_products)
        .execute(&mut **tx)
        .await?;
    }

    for (branch_key, existing_dn) in &existing_by_branch {
        if !imported_branches.contains(branch_key) {
            reimport_warnings.push(ImportIssue::new(
                "ABSENT_BRANCH_PRESERVED",
                &format!(
                    "Cabang {} tidak ada pada file terbaru dan tetap dipertahankan.",
                    existing_dn.branch_name
                ),
            ));
        }
    }

    let all_warnings: Vec<ImportIssue> = [
        parsed.diagnostics.warnings.clone(),
        reimport_warnings,
    ]
    .concat();

    sqlx::query(
        r#"UPDATE "Upload" SET "detectedHeaderRow"=$2,"detectedSheetName"=$3,"detectionConfidence"=$4,
           "deliveryNoteCount"=$5,"itemCount"=$6,"purchaseOrderCount"=1,"importStatus"='IMPORTED',
           "warnings"=$7,"errors"=$8,"updatedAt"=now() WHERE id=$1"#,
    )
    .bind(upload_id)
    .bind(parsed.diagnostics.header_row as i32)
    .bind(&parsed.detected_sheet)
    .bind(parsed.confidence as i32)
    .bind(parsed.summary.delivery_note_count as i32)
    .bind(parsed.summary.item_count as i32)
    .bind(issues_to_value(&all_warnings))
    .bind(issues_to_value(&[] as &[ImportIssue]))
    .execute(&mut **tx)
    .await?;

    let is_reimport = import_status == "REIMPORT_AFTER_DELETE" || import_status == "REVISION";
    let action = if is_reimport { "REIMPORT" } else { "IMPORT" };
    let db_changes = DatabaseChanges {
        purchase_orders_created: if is_new_po { 1 } else { 0 },
        purchase_orders_updated: if is_new_po { 0 } else { 1 },
        delivery_notes_created: dn_created,
        delivery_notes_updated: dn_updated,
        items_created,
        items_updated,
    };
    record_audit_event_tx(
        tx,
        actor,
        upload_id,
        &parsed.po_number,
        action,
        json!({
            "poNumber": parsed.po_number,
            "companyCode": parsed.company_code,
            "companyName": parsed.company_name,
            "period": parsed.period,
            "deliveryNoteCount": parsed.summary.delivery_note_count,
            "itemCount": parsed.summary.item_count,
        }),
        json!({
            "fileHash": file_hash,
            "fileName": Value::Null,
            "classification": import_status,
            "purchaseOrders": 1,
            "deliveryNotes": parsed.summary.delivery_note_count,
            "items": parsed.summary.item_count,
            "duplicate": false,
            "databaseChanges": serde_json::to_value(&db_changes).unwrap_or(Value::Null),
        }),
    )
    .await?;

    Ok(ImportPoResult {
        delivery_notes: parsed.summary.delivery_note_count,
        duplicate: false,
        warnings: all_warnings,
        database_changes: db_changes,
        items: parsed.summary.item_count,
        purchase_orders: 1,
    })
}

fn clone_item(i: &ExistingItem) -> ExistingItem {
    ExistingItem {
        normalized_product_name: i.normalized_product_name.clone(),
        original_product_name: i.original_product_name.clone(),
        display_product_name: i.display_product_name.clone(),
        source_quantity: i.source_quantity.clone(),
        quantity: i.quantity.clone(),
        sort_order: i.sort_order,
        is_manually_edited: i.is_manually_edited,
    }
}

async fn fetch_notes(
    tx: &mut Transaction<'_, Postgres>,
    po_id: &str,
) -> Result<Vec<ExistingNote>, sqlx::Error> {
    let rows = sqlx::query(
        r#"SELECT id, "branchName", "originalBranchName", "normalizedBranchName", "recipientCompanyName"
           FROM "DeliveryNote" WHERE "purchaseOrderId"=$1 AND "deletedAt" IS NULL"#,
    )
    .bind(po_id)
    .fetch_all(&mut **tx)
    .await?;
    let mut notes = Vec::new();
    for row in rows {
        let dn_id: String = row.try_get("id")?;
        let item_rows = sqlx::query(
            r#"SELECT "normalizedProductName","originalProductName","displayProductName",
                      "sourceQuantity","quantity","sortOrder","isManuallyEdited"
               FROM "DeliveryNoteItem" WHERE "deliveryNoteId"=$1"#,
        )
        .bind(&dn_id)
        .fetch_all(&mut **tx)
        .await?;
        let mut items = Vec::new();
        for ir in item_rows {
            let src: bigdecimal::BigDecimal = ir.try_get("sourceQuantity")?;
            let qty: bigdecimal::BigDecimal = ir.try_get("quantity")?;
            items.push(ExistingItem {
                normalized_product_name: ir.try_get("normalizedProductName")?,
                original_product_name: ir.try_get("originalProductName")?,
                display_product_name: ir.try_get("displayProductName")?,
                source_quantity: decimal_to_canonical_string(src),
                quantity: decimal_to_canonical_string(qty),
                sort_order: ir.try_get("sortOrder")?,
                is_manually_edited: ir.try_get("isManuallyEdited")?,
            });
        }
        notes.push(ExistingNote {
            id: dn_id,
            branch_name: row.try_get("branchName")?,
            original_branch_name: row.try_get("originalBranchName")?,
            normalized_branch_name: row.try_get("normalizedBranchName")?,
            recipient_company_name: row.try_get("recipientCompanyName")?,
            items,
        });
    }
    Ok(notes)
}

fn decimal_to_canonical_string(d: bigdecimal::BigDecimal) -> String {
    // Prisma.Decimal toString() == plain decimal, no exponent for these scales.
    let s = d.to_string();
    if let Some(dot) = s.find('.') {
        let frac_trimmed = s[dot + 1..].trim_end_matches('0');
        if frac_trimmed.is_empty() {
            s[..dot].to_string()
        } else {
            format!("{}.{}", &s[..dot], frac_trimmed)
        }
    } else {
        s
    }
}

/// Port of `processImportFile`. Never errors at top level for expected
/// failures — they become FAILED results (TS returns them). Only unexpected
/// DB errors propagate as `Err` only when the route's catch-all applies;
/// mirrors TS try/catch around include commit path returning FAILED.
pub async fn process_import_file(
    state: &AppState,
    payload: ImportFilePayload,
) -> Result<ImportFileResult, Box<dyn std::error::Error + Send + Sync>> {
    let file_name = sanitize_file_name(&payload.name);
    let file_hash = sha256_hex(&payload.buffer);
    let file_size = payload.buffer.len() as i64;
    let is_commit = payload.mode == "commit";

    let descriptor_issues = validate_file_descriptor(&ImportFileDescriptor {
        name: file_name.clone(),
        size: payload.buffer.len() as u64,
        mime_type: payload.mime_type.clone(),
    });
    if !descriptor_issues.is_empty() {
        if is_commit {
            record_failed_upload(
                &state.pool,
                &descriptor_issues,
                &[],
                &file_hash,
                &file_name,
                file_size,
                &payload.mime_type,
            )
            .await;
        }
        let mut r = failed_result(file_name, descriptor_issues, Vec::new());
        r.extension = Some(file_extension(&r.file_name.clone()));
        r.file_size = Some(file_size);
        return Ok(r);
    }

    let signature_issues =
        validate_workbook_signature(&payload.buffer, &file_name);
    if !signature_issues.is_empty() {
        if is_commit {
            record_failed_upload(
                &state.pool,
                &signature_issues,
                &[],
                &file_hash,
                &file_name,
                file_size,
                &payload.mime_type,
            )
            .await;
        }
        let mut r = failed_result(file_name, signature_issues, Vec::new());
        r.extension = Some(file_extension(&r.file_name.clone()));
        r.file_size = Some(file_size);
        return Ok(r);
    }

    let parsed = match parse_workbook_buffer(&payload.buffer) {
        Ok(p) => p,
        Err(e) => {
            let pipeline: ImportPipelineError = e;
            let errors = pipeline.issues.clone();
            let warnings = pipeline
                .diagnostics
                .as_ref()
                .map(|d| d.warnings.clone())
                .unwrap_or_default();
            if is_commit {
                record_failed_upload(
                    &state.pool,
                    &errors,
                    &warnings,
                    &file_hash,
                    &file_name,
                    file_size,
                    &payload.mime_type,
                )
                .await;
            }
            let mut r = failed_result(file_name, errors, warnings);
            r.extension = Some(file_extension(&r.file_name.clone()));
            r.file_size = Some(file_size);
            return Ok(r);
        }
    };

    // Dedupe lookups (TS: previousUpload asc, previousWithSameName desc, active PO)
    let previous_upload = sqlx::query(
        r#"SELECT id, "originalFileName" FROM "Upload"
           WHERE "fileHash"=$1 AND "importStatus" IN ('IMPORTED','DUPLICATE')
           ORDER BY "createdAt" ASC LIMIT 1"#,
    )
    .bind(&file_hash)
    .fetch_optional(&state.pool)
    .await?;
    let previous_same_name = sqlx::query(
        r#"SELECT id FROM "Upload"
           WHERE "originalFileName"=$1 AND "fileHash" <> $2 AND "importStatus" IN ('IMPORTED','DUPLICATE')
           ORDER BY "createdAt" DESC LIMIT 1"#,
    )
    .bind(&file_name)
    .bind(&file_hash)
    .fetch_optional(&state.pool)
    .await?;
    let active_po = sqlx::query(
        r#"SELECT id FROM "PurchaseOrder"
           WHERE "companyCode"=$1 AND "normalizedPoNumber"=$2 AND "deletedAt" IS NULL
           ORDER BY "createdAt" ASC LIMIT 1"#,
    )
    .bind(&parsed.company_code)
    .bind(&parsed.normalized_po_number)
    .fetch_optional(&state.pool)
    .await?;

    let active_po_id: Option<String> = active_po.as_ref().map(|r| r.try_get::<String, _>("id").ok()).flatten();
    let (mut import_status, mut classification) = ("NEW_FILE", "NEW_FILE");
    let mut existing_po_id: Option<String> = None;
    if let Some(prev) = &previous_upload {
        let prev_name: String = prev.try_get("originalFileName").unwrap_or_default();
        if let Some(po_id) = &active_po_id {
            import_status = "DUPLICATE_ACTIVE";
            classification = if prev_name == file_name {
                "DUPLICATE_ACTIVE"
            } else {
                "DIFFERENT_NAME_SAME_HASH"
            };
            existing_po_id = Some(po_id.clone());
        } else {
            import_status = "REIMPORT_AFTER_DELETE";
            classification = if prev_name == file_name {
                "REIMPORT_AFTER_DELETE"
            } else {
                "DIFFERENT_NAME_SAME_HASH"
            };
        }
    } else if let Some(po_id) = &active_po_id {
        import_status = "REVISION";
        classification = if previous_same_name.is_some() {
            "SAME_NAME_DIFFERENT_HASH"
        } else {
            "REVISION"
        };
        existing_po_id = Some(po_id.clone());
    } else {
        import_status = "NEW_FILE";
        classification = if previous_same_name.is_some() {
            "SAME_NAME_DIFFERENT_HASH"
        } else {
            "NEW_FILE"
        };
    }

    let base = |status: &str, warnings: Vec<ImportIssue>| ImportFileResult {
        confidence: Some(parsed.confidence),
        delivery_notes: parsed.summary.delivery_note_count,
        detected_sheet: Some(parsed.detected_sheet.clone()),
        errors: Vec::new(),
        file_name: file_name.clone(),
        items: parsed.summary.item_count,
        purchase_orders: 1,
        status: status.to_string(),
        warnings,
        classification: Some(classification.to_string()),
        company_code: Some(parsed.company_code.clone()),
        company_name: Some(parsed.company_name.clone()),
        extension: Some(file_extension(&file_name)),
        file_size: Some(file_size),
        period: parsed.period.clone(),
        po_number: Some(parsed.po_number.clone()),
        existing_purchase_order_id: existing_po_id.clone(),
        database_changes: None,
    };

    if !is_commit {
        return Ok(base(import_status, parsed.diagnostics.warnings.clone()));
    }

    if import_status == "DUPLICATE_ACTIVE" {
        let warning = ImportIssue::new(
            "DUPLICATE_FILE",
            "File dan data PO yang sama masih tersedia.",
        );
        let upload_id = cuid2::create_id();
        sqlx::query(
            r#"INSERT INTO "Upload"
               ("id","originalFileName","fileHash","fileSize","mimeType","importStatus",
                "detectedSheetName","detectedHeaderRow","detectionConfidence",
                "purchaseOrderCount","deliveryNoteCount","itemCount","warnings","errors","createdAt","updatedAt")
               VALUES ($1,$2,$3,$4,$5,'DUPLICATE',$6,$7,$8,1,$9,$10,$11,$12,now(),now())"#,
        )
        .bind(&upload_id)
        .bind(&file_name)
        .bind(&file_hash)
        .bind(file_size as i32)
        .bind(if payload.mime_type.is_empty() { None } else { Some(payload.mime_type.as_str()) })
        .bind(&parsed.detected_sheet)
        .bind(parsed.diagnostics.header_row as i32)
        .bind(parsed.confidence as i32)
        .bind(parsed.summary.delivery_note_count as i32)
        .bind(parsed.summary.item_count as i32)
        .bind(issues_to_value(&[warning.clone()]))
        .bind(issues_to_value(&[] as &[ImportIssue]))
        .execute(&state.pool)
        .await?;
        let mut r = base("DUPLICATE_ACTIVE", vec![warning]);
        r.database_changes = Some(DatabaseChanges::zero());
        return Ok(r);
    }

    let upload_id = cuid2::create_id();
    sqlx::query(
        r#"INSERT INTO "Upload"
           ("id","originalFileName","fileHash","fileSize","mimeType","importStatus","warnings","errors","createdAt","updatedAt")
           VALUES ($1,$2,$3,$4,$5,'PROCESSING',$6,$7,now(),now())"#,
    )
    .bind(&upload_id)
    .bind(&file_name)
    .bind(&file_hash)
    .bind(file_size as i32)
    .bind(if payload.mime_type.is_empty() { None } else { Some(payload.mime_type.as_str()) })
    .bind(issues_to_value(&[] as &[ImportIssue]))
    .bind(issues_to_value(&[] as &[ImportIssue]))
    .execute(&state.pool)
    .await?;

    let actor = payload.actor.clone().unwrap_or_else(system_actor);
    let mut tx = state.pool.begin().await?;
    match import_purchase_order(&mut tx, &file_hash, &parsed, &upload_id, import_status, &actor).await {
        Ok(imported) => {
            tx.commit().await?;
            let status = if imported.duplicate {
                "DUPLICATE_ACTIVE"
            } else if import_status == "REIMPORT_AFTER_DELETE" {
                "REIMPORT_AFTER_DELETE"
            } else {
                "IMPORTED"
            };
            let mut r = base(status, imported.warnings.clone());
            r.delivery_notes = imported.delivery_notes;
            r.items = imported.items;
            r.purchase_orders = imported.purchase_orders;
            r.database_changes = Some(imported.database_changes);
            Ok(r)
        }
        Err(e) => {
            let _ = tx.rollback().await;
            // Concurrent-PO race: NEW_FILE/REIMPORT that collided inside tx.
            if import_status == "NEW_FILE" || import_status == "REIMPORT_AFTER_DELETE" {
                if let Ok(Some(row)) = sqlx::query(
                    r#"SELECT id FROM "PurchaseOrder"
                       WHERE "companyCode"=$1 AND "normalizedPoNumber"=$2 AND "deletedAt" IS NULL
                       ORDER BY "createdAt" ASC LIMIT 1"#,
                )
                .bind(&parsed.company_code)
                .bind(&parsed.normalized_po_number)
                .fetch_optional(&state.pool)
                .await
                {
                    let concurrent_id: String = row.try_get("id").unwrap_or_default();
                    let warning = ImportIssue::new(
                        "DUPLICATE_FILE",
                        "Data PO yang sama baru saja di-import oleh proses lain.",
                    );
                    let _ = sqlx::query(
                        r#"UPDATE "Upload" SET "importStatus"='DUPLICATE',"warnings"=$2,"updatedAt"=now() WHERE id=$1"#,
                    )
                    .bind(&upload_id)
                    .bind(issues_to_value(&[warning.clone()]))
                    .execute(&state.pool)
                    .await;
                    let mut r = base("DUPLICATE_ACTIVE", vec![warning]);
                    r.existing_purchase_order_id = Some(concurrent_id);
                    r.database_changes = Some(DatabaseChanges::zero());
                    return Ok(r);
                }
            }
            // ponytail: TS distinguishes ImportPipelineError issues here; commit
            // path errors are DB errors in practice (parse already succeeded),
            // so IMPORT_FAILED fallback matches the observable result.
            let _ = e;
            let errors = vec![ImportIssue::new(
                "IMPORT_FAILED",
                "Import gagal dan tidak ada data dari file ini yang disimpan.",
            )];
            let _ = sqlx::query(
                r#"UPDATE "Upload" SET "importStatus"='FAILED',"errors"=$2,"warnings"=$3,"updatedAt"=now() WHERE id=$1"#,
            )
            .bind(&upload_id)
            .bind(issues_to_value(&errors))
            .bind(issues_to_value(&[] as &[ImportIssue]))
            .execute(&state.pool)
            .await;
            let mut r = failed_result(file_name.clone(), errors, Vec::new());
            r.classification = Some(classification.to_string());
            r.company_code = Some(parsed.company_code.clone());
            r.company_name = Some(parsed.company_name.clone());
            r.extension = Some(file_extension(&file_name));
            r.file_size = Some(file_size);
            r.period = parsed.period.clone();
            r.po_number = Some(parsed.po_number.clone());
            Ok(r)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_delivery_note_code_shape() {
        let code = create_stable_delivery_note_code("sof", "101/ABC/VII/2026", "cianjur");
        assert!(code.starts_with("SJ-"));
        assert_eq!(code.len(), 19);
        assert!(code[3..].chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()));
        // deterministic
        assert_eq!(code, create_stable_delivery_note_code("SOF", "101/ABC/VII/2026", "cianjur"));
    }

    #[test]
    fn system_actor_shape() {
        let a = system_actor();
        assert_eq!(a.name, "SYSTEM");
        assert_eq!(a.identifier, "SYSTEM");
        assert_eq!(a.role, "SYSTEM");
        assert!(a.id.is_none());
    }
}
