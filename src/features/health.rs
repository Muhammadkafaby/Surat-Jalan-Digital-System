use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

use crate::state::AppState;

/// Mirrors GET /api/health: SELECT 1, 200 ok or 503 unavailable, no-store.
pub async fn health(State(state): State<AppState>) -> Response {
    let headers = [(header::CACHE_CONTROL, "no-store")];
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (
            StatusCode::OK,
            headers,
            Json(json!({ "status": "ok", "application": "ok", "database": "ok" })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            headers,
            Json(json!({ "status": "error", "application": "ok", "database": "unavailable" })),
        )
            .into_response(),
    }
}
