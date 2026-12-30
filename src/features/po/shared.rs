//! Shared PO helpers: normalization (port of imports/normalization),
//! workspace shell context (dashboard pattern), local audit writer.
//! Flag: audit service module does not exist yet in Rust
//! (`src/features/audit/**` not created by design — audit worker owns it);
//! this local helper writes AuditEvent rows directly inside the caller's
//! transaction with TS `recordAuditEvent` shape. Integrator: swap for
//! `crate::features::audit::...` when it lands.
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Transaction};

use crate::features::layout;
use crate::models::User;

/// Port of `collapseWhitespace`: NFKC (approximation: Rust std has no
/// unicode normalization; whitespace collapse + trim is the observable
/// behavior for form input) then collapse internal whitespace runs.
pub fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Port of `normalizeLookupKey` (id-ID lowercase + strip spaces around
/// `()[]/-`).
pub fn normalize_lookup_key(value: &str) -> String {
    let lowered = value.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let is_boundary = |c: &char| matches!(c, '(' | ')' | '[' | ']' | '/' | '-');
    let chars: Vec<char> = lowered.chars().collect();
    let mut out = String::with_capacity(lowered.len());
    for (i, c) in chars.iter().enumerate() {
        if *c == ' ' {
            let prev = out.chars().last();
            let next = chars.get(i + 1).copied();
            if prev.map(|p| is_boundary(&p)).unwrap_or(false)
                || next.map(|n| is_boundary(&n)).unwrap_or(false)
            {
                continue;
            }
        }
        out.push(*c);
    }
    out
}

/// Port of `normalizePoNumber`.
pub fn normalize_po_number(value: &str) -> String {
    let upper = collapse_whitespace(value).to_uppercase();
    let mut out = String::with_capacity(upper.len());
    let chars: Vec<char> = upper.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == ' ' {
            if matches!(out.chars().last(), Some('/') | Some('-')) {
                continue;
            }
            if matches!(chars.get(i + 1), Some('/') | Some('-')) {
                continue;
            }
        }
        out.push(*c);
    }
    out
}

const ID_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

pub fn fmt_id_date(dt: &DateTime<Utc>) -> String {
    // id-ID short date: `12 Agu 2026` (locale month abbrs). chrono is built
    // without `alloc`/`clock` locale support here, so format manually.
    use chrono::Datelike;
    format!("{} {} {}", dt.day(), ID_MONTHS[(dt.month() - 1) as usize], dt.year())
}

pub fn fmt_id_datetime(dt: &DateTime<Utc>) -> String {
    // TS `toLocaleString("id-ID")` default -> `12/8/2026, 03.04.05`.
    use chrono::{Datelike, Timelike};
    format!(
        "{}/{}/{}, {:02}.{:02}.{:02}",
        dt.day(), dt.month() as u32, dt.year(), dt.hour(), dt.minute(), dt.second()
    )
}

pub fn fmt_id_date_key(dt: &DateTime<Utc>) -> String {
    dt.format("%Y-%m-%d").to_string()
}

pub fn parse_iso_datetime(value: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(value) {
        return Some(dt.with_timezone(&Utc));
    }
    chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f")
        .ok()
        .map(|n| DateTime::<Utc>::from_naive_utc_and_offset(n, Utc))
}

pub fn json_to_value(v: &Value) -> minijinja::Value {
    match v {
        Value::Null => minijinja::Value::UNDEFINED,
        Value::Bool(b) => minijinja::Value::from(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                minijinja::Value::from(i)
            } else if let Some(u) = n.as_u64() {
                minijinja::Value::from(u)
            } else {
                minijinja::Value::from(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(s) => minijinja::Value::from(s.clone()),
        Value::Array(items) => {
            minijinja::Value::from(items.iter().map(json_to_value).collect::<Vec<_>>())
        }
        Value::Object(map) => minijinja::Value::from_pairs(
            map.iter()
                .map(|(k, val)| (k.clone(), json_to_value(val))),
        ),
    }
}

pub fn workspace_shell(
    user: &User,
    active_path: &str,
) -> (Value, Value) {
    let (nav_items, breadcrumbs) = layout::workspace_context(user, active_path);
    let nav_json = serde_json::to_value(&nav_items).unwrap_or(Value::Null);
    let crumbs_json = serde_json::to_value(&breadcrumbs).unwrap_or(Value::Null);
    (nav_json, crumbs_json)
}

/// Port of TS `computeChangedFields`.
pub fn compute_changed_fields(before: Option<&Value>, after: Option<&Value>) -> Value {
    if after.is_some() {
        let before_obj = before.and_then(|v| v.as_object());
        let after_obj = after.and_then(|v| v.as_object());
        let empty = serde_json::Map::new();
        let b = before_obj.unwrap_or(&empty);
        let a = after_obj.unwrap_or(&empty);
        let mut keys: Vec<&String> = Vec::new();
        for k in b.keys().chain(a.keys()) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        let changed: Vec<Value> = keys
            .into_iter()
            .filter(|k| b.get(k.as_str()) != a.get(k.as_str()))
            .map(|k| json!(k.as_str()))
            .collect();
        Value::Array(changed)
    } else if before.is_some() {
        let keys: Vec<Value> = before
            .and_then(|v| v.as_object())
            .map(|o| o.keys().map(|k| json!(k)).collect())
            .unwrap_or_default();
        Value::Array(keys)
    } else {
        Value::Array(Vec::new())
    }
}

/// Local audit writer (see module doc). Runs inside caller's transaction.
pub async fn record_audit_event_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor: &User,
    entity_type: &str,
    entity_id: &str,
    entity_label: Option<&str>,
    action: &str,
    source: &str,
    before: Option<Value>,
    after: Option<Value>,
    metadata: Option<Value>,
    batch_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    let changed = compute_changed_fields(before.as_ref(), after.as_ref());
    sqlx::query(
        r#"INSERT INTO "AuditEvent"
           ("id","entityType","entityId","entityLabelSnapshot","action",
            "actorId","actorNameSnapshot","actorIdentifierSnapshot","actorRoleSnapshot",
            "occurredAt","source","requestId","batchId",
            "changedFields","beforeData","afterData","metadata")
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,now(),$10,$11,$12,$13,$14,$15,$16)"#,
    )
    .bind(cuid2::create_id())
    .bind(entity_type)
    .bind(entity_id)
    .bind(entity_label)
    .bind(action)
    .bind(Some(actor.id.as_str()))
    .bind(Some(actor.username.as_str()))
    .bind(Some(actor.username.as_str()))
    .bind(Some(actor.role.as_str()))
    .bind(source)
    .bind(None::<&str>)
    .bind(batch_id)
    .bind(Some(&changed))
    .bind(&before)
    .bind(&after)
    .bind(&metadata)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[allow(dead_code)]
pub async fn record_audit_event_pool(
    pool: &PgPool,
    actor: &User,
    entity_type: &str,
    entity_id: &str,
    entity_label: Option<&str>,
    action: &str,
    source: &str,
    before: Option<Value>,
    after: Option<Value>,
    metadata: Option<Value>,
    batch_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    let changed = compute_changed_fields(before.as_ref(), after.as_ref());
    sqlx::query(
        r#"INSERT INTO "AuditEvent"
           ("id","entityType","entityId","entityLabelSnapshot","action",
            "actorId","actorNameSnapshot","actorIdentifierSnapshot","actorRoleSnapshot",
            "occurredAt","source","requestId","batchId",
            "changedFields","beforeData","afterData","metadata")
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,now(),$10,$11,$12,$13,$14,$15,$16)"#,
    )
    .bind(cuid2::create_id())
    .bind(entity_type)
    .bind(entity_id)
    .bind(entity_label)
    .bind(action)
    .bind(Some(actor.id.as_str()))
    .bind(Some(actor.username.as_str()))
    .bind(Some(actor.username.as_str()))
    .bind(Some(actor.role.as_str()))
    .bind(source)
    .bind(None::<&str>)
    .bind(batch_id)
    .bind(Some(&changed))
    .bind(&before)
    .bind(&after)
    .bind(&metadata)
    .execute(pool)
    .await?;
    Ok(())
}
