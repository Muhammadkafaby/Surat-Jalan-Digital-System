pub mod delete_confirmation;
pub mod edit_view;
pub mod shared;
pub mod stats;

use axum::{
    extract::{Form, Path, Query, State},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::error::AppError;
use crate::models::PurchaseOrder;
use crate::state::AppState;

use shared::*;
use stats::{calculate_po_stats, PoStats};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/po", get(list_page))
        .route("/po/{id}", get(detail_page))
        .route("/po/{id}/edit", get(edit_page))
        .route("/po/{id}/edit", post(edit_action))
        .route("/po/delete", post(delete_action))
}

// ---------- shared query helpers ----------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PoAggRow {
    pub purchase_order_id: String,
    pub print_status: String,
    pub item_count: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PoListRow {
    pub id: String,
    pub po_number: String,
    pub normalized_po_number: String,
    pub company_code: String,
    pub company_name: String,
    pub period: Option<String>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub dn_count: i64,
}

pub async fn attach_po_stats(
    pool: &sqlx::PgPool,
    pos: Vec<PoListRow>,
) -> Result<Vec<(PoListRow, PoStats)>, AppError> {
    if pos.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<&str> = pos.iter().map(|p| p.id.as_str()).collect();
    let rows: Vec<PoAggRow> = sqlx::query_as(
        r#"SELECT dn."purchaseOrderId" AS purchase_order_id,
                  dn."printStatus"::text AS print_status,
                  (SELECT COUNT(*) FROM "DeliveryNoteItem" i
                    WHERE i."deliveryNoteId" = dn.id) AS item_count
           FROM "DeliveryNote" dn
           WHERE dn."purchaseOrderId" = ANY($1) AND dn."deletedAt" IS NULL"#,
    )
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    let mut map: HashMap<String, (i64, i64, i64)> = HashMap::new();
    for r in &rows {
        let e = map.entry(r.purchase_order_id.clone()).or_insert((0, 0, 0));
        e.0 += 1;
        e.2 += r.item_count;
        if r.print_status == "PRINTED" {
            e.1 += 1;
        }
    }
    Ok(pos
        .into_iter()
        .map(|po| {
            let (total, printed, items) = map
                .get(&po.id)
                .copied()
                .unwrap_or((po.dn_count, 0, 0));
            let s = calculate_po_stats(total, printed, items);
            (po, s)
        })
        .collect())
}

pub async fn load_active_po(pool: &sqlx::PgPool, id: &str) -> Result<Option<PurchaseOrder>, AppError> {
    let po: Option<PurchaseOrder> = sqlx::query_as(
        r#"SELECT id, "companyCode" AS company_code, "companyName" AS company_name,
                  "poNumber" AS po_number, "normalizedPoNumber" AS normalized_po_number,
                  period, "lastSourceUploadId" AS last_source_upload_id,
                  "deletedAt" AS deleted_at, "deletedById" AS deleted_by_id,
                  "deletionReason" AS deletion_reason, "trashBatchId" AS trash_batch_id,
                  "createdAt" AS created_at, "updatedAt" AS updated_at
           FROM "PurchaseOrder" WHERE id = $1 AND "deletedAt" IS NULL"#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(po)
}

fn render(
    state: &AppState,
    template: &str,
    ctx: minijinja::Value,
) -> Result<Response, AppError> {
    let tmpl = state
        .templates
        .get_template(template)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let html = tmpl
        .render(ctx)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(Html(html).into_response())
}

fn fmt_pct(v: f64) -> String {
    if v == v.trunc() {
        format!("{}", v as i64)
    } else {
        // JS default number-to-string for one-decimal percentages.
        let s = format!("{:.1}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

// ---------- GET /po ----------

#[derive(Debug, Deserialize)]
pub struct PoListQuery {
    pub q: Option<String>,
    pub page: Option<String>,
    pub limit: Option<String>,
    pub status: Option<String>,
    pub upload: Option<String>,
}

pub async fn list_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(q): Query<PoListQuery>,
) -> Result<Response, AppError> {
    let (_session, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(crate::auth::AuthError::Unauthorized) => {
            return Ok(Redirect::to("/login").into_response())
        }
        Err(crate::auth::AuthError::Forbidden) => {
            return Ok(Redirect::to("/login").into_response())
        }
        Err(e) => return Err(AppError::from(e)),
    };
    let _ = &user;
    let search = q.q.clone().unwrap_or_default().trim().to_string();
    let page: i64 = q
        .page
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|p| *p > 0)
        .unwrap_or(1);
    let limit: i64 = q
        .limit
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .map(|l| l.clamp(1, 100))
        .unwrap_or(20);
    let status_raw = q.status.clone().unwrap_or_else(|| "Semua".to_string());
    let allowed = ["Semua", "Belum Dimulai", "Dalam Proses", "Selesai", "Kosong"];
    let status: &str = if allowed.contains(&status_raw.as_str()) {
        &allowed[allowed.iter().position(|a| *a == status_raw).unwrap()]
    } else {
        "Semua"
    };
    let show_upload = q.upload.as_deref() == Some("true");
    let skip = (page - 1) * limit;

    let status_param = status;
    // Static SQL (sqlx rejects dynamic strings): status handled by EXISTS guards.
    let total: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM "PurchaseOrder" po
           WHERE po."deletedAt" IS NULL
             AND ($1 = '' OR po."poNumber" ILIKE '%'||$1||'%' OR po."companyCode" ILIKE '%'||$1||'%'
                  OR po."companyName" ILIKE '%'||$1||'%' OR po.period ILIKE '%'||$1||'%')
             AND ($2 = 'Semua' OR $2 = 'Belum Dimulai' OR $2 = 'Dalam Proses' OR $2 = 'Selesai' OR $2 = 'Kosong')
             AND ($2 <> 'Belum Dimulai' OR (
               EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL)
               AND NOT EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL AND dn."printStatus" = 'PRINTED')))
             AND ($2 <> 'Dalam Proses' OR (
               EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL AND dn."printStatus" = 'PRINTED')
               AND EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL AND dn."printStatus" = 'NOT_PRINTED')))
             AND ($2 <> 'Selesai' OR (
               EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL)
               AND NOT EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL AND dn."printStatus" = 'NOT_PRINTED')))
             AND ($2 <> 'Kosong' OR NOT EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL))"#,
    )
    .bind(&search)
    .bind(status_param)
    .fetch_one(&state.pool)
    .await?;
    let rows: Vec<PoListRow> = sqlx::query_as(
        r#"SELECT po.id, po."poNumber" AS po_number,
                  po."normalizedPoNumber" AS normalized_po_number,
                  po."companyCode" AS company_code, po."companyName" AS company_name,
                  po.period, po."updatedAt" AS updated_at,
                  (SELECT COUNT(*) FROM "DeliveryNote" dn
                    WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL) AS dn_count
           FROM "PurchaseOrder" po
           WHERE po."deletedAt" IS NULL
             AND ($1 = '' OR po."poNumber" ILIKE '%'||$1||'%' OR po."companyCode" ILIKE '%'||$1||'%'
                  OR po."companyName" ILIKE '%'||$1||'%' OR po.period ILIKE '%'||$1||'%')
             AND ($4 <> 'Belum Dimulai' OR (
               EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL)
               AND NOT EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL AND dn."printStatus" = 'PRINTED')))
             AND ($4 <> 'Dalam Proses' OR (
               EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL AND dn."printStatus" = 'PRINTED')
               AND EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL AND dn."printStatus" = 'NOT_PRINTED')))
             AND ($4 <> 'Selesai' OR (
               EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL)
               AND NOT EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL AND dn."printStatus" = 'NOT_PRINTED')))
             AND ($4 <> 'Kosong' OR NOT EXISTS (SELECT 1 FROM "DeliveryNote" dn WHERE dn."purchaseOrderId" = po.id AND dn."deletedAt" IS NULL))
           ORDER BY po."updatedAt" DESC, po.id DESC LIMIT $2 OFFSET $3"#,
    )
    .bind(&search)
    .bind(limit)
    .bind(skip)
    .bind(status_param)
    .fetch_all(&state.pool)
    .await?;
    let with_stats = attach_po_stats(&state.pool, rows).await?;
    let total_pages = if limit > 0 {
        (total + limit - 1) / limit
    } else {
        0
    };

    let items: Vec<Value> = with_stats
        .iter()
        .map(|(po, s)| {
            json!({
                "id": po.id,
                "po_number": po.po_number,
                "company_code": po.company_code,
                "company_name": po.company_name,
                "period": po.period,
                "updated_at_label": fmt_id_date(&po.updated_at),
                "total_count": s.total_count,
                "total_item_count": s.total_item_count,
                "printed_percentage": fmt_pct(s.printed_percentage),
                "not_printed_percentage": fmt_pct(s.not_printed_percentage),
                "status": s.status.as_str(),
                "status_class": match s.status {
                    stats::PoStatus::Selesai => "brand-status-success",
                    stats::PoStatus::DalamProses => "brand-status-progress",
                    stats::PoStatus::BelumDimulai => "brand-status-warning",
                    stats::PoStatus::Kosong => "brand-status-neutral",
                },
            })
        })
        .collect();

    let (nav_items, breadcrumbs) = workspace_shell(&user, "/po");
    let view = json!({
        "user_name": user.username,
        "nav_items": nav_items,
        "breadcrumbs": breadcrumbs,
        "q": search,
        "status": status,
        "status_options": ["Semua", "Belum Dimulai", "Dalam Proses", "Selesai", "Kosong"],
        "show_upload": show_upload,
        "pos": items,
        "has_pos": !items.is_empty(),
        "page": page,
        "limit": limit,
        "total": total,
        "total_pages": total_pages,
        "prev_page": page - 1,
        "next_page": page + 1,
        "has_prev": page > 1,
        "has_next": page < total_pages,
    });
    render(&state, "po/list.html", json_to_value(&view))
}

// ---------- GET /po/{id} ----------

#[derive(Debug, Deserialize)]
pub struct PoDetailQuery {
    pub q: Option<String>,
    pub status: Option<String>,
    pub page: Option<String>,
    pub limit: Option<String>,
}

pub async fn detail_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
    Query(q): Query<PoDetailQuery>,
) -> Result<Response, AppError> {
    let (_session, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(crate::auth::AuthError::Unauthorized) | Err(crate::auth::AuthError::Forbidden) => {
            return Ok(Redirect::to("/login").into_response())
        }
        Err(e) => return Err(AppError::from(e)),
    };
    let po = match load_active_po(&state.pool, &id).await? {
        Some(p) => p,
        None => return Err(AppError::NotFound("Not Found".to_string())),
    };
    let row = PoListRow {
        id: po.id.clone(),
        po_number: po.po_number.clone(),
        normalized_po_number: po.normalized_po_number.clone(),
        company_code: po.company_code.clone(),
        company_name: po.company_name.clone(),
        period: po.period.clone(),
        updated_at: po.updated_at,
        dn_count: 0,
    };
    let with_stats = attach_po_stats(&state.pool, vec![row]).await?;
    let (_, pstats) = with_stats.into_iter().next().unwrap();
    let dn_count_all: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM "DeliveryNote" WHERE "purchaseOrderId" = $1 AND "deletedAt" IS NULL"#,
    )
    .bind(&id)
    .fetch_one(&state.pool)
    .await?;

    // Delivery-note search params (forced purchaseOrderId), schema defaults/catch on bad input.
    let search_raw = q.q.clone().unwrap_or_default();
    let status_raw = q.status.clone().unwrap_or_else(|| "all".to_string());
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
    let status_val = match status_raw.as_str() {
        "not-printed" | "printed" => status_raw.clone(),
        _ => "all".to_string(),
    };
    let skip = (page - 1) * limit;

    let (dns, total_dns) = crate::features::delivery_notes::query_delivery_notes(
        &state.pool,
        Some(&id),
        &search_raw,
        &status_val,
        page,
        limit,
        skip,
    )
    .await?;

    let dn_items: Vec<Value> = dns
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
                "item_count": d.item_count,
            })
        })
        .collect();
    let total_pages = if limit > 0 { (total_dns + limit - 1) / limit } else { 0 };

    let (nav_items, breadcrumbs) = workspace_shell(&user, &format!("/po/{id}"));
    let view = json!({
        "user_name": user.username,
        "nav_items": nav_items,
        "breadcrumbs": breadcrumbs,
        "po": {
            "id": po.id,
            "po_number": po.po_number,
            "normalized_po_number": po.normalized_po_number,
            "company_code": po.company_code,
            "company_name": po.company_name,
            "period": po.period,
            "updated_at_iso": po.updated_at.to_rfc3339(),
            "dn_count": dn_count_all,
        },
        "stats": {
            "total_count": pstats.total_count,
            "printed_count": pstats.printed_count,
            "not_printed_count": pstats.not_printed_count,
            "total_item_count": pstats.total_item_count,
            "printed_percentage": fmt_pct(pstats.printed_percentage),
            "not_printed_percentage": fmt_pct(pstats.not_printed_percentage),
            "status": pstats.status.as_str(),
        },
        "q": search_raw,
        "status": status_val,
        "delivery_notes": dn_items,
        "has_delivery_notes": !dns.is_empty(),
        "page": page,
        "limit": limit,
        "total_pages": total_pages,
        "prev_page": page - 1,
        "next_page": page + 1,
        "has_prev": page > 1,
        "has_next": page < total_pages,
    });
    render(&state, "po/detail.html", json_to_value(&view))
}

// ---------- GET /po/{id}/edit ----------

pub async fn edit_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let (_session, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(crate::auth::AuthError::Unauthorized) | Err(crate::auth::AuthError::Forbidden) => {
            return Ok(Redirect::to("/login").into_response())
        }
        Err(e) => return Err(AppError::from(e)),
    };
    let po = match load_active_po(&state.pool, &id).await? {
        Some(p) => p,
        None => return Err(AppError::NotFound("Not Found".to_string())),
    };
    let dn_count: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM "DeliveryNote" WHERE "purchaseOrderId" = $1 AND "deletedAt" IS NULL"#,
    )
    .bind(&id)
    .fetch_one(&state.pool)
    .await?;
    let error = q.get("error").cloned();
    let (raw_nav, raw_crumbs) = crate::features::layout::workspace_context(&user, &format!("/po/{id}/edit"));
    let nav: Vec<edit_view::NavEntry> = raw_nav
        .into_iter()
        .map(|n| edit_view::NavEntry { name: n.name, href: n.href, active: n.active, icon_svg: n.icon_svg })
        .collect();
    let crumbs: Vec<edit_view::Crumb> = raw_crumbs
        .into_iter()
        .map(|c| edit_view::Crumb { title: c.title, href: c.href, is_last: c.is_last })
        .collect();
    let body = edit_view::render_po_edit_page(
        user.username.clone(),
        nav,
        crumbs,
        edit_view::PoEditData {
            id: po.id.clone(),
            po_number: po.po_number.clone(),
            company_code: po.company_code.clone(),
            company_name: po.company_name.clone(),
            period: po.period.clone(),
            updated_at_iso: po.updated_at.to_rfc3339(),
            dn_count,
        },
        error,
    );
    Ok(Html(body).into_response())
}

// ---------- POST /po/{id}/edit ----------

fn take<'a>(form: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    form.get(key).map(|s| s.as_str())
}

pub async fn edit_action(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let (_session, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(_) => {
            return Ok(error_redirect(
                &format!("/po/{id}/edit?error={}", err_enc("Sesi admin tidak valid. Silakan login kembali.")),
            ))
        }
    };
    // Schema: editPurchaseOrderSchema (trim/min/max + transforms).
    let company_code_raw = take(&form, "companyCode").unwrap_or("").trim();
    let company_name_raw = take(&form, "companyName").unwrap_or("").trim();
    let po_number_raw = take(&form, "poNumber").unwrap_or("").trim();
    let period_raw = take(&form, "period").unwrap_or("").trim();
    let expected_raw = take(&form, "expectedUpdatedAt").unwrap_or("");
    let expected: Option<chrono::DateTime<chrono::Utc>> = parse_iso_datetime(expected_raw);
    if company_code_raw.is_empty()
        || company_code_raw.chars().count() > 50
        || company_name_raw.is_empty()
        || company_name_raw.chars().count() > 255
        || po_number_raw.is_empty()
        || po_number_raw.chars().count() > 100
        || period_raw.chars().count() > 100
        || expected.is_none()
    {
        return Ok(error_redirect(&format!(
            "/po/{id}/edit?error={}",
            err_enc("Data form tidak valid. Periksa kembali seluruh field.")
        )));
    }
    let expected = expected.unwrap();
    let company_code = company_code_raw.to_uppercase();
    let company_name = collapse_whitespace(company_name_raw);
    let po_number = collapse_whitespace(po_number_raw);
    let period: Option<String> = if period_raw.is_empty() {
        None
    } else {
        Some(period_raw.to_string())
    };
    let normalized = normalize_po_number(&po_number);

    enum Outcome {
        Redirect(String),
    }
    let outcome: Result<Outcome, AppError> = async {
        let mut tx = state.pool.begin().await?;
        let existing = load_active_po_tx(&mut tx, &id).await?;
        let existing = match existing {
            Some(p) => p,
            None => {
                tx.rollback().await.ok();
                return Ok(Outcome::Redirect(format!(
                    "/po/{id}/edit?error={}",
                    err_enc("Purchase Order tidak ditemukan.")
                )));
            }
        };
        if existing.updated_at != expected {
            tx.rollback().await.ok();
            return Err(AppError::Internal("__CONCURRENCY__".to_string()));
        }
        let changed = existing.po_number != po_number
            || existing.normalized_po_number != normalized
            || existing.company_code != company_code
            || existing.company_name != company_name
            || existing.period != period;
        if !changed {
            tx.rollback().await.ok();
            return Ok(Outcome::Redirect(format!("/po/{id}")));
        }
        let duplicate: Option<String> = sqlx::query_scalar(
            r#"SELECT id FROM "PurchaseOrder"
               WHERE "companyCode" = $1 AND "normalizedPoNumber" = $2 AND "deletedAt" IS NULL"#,
        )
        .bind(&company_code)
        .bind(&normalized)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(dup_id) = duplicate {
            if dup_id != id {
                tx.rollback().await.ok();
                return Ok(Outcome::Redirect(format!(
                    "/po/{id}/edit?error={}",
                    err_enc(
                        "Purchase Order dengan nomor dan kode perusahaan tersebut sudah ada."
                    )
                )));
            }
        }
        let updated = sqlx::query(
            r#"UPDATE "PurchaseOrder"
               SET "poNumber"=$1,"normalizedPoNumber"=$2,"companyCode"=$3,"companyName"=$4,"period"=$5,"updatedAt"=now()
               WHERE id=$6 AND "updatedAt"=$7"#,
        )
        .bind(&po_number)
        .bind(&normalized)
        .bind(&company_code)
        .bind(&company_name)
        .bind(&period)
        .bind(&id)
        .bind(expected)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            tx.rollback().await.ok();
            return Err(AppError::Internal("__CONCURRENCY__".to_string()));
        }
        if existing.company_name != company_name {
            sqlx::query(
                r#"UPDATE "DeliveryNote" SET "recipientCompanyName"=$1,"printStatus"='NOT_PRINTED',"updatedAt"=now()
                   WHERE "purchaseOrderId"=$2"#,
            )
            .bind(&company_name)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query(
                r#"UPDATE "DeliveryNote" SET "printStatus"='NOT_PRINTED',"updatedAt"=now()
                   WHERE "purchaseOrderId"=$2"#,
            )
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        }
        let before = json!({
            "poNumber": existing.po_number,
            "normalizedPoNumber": existing.normalized_po_number,
            "companyCode": existing.company_code,
            "companyName": existing.company_name,
            "period": existing.period,
        });
        let after = json!({
            "poNumber": po_number,
            "normalizedPoNumber": normalized,
            "companyCode": company_code,
            "companyName": company_name,
            "period": period,
        });
        record_audit_event_tx(
            &mut tx,
            &user,
            "PURCHASE_ORDER",
            &id,
            Some(&po_number),
            "UPDATE",
            "PO_EDITOR",
            Some(before),
            Some(after),
            None,
            None,
        )
        .await?;
        tx.commit().await?;
        Ok(Outcome::Redirect(format!("/po/{id}")))
    }
    .await;

    match outcome {
        Ok(Outcome::Redirect(url)) => Ok(Redirect::to(&url).into_response()),
        Err(AppError::Internal(msg)) if msg == "__CONCURRENCY__" => Ok(error_redirect(&format!(
            "/po/{id}/edit?error={}",
            err_enc("Data PO sudah diperbarui dari sesi lain. Muat ulang halaman sebelum menyimpan kembali.")
        ))),
        Err(AppError::Sqlx(e)) => {
            tracing::error!(%e, "edit PO failed");
            Ok(error_redirect(&format!(
                "/po/{id}/edit?error={}",
                err_enc("Terjadi kesalahan sistem saat memperbarui Purchase Order.")
            )))
        }
        Err(e) => Err(e),
    }
}

async fn load_active_po_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
) -> Result<Option<PurchaseOrder>, AppError> {
    let po: Option<PurchaseOrder> = sqlx::query_as(
        r#"SELECT id, "companyCode" AS company_code, "companyName" AS company_name,
                  "poNumber" AS po_number, "normalizedPoNumber" AS normalized_po_number,
                  period, "lastSourceUploadId" AS last_source_upload_id,
                  "deletedAt" AS deleted_at, "deletedById" AS deleted_by_id,
                  "deletionReason" AS deletion_reason, "trashBatchId" AS trash_batch_id,
                  "createdAt" AS created_at, "updatedAt" AS updated_at
           FROM "PurchaseOrder" WHERE id = $1 AND "deletedAt" IS NULL"#,
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(po)
}

fn err_enc(msg: &str) -> String {
    urlencoding_simple(msg)
}

fn urlencoding_simple(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn error_redirect(url: &str) -> Response {
    Redirect::to(url).into_response()
}

// ---------- POST /po/delete ----------

pub async fn delete_action(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let (_session, user) = match crate::auth::require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(_) => {
            return Ok(error_redirect(&format!(
                "/po?error={}",
                err_enc("Sesi admin tidak valid. Silakan login kembali.")
            )))
        }
    };
    let id = take(&form, "id").unwrap_or("").to_string();
    let confirmation = take(&form, "confirmationPoNumber").unwrap_or("").to_string();
    let expected_raw = take(&form, "expectedUpdatedAt").unwrap_or("").to_string();
    let acknowledgment = take(&form, "acknowledgment") == Some("true");
    if id.is_empty() || confirmation.is_empty() && take(&form, "confirmationPoNumber").is_none() || expected_raw.is_empty() {
        // TS: typeof checks on get() — missing fields invalid.
        if take(&form, "id").is_none()
            || take(&form, "confirmationPoNumber").is_none()
            || take(&form, "expectedUpdatedAt").is_none()
        {
            return Ok(error_redirect(&format!(
                "/po/{id}?error={}",
                err_enc("Data konfirmasi penghapusan tidak valid.")
            )));
        }
    }
    let expected = match parse_iso_datetime(&expected_raw) {
        Some(d) => d,
        None => {
            return Ok(error_redirect(&format!(
                "/po/{id}?error={}",
                err_enc("Snapshot data PO tidak valid. Muat ulang halaman.")
            )))
        }
    };
    if !acknowledgment {
        return Ok(error_redirect(&format!(
            "/po/{id}?error={}",
            err_enc("Persetujuan penghapusan wajib dicentang.")
        )));
    }
    let deletion_reason_raw = take(&form, "deletionReason")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    enum Outcome {
        Redirect(String),
    }
    let outcome: Result<Outcome, AppError> = async {
        let mut tx = state.pool.begin().await?;
        let po_opt = load_active_po_tx(&mut tx, &id).await?;
        let po = match po_opt {
            Some(p) => p,
            None => {
                tx.rollback().await.ok();
                return Ok(Outcome::Redirect(format!(
                    "/po?error={}",
                    err_enc("Purchase Order tidak ditemukan.")
                )));
            }
        };
        if po.po_number != confirmation {
            tx.rollback().await.ok();
            return Ok(Outcome::Redirect(format!(
                "/po/{id}?error={}",
                err_enc("Nomor PO konfirmasi harus sama persis.")
            )));
        }
        if po.updated_at != expected {
            tx.rollback().await.ok();
            return Err(AppError::Internal("__CONCURRENCY__".to_string()));
        }
        let dn_count: i64 = sqlx::query_scalar(
            r#"SELECT COUNT(*) FROM "DeliveryNote" WHERE "purchaseOrderId" = $1"#,
        )
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
        let item_count: i64 = sqlx::query_scalar(
            r#"SELECT COUNT(*) FROM "DeliveryNoteItem" i
               JOIN "DeliveryNote" dn ON dn.id = i."deliveryNoteId"
               WHERE dn."purchaseOrderId" = $1"#,
        )
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
        let trash_batch_id = cuid2::create_id();
        let now = chrono::Utc::now();
        sqlx::query(
            r#"UPDATE "DeliveryNote"
               SET "deletedAt"=$1,"deletedById"=$2,"deletionReason"=$3,"trashBatchId"=$4,"updatedAt"=now()
               WHERE "purchaseOrderId"=$5 AND "deletedAt" IS NULL"#,
        )
        .bind(now)
        .bind(&user.id)
        .bind(&deletion_reason_raw)
        .bind(&trash_batch_id)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
        let updated = sqlx::query(
            r#"UPDATE "PurchaseOrder"
               SET "deletedAt"=$1,"deletedById"=$2,"deletionReason"=$3,"trashBatchId"=$4,"updatedAt"=now()
               WHERE id=$5 AND "updatedAt"=$6 AND "deletedAt" IS NULL"#,
        )
        .bind(now)
        .bind(&user.id)
        .bind(&deletion_reason_raw)
        .bind(&trash_batch_id)
        .bind(&id)
        .bind(expected)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            tx.rollback().await.ok();
            return Err(AppError::Internal("__CONCURRENCY__".to_string()));
        }
        let before = json!({
            "poNumber": po.po_number,
            "companyCode": po.company_code,
            "companyName": po.company_name,
            "period": po.period,
        });
        let metadata = json!({
            "deliveryNoteCount": dn_count,
            "itemCount": item_count,
            "relatedCounts": { "deliveryNoteCount": dn_count, "itemCount": item_count },
            "trashBatchId": trash_batch_id,
            "deletionReason": deletion_reason_raw,
        });
        record_audit_event_tx(
            &mut tx,
            &user,
            "PURCHASE_ORDER",
            &id,
            Some(&po.po_number),
            "DELETE",
            "PO_DELETE_DIALOG",
            Some(before),
            None,
            Some(metadata),
            Some(&trash_batch_id),
        )
        .await?;
        tx.commit().await?;
        Ok(Outcome::Redirect("/po".to_string()))
    }
    .await;

    match outcome {
        Ok(Outcome::Redirect(url)) => Ok(Redirect::to(&url).into_response()),
        Err(AppError::Internal(msg)) if msg == "__CONCURRENCY__" => Ok(error_redirect(&format!(
            "/po/{id}?error={}",
            err_enc("Data PO sudah berubah. Muat ulang halaman dan periksa ringkasan sebelum menghapus.")
        ))),
        Err(AppError::Sqlx(e)) => {
            tracing::error!(%e, "delete PO failed");
            Ok(error_redirect(&format!(
                "/po/{id}?error={}",
                err_enc("Terjadi kesalahan sistem saat menghapus Purchase Order.")
            )))
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::shared::*;
    #[test]
    fn normalization_matches_ts() {
        assert_eq!(normalize_po_number(" 678 / ppu sof - ccm "), "678/PPU SOF-CCM");
        assert_eq!(collapse_whitespace("  a   b\tc "), "a b c");
        assert_eq!(normalize_lookup_key("Barang ( Baru )"), "barang(baru)");
    }
}
