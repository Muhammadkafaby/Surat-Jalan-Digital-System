// Render + preview page handlers.
// TS: app/render/surat-jalan/[token]/page.tsx (token-gated, canonical doc only)
//     app/(workspace)/surat-jalan/[id]/preview/page.tsx (admin, preview shell)
use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    response::{Html, IntoResponse, Response},
};
use chrono::Utc;
use minijinja::context;

use crate::error::AppError;
use crate::state::AppState;

use super::document::{
    build_audit_view, build_document_view, css_vars_to_style,
    has_delivery_note_pdf_export, load_delivery_note_for_preview,
};
use super::paper_profiles::{
    default_paper_profile, resolve_paper_profile, CustomPaperInput, PaperOrientation,
    PaperSizeId, PAPER_SIZE_OPTIONS,
};
use super::render_token::verify_render_token;

/// GET /render/surat-jalan/:token — TS `notFound()` on bad token / missing DN.
/// Rust: AppError::NotFound (404). Custom-invalid falls back to safe profile
/// (TS render page uses resolution.profile unconditionally = fallback on error).
async fn render_page(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    let Some(payload) = verify_render_token(&token) else {
        return Err(AppError::NotFound("Tidak ditemukan.".into()));
    };
    let (Some(paper), Some(orientation)) = (
        PaperSizeId::parse(&payload.paper),
        PaperOrientation::parse(&payload.orientation),
    ) else {
        return Err(AppError::NotFound("Tidak ditemukan.".into()));
    };
    let Some(preview) =
        load_delivery_note_for_preview(&state.pool, &payload.delivery_note_id).await?
    else {
        return Err(AppError::NotFound("Tidak ditemukan.".into()));
    };
    let resolution = resolve_paper_profile(
        paper,
        orientation,
        &CustomPaperInput {
            width_mm: payload.width.unwrap_or(250.0),
            height_mm: payload.height.unwrap_or(180.0),
            margin_mm: payload.margin.unwrap_or(7.0),
            orientation,
        },
    );
    let (doc, vars) = build_document_view(
        &preview.document,
        &resolution.profile,
        Utc::now(),
    );
    let html = state
        .templates
        .get_template("pdf/render.html")
        .map_err(|e| AppError::Internal(e.to_string()))?
        .render(context! {
            doc => json_to_value(&serde_json::to_value(&doc).unwrap_or(serde_json::Value::Null)),
            css_style => css_vars_to_style(&vars),
        })
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(Html(html).into_response())
}

// Same serde_json -> minijinja conversion as dashboard::json_to_value
// (minijinja `json` feature does not provide From<Serialize> for Value here).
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
            map.iter()
                .map(|(k, val)| (k.clone(), json_to_value(val))),
        ),
    }
}

fn parse_num(query: &HashMap<String, String>, key: &str) -> Option<f64> {
    query.get(key).and_then(|s| {
        let t = s.trim();
        if t.is_empty() {
            None
        } else {
            t.parse::<f64>().ok().filter(|v| v.is_finite())
        }
    })
}

fn fmt_input(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// GET /surat-jalan/:id/preview?paper=&orientation=&width=&height=&margin=
/// Mirrors TS preview page + shell defaults (HALF_FOLIO/LANDSCAPE, custom
/// 250×180 margin 7). Invalid enum/missing DN -> 404; require_admin via
/// AppError (settings pattern: Unauthorized -> /login, Forbidden -> 403).
async fn preview_page(
    State(state): State<AppState>,
    jar: axum_extra::extract::CookieJar,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let (_session, user) = crate::auth::require_admin(&state.pool, &jar)
        .await
        .map_err(AppError::from)?;
    let (nav_items, breadcrumbs) =
        crate::features::layout::workspace_context(&user, &format!("/surat-jalan/{id}/preview"));
    let Some(preview) = load_delivery_note_for_preview(&state.pool, &id).await? else {
        return Err(AppError::NotFound("Tidak ditemukan.".into()));
    };
    let paper = match query.get("paper") {
        None => PaperSizeId::HalfFolio,
        Some(s) => PaperSizeId::parse(s)
            .ok_or_else(|| AppError::NotFound("Tidak ditemukan.".into()))?,
    };
    let orientation = match query.get("orientation") {
        None => PaperOrientation::Landscape,
        Some(s) => PaperOrientation::parse(s)
            .ok_or_else(|| AppError::NotFound("Tidak ditemukan.".into()))?,
    };
    let width = parse_num(&query, "width").unwrap_or(250.0);
    let height = parse_num(&query, "height").unwrap_or(180.0);
    let margin = parse_num(&query, "margin").unwrap_or(7.0);
    let resolution = resolve_paper_profile(
        paper,
        orientation,
        &CustomPaperInput {
            width_mm: width,
            height_mm: height,
            margin_mm: margin,
            orientation,
        },
    );
    let has_been_downloaded = has_delivery_note_pdf_export(&state.pool, &id).await?;
    let audit = build_audit_view(&preview);
    let (doc, vars) = build_document_view(
        &preview.document,
        &resolution.profile,
        Utc::now(),
    );
    // Printed document fragment stays minijinja (batch no.7); only the
    // preview shell around it is Leptos (`preview_view`).
    let document_html = state
        .templates
        .get_template("pdf/document.html")
        .map_err(|e| AppError::Internal(e.to_string()))?
        .render(context! {
            doc => json_to_value(&serde_json::to_value(&doc).unwrap_or(serde_json::Value::Null)),
            css_style => css_vars_to_style(&vars),
        })
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let html = super::preview_view::render_preview_page(
        user.username.clone(),
        nav_items,
        breadcrumbs,
        super::preview_view::PreviewPageData {
            branch_name: doc.branch_name.clone(),
            po_number: doc.po_number.clone(),
            paper_profile_id: doc.paper_profile_id.clone(),
            paper_label: doc.paper_label.clone(),
            paper_width_mm: doc.paper_width_mm,
            paper_height_mm: doc.paper_height_mm,
            page_count: doc.page_count,
            print_css: doc.print_css.clone(),
            audit,
            has_been_downloaded,
            delivery_note_id: id.clone(),
            purchase_order_id: preview.document.purchase_order_id.clone(),
            paper: paper.as_str().to_string(),
            orientation: orientation.as_str().to_string(),
            width: fmt_input(width),
            height: fmt_input(height),
            margin: fmt_input(margin),
            paper_options: PAPER_SIZE_OPTIONS
                .iter()
                .map(|(v, l)| super::preview_view::PaperOptionView {
                    value: (*v).to_string(),
                    label: (*l).to_string(),
                })
                .collect(),
            resolution_errors: resolution.errors.clone(),
            resolution_warnings: resolution.warnings.clone(),
            default_label: default_paper_profile().label.clone(),
            is_half_folio: paper == PaperSizeId::HalfFolio,
            is_custom: paper == PaperSizeId::Custom,
            // Confirm-printed (merged from DN preview; TS PrintDeliveryNoteButton
            // calls confirmDeliveryNotePrintedAction after window.print()).
            dn_updated_at_iso: preview.document.updated_at.to_rfc3339(),
            css_style: css_vars_to_style(&vars),
            document_html,
        },
    );
    Ok(Html(html).into_response())
}

#[cfg(test)]
mod tests {
    use super::super::document::build_document_view;
    use super::super::mapper::{map_delivery_note_to_document, SourceDeliveryNote, SourceItem};
    use super::super::paper_profiles::default_paper_profile;
    use chrono::TimeZone;

    // Templates exist + render end-to-end (loader path-based from crate root).
    #[test]
    fn render_template_renders_document() {
        let mut env = minijinja::Environment::new();
        env.set_loader(minijinja::path_loader("templates"));
        let src = SourceDeliveryNote {
            id: "dn1".into(),
            purchase_order_id: "po1".into(),
            unique_code: "U1".into(),
            document_number: Some("SJ-1".into()),
            document_date: Some(chrono::Utc.with_ymd_and_hms(2026, 8, 2, 0, 0, 0).unwrap()),
            recipient_company_name: "PT X".into(),
            branch_name: "Cianjur".into(),
            vehicle_name: None,
            vehicle_number: None,
            additional_po_number: None,
            recipient_name: None,
            updated_at: chrono::Utc.with_ymd_and_hms(2026, 8, 2, 1, 0, 0).unwrap(),
            company_code: "SOF".into(),
            po_number: "PO-1".into(),
            items: vec![SourceItem {
                id: "i1".into(),
                quantity: "5".into(),
                unit: Some("pcs".into()),
                display_product_name: "Barang A".into(),
                description: None,
                sort_order: 1,
            }],
        };
        let data = map_delivery_note_to_document(&src);
        let now = chrono::Utc.with_ymd_and_hms(2026, 8, 2, 17, 0, 0).unwrap();
        let (doc, vars) = build_document_view(&data, &default_paper_profile(), now);
        let css = super::super::document::css_vars_to_style(&vars);
        let html = env
            .get_template("pdf/render.html")
            .expect("render template")
            .render(minijinja::context! {
                doc => super::json_to_value(&serde_json::to_value(&doc).unwrap()),
                css_style => css,
            })
            .expect("render html");
        assert!(html.contains("data-delivery-note-document"), "{html}");
        assert!(html.contains("Barang A"), "{html}");
        assert!(html.contains("SJ-1"), "{html}");
        assert!(html.contains("Bandung, 2 Agustus 2026") || html.contains("2 Agustus"), "{html}");
        assert!(env.get_template("pdf/document.html").is_ok());
    }
}

pub fn page_router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/render/surat-jalan/{token}", axum::routing::get(render_page))
        .route(
            "/surat-jalan/{id}/preview",
            axum::routing::get(preview_page),
        )
}
