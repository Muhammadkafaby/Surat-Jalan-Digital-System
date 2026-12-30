// Port of src/features/audit (schemas + queries + get-audit-event action)
// and src/app/(workspace)/history/page.tsx. Routes: GET /history, GET /history/{id}.
use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::get,
    Json,
};
use axum_extra::extract::cookie::CookieJar;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::{auth::require_admin, error::AppError, state::AppState};

pub mod redact;
pub use redact::{redact_sensitive_data, to_safe_json};


// minijinja built with features=["json"] only (no serde): map serde_json -> Value.
pub fn json_to_value(v: &Value) -> minijinja::Value {
    match v {
        Value::Null => minijinja::Value::UNDEFINED,
        Value::Bool(b) => minijinja::Value::from(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() { minijinja::Value::from(i) }
            else if let Some(u) = n.as_u64() { minijinja::Value::from(u) }
            else { minijinja::Value::from(n.as_f64().unwrap_or(0.0)) }
        }
        Value::String(s) => minijinja::Value::from(s.clone()),
        Value::Array(items) => minijinja::Value::from(items.iter().map(json_to_value).collect::<Vec<_>>()),
        Value::Object(map) => minijinja::Value::from_pairs(map.iter().map(|(k, val)| (k.clone(), json_to_value(val)))),
    }
}
fn val(v: Value) -> minijinja::Value { json_to_value(&v) }

pub fn ceil_div(n: i64, d: i64) -> i64 { if d <= 0 { 0 } else { (n + d - 1) / d } }

pub fn router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/history", get(history_page))
        .route("/history/{id}", get(audit_detail_page))
        .route("/api/history/{id}", get(audit_detail_json))
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuditHistoryParams {
    pub q: String,
    pub actor: String,
    pub action: String,
    pub entity: String,
    pub from: String,
    pub to: String,
    pub page: i64,
    pub limit: i64,
}

// auditHistorySearchSchema: page coerces int>=1 catch 1; limit 1..=100 catch 25.
pub fn parse_history_params(qs: &HashMap<String, String>) -> AuditHistoryParams {
    let get = |k: &str| qs.get(k).cloned().unwrap_or_default();
    let page = get("page").trim().parse::<f64>().ok()
        .filter(|v| v.fract() == 0.0 && *v >= 1.0).map(|v| v as i64).unwrap_or(1);
    let limit = get("limit").trim().parse::<f64>().ok()
        .filter(|v| v.fract() == 0.0 && (1.0..=100.0).contains(v)).map(|v| v as i64).unwrap_or(25);
    AuditHistoryParams {
        q: get("q"), actor: get("actor"), action: get("action"), entity: get("entity"),
        from: get("from"), to: get("to"), page, limit,
    }
}

pub const ACTION_FILTER_OPTIONS: &[(&str, &str)] = &[
    ("", "Semua Aksi"), ("CREATE", "Dibuat"), ("UPDATE", "Diubah"), ("DELETE", "Dihapus"),
    ("RESTORE", "Dipulihkan"), ("PERMANENT_DELETE", "Dihapus Permanen"), ("IMPORT", "Import"),
    ("REIMPORT", "Import Ulang"), ("PRINT", "Cetak"), ("REPRINT", "Cetak Ulang"),
    ("PRINT_STATUS_RESET", "Reset Status Cetak"), ("STATUS_CHANGE", "Perubahan Status"),
    ("PDF_EXPORT", "Export PDF"), ("LOGIN", "Login"), ("LOGOUT", "Logout"),
    ("PASSWORD_CHANGE", "Ubah Password"),
];
pub const ENTITY_FILTER_OPTIONS: &[(&str, &str)] = &[
    ("", "Semua Jenis Data"), ("PURCHASE_ORDER", "Purchase Order"), ("DELIVERY_NOTE", "Surat Jalan"),
    ("DELIVERY_NOTE_ITEM", "Item Surat Jalan"), ("IMPORT_JOB", "Import"),
    ("PRINT_AUDIT", "Audit Cetak"), ("USER_AUTH", "Autentikasi"),
];
pub const SOURCE_FILTER_OPTIONS: &[(&str, &str)] = &[
    ("", "Semua Sumber"), ("PO_IMPORT", "Import PO"), ("PO_EDITOR", "Editor PO"),
    ("PO_DELETE_DIALOG", "Dialog Hapus PO"), ("DELIVERY_NOTE_EDITOR", "Editor Surat Jalan"),
    ("DELIVERY_NOTE_PRINT", "Cetak Surat Jalan"), ("AUTH", "Autentikasi"), ("SYSTEM", "Sistem"),
];

pub fn action_label(action: &str) -> &str {
    match action {
        "CREATE" => "Dibuat", "UPDATE" => "Diubah", "DELETE" => "Dihapus",
        "RESTORE" => "Dipulihkan", "PERMANENT_DELETE" => "Dihapus Permanen",
        "IMPORT" => "Import", "REIMPORT" => "Import Ulang", "PRINT" => "Cetak",
        "REPRINT" => "Cetak Ulang", "PRINT_STATUS_RESET" => "Reset Status Cetak",
        "STATUS_CHANGE" => "Perubahan Status", "PDF_EXPORT" => "Export PDF",
        "LOGIN" => "Login", "LOGOUT" => "Logout", "PASSWORD_CHANGE" => "Ubah Password",
        other => return other,
    }
}
pub fn entity_label(entity: &str) -> &str {
    match entity {
        "PURCHASE_ORDER" => "Purchase Order", "DELIVERY_NOTE" => "Surat Jalan",
        "DELIVERY_NOTE_ITEM" => "Item Surat Jalan", "IMPORT_JOB" => "Import",
        "PRINT_AUDIT" => "Audit Cetak", "USER_AUTH" => "Autentikasi",
        "SYSTEM_SETTING" => "Pengaturan", other => return other,
    }
}
pub fn source_label(source: &str) -> &str {
    match source {
        "PO_IMPORT" => "Import PO", "PO_EDITOR" => "Editor PO",
        "PO_DELETE_DIALOG" => "Dialog Hapus PO", "DELIVERY_NOTE_EDITOR" => "Editor Surat Jalan",
        "DELIVERY_NOTE_PRINT" => "Cetak Surat Jalan", "PDF_EXPORT" => "Export PDF",
        "AUTH" => "Autentikasi", "RECYCLE_BIN" => "Recycle Bin", "SYSTEM" => "Sistem",
        other => return other,
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AuditListRow {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub entity_label_snapshot: Option<String>,
    pub action: String,
    pub actor_name_snapshot: Option<String>,
    pub actor_role_snapshot: Option<String>,
    pub occurred_at: DateTime<Utc>,
    pub source: String,
    pub changed_fields: Option<Value>,
    pub batch_id: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AuditDetail {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub entity_label_snapshot: Option<String>,
    pub action: String,
    pub actor_id: Option<String>,
    pub actor_name_snapshot: Option<String>,
    pub actor_role_snapshot: Option<String>,
    pub occurred_at: DateTime<Utc>,
    pub source: String,
    pub request_id: Option<String>,
    pub batch_id: Option<String>,
    pub changed_fields: Option<Value>,
    pub before_data: Option<Value>,
    pub after_data: Option<Value>,
    pub metadata: Option<Value>,
}

fn valid_date(v: &str) -> bool {
    // JS `new Date(v)` accepts ISO dates too; date-only is the form's shape.
    chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok()
        || DateTime::parse_from_rfc3339(v).is_ok()
}

// Mirrors queryAuditHistory. User input only via binds ($n), never interpolated.
pub async fn query_audit_history(
    pool: &PgPool,
    p: &AuditHistoryParams,
) -> Result<(Vec<AuditListRow>, i64), AppError> {
    // ponytail: fixed-shape query supports up to 4 search terms (TS ANDs all);
    // longer q truncated in SQL — upgrade to QueryBuilder if needed.
    query_audit_history_fixed(pool, p).await
}

async fn query_audit_history_fixed(
    pool: &PgPool,
    p: &AuditHistoryParams,
) -> Result<(Vec<AuditListRow>, i64), AppError> {
    // Fixed-shape query: empty string disables each optional filter in SQL.
    let from_ok = valid_date(&p.from);
    let to_ok = valid_date(&p.to);
    let terms: Vec<String> = p.q.split_whitespace().map(|t| format!("%{t}%")).collect();
    let term1 = terms.first().cloned().unwrap_or_default();
    let term2 = terms.get(1).cloned().unwrap_or_default();
    let term3 = terms.get(2).cloned().unwrap_or_default();
    let term4 = terms.get(3).cloned().unwrap_or_default();
    let nterms = terms.len().min(4) as i64;
    // ISO date-only strings compare fine in Postgres as timestamptz binds.
    let rows = sqlx::query_as::<_, AuditListRow>(
        r#"SELECT id, "entityType" AS entity_type, "entityId" AS entity_id,
                  "entityLabelSnapshot" AS entity_label_snapshot, action,
                  "actorNameSnapshot" AS actor_name_snapshot,
                  "actorRoleSnapshot" AS actor_role_snapshot,
                  "occurredAt" AS occurred_at, source, "changedFields" AS changed_fields,
                  "batchId" AS batch_id
             FROM "AuditEvent"
            WHERE ($1 = '' OR action = $1)
              AND ($2 = '' OR "entityType" = $2)
              AND ($3 = '' OR "actorNameSnapshot" ILIKE '%'||$3||'%' OR "actorIdentifierSnapshot" ILIKE '%'||$3||'%')
              AND ($4 = false OR "occurredAt" >= $5::timestamptz)
              AND ($6 = false OR "occurredAt" <= $7::timestamptz)
              AND ($8 = 0 OR "entityLabelSnapshot" ILIKE $9 OR "entityId" ILIKE $9 OR "actorNameSnapshot" ILIKE $9)
              AND ($8 < 2 OR "entityLabelSnapshot" ILIKE $10 OR "entityId" ILIKE $10 OR "actorNameSnapshot" ILIKE $10)
              AND ($8 < 3 OR "entityLabelSnapshot" ILIKE $11 OR "entityId" ILIKE $11 OR "actorNameSnapshot" ILIKE $11)
              AND ($8 < 4 OR "entityLabelSnapshot" ILIKE $12 OR "entityId" ILIKE $12 OR "actorNameSnapshot" ILIKE $12)
            ORDER BY "occurredAt" DESC, id DESC
            LIMIT $13 OFFSET $14"#,
    )
    .bind(&p.action).bind(&p.entity).bind(&p.actor)
    .bind(from_ok).bind(&p.from).bind(to_ok).bind(&p.to)
    .bind(nterms).bind(&term1).bind(&term2).bind(&term3).bind(&term4)
    .bind(p.limit).bind((p.page - 1) * p.limit)
    .fetch_all(pool).await?;
    let total: (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM "AuditEvent"
            WHERE ($1 = '' OR action = $1)
              AND ($2 = '' OR "entityType" = $2)
              AND ($3 = '' OR "actorNameSnapshot" ILIKE '%'||$3||'%' OR "actorIdentifierSnapshot" ILIKE '%'||$3||'%')
              AND ($4 = false OR "occurredAt" >= $5::timestamptz)
              AND ($6 = false OR "occurredAt" <= $7::timestamptz)
              AND ($8 = 0 OR "entityLabelSnapshot" ILIKE $9 OR "entityId" ILIKE $9 OR "actorNameSnapshot" ILIKE $9)
              AND ($8 < 2 OR "entityLabelSnapshot" ILIKE $10 OR "entityId" ILIKE $10 OR "actorNameSnapshot" ILIKE $10)
              AND ($8 < 3 OR "entityLabelSnapshot" ILIKE $11 OR "entityId" ILIKE $11 OR "actorNameSnapshot" ILIKE $11)
              AND ($8 < 4 OR "entityLabelSnapshot" ILIKE $12 OR "entityId" ILIKE $12 OR "actorNameSnapshot" ILIKE $12)"#,
    )
    .bind(&p.action).bind(&p.entity).bind(&p.actor)
    .bind(from_ok).bind(&p.from).bind(to_ok).bind(&p.to)
    .bind(nterms).bind(&term1).bind(&term2).bind(&term3).bind(&term4)
    .fetch_one(pool).await?;
    Ok((rows, total.0))
}

pub async fn get_audit_event_by_id(pool: &PgPool, id: &str) -> Result<Option<AuditDetail>, AppError> {
    let row = sqlx::query_as::<_, AuditDetail>(
        r#"SELECT id, "entityType" AS entity_type, "entityId" AS entity_id,
                  "entityLabelSnapshot" AS entity_label_snapshot, action,
                  "actorId" AS actor_id,
                  "actorNameSnapshot" AS actor_name_snapshot,
                  "actorRoleSnapshot" AS actor_role_snapshot,
                  "occurredAt" AS occurred_at, source,
                  "requestId" AS request_id, "batchId" AS batch_id,
                  "changedFields" AS changed_fields, "beforeData" AS before_data,
                  "afterData" AS after_data, metadata
             FROM "AuditEvent" WHERE id = $1"#,
    )
    .bind(id).fetch_optional(pool).await?;
    Ok(row)
}

pub fn field_label(field: &str) -> String {
    let known = match field {
        "poNumber" => "Nomor PO", "companyCode" => "Kode Perusahaan",
        "companyName" => "Nama Perusahaan", "period" => "Periode",
        "documentNumber" => "Nomor Surat Jalan", "documentDate" => "Tanggal Surat Jalan",
        "recipientCompanyName" => "Perusahaan Penerima", "branchName" => "Nama Cabang",
        "recipientName" => "Nama Penerima", "vehicleName" => "Kendaraan",
        "vehicleNumber" => "Nomor Kendaraan", "additionalPoNumber" => "Nomor PO Tambahan",
        "printStatus" => "Status Cetak", "printCount" => "Jumlah Cetak",
        "quantity" => "Kuantitas", "unit" => "Satuan",
        "displayProductName" => "Nama Barang", "description" => "Keterangan",
        "sortOrder" => "Urutan", "purchaseOrderId" => "ID Purchase Order",
        "paperProfile" => "Profil Kertas", "paperWidthMm" => "Lebar Kertas (mm)",
        "paperHeightMm" => "Tinggi Kertas (mm)", "orientation" => "Orientasi",
        "pageCount" => "Jumlah Halaman", "filename" => "Nama File",
        "outputSizeBytes" => "Ukuran File (byte)", "durationMs" => "Durasi Proses (ms)",
        "deliveryNoteCount" => "Jumlah Surat Jalan", "itemCount" => "Jumlah Barang",
        "status" => "Status",
        _ => "",
    };
    if !known.is_empty() { return known.to_string(); }
    // JS: camelCase -> spaces, [_-]+ -> space, capitalize first char.
    let mut out = String::new();
    let mut prev_lower_or_digit = false;
    for ch in field.chars() {
        if ch == '_' || ch == '-' {
            if !out.ends_with(' ') && !out.is_empty() { out.push(' '); }
            prev_lower_or_digit = false;
        } else if ch.is_ascii_uppercase() && prev_lower_or_digit {
            out.push(' '); out.push(ch);
            prev_lower_or_digit = false;
        } else {
            out.push(ch);
            prev_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        }
    }
    let mut chars = out.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => out,
    }
}

pub fn format_value(value: &Value) -> String {
    match value {
        Value::Null => "—".to_string(),
        Value::Bool(b) => if *b { "Ya" } else { "Tidak" }.to_string(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Array(_) | Value::Object(_) => value.to_string(),
    }
}

pub fn build_query_string(params: &AuditHistoryParams, page: i64) -> String {
    let mut parts: Vec<String> = Vec::new();
    // TS order: q, actor, action, entity, from, to (non-empty), then page, limit.
    let fields = [
        ("q", params.q.as_str()), ("actor", params.actor.as_str()),
        ("action", params.action.as_str()), ("entity", params.entity.as_str()),
        ("from", params.from.as_str()), ("to", params.to.as_str()),
    ];
    for (k, v) in fields { if !v.is_empty() { parts.push(format!("{}={}", k, urlenc(v))); } }
    parts.push(format!("page={page}"));
    parts.push(format!("limit={}", params.limit));
    format!("/history?{}", parts.join("&"))
}
fn urlenc(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn occurred_display(dt: &DateTime<Utc>) -> String {
    dt.format("%d %b %Y %H.%M").to_string()
}
fn detail_time_display(dt: &DateTime<Utc>) -> String {
    dt.format("%d/%m/%Y %H.%M.%S").to_string()
}

fn row_view(r: &AuditListRow) -> minijinja::Value {
    let actor = r.actor_name_snapshot.clone().unwrap_or_else(|| "SYSTEM".into());
    let initial = actor.chars().next().map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "S".into());
    val(json!({
        "id": r.id, "entityType": r.entity_type, "entityId": r.entity_id,
        "entityLabelSnapshot": r.entity_label_snapshot, "action": r.action,
        "actionLabel": action_label(&r.action),
        "entityLabel": entity_label(&r.entity_type),
        "sourceLabel": source_label(&r.source),
        "actorName": actor, "actorInitial": initial,
        "actorRoleSnapshot": r.actor_role_snapshot,
        "occurredDisplay": occurred_display(&r.occurred_at),
        "source": r.source,
        "identity": r.entity_label_snapshot.clone().unwrap_or_else(|| r.entity_id.clone()),
        "actionClass": format!("audit-action-{}", r.action.to_lowercase()),
    }))
}

fn changed_fields_list(v: &Option<Value>) -> Vec<minijinja::Value> {
    match v {
        Some(Value::Array(items)) => items.iter().filter_map(|i| i.as_str().map(|s| {
            val(json!(s))
        })).collect(),
        _ => vec![],
    }
}

fn detail_view(d: &AuditDetail) -> minijinja::Value {
    let actor = d.actor_name_snapshot.clone().unwrap_or_else(|| "SYSTEM".into());
    let fields = changed_fields_list(&d.changed_fields);
    let mut before_after = Vec::new();
    for f in &fields {
        let name = f.as_str().unwrap_or_default().to_string();
        let get = |data: &Option<Value>| -> Value {
            data.as_ref().and_then(|v| v.get(&name)).cloned().unwrap_or(Value::Null)
        };
        before_after.push(json!({
            "field": name, "label": field_label(&name),
            "before": format_value(&get(&d.before_data)),
            "after": format_value(&get(&d.after_data)),
        }));
    }
    let metadata_rows: Vec<Value> = match &d.metadata {
        Some(Value::Object(map)) => map.iter().map(|(k, v)| {
            json!({
                "label": field_label(k), "value": format_value(v),
            })
        }).collect(),
        _ => vec![],
    };
    val(json!({
        "id": d.id, "entityType": d.entity_type, "entityId": d.entity_id,
        "entityLabelSnapshot": d.entity_label_snapshot, "action": d.action,
        "actionLabel": action_label(&d.action),
        "entityLabel": entity_label(&d.entity_type),
        "sourceLabel": source_label(&d.source),
        "actorId": d.actor_id, "actorName": actor,
        "actorRole": d.actor_role_snapshot.clone().unwrap_or_else(|| "-".into()),
        "occurredDisplay": detail_time_display(&d.occurred_at),
        "source": d.source, "requestId": d.request_id, "batchId": d.batch_id,
        "identity": d.entity_label_snapshot.clone().unwrap_or_else(|| d.entity_id.clone()),
        "beforeAfter": before_after, "metadataRows": metadata_rows,
        "hasMetadata": d.metadata.is_some(),
    }))
}

fn render(state: &AppState, name: &str, ctx: minijinja::Value) -> Result<Response, AppError> {
    let tmpl = state.templates.get_template(name)
        .map_err(|e| AppError::internal(e.to_string()))?;
    let body = tmpl.render(ctx).map_err(|e| AppError::internal(e.to_string()))?;
    Ok(Html(body).into_response())
}

pub async fn history_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(qs): Query<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let _user = require_admin(&state.pool, &jar).await?;
    let params = parse_history_params(&qs);
    let (rows, total) = query_audit_history(&state.pool, &params).await?;
    let total_pages = if params.limit > 0 { ceil_div(total, params.limit) } else { 0 };
    let mut filters: Vec<minijinja::Value> = Vec::new();
    let mut push = |label: String| filters.push(val(json!({ "label": label })));
    if !params.action.is_empty() { push(action_label(&params.action).to_string()); }
    if !params.entity.is_empty() { push(entity_label(&params.entity).to_string()); }
    if !params.actor.is_empty() { push(format!("Actor: {}", params.actor)); }
    if !params.q.is_empty() { push(format!("Cari: {}", params.q)); }
    if !params.from.is_empty() { push(format!("Dari {}", params.from)); }
    if !params.to.is_empty() { push(format!("Sampai {}", params.to)); }
    let (q_v, actor_v, action_v, entity_v, from_v, to_v) = (params.q.clone(), params.actor.clone(), params.action.clone(), params.entity.clone(), params.from.clone(), params.to.clone());
    let prev_href = build_query_string(&params, params.page - 1);
    let next_href = build_query_string(&params, params.page + 1);
    let ctx = minijinja::context! {
        events => rows.iter().map(row_view).collect::<Vec<_>>(),
        total => total, page => params.page, totalPages => total_pages,
        shown => rows.len() as i64,
        hasFilter => !filters.is_empty(), activeFilters => filters,
        q => q_v, actor => actor_v,
        actionOptions => ACTION_FILTER_OPTIONS.iter().map(|(v, l)| val(json!({"value": v, "label": l}))).collect::<Vec<_>>(),
        entityOptions => ENTITY_FILTER_OPTIONS.iter().map(|(v, l)| val(json!({"value": v, "label": l}))).collect::<Vec<_>>(),
        selectedAction => action_v, selectedEntity => entity_v,
        from => from_v, to => to_v,
        prevHref => prev_href,
        nextHref => next_href,
        prevDisabled => params.page <= 1, nextDisabled => params.page >= total_pages,
    };
    render(&state, "history/page.html", ctx)
}

pub async fn audit_detail_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let _user = require_admin(&state.pool, &jar).await?;
    let Some(d) = get_audit_event_by_id(&state.pool, &id).await? else {
        return Ok((StatusCode::NOT_FOUND, Html("<!doctype html><html lang=\"id\"><body><p>Event audit tidak ditemukan.</p></body></html>")).into_response());
    };
    let ctx = minijinja::context! { event => detail_view(&d) };
    render(&state, "audit/detail.html", ctx)
}

// Mirrors getAuditEventDetailAction: null (not redirect) on auth failure/miss.
pub async fn audit_detail_json(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
) -> Response {
    if require_admin(&state.pool, &jar).await.is_err() {
        return Json(Value::Null).into_response();
    }
    match get_audit_event_by_id(&state.pool, &id).await {
        Ok(Some(d)) => Json(json!({
            "id": d.id, "entityType": d.entity_type, "entityId": d.entity_id,
            "entityLabelSnapshot": d.entity_label_snapshot, "action": d.action,
            "actorId": d.actor_id, "actorNameSnapshot": d.actor_name_snapshot,
            "actorRoleSnapshot": d.actor_role_snapshot, "occurredAt": d.occurred_at,
            "source": d.source, "requestId": d.request_id, "batchId": d.batch_id,
            "changedFields": d.changed_fields, "beforeData": d.before_data,
            "afterData": d.after_data, "metadata": d.metadata,
        })).into_response(),
        _ => Json(Value::Null).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_params_defaults_and_catch() {
        let p = parse_history_params(&HashMap::new());
        assert_eq!((p.page, p.limit), (1, 25));
        let mut m = HashMap::new();
        m.insert("page".into(), "abc".into()); m.insert("limit".into(), "999".into());
        assert_eq!((parse_history_params(&m).page, parse_history_params(&m).limit), (1, 25));
        let mut m = HashMap::new();
        m.insert("page".into(), "3".into()); m.insert("limit".into(), "50".into());
        assert_eq!((parse_history_params(&m).page, parse_history_params(&m).limit), (3, 50));
    }

    #[test]
    fn labels_exact() {
        assert_eq!(action_label("PASSWORD_CHANGE"), "Ubah Password");
        assert_eq!(action_label("UNKNOWN"), "UNKNOWN");
        assert_eq!(entity_label("DELIVERY_NOTE"), "Surat Jalan");
        assert_eq!(source_label("RECYCLE_BIN"), "Recycle Bin");
        assert_eq!(field_label("poNumber"), "Nomor PO");
        assert_eq!(field_label("printStatus"), "Status Cetak");
        assert_eq!(field_label("customFieldName"), "Custom Field Name");
        assert_eq!(field_label("some_field"), "Some field");
        assert_eq!(format_value(&Value::Null), "—");
        assert_eq!(format_value(&json!(true)), "Ya");
        assert_eq!(format_value(&json!(false)), "Tidak");
    }

    #[test]
    fn build_query_string_order() {
        let p = AuditHistoryParams { q: "x".into(), actor: "".into(), action: "CREATE".into(),
            entity: "".into(), from: "".into(), to: "".into(), page: 1, limit: 25 };
        assert_eq!(build_query_string(&p, 2), "/history?q=x&action=CREATE&page=2&limit=25");
    }

    #[tokio::test]
    #[ignore = "requires PostgreSQL"]
    async fn query_history_needs_db() {
        let pool = crate::db::connect(&std::env::var("DATABASE_URL").unwrap_or_default())
            .await.expect("DATABASE_URL");
        let (_, total) = query_audit_history(&pool, &AuditHistoryParams::default()).await.unwrap();
        let _ = total;
    }
}
