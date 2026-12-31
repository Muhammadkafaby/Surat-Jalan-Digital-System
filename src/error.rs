use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Forbidden")]
    Forbidden,
    #[error("{0}")]
    NotFound(String),
    #[error("Not Found")]
    NotFoundPage,
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Internal(String),
    #[error("{message}")]
    Json { status: StatusCode, message: String },
}

impl AppError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        AppError::BadRequest(message.into())
    }
    pub fn internal(message: impl Into<String>) -> Self {
        AppError::Internal(message.into())
    }
}

impl From<crate::auth::AuthError> for AppError {
    fn from(value: crate::auth::AuthError) -> Self {
        match value {
            crate::auth::AuthError::Sqlx(e) => AppError::Sqlx(e),
            crate::auth::AuthError::Unauthorized => AppError::Unauthorized,
            crate::auth::AuthError::Forbidden => AppError::Forbidden,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Unauthorized => (
                StatusCode::FOUND,
                [(axum::http::header::LOCATION, "/login")],
            )
                .into_response(),
            AppError::Forbidden => StatusCode::FORBIDDEN.into_response(),
            AppError::NotFound(message) => (StatusCode::NOT_FOUND, message).into_response(),
            AppError::NotFoundPage => crate::features::fallback::html_not_found(),
            AppError::BadRequest(message) => (StatusCode::BAD_REQUEST, message).into_response(),
            AppError::Sqlx(err) => {
                tracing::error!(%err, "database error");
                (StatusCode::INTERNAL_SERVER_ERROR, "Kesalahan server.").into_response()
            }
            AppError::Internal(err) => {
                tracing::error!(%err, "internal error");
                (StatusCode::INTERNAL_SERVER_ERROR, "Kesalahan server.").into_response()
            }
            AppError::Json { status, message } => {
                (status, Json(json!({ "error": { "message": message } }))).into_response()
            }
        }
    }
}
