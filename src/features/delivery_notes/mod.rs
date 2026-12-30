pub mod print_audit;

use axum::{
    extract::{Form, Path, Query, State},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use axum_extra::extract::cookie::CookieJar;
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use crate::error::AppError;
use crate::features::po::shared::*;
use crate::models::{DeliveryNote, DeliveryNoteItem};
use crate::state::AppState;

use print_audit::{calculate_next_print_audit, CurrentPrintAudit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/surat-jalan", get(list_page))
        .route("/surat-jalan/{id}", get(detail_page))
        .route("/surat-jalan/{id}/edit", get(edit_page))
        .route("/surat-jalan/{id}/edit", post(edit_action))
        .route(
            "/surat-jalan/{id}/confirm-printed",
            post(confirm_printed_action),
        )
}

// ---------- row types ----------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DnListRow {
    pub id: String,
    pub purchase_order_id: String,
    pub unique_code: String,
    pub document_number: Option<String>,
    pub document_date: Option<DateTime<Utc>>,
    pub recipient_company_name: String,
    pub branch_name: String,
    pub print_status: String,
    pub updated_at: DateTime<Utc>,
    pub item_count: i64,
    pub po_number: String,
    pub company_code: String,
    pub company_name: String,
}

pub async fn query_delivery_notes(
    pool: &sqlx::PgPool,
    purchase_order_id: Option<&str>,
    q: &str,
    status: &str,
    page: i64,
    limit: i64,
    skip: i64,
) -> Result<(Vec<DnListRow>, i64), AppError> {
    let _ = page;
    let terms: Vec<String> = if q.trim().is_empty() {
        Vec::new()
    } else {
        q.trim().split_whitespace().take(6).map(|s| s.to_string()).collect()
    };
    let mut slots: Vec<String> = terms;
    while slots.len() < 6 { slots.push(String::new()); }
    let po_id = purchase_order_id.unwrap_or("");
    let print_status = match status {
        "not-printed" => "NOT_PRINTED",
        "printed" => "PRINTED",
        _ => "",
    };
    let data: Vec<DnListRow> = sqlx::query_as(
        r#"SELECT dn.id, dn."purchaseOrderId" AS purchase_order_id,
                  dn."uniqueCode" AS unique_code, dn."documentNumber" AS document_number,
                  dn."documentDate" AS document_date,
                  dn."recipientCompanyName" AS recipient_company_name,
                  dn."branchName" AS branch_name, dn."printStatus"::text AS print_status,
                  dn."updatedAt" AS updated_at,
                  (SELECT COUNT(*) FROM "DeliveryNoteItem" i WHERE i."deliveryNoteId" = dn.id) AS item_count,
                  po."poNumber" AS po_number, po."companyCode" AS company_code,
                  po."companyName" AS company_name
           FROM "DeliveryNote" dn
           JOIN "PurchaseOrder" po ON po.id = dn."purchaseOrderId"
           WHERE dn."deletedAt" IS NULL
             AND ($1 = '' OR dn."purchaseOrderId" = $1)
             AND ($2 = '' OR dn."printStatus" = $2::"PrintStatus")
             AND ($3 = '' OR dn."branchName" ILIKE '%'||$3||'%' OR dn."normalizedBranchName" ILIKE '%'||$3||'%' OR dn."originalBranchName" ILIKE '%'||$3||'%' OR dn."uniqueCode" ILIKE '%'||$3||'%' OR dn."documentNumber" ILIKE '%'||$3||'%' OR dn."recipientCompanyName" ILIKE '%'||$3||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$3||'%' OR po."normalizedPoNumber" ILIKE '%'||$3||'%' OR po."companyCode" ILIKE '%'||$3||'%' OR po."companyName" ILIKE '%'||$3||'%'))) AND ($4 = '' OR dn."branchName" ILIKE '%'||$4||'%' OR dn."normalizedBranchName" ILIKE '%'||$4||'%' OR dn."originalBranchName" ILIKE '%'||$4||'%' OR dn."uniqueCode" ILIKE '%'||$4||'%' OR dn."documentNumber" ILIKE '%'||$4||'%' OR dn."recipientCompanyName" ILIKE '%'||$4||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$4||'%' OR po."normalizedPoNumber" ILIKE '%'||$4||'%' OR po."companyCode" ILIKE '%'||$4||'%' OR po."companyName" ILIKE '%'||$4||'%'))) AND ($5 = '' OR dn."branchName" ILIKE '%'||$5||'%' OR dn."normalizedBranchName" ILIKE '%'||$5||'%' OR dn."originalBranchName" ILIKE '%'||$5||'%' OR dn."uniqueCode" ILIKE '%'||$5||'%' OR dn."documentNumber" ILIKE '%'||$5||'%' OR dn."recipientCompanyName" ILIKE '%'||$5||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$5||'%' OR po."normalizedPoNumber" ILIKE '%'||$5||'%' OR po."companyCode" ILIKE '%'||$5||'%' OR po."companyName" ILIKE '%'||$5||'%'))) AND ($6 = '' OR dn."branchName" ILIKE '%'||$6||'%' OR dn."normalizedBranchName" ILIKE '%'||$6||'%' OR dn."originalBranchName" ILIKE '%'||$6||'%' OR dn."uniqueCode" ILIKE '%'||$6||'%' OR dn."documentNumber" ILIKE '%'||$6||'%' OR dn."recipientCompanyName" ILIKE '%'||$6||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$6||'%' OR po."normalizedPoNumber" ILIKE '%'||$6||'%' OR po."companyCode" ILIKE '%'||$6||'%' OR po."companyName" ILIKE '%'||$6||'%'))) AND ($7 = '' OR dn."branchName" ILIKE '%'||$7||'%' OR dn."normalizedBranchName" ILIKE '%'||$7||'%' OR dn."originalBranchName" ILIKE '%'||$7||'%' OR dn."uniqueCode" ILIKE '%'||$7||'%' OR dn."documentNumber" ILIKE '%'||$7||'%' OR dn."recipientCompanyName" ILIKE '%'||$7||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$7||'%' OR po."normalizedPoNumber" ILIKE '%'||$7||'%' OR po."companyCode" ILIKE '%'||$7||'%' OR po."companyName" ILIKE '%'||$7||'%'))) AND ($8 = '' OR dn."branchName" ILIKE '%'||$8||'%' OR dn."normalizedBranchName" ILIKE '%'||$8||'%' OR dn."originalBranchName" ILIKE '%'||$8||'%' OR dn."uniqueCode" ILIKE '%'||$8||'%' OR dn."documentNumber" ILIKE '%'||$8||'%' OR dn."recipientCompanyName" ILIKE '%'||$8||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$8||'%' OR po."normalizedPoNumber" ILIKE '%'||$8||'%' OR po."companyCode" ILIKE '%'||$8||'%' OR po."companyName" ILIKE '%'||$8||'%')))
           ORDER BY po."createdAt" DESC, dn."branchName" ASC, dn.id ASC
           LIMIT $9 OFFSET $10"#,
    )
    .bind(po_id).bind(print_status)
    .bind(&slots[0]).bind(&slots[1]).bind(&slots[2]).bind(&slots[3]).bind(&slots[4]).bind(&slots[5])
    .bind(limit).bind(skip)
    .fetch_all(pool).await?;
    let total: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM "DeliveryNote" dn
           JOIN "PurchaseOrder" po ON po.id = dn."purchaseOrderId"
           WHERE dn."deletedAt" IS NULL
             AND ($1 = '' OR dn."purchaseOrderId" = $1)
             AND ($2 = '' OR dn."printStatus" = $2::"PrintStatus")
             AND ($3 = '' OR dn."branchName" ILIKE '%'||$3||'%' OR dn."normalizedBranchName" ILIKE '%'||$3||'%' OR dn."originalBranchName" ILIKE '%'||$3||'%' OR dn."uniqueCode" ILIKE '%'||$3||'%' OR dn."documentNumber" ILIKE '%'||$3||'%' OR dn."recipientCompanyName" ILIKE '%'||$3||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$3||'%' OR po."normalizedPoNumber" ILIKE '%'||$3||'%' OR po."companyCode" ILIKE '%'||$3||'%' OR po."companyName" ILIKE '%'||$3||'%'))) AND ($4 = '' OR dn."branchName" ILIKE '%'||$4||'%' OR dn."normalizedBranchName" ILIKE '%'||$4||'%' OR dn."originalBranchName" ILIKE '%'||$4||'%' OR dn."uniqueCode" ILIKE '%'||$4||'%' OR dn."documentNumber" ILIKE '%'||$4||'%' OR dn."recipientCompanyName" ILIKE '%'||$4||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$4||'%' OR po."normalizedPoNumber" ILIKE '%'||$4||'%' OR po."companyCode" ILIKE '%'||$4||'%' OR po."companyName" ILIKE '%'||$4||'%'))) AND ($5 = '' OR dn."branchName" ILIKE '%'||$5||'%' OR dn."normalizedBranchName" ILIKE '%'||$5||'%' OR dn."originalBranchName" ILIKE '%'||$5||'%' OR dn."uniqueCode" ILIKE '%'||$5||'%' OR dn."documentNumber" ILIKE '%'||$5||'%' OR dn."recipientCompanyName" ILIKE '%'||$5||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$5||'%' OR po."normalizedPoNumber" ILIKE '%'||$5||'%' OR po."companyCode" ILIKE '%'||$5||'%' OR po."companyName" ILIKE '%'||$5||'%'))) AND ($6 = '' OR dn."branchName" ILIKE '%'||$6||'%' OR dn."normalizedBranchName" ILIKE '%'||$6||'%' OR dn."originalBranchName" ILIKE '%'||$6||'%' OR dn."uniqueCode" ILIKE '%'||$6||'%' OR dn."documentNumber" ILIKE '%'||$6||'%' OR dn."recipientCompanyName" ILIKE '%'||$6||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$6||'%' OR po."normalizedPoNumber" ILIKE '%'||$6||'%' OR po."companyCode" ILIKE '%'||$6||'%' OR po."companyName" ILIKE '%'||$6||'%'))) AND ($7 = '' OR dn."branchName" ILIKE '%'||$7||'%' OR dn."normalizedBranchName" ILIKE '%'||$7||'%' OR dn."originalBranchName" ILIKE '%'||$7||'%' OR dn."uniqueCode" ILIKE '%'||$7||'%' OR dn."documentNumber" ILIKE '%'||$7||'%' OR dn."recipientCompanyName" ILIKE '%'||$7||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$7||'%' OR po."normalizedPoNumber" ILIKE '%'||$7||'%' OR po."companyCode" ILIKE '%'||$7||'%' OR po."companyName" ILIKE '%'||$7||'%'))) AND ($8 = '' OR dn."branchName" ILIKE '%'||$8||'%' OR dn."normalizedBranchName" ILIKE '%'||$8||'%' OR dn."originalBranchName" ILIKE '%'||$8||'%' OR dn."uniqueCode" ILIKE '%'||$8||'%' OR dn."documentNumber" ILIKE '%'||$8||'%' OR dn."recipientCompanyName" ILIKE '%'||$8||'%' OR EXISTS (SELECT 1 FROM "PurchaseOrder" po WHERE po.id = dn."purchaseOrderId" AND (po."poNumber" ILIKE '%'||$8||'%' OR po."normalizedPoNumber" ILIKE '%'||$8||'%' OR po."companyCode" ILIKE '%'||$8||'%' OR po."companyName" ILIKE '%'||$8||'%')))"#,
    )
    .bind(po_id).bind(print_status)
    .bind(&slots[0]).bind(&slots[1]).bind(&slots[2]).bind(&slots[3]).bind(&slots[4]).bind(&slots[5])
    .fetch_one(pool).await?;
    Ok((data, total))
}

async fn load_dn(pool: &sqlx::PgPool, id: &str) -> Result<Option<DeliveryNote>, AppError> {
    let dn: Option<DeliveryNote> = sqlx::query_as(
        r#"SELECT id, "purchaseOrderId" AS purchase_order_id, "uniqueCode" AS unique_code,
                  "documentNumber" AS document_number, "documentDate" AS document_date,
                  "recipientCompanyName" AS recipient_company_name,
                  "originalBranchName" AS original_branch_name, "branchName" AS branch_name,
                  "normalizedBranchName" AS normalized_branch_name,
                  "vehicleName" AS vehicle_name, "vehicleNumber" AS vehicle_number,
                  "additionalPoNumber" AS additional_po_number,
                  "recipientName" AS recipient_name, "printStatus"::text AS print_status,
                  "firstPrintedAt" AS first_printed_at, "lastPrintedAt" AS last_printed_at,
                  "printCount" AS print_count, "deletedAt" AS deleted_at,
                  "deletedById" AS deleted_by_id, "deletionReason" AS deletion_reason,
                  "trashBatchId" AS trash_batch_id, "createdAt" AS created_at,
                  "updatedAt" AS updated_at
           FROM "DeliveryNote" WHERE id = $1 AND "deletedAt" IS NULL"#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(dn)
}

async fn load_dn_items(
    pool: &sqlx::PgPool,
    dn_id: &str,
) -> Result<Vec<DeliveryNoteItem>, AppError> {
    let items: Vec<DeliveryNoteItem> = sqlx::query_as(
        r#"SELECT id, "deliveryNoteId" AS delivery_note_id,
                  "originalProductName" AS original_product_name,
                  "displayProductName" AS display_product_name,
                  "normalizedProductName" AS normalized_product_name,
                  "sourceQuantity" AS source_quantity, quantity, unit, description,
                  "sortOrder" AS sort_order, "isManuallyEdited" AS is_manually_edited,
                  "createdAt" AS created_at, "updatedAt" AS updated_at
           FROM "DeliveryNoteItem" WHERE "deliveryNoteId" = $1
           ORDER BY "sortOrder" ASC, id ASC"#,
    )
    .bind(dn_id)
    .fetch_all(pool)
    .await?;
    Ok(items)
}

async fn has_pdf_export(pool: &sqlx::PgPool, dn_id: &str) -> Result<bool, AppError> {
    let exists: Option<String> = sqlx::query_scalar(
        r#"SELECT id FROM "AuditEvent"
           WHERE "entityType" = 'DELIVERY_NOTE' AND "entityId" = $1 AND action = 'PDF_EXPORT'
           LIMIT 1"#,
    )
    .bind(dn_id)
    .fetch_optional(pool)
    .await?;
    Ok(exists.is_some())
}

fn render(state: &AppState, template: &str, ctx: Value) -> Result<Response, AppError> {
    let tmpl = state
        .templates
        .get_template(template)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let html = tmpl
        .render(json_to_value(&ctx))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(Html(html).into_response())
}

fn err_enc_url(msg: &str) -> String {
    let mut out = String::new();
    for b in msg.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

// ---------- GET /surat-jalan ----------

#[derive(Debug, Deserialize)]
pub struct DnListQuery {
    pub q: Option<String>,
    pub status: Option<String>,
    pub page: Option<String>,
    pub limit: Option<String>,
    pub purchase_order_id: Option<String>,
}

pub async fn list_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(q): Query<DnListQuery>,
) -> Result<Response, AppError> {
    let (_s, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(crate::auth::AuthError::Unauthorized) | Err(crate::auth::AuthError::Forbidden) => {
            return Ok(Redirect::to("/login").into_response())
        }
        Err(e) => return Err(AppError::from(e)),
    };
    let search = q.q.clone().unwrap_or_default();
    let status_raw = q.status.clone().unwrap_or_else(|| "all".to_string());
    let status_val = match status_raw.as_str() {
        "not-printed" | "printed" => status_raw.clone(),
        _ => "all".to_string(),
    };
    let page: i64 = q
        .page
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|p| *p >= 1)
        .unwrap_or(1);
    let limit: i64 = q
        .limit
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|l| (1..=100).contains(l))
        .unwrap_or(20);
    let skip = (page - 1) * limit;
    let (rows, total) = query_delivery_notes(
        &state.pool,
        q.purchase_order_id.as_deref(),
        &search,
        &status_val,
        page,
        limit,
        skip,
    )
    .await?;
    let total_pages = if limit > 0 { (total + limit - 1) / limit } else { 0 };
    let items: Vec<Value> = rows
        .iter()
        .map(|d| {
            json!({
                "id": d.id,
                "unique_code": d.unique_code,
                "document_number": d.document_number,
                "branch_name": d.branch_name,
                "recipient_company_name": d.recipient_company_name,
                "print_status": d.print_status,
                "print_status_label": if d.print_status == "PRINTED" { "Sudah Dicetak" } else { "Belum Dicetak" },
                "print_status_class": if d.print_status == "PRINTED" { "badge-success" } else { "badge-neutral" },
                "updated_at_label": fmt_id_date(&d.updated_at),
                "po_number": d.po_number,
                "company_code": d.company_code,
                "company_name": d.company_name,
                "item_count": d.item_count,
            })
        })
        .collect();
    let (nav_items, breadcrumbs) = workspace_shell(&user, "/surat-jalan");
    let view = json!({
        "user_name": user.username,
        "nav_items": nav_items,
        "breadcrumbs": breadcrumbs,
        "q": search,
        "status": status_val,
        "delivery_notes": items,
        "has_delivery_notes": !rows.is_empty(),
        "has_filter": !search.trim().is_empty() || status_val != "all",
        "page": page,
        "limit": limit,
        "total_pages": total_pages,
        "prev_page": page - 1,
        "next_page": page + 1,
        "has_prev": page > 1,
        "has_next": page < total_pages,
    });
    render(&state, "delivery_notes/list.html", view)
}

// ---------- GET /surat-jalan/{id} ----------

pub async fn detail_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let (_s, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(crate::auth::AuthError::Unauthorized) | Err(crate::auth::AuthError::Forbidden) => {
            return Ok(Redirect::to("/login").into_response())
        }
        Err(e) => return Err(AppError::from(e)),
    };
    let dn = match load_dn(&state.pool, &id).await? {
        Some(d) => d,
        None => return Err(AppError::NotFound("Not Found".to_string())),
    };
    let po = crate::features::po::load_active_po(&state.pool, &dn.purchase_order_id).await?;
    let po = match po {
        Some(p) => p,
        None => return Err(AppError::NotFound("Not Found".to_string())),
    };
    let items = load_dn_items(&state.pool, &id).await?;
    let has_downloaded = has_pdf_export(&state.pool, &id).await?;
    let item_views: Vec<Value> = items
        .iter()
        .map(|i| {
            json!({
                "quantity": i.quantity.to_string(),
                "unit": i.unit,
                "display_product_name": i.display_product_name,
                "description": i.description,
            })
        })
        .collect();
    let (nav_items, breadcrumbs) = workspace_shell(&user, &format!("/surat-jalan/{id}"));
    let view = json!({
        "user_name": user.username,
        "nav_items": nav_items,
        "breadcrumbs": breadcrumbs,
        "has_been_downloaded": has_downloaded,
        "dn": {
            "id": dn.id,
            "purchase_order_id": dn.purchase_order_id,
            "unique_code": dn.unique_code,
            "document_number": dn.document_number,
            "document_date_label": dn.document_date.as_ref().map(|d| fmt_id_date(d)),
            "recipient_company_name": dn.recipient_company_name,
            "branch_name": dn.branch_name,
            "vehicle_name": dn.vehicle_name,
            "vehicle_number": dn.vehicle_number,
            "additional_po_number": dn.additional_po_number,
            "recipient_name": dn.recipient_name,
            "print_status": dn.print_status,
            "print_status_label": if dn.print_status == "PRINTED" { "Sudah Dicetak" } else { "Belum Dicetak" },
            "print_status_class": if dn.print_status == "PRINTED" { "badge-success" } else { "badge-neutral" },
            "created_at_label": fmt_id_datetime(&dn.created_at),
            "updated_at_label": fmt_id_datetime(&dn.updated_at),
            "first_printed_at_label": dn.first_printed_at.as_ref().map(|d| fmt_id_datetime(d)),
            "last_printed_at_label": dn.last_printed_at.as_ref().map(|d| fmt_id_datetime(d)),
            "print_count": dn.print_count,
            "updated_at_iso": dn.updated_at.to_rfc3339(),
        },
        "po": {
            "id": po.id,
            "po_number": po.po_number,
            "company_code": po.company_code,
            "company_name": po.company_name,
        },
        "items": item_views,
        "has_items": !items.is_empty(),
    });
    render(&state, "delivery_notes/detail.html", view)
}

// ---------- GET /surat-jalan/{id}/edit ----------

pub async fn edit_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let (_s, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(crate::auth::AuthError::Unauthorized) | Err(crate::auth::AuthError::Forbidden) => {
            return Ok(Redirect::to("/login").into_response())
        }
        Err(e) => return Err(AppError::from(e)),
    };
    let dn = match load_dn(&state.pool, &id).await? {
        Some(d) => d,
        None => return Err(AppError::NotFound("Not Found".to_string())),
    };
    let po = crate::features::po::load_active_po(&state.pool, &dn.purchase_order_id).await?;
    let po = match po {
        Some(p) => p,
        None => return Err(AppError::NotFound("Not Found".to_string())),
    };
    let items = load_dn_items(&state.pool, &id).await?;
    let item_views: Vec<Value> = items
        .iter()
        .enumerate()
        .map(|(idx, i)| {
            json!({
                "idx": idx,
                "id": i.id,
                "quantity": i.quantity.to_string(),
                "unit": i.unit.clone().unwrap_or_default(),
                "display_product_name": i.display_product_name,
                "description": i.description.clone().unwrap_or_default(),
                "sort_order": i.sort_order,
            })
        })
        .collect();
    let error = q.get("error").cloned();
    let (nav_items, breadcrumbs) = workspace_shell(&user, &format!("/surat-jalan/{id}/edit"));
    let view = json!({
        "user_name": user.username,
        "nav_items": nav_items,
        "breadcrumbs": breadcrumbs,
        "error": error,
        "dn": {
            "id": dn.id,
            "document_number": dn.document_number.unwrap_or_default(),
            "document_date": dn.document_date.as_ref().map(|d| fmt_id_date_key(d)).unwrap_or_default(),
            "recipient_company_name": dn.recipient_company_name,
            "branch_name": dn.branch_name,
            "recipient_name": dn.recipient_name.unwrap_or_default(),
            "vehicle_name": dn.vehicle_name.unwrap_or_default(),
            "vehicle_number": dn.vehicle_number.unwrap_or_default(),
            "additional_po_number": dn.additional_po_number.unwrap_or_default(),
            "updated_at_iso": dn.updated_at.to_rfc3339(),
        },
        "po_number": po.po_number,
        "items": item_views,
    });
    render(&state, "delivery_notes/edit.html", view)
}

// ---------- DN update service (port of services/index.ts#updateDeliveryNote) ----------

#[derive(Debug, Clone)]
pub struct DnItemInput {
    pub id: Option<String>,
    pub quantity_raw: String,
    pub unit: Option<String>,
    pub display_product_name: String,
    pub description: Option<String>,
    pub sort_order: i32,
    pub is_manually_edited: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct DnEditInput {
    pub id: String,
    pub document_number: Option<String>,
    pub document_date_raw: Option<String>,
    pub po_number: String,
    pub branch_name: String,
    pub recipient_company_name: String,
    pub recipient_name: Option<String>,
    pub vehicle_name: Option<String>,
    pub vehicle_number: Option<String>,
    pub additional_po_number: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub items: Vec<DnItemInput>,
}

fn optional_text(v: &Option<String>) -> Option<String> {
    let t = v.as_deref().unwrap_or("").trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

fn document_date(v: &Option<String>) -> Option<DateTime<Utc>> {
    let s = v.as_deref().unwrap_or("");
    if s.is_empty() {
        return None;
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .ok()
        .map(|d| d.and_hms_opt(0, 0, 0).unwrap())
        .map(|n| DateTime::<Utc>::from_naive_utc_and_offset(n, Utc))
}

fn date_key(v: &Option<DateTime<Utc>>) -> String {
    v.as_ref()
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

pub enum DnUpdateOutcome {
    Success { purchase_order_id: String },
    Error(String),
    Concurrency,
    InternalError,
}

pub async fn update_delivery_note(
    pool: &sqlx::PgPool,
    actor: &crate::models::User,
    data: &DnEditInput,
) -> DnUpdateOutcome {
    // Validation mirrors deliveryNoteEditSchema (service re-parses).
    if data.po_number.is_empty()
        || data.branch_name.is_empty()
        || data.recipient_company_name.is_empty()
        || data.items.is_empty()
    {
        return DnUpdateOutcome::Error("Data tidak valid".to_string());
    }
    if let Some(dd) = &data.document_date_raw {
        if !dd.is_empty() && NaiveDate::parse_from_str(dd, "%Y-%m-%d").is_err() {
            return DnUpdateOutcome::Error("Data tidak valid".to_string());
        }
    }
    for it in &data.items {
        let qty_ok = it
            .quantity_raw
            .trim()
            .parse::<f64>()
            .map(|n| n > 0.0 && n.is_finite())
            .unwrap_or(false);
        if !qty_ok || it.display_product_name.is_empty() {
            return DnUpdateOutcome::Error("Data tidak valid".to_string());
        }
    }

    let result: Result<DnUpdateOutcome, sqlx::Error> = async {
        let mut tx = pool.begin().await?;
        let current: Option<DeliveryNote> = sqlx::query_as(
            r#"SELECT "purchaseOrderId" AS purchase_order_id, "uniqueCode" AS unique_code,
                      "documentNumber" AS document_number, "documentDate" AS document_date,
                      "recipientCompanyName" AS recipient_company_name,
                      "originalBranchName" AS original_branch_name, "branchName" AS branch_name,
                      "normalizedBranchName" AS normalized_branch_name,
                      "vehicleName" AS vehicle_name, "vehicleNumber" AS vehicle_number,
                      "additionalPoNumber" AS additional_po_number,
                      "recipientName" AS recipient_name, "printStatus"::text AS print_status,
                      "firstPrintedAt" AS first_printed_at, "lastPrintedAt" AS last_printed_at,
                      "printCount" AS print_count, "deletedAt" AS deleted_at,
                      "deletedById" AS deleted_by_id, "deletionReason" AS deletion_reason,
                      "trashBatchId" AS trash_batch_id, "createdAt" AS created_at,
                      "updatedAt" AS updated_at
               FROM "DeliveryNote" WHERE id = $1 AND "deletedAt" IS NULL"#,
        )
        .bind(&data.id)
        .fetch_optional(&mut *tx)
        .await?;
        let current = match current {
            Some(c) => c,
            None => {
                tx.rollback().await.ok();
                return Ok(DnUpdateOutcome::Error("Surat jalan tidak ditemukan".to_string()));
            }
        };
        if current.updated_at != data.updated_at {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Concurrency);
        }
        let po: Option<crate::models::PurchaseOrder> = sqlx::query_as(
            r#"SELECT id, "companyCode" AS company_code, "companyName" AS company_name,
                      "poNumber" AS po_number, "normalizedPoNumber" AS normalized_po_number,
                      period, "lastSourceUploadId" AS last_source_upload_id,
                      "deletedAt" AS deleted_at, "deletedById" AS deleted_by_id,
                      "deletionReason" AS deletion_reason, "trashBatchId" AS trash_batch_id,
                      "createdAt" AS created_at, "updatedAt" AS updated_at
               FROM "PurchaseOrder" WHERE id = $1"#,
        )
        .bind(&current.purchase_order_id)
        .fetch_optional(&mut *tx)
        .await?;
        let po_norm = po.as_ref().map(|p| p.normalized_po_number.clone()).unwrap_or_default();
        if po_norm != normalize_po_number(&data.po_number) {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Error(
                "Nomor PO hanya dapat diubah melalui halaman Edit PO agar seluruh surat jalan tetap konsisten.".to_string(),
            ));
        }
        let branch_name = data.branch_name.trim().to_string();
        let duplicate_branch: Option<String> = sqlx::query_scalar(
            r#"SELECT id FROM "DeliveryNote"
               WHERE id <> $1 AND "purchaseOrderId" = $2
                 AND "branchName" ILIKE $3 LIMIT 1"#,
        )
        .bind(&data.id)
        .bind(&current.purchase_order_id)
        .bind(&branch_name)
        .fetch_optional(&mut *tx)
        .await?;
        if duplicate_branch.is_some() {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Error(
                "Nama cabang sudah ada di Purchase Order ini.".to_string(),
            ));
        }

        let current_items: Vec<DeliveryNoteItem> = sqlx::query_as(
            r#"SELECT id, "deliveryNoteId" AS delivery_note_id,
                      "originalProductName" AS original_product_name,
                      "displayProductName" AS display_product_name,
                      "normalizedProductName" AS normalized_product_name,
                      "sourceQuantity" AS source_quantity, quantity, unit, description,
                      "sortOrder" AS sort_order, "isManuallyEdited" AS is_manually_edited,
                      "createdAt" AS created_at, "updatedAt" AS updated_at
               FROM "DeliveryNoteItem" WHERE "deliveryNoteId" = $1
               ORDER BY "sortOrder" ASC, id ASC"#,
        )
        .bind(&data.id)
        .fetch_all(&mut *tx)
        .await?;

        let submitted_ids: Vec<String> = data
            .items
            .iter()
            .filter_map(|i| i.id.clone().filter(|s| !s.is_empty()))
            .collect();
        let uniq: HashSet<&String> = submitted_ids.iter().collect();
        if uniq.len() != submitted_ids.len() {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Error("Payload barang mengandung ID duplikat.".to_string()));
        }
        let current_ids: HashSet<&str> = current_items.iter().map(|i| i.id.as_str()).collect();
        if submitted_ids.iter().any(|id| !current_ids.contains(id.as_str())) {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Error(
                "Salah satu barang bukan milik surat jalan ini. Muat ulang halaman sebelum menyimpan.".to_string(),
            ));
        }
        let mut seen_names: HashSet<String> = HashSet::new();
        for item in &data.items {
            let normalized = normalize_lookup_key(&item.display_product_name);
            if seen_names.contains(&normalized) {
                tx.rollback().await.ok();
                return Ok(DnUpdateOutcome::Error(format!(
                    "Barang dengan nama yang sama sudah tersedia: {}",
                    item.display_product_name
                )));
            }
            seen_names.insert(normalized);
        }

        let next_document_date = document_date(&data.document_date_raw);
        let next_document_number = optional_text(&data.document_number);
        let next_recipient_company = data.recipient_company_name.trim().to_string();
        let next_recipient_name = optional_text(&data.recipient_name);
        let next_vehicle_name = optional_text(&data.vehicle_name);
        let next_vehicle_number = optional_text(&data.vehicle_number);
        let next_additional_po = optional_text(&data.additional_po_number);

        let document_changed = current.document_number != next_document_number
            || date_key(&current.document_date) != date_key(&next_document_date)
            || current.recipient_company_name != next_recipient_company
            || current.branch_name != branch_name
            || current.recipient_name != next_recipient_name
            || current.vehicle_name != next_vehicle_name
            || current.vehicle_number != next_vehicle_number
            || current.additional_po_number != next_additional_po;

        let mut items_changed = data.items.len() != current_items.len();
        if !items_changed {
            for item in &data.items {
                let existing = item
                    .id
                    .as_ref()
                    .and_then(|iid| current_items.iter().find(|c| &c.id == iid));
                let qty: Option<sqlx::types::BigDecimal> =
                    item.quantity_raw.trim().parse().ok();
                let changed_item = match (existing, qty) {
                    (Some(ex), Some(q)) => {
                        ex.quantity != q
                            || ex.unit.as_deref().map(str::trim).filter(|s| !s.is_empty())
                                != optional_text(&item.unit).as_deref()
                            || ex.display_product_name != item.display_product_name.trim()
                            || ex.description.as_deref().map(str::trim).filter(|s| !s.is_empty())
                                != optional_text(&item.description).as_deref()
                            || ex.sort_order != item.sort_order
                    }
                    _ => true,
                };
                if changed_item {
                    items_changed = true;
                    break;
                }
            }
        }

        if !document_changed && !items_changed {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Success {
                purchase_order_id: current.purchase_order_id.clone(),
            });
        }

        // Delete removed items.
        if submitted_ids.is_empty() {
            sqlx::query(r#"DELETE FROM "DeliveryNoteItem" WHERE "deliveryNoteId" = $1"#)
                .bind(&data.id)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query(
                r#"DELETE FROM "DeliveryNoteItem" WHERE "deliveryNoteId" = $1 AND id <> ALL($2)"#,
            )
            .bind(&data.id)
            .bind(&submitted_ids)
            .execute(&mut *tx)
            .await?;
        }

        let mut kept_identity_keys: HashSet<String> = current_items
            .iter()
            .filter(|i| submitted_ids.contains(&i.id))
            .map(|i| i.normalized_product_name.clone())
            .collect();

        for item in &data.items {
            let display_name = item.display_product_name.trim().to_string();
            let quantity: sqlx::types::BigDecimal = match item.quantity_raw.trim().parse() {
                Ok(q) => q,
                Err(_) => {
                    tx.rollback().await.ok();
                    return Ok(DnUpdateOutcome::Error("Data tidak valid".to_string()));
                }
            };
            let unit = optional_text(&item.unit);
            let description = optional_text(&item.description);
            if let Some(item_id) = &item.id {
                if item_id.is_empty() {
                    // treated as new below
                } else {
                    let existing = current_items.iter().find(|c| &c.id == item_id);
                    let existing = match existing {
                        Some(e) => e,
                        None => {
                            tx.rollback().await.ok();
                            return Ok(DnUpdateOutcome::Error(
                                "Barang surat jalan tidak ditemukan.".to_string(),
                            ));
                        }
                    };
                    let changed = existing.quantity != quantity
                        || existing.unit != unit
                        || existing.display_product_name != display_name
                        || existing.description != description
                        || existing.sort_order != item.sort_order;
                    if changed {
                        sqlx::query(
                            r#"UPDATE "DeliveryNoteItem"
                               SET quantity=$1, unit=$2, "displayProductName"=$3,
                                   description=$4, "sortOrder"=$5, "isManuallyEdited"=true,
                                   "updatedAt"=now()
                               WHERE id=$6 AND "deliveryNoteId"=$7"#,
                        )
                        .bind(&quantity)
                        .bind(&unit)
                        .bind(&display_name)
                        .bind(&description)
                        .bind(item.sort_order)
                        .bind(item_id)
                        .bind(&data.id)
                        .execute(&mut *tx)
                        .await?;
                    }
                    continue;
                }
            }
            // New item.
            let base_identity = normalize_lookup_key(&display_name);
            let normalized_product_name = if kept_identity_keys.contains(&base_identity) {
                format!("{}#manual-{}", base_identity, cuid2::create_id())
            } else {
                base_identity
            };
            kept_identity_keys.insert(normalized_product_name.clone());
            sqlx::query(
                r#"INSERT INTO "DeliveryNoteItem"
                   ("id","deliveryNoteId","originalProductName","displayProductName",
                    "normalizedProductName","sourceQuantity",quantity,unit,description,
                    "sortOrder","isManuallyEdited","createdAt","updatedAt")
                   VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,true,now(),now())"#,
            )
            .bind(cuid2::create_id())
            .bind(&data.id)
            .bind(&display_name)
            .bind(&display_name)
            .bind(&normalized_product_name)
            .bind(&quantity)
            .bind(&quantity)
            .bind(&unit)
            .bind(&description)
            .bind(item.sort_order)
            .execute(&mut *tx)
            .await?;
        }

        let next_print_status = if current.print_status == "PRINTED" {
            "NOT_PRINTED"
        } else {
            current.print_status.as_str()
        };
        let updated = sqlx::query(
            r#"UPDATE "DeliveryNote"
               SET "documentNumber"=$1,"documentDate"=$2,"recipientCompanyName"=$3,
                   "branchName"=$4,"recipientName"=$5,"vehicleName"=$6,
                   "vehicleNumber"=$7,"additionalPoNumber"=$8,
                   "printStatus"=$9::"PrintStatus","updatedAt"=now()
               WHERE id=$10 AND "updatedAt"=$11"#,
        )
        .bind(&next_document_number)
        .bind(&next_document_date)
        .bind(&next_recipient_company)
        .bind(&branch_name)
        .bind(&next_recipient_name)
        .bind(&next_vehicle_name)
        .bind(&next_vehicle_number)
        .bind(&next_additional_po)
        .bind(next_print_status)
        .bind(&data.id)
        .bind(data.updated_at)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Concurrency);
        }

        let document_before = json!({
            "documentNumber": current.document_number,
            "documentDate": current.document_date.as_ref().map(|d| d.format("%Y-%m-%d").to_string()),
            "recipientCompanyName": current.recipient_company_name,
            "branchName": current.branch_name,
            "recipientName": current.recipient_name,
            "vehicleName": current.vehicle_name,
            "vehicleNumber": current.vehicle_number,
            "additionalPoNumber": current.additional_po_number,
        });
        let document_after = json!({
            "documentNumber": next_document_number,
            "documentDate": next_document_date.as_ref().map(|d| d.format("%Y-%m-%d").to_string()),
            "recipientCompanyName": next_recipient_company,
            "branchName": branch_name,
            "recipientName": next_recipient_name,
            "vehicleName": next_vehicle_name,
            "vehicleNumber": next_vehicle_number,
            "additionalPoNumber": next_additional_po,
        });
        let entity_label = if !current.branch_name.is_empty() {
            current.branch_name.clone()
        } else {
            current.unique_code.clone()
        };

        if document_changed || items_changed {
            record_audit_event_tx(
                &mut tx,
                actor,
                "DELIVERY_NOTE",
                &data.id,
                Some(&entity_label),
                "UPDATE",
                "DELIVERY_NOTE_EDITOR",
                if document_changed { Some(document_before.clone()) } else { None },
                if document_changed { Some(document_after.clone()) } else { None },
                Some(json!({
                    "purchaseOrderId": current.purchase_order_id,
                    "poNumber": po_norm,
                    "itemsChanged": items_changed,
                    "documentChanged": document_changed,
                })),
                Some(&data.id),
            )
            .await?;
        }
        if current.print_status == "PRINTED" {
            let before_obj = document_before.as_object().cloned().unwrap_or_default();
            let after_obj = document_after.as_object().cloned().unwrap_or_default();
            let edited_fields: Vec<Value> = after_obj
                .iter()
                .filter(|(k, v)| before_obj.get(*k) != Some(*v))
                .map(|(k, _)| json!(k))
                .collect();
            record_audit_event_tx(
                &mut tx,
                actor,
                "DELIVERY_NOTE",
                &data.id,
                Some(&entity_label),
                "PRINT_STATUS_RESET",
                "DELIVERY_NOTE_EDITOR",
                Some(json!({
                    "printStatus": current.print_status,
                    "printCount": current.print_count,
                })),
                Some(json!({
                    "printStatus": "NOT_PRINTED",
                    "printCount": current.print_count,
                })),
                Some(json!({
                    "previousStatus": current.print_status,
                    "newStatus": "NOT_PRINTED",
                    "editedFields": edited_fields,
                    "previousPrintCount": current.print_count,
                })),
                Some(&data.id),
            )
            .await?;
        }

        tx.commit().await?;
        Ok(DnUpdateOutcome::Success {
            purchase_order_id: current.purchase_order_id.clone(),
        })
    }
    .await;

    match result {
        Ok(o) => o,
        Err(e) => {
            tracing::error!(%e, "update DN failed");
            DnUpdateOutcome::InternalError
        }
    }
}

// ---------- POST /surat-jalan/{id}/edit ----------

pub async fn edit_action(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let (_s, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(_) => {
            return Ok(Redirect::to("/login").into_response());
        }
    };
    let get = |k: &str| form.get(k).map(|s| s.trim().to_string());
    let updated_at = form
        .get("updatedAt")
        .and_then(|s| parse_iso_datetime(s));
    let updated_at = match updated_at {
        Some(d) => d,
        None => {
            return Ok(Redirect::to(&format!(
                "/surat-jalan/{id}/edit?error={}",
                err_enc_url("Data tidak valid")
            ))
            .into_response())
        }
    };

    // Items: indexed fields item_{i}_id/quantity/unit/name/description/sort_order.
    let mut items: Vec<DnItemInput> = Vec::new();
    let mut idx = 0usize;
    loop {
        let q_key = format!("item_{idx}_quantity");
        let n_key = format!("item_{idx}_name");
        if !form.contains_key(&q_key) && !form.contains_key(&n_key) {
            break;
        }
        let item_id = form
            .get(&format!("item_{idx}_id"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let sort_order: i32 = form
            .get(&format!("item_{idx}_sort_order"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(idx as i32);
        items.push(DnItemInput {
            id: item_id,
            quantity_raw: form.get(&q_key).cloned().unwrap_or_default(),
            unit: form.get(&format!("item_{idx}_unit")).cloned(),
            display_product_name: form.get(&n_key).cloned().unwrap_or_default(),
            description: form.get(&format!("item_{idx}_description")).cloned(),
            sort_order,
            is_manually_edited: None,
        });
        idx += 1;
        if idx > 500 {
            break;
        }
    }

    // New-item rows appended by the server-rendered form (item_new_{k}_*).
    {
        let mut k = 0usize;
        loop {
            let q_key = format!("item_new_{k}_quantity");
            let n_key = format!("item_new_{k}_name");
            if !form.contains_key(&q_key) && !form.contains_key(&n_key) {
                break;
            }
            let name = form.get(&n_key).cloned().unwrap_or_default();
            let qty = form.get(&q_key).cloned().unwrap_or_default();
            if !name.trim().is_empty() && !qty.trim().is_empty() {
                let sort_order: i32 = form
                    .get(&format!("item_new_{k}_sort_order"))
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(items.len() as i32);
                items.push(DnItemInput {
                    id: None,
                    quantity_raw: qty,
                    unit: form.get(&format!("item_new_{k}_unit")).cloned(),
                    display_product_name: name,
                    description: form.get(&format!("item_new_{k}_description")).cloned(),
                    sort_order,
                    is_manually_edited: None,
                });
            }
            k += 1;
            if k > 100 { break; }
        }
    }

    let data = DnEditInput {
        id: id.clone(),
        document_number: get("documentNumber"),
        document_date_raw: get("documentDate"),
        po_number: get("poNumber").unwrap_or_default(),
        branch_name: get("branchName").unwrap_or_default(),
        recipient_company_name: get("recipientCompanyName").unwrap_or_default(),
        recipient_name: get("recipientName"),
        vehicle_name: get("vehicleName"),
        vehicle_number: get("vehicleNumber"),
        additional_po_number: get("additionalPoNumber"),
        updated_at,
        items,
    };
    let destination = form.get("destination").map(|s| s.as_str()).unwrap_or("detail");
    let outcome = update_delivery_note(&state.pool, &user, &data).await;
    match outcome {
        DnUpdateOutcome::Success { .. } => {
            let url = if destination == "preview" {
                format!("/surat-jalan/{id}/preview")
            } else {
                format!("/surat-jalan/{id}")
            };
            Ok(Redirect::to(&url).into_response())
        }
        DnUpdateOutcome::Concurrency => Ok(Redirect::to(&format!(
            "/surat-jalan/{id}/edit?error={}",
            err_enc_url("Data ini sudah diperbarui dari sesi lain. Muat ulang halaman sebelum menyimpan kembali.")
        ))
        .into_response()),
        DnUpdateOutcome::InternalError => Ok(Redirect::to(&format!(
            "/surat-jalan/{id}/edit?error={}",
            err_enc_url("Terjadi kesalahan sistem saat menyimpan data.")
        ))
        .into_response()),
        DnUpdateOutcome::Error(msg) => Ok(Redirect::to(&format!(
            "/surat-jalan/{id}/edit?error={}",
            err_enc_url(&msg)
        ))
        .into_response()),
    }
}

// ---------- POST /surat-jalan/{id}/confirm-printed ----------

#[derive(Debug, Deserialize)]
pub struct ConfirmPrintedForm {
    pub expected_updated_at: Option<String>,
    pub paper_profile: Option<String>,
    pub paper_width_mm: Option<String>,
    pub paper_height_mm: Option<String>,
    pub orientation: Option<String>,
    pub page_count: Option<String>,
}

pub async fn confirm_printed_action(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let (_s, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(_) => {
            return Ok((
                axum::http::StatusCode::UNAUTHORIZED,
                axum::Json(json!({ "error": { "message": "Sesi Anda telah berakhir. Silakan login kembali." } })),
            )
                .into_response())
        }
    };
    let expected_raw = form.get("expectedUpdatedAt").cloned().unwrap_or_default();
    let expected = parse_iso_datetime(&expected_raw);
    if id.is_empty() || expected.is_none() {
        return Ok((
            axum::http::StatusCode::BAD_REQUEST,
            axum::Json(json!({ "error": { "message": "Permintaan konfirmasi cetak tidak valid." } })),
        )
            .into_response());
    }
    let expected = expected.unwrap();

    let outcome_result: Result<DnUpdateOutcome, sqlx::Error> = async {
        let mut tx = state.pool.begin().await?;
        #[derive(Clone, sqlx::FromRow)]
        struct Cur {
            purchase_order_id: String,
            unique_code: String,
            branch_name: String,
            updated_at: DateTime<Utc>,
            first_printed_at: Option<DateTime<Utc>>,
            print_count: i32,
        }
        let current: Option<Cur> = sqlx::query_as(
            r#"SELECT "purchaseOrderId" AS purchase_order_id, "uniqueCode" AS unique_code,
                      "branchName" AS branch_name, "updatedAt" AS updated_at,
                      "firstPrintedAt" AS first_printed_at, "printCount" AS print_count
               FROM "DeliveryNote" WHERE id = $1 AND "deletedAt" IS NULL"#,
        )
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await?;
        let current = match current {
            Some(c) => c,
            None => {
                tx.rollback().await.ok();
                return Ok(DnUpdateOutcome::Error(
                    "Data Surat Jalan tidak ditemukan.".to_string(),
                ));
            }
        };
        if current.updated_at != expected {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Concurrency);
        }
        let next = calculate_next_print_audit(
            &CurrentPrintAudit {
                first_printed_at: current.first_printed_at,
                print_count: current.print_count,
            },
            Utc::now(),
        );
        let updated = sqlx::query(
            r#"UPDATE "DeliveryNote"
               SET "printStatus"=$1::"PrintStatus","firstPrintedAt"=$2,"lastPrintedAt"=$3,"printCount"=$4,"updatedAt"=now()
               WHERE id=$5 AND "updatedAt"=$6"#,
        )
        .bind(next.print_status)
        .bind(next.first_printed_at)
        .bind(next.last_printed_at)
        .bind(next.print_count)
        .bind(&id)
        .bind(expected)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            tx.rollback().await.ok();
            return Ok(DnUpdateOutcome::Concurrency);
        }
        let is_reprint = current.print_count > 0;
        let paper_profile = form
            .get("paperProfile")
            .map(|s| json!(s))
            .unwrap_or(Value::Null);
        let paper_width: Value = form
            .get("paperWidthMm")
            .and_then(|s| s.parse::<f64>().ok())
            .map(|n| json!(n))
            .unwrap_or(Value::Null);
        let paper_height: Value = form
            .get("paperHeightMm")
            .and_then(|s| s.parse::<f64>().ok())
            .map(|n| json!(n))
            .unwrap_or(Value::Null);
        let orientation = form
            .get("orientation")
            .map(|s| json!(s))
            .unwrap_or(Value::Null);
        let page_count: Value = form
            .get("pageCount")
            .and_then(|s| s.parse::<i64>().ok())
            .map(|n| json!(n))
            .unwrap_or(Value::Null);
        let metadata = json!({
            "paperProfile": paper_profile,
            "paperWidthMm": paper_width,
            "paperHeightMm": paper_height,
            "orientation": orientation,
            "pageCount": page_count,
            "previousPrintCount": current.print_count,
            "newPrintCount": next.print_count,
        });
        let label = if !current.branch_name.is_empty() {
            current.branch_name.clone()
        } else {
            current.unique_code.clone()
        };
        record_audit_event_tx(
            &mut tx,
            &user,
            "DELIVERY_NOTE",
            &id,
            Some(&label),
            if is_reprint { "REPRINT" } else { "PRINT" },
            "DELIVERY_NOTE_PRINT",
            None,
            Some(json!({
                "printStatus": next.print_status,
                "firstPrintedAt": next.first_printed_at.to_rfc3339(),
                "lastPrintedAt": next.last_printed_at.to_rfc3339(),
                "printCount": next.print_count,
            })),
            Some(metadata),
            None,
        )
        .await?;
        tx.commit().await?;
        Ok(DnUpdateOutcome::Success {
            purchase_order_id: current.purchase_order_id.clone(),
        })
    }
    .await;

    match outcome_result {
        Ok(DnUpdateOutcome::Success { .. }) => Ok((
            axum::http::StatusCode::OK,
            axum::Json(json!({ "success": true })),
        )
            .into_response()),
        Ok(DnUpdateOutcome::Concurrency) => Ok((
            axum::http::StatusCode::CONFLICT,
            axum::Json(json!({ "error": { "message": "Data Surat Jalan telah berubah. Muat ulang preview sebelum mengonfirmasi hasil cetak." } })),
        )
            .into_response()),
        Ok(DnUpdateOutcome::Error(msg)) => Ok((
            axum::http::StatusCode::NOT_FOUND,
            axum::Json(json!({ "error": { "message": msg } })),
        )
            .into_response()),
        Ok(DnUpdateOutcome::InternalError) => Ok((
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(json!({ "error": { "message": "Status cetak gagal diperbarui." } })),
        )
            .into_response()),
        Err(e) => {
            tracing::error!(%e, "confirm printed failed");
            Ok((
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(json!({ "error": { "message": "Status cetak gagal diperbarui." } })),
            )
                .into_response())
        }
    }
}

// ---------- GET /surat-jalan/{id}/preview ----------

pub async fn preview_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let (_s, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(crate::auth::AuthError::Unauthorized) | Err(crate::auth::AuthError::Forbidden) => {
            return Ok(Redirect::to("/login").into_response())
        }
        Err(e) => return Err(AppError::from(e)),
    };
    let dn = match load_dn(&state.pool, &id).await? {
        Some(d) => d,
        None => return Err(AppError::NotFound("Not Found".to_string())),
    };
    let po = crate::features::po::load_active_po(&state.pool, &dn.purchase_order_id).await?;
    let po = match po {
        Some(p) => p,
        None => return Err(AppError::NotFound("Not Found".to_string())),
    };
    let items = load_dn_items(&state.pool, &id).await?;
    let has_downloaded = has_pdf_export(&state.pool, &id).await?;
    let item_views: Vec<Value> = items
        .iter()
        .map(|i| {
            json!({
                "quantity": i.quantity.to_string(),
                "unit": i.unit,
                "display_product_name": i.display_product_name,
                "original_product_name": i.original_product_name,
                "description": i.description,
                "sort_order": i.sort_order,
            })
        })
        .collect();
    let (nav_items, breadcrumbs) = workspace_shell(&user, &format!("/surat-jalan/{id}/preview"));
    let view = json!({
        "user_name": user.username,
        "nav_items": nav_items,
        "breadcrumbs": breadcrumbs,
        "has_been_downloaded": has_downloaded,
        "dn": {
            "id": dn.id,
            "unique_code": dn.unique_code,
            "document_number": dn.document_number,
            "document_date_label": dn.document_date.as_ref().map(|d| fmt_id_date(d)),
            "recipient_company_name": dn.recipient_company_name,
            "branch_name": dn.branch_name,
            "vehicle_name": dn.vehicle_name,
            "vehicle_number": dn.vehicle_number,
            "additional_po_number": dn.additional_po_number,
            "recipient_name": dn.recipient_name,
            "print_status": dn.print_status,
            "print_status_label": if dn.print_status == "PRINTED" { "Sudah Dicetak" } else { "Belum Dicetak" },
            "first_printed_at_label": dn.first_printed_at.as_ref().map(|d| fmt_id_datetime(d)),
            "last_printed_at_label": dn.last_printed_at.as_ref().map(|d| fmt_id_datetime(d)),
            "print_count": dn.print_count,
            "updated_at_iso": dn.updated_at.to_rfc3339(),
        },
        "po": {
            "company_code": po.company_code,
            "po_number": po.po_number,
        },
        "items": item_views,
        "has_items": !items.is_empty(),
    });
    render(&state, "delivery_notes/preview.html", view)
}
