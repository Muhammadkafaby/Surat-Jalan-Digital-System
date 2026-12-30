//! Excel PO import pipeline (port of `src/features/imports/**` + `app/api/imports/route.ts`).
//! ponytail: compile errors from pdf E0583 (process restart) — resolve once pdf lands.
pub mod normalize;
pub mod parser;
pub mod service;
pub mod types;
pub mod validation;

use axum::{
    extract::State,
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use minijinja::context;
use axum_extra::extract::cookie::CookieJar;
use axum_extra::extract::Multipart;
use serde_json::json;

use crate::{auth::require_admin, state::AppState};

use self::service::{actor_from_user, process_import_file, ImportFilePayload};
use self::types::ImportFileResult;
use self::validation::{sanitize_file_name, MAX_IMPORT_FILES};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/imports", post(post_imports))
        .route("/upload", get(upload_page))
}

/// GET /upload — upload form page (template previously orphaned; TS
/// `/upload` page redirects to `/po?upload=true`, whose panel embeds the
/// same form). Renders `imports/upload.html` posting to `/api/imports`.
async fn upload_page(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, crate::error::AppError> {
    let (_session, user) = require_admin(&state.pool, &jar).await?;
    let (nav_items, breadcrumbs) =
        crate::features::layout::workspace_context(&user, "/upload");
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
    let nav_json = serde_json::to_value(&nav_items).unwrap_or(serde_json::Value::Null);
    let crumbs_json = serde_json::to_value(&breadcrumbs).unwrap_or(serde_json::Value::Null);
    let html = state
        .templates
        .get_template("imports/upload.html")
        .map_err(|e| crate::error::AppError::Internal(e.to_string()))?
        .render(context! {
            user_name => user.username.as_str(),
            nav_items => json_to_value(&nav_json),
            breadcrumbs => json_to_value(&crumbs_json),
            file_count_label => format!("0/{MAX_IMPORT_FILES} file"),
            error_message => minijinja::Value::UNDEFINED,
        })
        .map_err(|e| crate::error::AppError::Internal(e.to_string()))?;
    Ok(Html(html).into_response())
}

fn no_store_json(status: StatusCode, body: serde_json::Value) -> Response {
    let mut resp = Json(body).into_response();
    *resp.status_mut() = status;
    resp.headers_mut().insert(
        "Cache-Control",
        axum::http::HeaderValue::from_static("no-store"),
    );
    resp
}

fn invalid_request(message: &str) -> Response {
    no_store_json(
        StatusCode::BAD_REQUEST,
        json!({
            "error": { "code": "INVALID_UPLOAD_REQUEST", "message": message },
            "results": [],
        }),
    )
}

/// Port of `POST /api/imports` (route.ts). Order: requireAdmin -> formData ->
/// mode -> files count -> per-file (oversize short-circuit | processImportFile).
async fn post_imports(
    State(state): State<AppState>,
    jar: CookieJar,
    mut multipart: Multipart,
) -> Response {
    let user = match require_admin(&state.pool, &jar).await {
        Ok((_session, user)) => user,
        Err(_) => {
            return no_store_json(
                StatusCode::UNAUTHORIZED,
                json!({
                    "error": {
                        "code": "UNAUTHORIZED",
                        "message": "Sesi admin tidak valid. Silakan login kembali.",
                    },
                    "results": [],
                }),
            );
        }
    };
    let actor = actor_from_user(&user);

    let mut mode = "preview";
    let mut files: Vec<(String, String, Vec<u8>)> = Vec::new();
    loop {
        match multipart.next_field().await {
            Ok(Some(field)) => {
                let name = field.name().unwrap_or_default().to_owned();
                if name == "mode" {
                    if let Ok(text) = field.text().await {
                        if text == "commit" {
                            mode = "commit";
                        }
                    }
                } else if name == "files" {
                    let file_name = field
                        .file_name()
                        .map(|s| s.to_owned())
                        .unwrap_or_default();
                    let mime = field
                        .content_type()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    match field.bytes().await {
                        Ok(bytes) => files.push((file_name, mime, bytes.to_vec())),
                        Err(_) => return invalid_request("Request upload tidak dapat dibaca."),
                    }
                }
            }
            Ok(None) => break,
            Err(_) => return invalid_request("Request upload tidak dapat dibaca."),
        }
    }

    if files.is_empty() {
        return invalid_request("Pilih minimal satu file Excel.");
    }
    if files.len() > MAX_IMPORT_FILES {
        return invalid_request(&format!(
            "Maksimal {} file dalam satu proses import.",
            MAX_IMPORT_FILES
        ));
    }

    let mode_owned = mode.to_string();
    let mut results: Vec<ImportFileResult> = Vec::new();
    for (raw_name, mime, bytes) in files {
        let file_name = sanitize_file_name(&raw_name);
        if bytes.len() as u64 > crate::features::imports::validation::MAX_IMPORT_FILE_BYTES as u64 {
            let extension = match file_name.rfind('.') {
                Some(i) => file_name[i..].to_lowercase(),
                None => String::new(),
            };
            let mut r = ImportFileResult::failed(file_name.clone());
            r.errors = vec![crate::features::imports::types::ImportIssue::new(
                "FILE_TOO_LARGE",
                "Ukuran file melebihi batas 10 MB.",
            )];
            r.file_size = Some(bytes.len() as i64);
            r.extension = Some(extension);
            results.push(r);
            continue;
        }
        let payload = ImportFilePayload {
            buffer: bytes,
            name: file_name,
            mime_type: mime,
            mode: mode_owned.clone(),
            actor: Some(actor.clone()),
        };
        let payload_name = payload.name.clone();
        match process_import_file(&state, payload).await {
            Ok(r) => results.push(r),
            Err(_) => {
                let mut r = ImportFileResult::failed(sanitize_file_name(&payload_name));
                r.errors = vec![crate::features::imports::types::ImportIssue::new(
                    "IMPORT_FAILED",
                    "Import gagal dan tidak ada data dari file ini yang disimpan.",
                )];
                results.push(r);
            }
        }
    }

    let ok = results.iter().any(|r| r.status != "FAILED");
    let status = if ok {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    no_store_json(
        status,
        json!({ "results": serde_json::to_value(&results).unwrap_or(serde_json::Value::Null) }),
    )
}
