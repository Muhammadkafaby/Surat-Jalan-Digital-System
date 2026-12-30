//! Dashboard feature: `GET /dashboard`.
//!
//! Port of TS `src/app/(workspace)/dashboard/page.tsx` + po-stats logic
//! (`features/po/services/po-stats.ts` → `attachPOStats`, using existing
//! Rust `crate::features::po::stats::calculate_po_stats`).
//! Guard: workspace layout (`require_admin` via layout module) — mirrors
//! `(workspace)/layout.tsx` redirect to `/login`.
//! Active-only filters: `deletedAt IS NULL` (soft-delete ACTIVE_*_FILTER).

use axum::extract::State;
use axum_extra::extract::cookie::CookieJar;
use axum::{
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
};
use minijinja::context;
use serde::Serialize;

use crate::error::AppError;
use crate::features::layout;
use crate::features::po::stats::calculate_po_stats;
use crate::state::AppState;

pub fn router() -> axum::Router<AppState> {
    axum::Router::new().route("/dashboard", get(dashboard_page))
}

#[derive(Debug, Clone, Serialize)]
pub struct PoListItem {
    pub id: String,
    pub po_number: String,
    pub company_name: String,
    pub total_count: i64,
    pub printed_count: i64,
    pub not_printed_count: i64,
    pub printed_percentage: String,
    pub status: String,
}

#[derive(Debug, sqlx::FromRow)]
struct PoRow {
    id: String,
    po_number: String,
    company_name: String,
}

#[derive(Debug, sqlx::FromRow)]
struct AggRow {
    purchase_order_id: String,
    total: i64,
    printed: i64,
    items: i64,
}

fn fmt_pct(v: f64) -> String {
    // TS renders {po.stats.printedPercentage} — JS number prints whole
    // floats without decimal (e.g. 50, 33.3). Match that.
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.1}");
        s
    }
}

async fn attach_stats(pool: &sqlx::PgPool, pos: Vec<PoRow>) -> Result<Vec<PoListItem>, AppError> {
    if pos.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<&str> = pos.iter().map(|p| p.id.as_str()).collect();
    // attachPOStats: deliveryNotes where purchaseOrderId in ids AND active,
    // grouped; items counted via DeliveryNoteItem rows (TS _count.items).
    let rows = sqlx::query_as::<_, AggRow>(
        r#"SELECT dn."purchaseOrderId" AS purchase_order_id,
                  COUNT(*)::bigint AS total,
                  COUNT(*) FILTER (WHERE dn."printStatus" = 'PRINTED')::bigint AS printed,
                  COALESCE(SUM((SELECT COUNT(*) FROM "DeliveryNoteItem" i WHERE i."deliveryNoteId" = dn.id)), 0)::bigint AS items
           FROM "DeliveryNote" dn
           WHERE dn."purchaseOrderId" = ANY($1) AND dn."deletedAt" IS NULL
           GROUP BY dn."purchaseOrderId""#,
    )
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    let mut map = std::collections::HashMap::new();
    for r in rows {
        let key = r.purchase_order_id.clone();
        map.insert(key, r);
    }
    Ok(pos
        .into_iter()
        .map(|po| {
            let agg = map.get(&po.id);
            let (total, printed, items) = match agg {
                Some(a) => (a.total, a.printed, a.items),
                None => (0, 0, 0),
            };
            let stats = calculate_po_stats(total, printed, items);
            PoListItem {
                id: po.id,
                po_number: po.po_number,
                company_name: po.company_name,
                total_count: stats.total_count,
                printed_count: stats.printed_count,
                not_printed_count: stats.not_printed_count,
                printed_percentage: fmt_pct(stats.printed_percentage),
                status: stats.status.as_str().to_string(),
            }
        })
        .collect())
}

/// `GET /dashboard`.
pub async fn dashboard_page(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    let (_session, user) = match layout::require_workspace(&state, &jar).await {
        Ok(pair) => pair,
        Err(crate::error::AppError::Unauthorized) | Err(crate::error::AppError::Forbidden) => {
            return Ok(Redirect::to("/login").into_response());
        }
        Err(e) => return Err(e),
    };

    let pool = &state.pool;
    // Aggregate metrics (ACTIVE filters).
    let total_po: i64 = sqlx::query_scalar(r#"SELECT COUNT(*) FROM "PurchaseOrder" WHERE "deletedAt" IS NULL"#)
        .fetch_one(pool)
        .await?;
    let total_sj: i64 = sqlx::query_scalar(r#"SELECT COUNT(*) FROM "DeliveryNote" WHERE "deletedAt" IS NULL"#)
        .fetch_one(pool)
        .await?;
    let printed_sj: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM "DeliveryNote" WHERE "deletedAt" IS NULL AND "printStatus" = 'PRINTED'"#,
    )
    .fetch_one(pool)
    .await?;

    let progress_percentage: i64 = if total_sj > 0 {
        ((printed_sj as f64 / total_sj as f64) * 100.0).round() as i64
    } else {
        0
    };
    let not_printed_sj = total_sj - printed_sj;

    let recent_rows = sqlx::query_as::<_, PoRow>(
        r#"SELECT id, "poNumber" AS po_number, "companyName" AS company_name
           FROM "PurchaseOrder" WHERE "deletedAt" IS NULL
           ORDER BY "updatedAt" DESC, id DESC LIMIT 5"#,
    )
    .fetch_all(pool)
    .await?;
    let recent_pos = attach_stats(pool, recent_rows).await?;

    let pending_rows = sqlx::query_as::<_, PoRow>(
        r#"SELECT po.id, po."poNumber" AS po_number, po."companyName" AS company_name
           FROM "PurchaseOrder" po
           WHERE po."deletedAt" IS NULL
             AND EXISTS (SELECT 1 FROM "DeliveryNote" dn
                         WHERE dn."purchaseOrderId" = po.id
                           AND dn."printStatus" = 'NOT_PRINTED'
                           AND dn."deletedAt" IS NULL)
           ORDER BY po."updatedAt" DESC, po.id DESC LIMIT 5"#,
    )
    .fetch_all(pool)
    .await?;
    let pending_pos = attach_stats(pool, pending_rows).await?;

    let (nav_items, breadcrumbs) = layout::workspace_context(&user, "/dashboard");

    let tmpl = state
        .templates
        .get_template("dashboard/index.html")
        .map_err(|e| AppError::Internal(e.to_string()))?;
    // minijinja built without `serde` feature (Cargo: features=["json"] only,
    // feature cannot be added here — do not touch Cargo.toml): build Value
    // via from_pairs/from_object-free mapping from serde_json.
    fn json_to_value(v: &serde_json::Value) -> minijinja::Value {
        match v {
            serde_json::Value::Null => minijinja::Value::UNDEFINED,
            serde_json::Value::Bool(b) => minijinja::Value::from(*b),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    minijinja::Value::from(i)
                } else if let Some(u) = n.as_u64() {
                    minijinja::Value::from(u)
                } else {
                    minijinja::Value::from(n.as_f64().unwrap_or(0.0))
                }
            }
            serde_json::Value::String(s) => minijinja::Value::from(s.clone()),
            serde_json::Value::Array(items) => {
                minijinja::Value::from(items.iter().map(json_to_value).collect::<Vec<_>>())
            }
            serde_json::Value::Object(map) => minijinja::Value::from_pairs(
                map.iter().map(|(k, val)| (k.clone(), json_to_value(val))),
            ),
        }
    }
    let to_value = json_to_value;
    let nav_json = serde_json::to_value(&nav_items).unwrap_or(serde_json::Value::Null);
    let crumbs_json = serde_json::to_value(&breadcrumbs).unwrap_or(serde_json::Value::Null);
    let recent_json = serde_json::to_value(&recent_pos).unwrap_or(serde_json::Value::Null);
    let pending_json = serde_json::to_value(&pending_pos).unwrap_or(serde_json::Value::Null);
    let html = tmpl
        .render(context! {
            user_name => minijinja::Value::from(user.username.as_str()),
            nav_items => to_value(&nav_json),
            breadcrumbs => to_value(&crumbs_json),
            total_po => total_po,
            total_sj => total_sj,
            printed_sj => printed_sj,
            not_printed_sj => not_printed_sj,
            progress_percentage => progress_percentage,
            recent_pos => to_value(&recent_json),
            pending_pos => to_value(&pending_json),
        })
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(Html(html).into_response())
}
