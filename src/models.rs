use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub role: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Session {
    pub id: String,
    pub user_id: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct PurchaseOrder {
    pub id: String,
    pub company_code: String,
    pub company_name: String,
    pub po_number: String,
    pub normalized_po_number: String,
    pub period: Option<String>,
    pub last_source_upload_id: Option<String>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub deleted_by_id: Option<String>,
    pub deletion_reason: Option<String>,
    pub trash_batch_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct DeliveryNote {
    pub id: String,
    pub purchase_order_id: String,
    pub unique_code: String,
    pub document_number: Option<String>,
    pub document_date: Option<DateTime<Utc>>,
    pub recipient_company_name: String,
    pub original_branch_name: String,
    pub branch_name: String,
    pub normalized_branch_name: String,
    pub vehicle_name: Option<String>,
    pub vehicle_number: Option<String>,
    pub additional_po_number: Option<String>,
    pub recipient_name: Option<String>,
    pub print_status: String,
    pub first_printed_at: Option<DateTime<Utc>>,
    pub last_printed_at: Option<DateTime<Utc>>,
    pub print_count: i32,
    pub deleted_at: Option<DateTime<Utc>>,
    pub deleted_by_id: Option<String>,
    pub deletion_reason: Option<String>,
    pub trash_batch_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct DeliveryNoteItem {
    pub id: String,
    pub delivery_note_id: String,
    pub original_product_name: String,
    pub display_product_name: String,
    pub normalized_product_name: String,
    pub source_quantity: sqlx::types::BigDecimal,
    pub quantity: sqlx::types::BigDecimal,
    pub unit: Option<String>,
    pub description: Option<String>,
    pub sort_order: i32,
    pub is_manually_edited: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Upload {
    pub id: String,
    pub original_file_name: String,
    pub file_hash: String,
    pub file_size: i32,
    pub mime_type: Option<String>,
    pub import_status: String,
    pub detected_sheet_name: Option<String>,
    pub detected_header_row: Option<i32>,
    pub detection_confidence: Option<i32>,
    pub purchase_order_count: i32,
    pub delivery_note_count: i32,
    pub item_count: i32,
    pub warnings: Option<serde_json::Value>,
    pub errors: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AuditEvent {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub entity_label_snapshot: Option<String>,
    pub action: String,
    pub actor_id: Option<String>,
    pub actor_name_snapshot: Option<String>,
    pub actor_identifier_snapshot: Option<String>,
    pub actor_role_snapshot: Option<String>,
    pub occurred_at: DateTime<Utc>,
    pub source: String,
    pub request_id: Option<String>,
    pub batch_id: Option<String>,
    pub changed_fields: Option<serde_json::Value>,
    pub before_data: Option<serde_json::Value>,
    pub after_data: Option<serde_json::Value>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}
