// Port of src/features/pdf/services/generate-delivery-note-pdf.ts
// + download route handler (src/app/api/delivery-notes/[id]/pdf/route.ts).
use std::time::Instant;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap},
    response::{IntoResponse, Response},
    routing::get,
    Json,
};
use serde_json::json;
use sqlx::Row;

use crate::auth::require_admin;
use crate::error::AppError;
use crate::state::AppState;

use super::audit::{actor_from_session, record_pdf_export_audit, AuditActor};
use super::filename::build_pdf_filename;
use super::paper_profiles::{
    resolve_paper_profile, CustomPaperInput, PaperOrientation, PaperSizeId,
};
use super::pdf_renderer::{render_url_to_pdf, PdfPageOptions, PdfRenderResult};
use super::render_token::{create_render_token, CreateRenderTokenInput};
use super::schemas::validate_custom_paper_dimensions;

pub type BoxFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<PdfRenderResult, String>> + Send>>;

pub struct GeneratePdfInput {
    pub delivery_note_id: String,
    pub paper: PaperSizeId,
    pub orientation: PaperOrientation,
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    pub margin_mm: Option<f64>,
    pub actor: AuditActor,
}

pub struct GeneratePdfResult {
    pub buffer: Vec<u8>,
    pub filename: String,
    pub page_count: usize,
}

struct PreviewRow {
    purchase_order_id: String,
    unique_code: String,
    branch_name: String,
    po_number: String,
}

/// Loads active DN + active parent PO fresh server-side (TS:
/// getDeliveryNoteForPreview ACTIVE filter + parent PO deletedAt null).
/// DN missing/inactive -> `not_found`; PO missing/trashed -> `trashed`.
async fn load_preview(
    pool: &sqlx::PgPool,
    id: &str,
) -> Result<PreviewRow, &'static str> {
    let dn = sqlx::query(
        r#"SELECT "purchaseOrderId", "uniqueCode", "branchName"
           FROM "DeliveryNote" WHERE "id" = $1 AND "deletedAt" IS NULL"#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|_| "not_found")?;
    let Some(dn) = dn else {
        return Err("not_found");
    };
    let purchase_order_id: String = dn.try_get("purchaseOrderId").map_err(|_| "not_found")?;
    let po = sqlx::query(r#"SELECT "poNumber" FROM "PurchaseOrder" WHERE "id" = $1 AND "deletedAt" IS NULL"#)
        .bind(&purchase_order_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| "trashed")?;
    let Some(po) = po else {
        return Err("trashed");
    };
    Ok(PreviewRow {
        purchase_order_id,
        unique_code: dn.try_get("uniqueCode").unwrap_or_default(),
        branch_name: dn.try_get("branchName").unwrap_or_default(),
        po_number: po.try_get("poNumber").unwrap_or_default(),
    })
}

/// End-to-end individual PDF service with injectable renderer (TS `renderer` param).
pub async fn generate_delivery_note_pdf<F>(
    state: &AppState,
    input: GeneratePdfInput,
    render: F,
) -> Result<GeneratePdfResult, String>
where
    F: FnOnce(String, PdfPageOptions, Option<String>) -> BoxFuture,
{
    let started = Instant::now();
    let dn = load_preview(&state.pool, &input.delivery_note_id).await.map_err(|e| {
        if e == "trashed" {
            "Surat Jalan berada di Recycle Bin.".to_string()
        } else {
            "Surat Jalan tidak ditemukan atau tidak lagi aktif.".to_string()
        }
    })?;
    if input.paper == PaperSizeId::Custom {
        let errors = validate_custom_paper_dimensions(
            input.width_mm,
            input.height_mm,
            input.margin_mm,
        );
        if let Some(first) = errors.first() {
            return Err(first.clone());
        }
    }
    let resolution = resolve_paper_profile(
        input.paper,
        input.orientation,
        &CustomPaperInput {
            width_mm: input.width_mm.unwrap_or(250.0),
            height_mm: input.height_mm.unwrap_or(180.0),
            margin_mm: input.margin_mm.unwrap_or(7.0),
            orientation: input.orientation,
        },
    );
    if !resolution.errors.is_empty() {
        return Err("Ukuran kertas tidak valid.".into());
    }
    let profile = &resolution.profile;
    let filename = build_pdf_filename(&dn.po_number, &dn.branch_name);
    let token = create_render_token(&CreateRenderTokenInput {
        delivery_note_id: input.delivery_note_id.clone(),
        paper: input.paper.as_str().to_string(),
        orientation: input.orientation.as_str().to_string(),
        width: input.width_mm,
        height: input.height_mm,
        margin: input.margin_mm,
    })?;
    // TS getAppOrigin(): APP_ORIGIN || http://localhost:3000; Config requires
    // APP_ORIGIN so trimmed origin is used directly, trailing slash stripped.
    let origin = state.config.app_origin.trim_end_matches('/');
    let url = format!("{origin}/render/surat-jalan/{token}");
    let rendered = render(
        url,
        PdfPageOptions {
            width_mm: profile.width_mm,
            height_mm: profile.height_mm,
        },
        state.config.chrome_path.clone(),
    )
    .await?;
    let duration_ms = started.elapsed().as_millis() as i64;
    let label = if dn.branch_name.is_empty() {
        dn.unique_code.clone()
    } else {
        dn.branch_name.clone()
    };
    record_pdf_export_audit(
        &state.pool,
        &input.actor,
        &input.delivery_note_id,
        &label,
        &dn.purchase_order_id,
        &dn.po_number,
        &dn.branch_name,
        profile.id,
        profile.width_mm,
        profile.height_mm,
        input.orientation.as_str(),
        rendered.page_count,
        &filename,
        rendered.buffer.len(),
        duration_ms,
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(GeneratePdfResult {
        buffer: rendered.buffer,
        filename,
        page_count: rendered.page_count,
    })
}

pub fn router() -> axum::Router<AppState> {
    axum::Router::new().route(
        "/api/delivery-notes/{id}/pdf",
        get(download_pdf),
    )
}

async fn download_pdf(
    State(state): State<AppState>,
    jar: axum_extra::extract::CookieJar,
    Path(id): Path<String>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, AppError> {
    // TS route: requireAdmin failure -> 401 "Anda tidak memiliki izin."
    let (_session, user) = match require_admin(&state.pool, &jar).await {
        Ok(v) => v,
        Err(_) => {
            return Ok((
                axum::http::StatusCode::UNAUTHORIZED,
                Json(json!({ "error": { "message": "Anda tidak memiliki izin." } })),
            )
                .into_response());
        }
    };
    let parsed = super::schemas::parse_pdf_download_query(
        &id,
        query.get("paper").map(|s| s.as_str()),
        query.get("orientation").map(|s| s.as_str()),
        query.get("width").map(|s| s.as_str()),
        query.get("height").map(|s| s.as_str()),
        query.get("margin").map(|s| s.as_str()),
    );
    let Some(q) = parsed else {
        return Ok((
            axum::http::StatusCode::BAD_REQUEST,
            Json(json!({ "error": { "message": "Parameter download PDF tidak valid." } })),
        )
            .into_response());
    };
    let actor = actor_from_session(&user.id, &user.username, &user.role);
    let result = generate_delivery_note_pdf(
        &state,
        GeneratePdfInput {
            delivery_note_id: q.id,
            paper: q.paper,
            orientation: q.orientation,
            width_mm: q.width,
            height_mm: q.height,
            margin_mm: q.margin,
            actor,
        },
        |url, opts, chrome| {
            Box::pin(async move { render_url_to_pdf(&url, &opts, chrome.as_deref()).await })
        },
    )
    .await
    .map_err(|message| {
        // TS route catches service errors as 500 with the service message.
        AppError::Json {
            status: axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            message,
        }
    })?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, "application/pdf".parse().unwrap());
    headers.insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{}\"", result.filename)
            .parse()
            .unwrap_or_else(|_| "attachment".parse().unwrap()),
    );
    headers.insert(header::HeaderName::from_static("x-content-type-options"), "nosniff".parse().unwrap());
    headers.insert(header::CONTENT_LENGTH, result.buffer.len().to_string().parse().unwrap());
    Ok((headers, result.buffer).into_response())
}
