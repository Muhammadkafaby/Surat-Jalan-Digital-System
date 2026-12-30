// Local PDF_EXPORT audit helper.
// ponytail: no Rust audit feature module exists yet (src/features/audit/**
// intentionally not created per assignment); this writes the same
// "AuditEvent" row TS recordAuditEvent writes. Upgrade: move to
// crate::features::audit when that module lands; callers keep same input.
use chrono::Utc;
use serde_json::json;
use sqlx::PgPool;

pub const AUDIT_ACTION_PDF_EXPORT: &str = "PDF_EXPORT";
pub const AUDIT_ENTITY_TYPE_DELIVERY_NOTE: &str = "DELIVERY_NOTE";
pub const AUDIT_SOURCE_PDF_EXPORT: &str = "PDF_EXPORT";

#[derive(Debug, Clone)]
pub struct AuditActor {
    pub id: Option<String>,
    pub name: String,
    pub identifier: String,
    pub role: String,
}

/// Mirrors TS actorFromSession(session).
pub fn actor_from_session(user_id: &str, username: &str, role: &str) -> AuditActor {
    AuditActor {
        id: Some(user_id.to_string()),
        name: username.to_string(),
        identifier: username.to_string(),
        role: role.to_string(),
    }
}

/// Inserts one AuditEvent row (quoted camelCase per prisma-migrations).
/// Metadata keys mirror TS generate-delivery-note-pdf.ts exactly.
#[allow(clippy::too_many_arguments)]
pub async fn record_pdf_export_audit(
    pool: &PgPool,
    actor: &AuditActor,
    delivery_note_id: &str,
    entity_label: &str,
    purchase_order_id: &str,
    po_number: &str,
    branch_name: &str,
    paper_profile: &str,
    paper_width_mm: f64,
    paper_height_mm: f64,
    orientation: &str,
    page_count: usize,
    filename: &str,
    output_size_bytes: usize,
    duration_ms: i64,
) -> Result<(), sqlx::Error> {
    let metadata = json!({
        "purchaseOrderId": purchase_order_id,
        "poNumber": po_number,
        "branchName": branch_name,
        "paperProfile": paper_profile,
        "paperWidthMm": paper_width_mm,
        "paperHeightMm": paper_height_mm,
        "orientation": orientation,
        "pageCount": page_count,
        "filename": filename,
        "outputSizeBytes": output_size_bytes,
        "durationMs": duration_ms,
    });
    let now = Utc::now();
    sqlx::query(
        r#"INSERT INTO "AuditEvent"
            ("id", "entityType", "entityId", "entityLabelSnapshot", "action",
             "actorId", "actorNameSnapshot", "actorIdentifierSnapshot", "actorRoleSnapshot",
             "occurredAt", "source", "requestId", "batchId",
             "changedFields", "beforeData", "afterData", "metadata")
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)"#,
    )
    .bind(cuid2::create_id())
    .bind(AUDIT_ENTITY_TYPE_DELIVERY_NOTE)
    .bind(delivery_note_id)
    .bind(entity_label)
    .bind(AUDIT_ACTION_PDF_EXPORT)
    .bind(actor.id.as_deref())
    .bind(&actor.name)
    .bind(&actor.identifier)
    .bind(&actor.role)
    .bind(now)
    .bind(AUDIT_SOURCE_PDF_EXPORT)
    .bind(None::<&str>)
    .bind(None::<&str>)
    .bind(json!([]))
    .bind(None::<serde_json::Value>)
    .bind(None::<serde_json::Value>)
    .bind(metadata)
    .execute(pool)
    .await
    .map(|_| ())
}
