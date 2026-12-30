// Port of src/app/(workspace)/recycle-bin/page.tsx + recycle-bin/{queries,actions}.
// Routes: GET /recycle-bin, POST /recycle-bin/{purchase-order,delivery-note}/{id}/restore|permanent
// Mutations delegate to features::soft_delete (owned by po/dn worker, not present
// yet): page queries filter deletedAt IS NOT NULL directly; restore/permanent
// use sqlx tx here mirroring services.ts semantics, flagged for cutover once
// soft_delete helpers land.
use std::collections::HashMap;

use axum::{
    extract::{Form, Path, Query, State},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use axum_extra::extract::cookie::CookieJar;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::{auth::require_admin, error::AppError, models::User, state::AppState};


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
        .route("/recycle-bin", get(recycle_bin_page))
        .route("/recycle-bin/purchase-order/{id}/restore", post(restore_po))
        .route("/recycle-bin/delivery-note/{id}/restore", post(restore_dn))
        .route("/recycle-bin/purchase-order/{id}/permanent", post(permanent_po))
        .route("/recycle-bin/delivery-note/{id}/permanent", post(permanent_dn))
}

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct DeletedPoRow {
    pub id: String,
    pub company_code: String,
    pub company_name: String,
    pub po_number: String,
    pub delivery_note_count: i64,
    pub item_count: i64,
    pub deleted_by_username: Option<String>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct DeletedDnRow {
    pub id: String,
    pub unique_code: String,
    pub branch_name: String,
    pub po_number: String,
    pub parent_deleted: bool,
    pub item_count: i64,
    pub deleted_by_username: Option<String>,
    pub deleted_at: Option<DateTime<Utc>>,
}

pub fn parse_tab_page(qs: &HashMap<String, String>) -> (String, i64, String) {
    let tab = if qs.get("tab").map(|s| s.as_str()) == Some("delivery-note") {
        "delivery-note".to_string()
    } else {
        "purchase-order".to_string()
    };
    let page = qs.get("page").and_then(|s| s.parse::<i64>().ok()).filter(|v| *v > 0).unwrap_or(1);
    (tab, page, qs.get("q").cloned().unwrap_or_default())
}

pub fn build_link(tab: &str, q: &str, page: i64) -> String {
    let mut parts = vec![format!("tab={tab}")];
    if !q.is_empty() { parts.push(format!("q={}", urlenc(q))); }
    parts.push(format!("page={page}"));
    format!("/recycle-bin?{}", parts.join("&"))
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

pub fn format_date(v: &Option<DateTime<Utc>>) -> String {
    v.map(|d| d.format("%d %b %Y %H.%M").to_string()).unwrap_or_else(|| "-".into())
}
pub fn age_in_days(v: &Option<DateTime<Utc>>, now: DateTime<Utc>) -> i64 {
    v.map(|d| (now - d).num_days()).unwrap_or(0)
}

pub async fn query_deleted_purchase_orders(
    pool: &PgPool, q: &str, page: i64, limit: i64,
) -> Result<(Vec<DeletedPoRow>, i64), AppError> {
    let pattern = format!("%{q}%");
    let rows = sqlx::query_as::<_, DeletedPoRow>(
        r#"SELECT po.id, po."companyCode" AS company_code, po."companyName" AS company_name,
                  po."poNumber" AS po_number,
                  (SELECT COUNT(*) FROM "DeliveryNote" dn
                    WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NOT NULL) AS delivery_note_count,
                  (SELECT COUNT(*) FROM "DeliveryNoteItem" i
                    JOIN "DeliveryNote" dn2 ON dn2.id = i."deliveryNoteId"
                    WHERE dn2."purchaseOrderId" = po.id AND dn2."deletedAt" IS NOT NULL) AS item_count,
                  u.username AS deleted_by_username,
                  po."deletedAt" AS deleted_at
             FROM "PurchaseOrder" po
             LEFT JOIN "User" u ON u.id = po."deletedById"
            WHERE po."deletedAt" IS NOT NULL
              AND ($1 = '' OR po."poNumber" ILIKE $2 OR po."companyCode" ILIKE $2 OR po."companyName" ILIKE $2)
            ORDER BY po."deletedAt" DESC, po.id DESC
            LIMIT $3 OFFSET $4"#,
    )
    .bind(q).bind(&pattern).bind(limit).bind((page - 1) * limit)
    .fetch_all(pool).await?;
    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM "PurchaseOrder"
            WHERE "deletedAt" IS NOT NULL
              AND ($1 = '' OR "poNumber" ILIKE $2 OR "companyCode" ILIKE $2 OR "companyName" ILIKE $2)"#,
    )
    .bind(q).bind(&pattern).fetch_one(pool).await?;
    Ok((rows, total))
}

pub async fn query_deleted_delivery_notes(
    pool: &PgPool, q: &str, page: i64, limit: i64,
) -> Result<(Vec<DeletedDnRow>, i64), AppError> {
    let pattern = format!("%{q}%");
    let rows = sqlx::query_as::<_, DeletedDnRow>(
        r#"SELECT dn.id, dn."uniqueCode" AS unique_code, dn."branchName" AS branch_name,
                  po."poNumber" AS po_number,
                  (po."deletedAt" IS NOT NULL) AS parent_deleted,
                  (SELECT COUNT(*) FROM "DeliveryNoteItem" i WHERE i."deliveryNoteId" = dn.id) AS item_count,
                  u.username AS deleted_by_username,
                  dn."deletedAt" AS deleted_at
             FROM "DeliveryNote" dn
             JOIN "PurchaseOrder" po ON po.id = dn."purchaseOrderId"
             LEFT JOIN "User" u ON u.id = dn."deletedById"
            WHERE dn."deletedAt" IS NOT NULL
              AND ($1 = '' OR dn."uniqueCode" ILIKE $2 OR dn."branchName" ILIKE $2
                   OR dn."documentNumber" ILIKE $2 OR po."poNumber" ILIKE $2)
            ORDER BY dn."deletedAt" DESC, dn.id DESC
            LIMIT $3 OFFSET $4"#,
    )
    .bind(q).bind(&pattern).bind(limit).bind((page - 1) * limit)
    .fetch_all(pool).await?;
    let (total,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM "DeliveryNote" dn
             JOIN "PurchaseOrder" po ON po.id = dn."purchaseOrderId"
            WHERE dn."deletedAt" IS NOT NULL
              AND ($1 = '' OR dn."uniqueCode" ILIKE $2 OR dn."branchName" ILIKE $2
                   OR dn."documentNumber" ILIKE $2 OR po."poNumber" ILIKE $2)"#,
    )
    .bind(q).bind(&pattern).fetch_one(pool).await?;
    Ok((rows, total))
}

fn po_view(r: &DeletedPoRow, now: DateTime<Utc>) -> minijinja::Value {
    val(json!({
        "id": r.id, "poNumber": r.po_number, "companyName": r.company_name,
        "companyCode": r.company_code,
        "deliveryNoteCount": r.delivery_note_count, "itemCount": r.item_count,
        "deletedByUsername": r.deleted_by_username.clone().unwrap_or_else(|| "-".into()),
        "deletedDate": format_date(&r.deleted_at),
        "deletedAgeDays": age_in_days(&r.deleted_at, now),
    }))
}
fn dn_view(r: &DeletedDnRow, now: DateTime<Utc>) -> minijinja::Value {
    val(json!({
        "id": r.id, "uniqueCode": r.unique_code, "branchName": r.branch_name,
        "poNumber": r.po_number, "itemCount": r.item_count,
        "parentDeleted": r.parent_deleted,
        "deletedByUsername": r.deleted_by_username.clone().unwrap_or_else(|| "-".into()),
        "deletedDate": format_date(&r.deleted_at),
        "deletedAgeDays": age_in_days(&r.deleted_at, now),
    }))
}

fn render(state: &AppState, ctx: minijinja::Value) -> Result<Response, AppError> {
    let tmpl = state.templates.get_template("recycle_bin/page.html")
        .map_err(|e| AppError::internal(e.to_string()))?;
    let body = tmpl.render(ctx).map_err(|e| AppError::internal(e.to_string()))?;
    Ok(Html(body).into_response())
}

pub async fn recycle_bin_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(qs): Query<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let _user = require_admin(&state.pool, &jar).await?;
    let (tab, page, q) = parse_tab_page(&qs);
    let now = Utc::now();
    let limit = 20;
    let (pos, dn_list, total): (Vec<DeletedPoRow>, Vec<DeletedDnRow>, i64) =
        if tab == "purchase-order" {
            let (rows, t) = query_deleted_purchase_orders(&state.pool, &q, page, limit).await?;
            let total_pages = ceil_div(t, limit);
            let _ = total_pages;
            (rows, vec![], t)
        } else {
            let (rows, t) = query_deleted_delivery_notes(&state.pool, &q, page, limit).await?;
            (vec![], rows, t)
        };
    let total_pages = ceil_div(total, limit);
    let po_tab_href = build_link("purchase-order", &q, 1);
    let dn_tab_href = build_link("delivery-note", &q, 1);
    let prev_href = build_link(&tab, &q, page - 1);
    let next_href = build_link(&tab, &q, page + 1);
    let ctx = minijinja::context! {
        tab => tab.clone(), q => q.clone(), page => page, total => total, totalPages => total_pages,
        isPo => tab == "purchase-order",
        pos => pos.iter().map(|r| po_view(r, now)).collect::<Vec<_>>(),
        dns => dn_list.iter().map(|r| dn_view(r, now)).collect::<Vec<_>>(),
        prevHref => prev_href,
        nextHref => next_href,
        poTabHref => po_tab_href,
        dnTabHref => dn_tab_href,
        prevDisabled => page <= 1, nextDisabled => page >= total_pages,
    };
    render(&state, ctx)
}

const SESSION_INVALID: &str = "Sesi admin tidak valid. Silakan login kembali.";

// --- Actions (TS actions.ts): session failure -> in-page error state, here
// redirect back to /recycle-bin with ?error=. Success -> redirect (TS router.refresh).

async fn admin_or_error(pool: &PgPool, jar: &CookieJar) -> Result<User, Response> {
    match require_admin(pool, jar).await {
        Ok((_, user)) => Ok(user),
        Err(_) => Err(Redirect::to("/recycle-bin?error=Sesi%20admin%20tidak%20valid.%20Silakan%20login%20kembali.").into_response()),
    }
}

pub async fn restore_po(State(state): State<AppState>, jar: CookieJar, Path(id): Path<String>) -> Response {
    let user = match admin_or_error(&state.pool, &jar).await { Ok(u) => u, Err(r) => return r };
    match restore_purchase_order(&state.pool, &id, &user).await {
        Ok(()) => Redirect::to("/recycle-bin?success=Purchase%20Order%20berhasil%20dipulihkan.").into_response(),
        Err(m) => Redirect::to(&format!("/recycle-bin?error={}", urlenc(&m))).into_response(),
    }
}

pub async fn restore_dn(State(state): State<AppState>, jar: CookieJar, Path(id): Path<String>) -> Response {
    let user = match admin_or_error(&state.pool, &jar).await { Ok(u) => u, Err(r) => return r };
    match restore_delivery_note(&state.pool, &id, &user).await {
        Ok(()) => Redirect::to("/recycle-bin?success=Surat%20Jalan%20berhasil%20dipulihkan.").into_response(),
        Err(m) => Redirect::to(&format!("/recycle-bin?error={}", urlenc(&m))).into_response(),
    }
}

pub async fn permanent_po(
    State(state): State<AppState>, jar: CookieJar, Path(id): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let user = match admin_or_error(&state.pool, &jar).await { Ok(u) => u, Err(r) => return r };
    match validate_permanent(&form, "Nomor PO wajib diketik untuk konfirmasi.") {
        Err(m) => return Redirect::to(&format!("/recycle-bin?error={}", urlenc(&m))).into_response(),
        Ok(identity) => {
            let po: Option<String> = sqlx::query_scalar(
                r#"SELECT "poNumber" FROM "PurchaseOrder" WHERE id = $1 AND "deletedAt" IS NOT NULL"#,
            ).bind(&id).fetch_optional(&state.pool).await.unwrap_or(None);
            match po {
                None => Redirect::to("/recycle-bin?error=Purchase%20Order%20tidak%20ditemukan%20di%20Recycle%20Bin.").into_response(),
                Some(num) if num != identity => Redirect::to("/recycle-bin?error=Nomor%20PO%20konfirmasi%20tidak%20sama.").into_response(),
                Some(_) => match permanently_delete_purchase_order(&state.pool, &id, &user).await {
                    Ok(()) => Redirect::to("/recycle-bin?success=Purchase%20Order%20dihapus%20permanen.").into_response(),
                    Err(m) => Redirect::to(&format!("/recycle-bin?error={}", urlenc(&m))).into_response(),
                },
            }
        }
    }
}

pub async fn permanent_dn(
    State(state): State<AppState>, jar: CookieJar, Path(id): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let user = match admin_or_error(&state.pool, &jar).await { Ok(u) => u, Err(r) => return r };
    match validate_permanent(&form, "Kode Surat Jalan wajib diketik untuk konfirmasi.") {
        Err(m) => return Redirect::to(&format!("/recycle-bin?error={}", urlenc(&m))).into_response(),
        Ok(identity) => {
            let code: Option<String> = sqlx::query_scalar(
                r#"SELECT "uniqueCode" FROM "DeliveryNote" WHERE id = $1 AND "deletedAt" IS NOT NULL"#,
            ).bind(&id).fetch_optional(&state.pool).await.unwrap_or(None);
            match code {
                None => Redirect::to("/recycle-bin?error=Surat%20Jalan%20tidak%20ditemukan%20di%20Recycle%20Bin.").into_response(),
                Some(c) if c != identity => Redirect::to("/recycle-bin?error=Kode%20Surat%20Jalan%20konfirmasi%20tidak%20sama.").into_response(),
                Some(_) => match permanently_delete_delivery_note(&state.pool, &id, &user).await {
                    Ok(()) => Redirect::to("/recycle-bin?success=Surat%20Jalan%20dihapus%20permanen.").into_response(),
                    Err(m) => Redirect::to(&format!("/recycle-bin?error={}", urlenc(&m))).into_response(),
                },
            }
        }
    }
}

fn validate_permanent(form: &HashMap<String, String>, identity_required: &str) -> Result<String, String> {
    if form.get("phrase").map(|s| s.as_str()) != Some("HAPUS PERMANEN") {
        return Err("Teks konfirmasi harus HAPUS PERMANEN.".to_string());
    }
    if form.get("acknowledgment").map(|s| s.as_str()) != Some("true") {
        return Err("Persetujuan wajib dicentang.".to_string());
    }
    let identity = form.get("identity").cloned().unwrap_or_default();
    if identity.trim().is_empty() { return Err(identity_required.to_string()); }
    Ok(identity.trim().to_string())
}

// services.ts mirrors (direct SQL pending features::soft_delete cutover).
// ponytail: replace bodies with soft_delete::restore_* when that module lands.

pub async fn restore_purchase_order(pool: &PgPool, id: &str, _actor: &User) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|_| "Terjadi kesalahan sistem saat memulihkan Purchase Order.".to_string())?;
    let n = sqlx::query(r#"UPDATE "PurchaseOrder" SET "deletedAt" = NULL, "deletedById" = NULL, "deletionReason" = NULL WHERE id = $1 AND "deletedAt" IS NOT NULL"#)
        .bind(id).execute(&mut *tx).await.map_err(|_| "Terjadi kesalahan sistem saat memulihkan Purchase Order.".to_string())?;
    if n.rows_affected() == 0 { return Err("Purchase Order tidak ditemukan di Recycle Bin.".into()); }
    sqlx::query(r#"UPDATE "DeliveryNote" SET "deletedAt" = NULL, "deletedById" = NULL, "deletionReason" = NULL WHERE "purchaseOrderId" = $1 AND "deletedAt" IS NOT NULL"#)
        .bind(id).execute(&mut *tx).await.map_err(|_| "Terjadi kesalahan sistem saat memulihkan Purchase Order.".to_string())?;
    tx.commit().await.map_err(|_| "Terjadi kesalahan sistem saat memulihkan Purchase Order.".to_string())?;
    Ok(())
}

pub async fn restore_delivery_note(pool: &PgPool, id: &str, _actor: &User) -> Result<(), String> {
    let parent: Option<bool> = sqlx::query_scalar(
        r#"SELECT (po."deletedAt" IS NOT NULL) FROM "DeliveryNote" dn JOIN "PurchaseOrder" po ON po.id = dn."purchaseOrderId" WHERE dn.id = $1 AND dn."deletedAt" IS NOT NULL"#,
    ).bind(id).fetch_optional(pool).await.map_err(|_| "Terjadi kesalahan sistem saat memulihkan Surat Jalan.".to_string())?;
    match parent {
        None => Err("Surat Jalan tidak ditemukan di Recycle Bin.".into()),
        Some(true) => Err("Pulihkan Purchase Order terlebih dahulu.".into()),
        Some(false) => {
            sqlx::query(r#"UPDATE "DeliveryNote" SET "deletedAt" = NULL, "deletedById" = NULL, "deletionReason" = NULL WHERE id = $1 AND "deletedAt" IS NOT NULL"#)
                .bind(id).execute(pool).await.map_err(|_| "Terjadi kesalahan sistem saat memulihkan Surat Jalan.".to_string())?;
            Ok(())
        }
    }
}

pub async fn permanently_delete_purchase_order(pool: &PgPool, id: &str, _actor: &User) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Purchase Order.".to_string())?;
    sqlx::query(r#"DELETE FROM "DeliveryNoteItem" WHERE "deliveryNoteId" IN (SELECT id FROM "DeliveryNote" WHERE "purchaseOrderId" = $1)"#)
        .bind(id).execute(&mut *tx).await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Purchase Order.".to_string())?;
    sqlx::query(r#"DELETE FROM "DeliveryNote" WHERE "purchaseOrderId" = $1"#)
        .bind(id).execute(&mut *tx).await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Purchase Order.".to_string())?;
    let n = sqlx::query(r#"DELETE FROM "PurchaseOrder" WHERE id = $1 AND "deletedAt" IS NOT NULL"#)
        .bind(id).execute(&mut *tx).await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Purchase Order.".to_string())?;
    if n.rows_affected() == 0 { return Err("Purchase Order tidak ditemukan di Recycle Bin.".into()); }
    tx.commit().await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Purchase Order.".to_string())?;
    Ok(())
}

pub async fn permanently_delete_delivery_note(pool: &PgPool, id: &str, _actor: &User) -> Result<(), String> {
    let parent: Option<bool> = sqlx::query_scalar(
        r#"SELECT (po."deletedAt" IS NOT NULL) FROM "DeliveryNote" dn JOIN "PurchaseOrder" po ON po.id = dn."purchaseOrderId" WHERE dn.id = $1 AND dn."deletedAt" IS NOT NULL"#,
    ).bind(id).fetch_optional(pool).await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Surat Jalan.".to_string())?;
    match parent {
        None => Err("Surat Jalan tidak ditemukan di Recycle Bin.".into()),
        Some(true) => Err("Surat Jalan milik Purchase Order yang sudah dihapus tidak dapat dihapus terpisah.".into()),
        Some(false) => {
            let mut tx = pool.begin().await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Surat Jalan.".to_string())?;
            sqlx::query(r#"DELETE FROM "DeliveryNoteItem" WHERE "deliveryNoteId" = $1"#)
                .bind(id).execute(&mut *tx).await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Surat Jalan.".to_string())?;
            sqlx::query(r#"DELETE FROM "DeliveryNote" WHERE id = $1 AND "deletedAt" IS NOT NULL"#)
                .bind(id).execute(&mut *tx).await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Surat Jalan.".to_string())?;
            tx.commit().await.map_err(|_| "Terjadi kesalahan sistem saat menghapus permanen Surat Jalan.".to_string())?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_page_parse() {
        let mut m = HashMap::new();
        assert_eq!(parse_tab_page(&m), ("purchase-order".to_string(), 1, "".to_string()));
        m.insert("tab".into(), "delivery-note".into()); m.insert("page".into(), "0".into());
        assert_eq!(parse_tab_page(&m).0, "delivery-note");
        assert_eq!(parse_tab_page(&m).1, 1);
        m.insert("page".into(), "3".into()); m.insert("q".into(), "abc".into());
        assert_eq!(parse_tab_page(&m), ("delivery-note".to_string(), 3, "abc".to_string()));
    }

    #[test]
    fn build_link_shape() {
        assert_eq!(build_link("purchase-order", "", 1), "/recycle-bin?tab=purchase-order&page=1");
        assert_eq!(build_link("delivery-note", "x y", 2), "/recycle-bin?tab=delivery-note&q=x+y&page=2");
    }

    #[test]
    fn permanent_validation_messages() {
        let mut f = HashMap::new();
        f.insert("phrase".into(), "salah".into());
        assert_eq!(validate_permanent(&f, "x"), Err("Teks konfirmasi harus HAPUS PERMANEN.".to_string()));
        f.insert("phrase".into(), "HAPUS PERMANEN".into());
        assert_eq!(validate_permanent(&f, "x"), Err("Persetujuan wajib dicentang.".to_string()));
        f.insert("acknowledgment".into(), "true".into());
        assert_eq!(validate_permanent(&f, "Nomor PO wajib diketik untuk konfirmasi."), Err("Nomor PO wajib diketik untuk konfirmasi.".to_string()));
    }

    #[tokio::test]
    #[ignore = "requires PostgreSQL"]
    async fn deleted_queries_need_db() {
        let pool = crate::db::connect(&std::env::var("DATABASE_URL").unwrap_or_default())
            .await.expect("DATABASE_URL");
        let _ = query_deleted_purchase_orders(&pool, "", 1, 20).await.unwrap();
    }
}
