//! Router fallback: unknown paths render the modern error page instead of
//! axum's bare empty 404. API/asset paths keep machine-readable responses.

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::Response;
use leptos::prelude::*;

use crate::features::layout::layout_view::IconHome;
use crate::features::offline::{PWA_HEAD, PWA_SCRIPT};
use crate::state::AppState;

const CSS: &str = r#"
:root { color-scheme: light; }
body { margin: 0; font-family: Inter, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; background: #f4f5f6; color: #18181b; }
.error-wrap { min-height: 100vh; display: grid; place-items: center; padding: 24px; box-sizing: border-box; background: var(--surface-muted); }
.workspace-error { width: min(100%, 640px); text-align: center; }
.workspace-error .empty-icon-tile { margin: 0 auto 4px; }
.workspace-error h1 { margin: 8px 0 0; font-family: Inter, ui-sans-serif, system-ui, sans-serif; font-size: 1.7rem; letter-spacing: -0.02em; }
.workspace-error p { color: #767a82; line-height: 1.6; }
.workspace-error .row { display: flex; flex-wrap: wrap; gap: 10px; justify-content: center; margin-top: 22px; }
button { cursor: pointer; }
"#;

pub(crate) fn error_page(title: &str, heading: &str, message: &str, status: StatusCode) -> Response {
    let html = view! {
        <div class="error-wrap">
            <div class="brand-card workspace-error" role="alert">
                <span class="empty-icon-tile" aria-hidden="true">
                    <svg aria-hidden="true" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"/>
                        <path d="M12 9v4"/>
                        <path d="M12 17h.01"/>
                    </svg>
                </span>
                <p class="brand-eyebrow">"Terjadi kendala"</p>
                <h1>{heading.to_string()}</h1>
                <p>{message.to_string()}</p>
                <div class="row">
                    <a class="brand-secondary-button" href="/dashboard">
                        <IconHome/>
                        "Dashboard"
                    </a>
                    <button class="brand-primary-button" type="button" onclick="window.location.reload()">"Coba Lagi"</button>
                </div>
            </div>
        </div>
    }
    .to_html();
    let html = format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"/><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/><meta name=\"color-scheme\" content=\"light\"/><meta name=\"theme-color\" content=\"#b90f15\"/><title>{title}</title><meta name=\"description\" content=\"Aplikasi internal CV. Pramudya Putra untuk pengelolaan surat jalan berbasis data purchase order.\"/><link rel=\"stylesheet\" href=\"/static/globals.css\"/>{PWA_HEAD}<style>{CSS}</style></head><body class=\"antialiased bg-gray-50\">{html}{PWA_SCRIPT}</body></html>"
    );
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(Body::from(html))
        .expect("valid error page response")
}

/// Fallback for unknown routes. API/static paths keep plain machine responses;
/// everything else gets the shared error page with a real 404 status.
pub(crate) fn html_not_found_err() -> crate::error::AppError {
    crate::error::AppError::NotFoundPage
}

pub(crate) fn html_not_found() -> Response {
    error_page(
        "Sistem Surat Jalan",
        "Halaman belum dapat ditampilkan",
        "Alamat halaman tidak ditemukan. Data Anda tidak diubah. Coba muat kembali halaman atau kembali ke Dashboard.",
        StatusCode::NOT_FOUND,
    )
}

pub async fn not_found(State(_state): State<AppState>, req: axum::http::Request<Body>) -> Response {
    let path = req.uri().path();
    if path.starts_with("/api/") || path.starts_with("/static/") {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Body::from("Tidak ditemukan"))
            .expect("valid 404 response");
    }
    html_not_found()
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn unknown_route_renders_error_page_with_404() {
        let pool = sqlx::PgPool::connect_lazy("postgres://unused:unused@127.0.0.1:1/unused")
            .expect("lazy pool");
        let mut templates = minijinja::Environment::new();
        templates.set_loader(minijinja::path_loader("templates"));
        let state = AppState {
            pool,
            config: crate::config::Config {
                database_url: "postgres://unused".into(),
                app_origin: "http://localhost".into(),
                chrome_path: None,
                bind_addr: "127.0.0.1:0".into(),
                secure_cookies: false,
            },
            templates: std::sync::Arc::new(templates),
        };
        let app = crate::features::router().with_state(state);
        let response = tower::ServiceExt::oneshot(
            app,
            axum::http::Request::builder()
                .uri("/halaman-tidak-ada-xyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let html = String::from_utf8_lossy(&bytes);
        assert!(html.contains("Halaman belum dapat ditampilkan"), "missing heading: {html}");
        assert!(html.contains("/static/globals.css"), "missing stylesheet: {html}");
        assert!(html.contains("/manifest.webmanifest"), "missing PWA head: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(html.contains("<svg aria-hidden=\"true\""), "icon must be a real SVG node: {html}");
        assert!(!html.contains("&lt;svg"), "raw SVG markup leaked as text: {html}");
    }
}
