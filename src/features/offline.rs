//! Offline/PWA support: service worker at `/sw.js`, web app manifest, and
//! shared HTML tags injected into every full-page render.
//!
//! The service worker itself lives in `static/sw.js` and is served from the
//! site root so its scope covers all routes. Pages are cached network-first
//! (fallback: cached page, then embedded offline page); static assets are
//! cached network-first with cache fallback; workspace routes are warmed
//! after login so every main route is reachable offline.

use axum::body::Body;
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;

use crate::state::AppState;

/// Injected before `</head>` in every full HTML document.
pub const PWA_HEAD: &str = r#"<link rel="manifest" href="/manifest.webmanifest"/><link rel="icon" type="image/png" href="/static/brand/app-icon-192.png"/><meta name="apple-mobile-web-app-capable" content="yes"/><meta name="mobile-web-app-capable" content="yes"/><meta name="apple-mobile-web-app-title" content="Surat Jalan"/>"#;

/// Injected before `</body>`: registers `/sw.js`, warms main workspace routes
/// once per session (after login), and clears cached pages on logout.
pub const PWA_SCRIPT: &str = r#"<script>
(function () {
  if (!('serviceWorker' in navigator)) return;
  var WARM_KEY = 'sjl-offline-warm-v1';
  function readyWorker() {
    return navigator.serviceWorker.ready.then(function (reg) {
      return navigator.serviceWorker.controller || reg.active;
    });
  }
  window.addEventListener('load', function () {
    navigator.serviceWorker.register('/sw.js').then(function (reg) {
      if (!navigator.onLine || location.pathname === '/login') return;
      try {
        if (sessionStorage.getItem(WARM_KEY)) return;
        sessionStorage.setItem(WARM_KEY, '1');
      } catch (e) {}
      var routes = ['/dashboard', '/po', '/surat-jalan', '/history', '/recycle-bin', '/upload', '/settings'];
      var worker = navigator.serviceWorker.controller || reg.active;
      if (worker) {
        worker.postMessage({ type: 'WARM_ROUTES', routes: routes });
      } else {
        readyWorker().then(function (active) {
          if (active) active.postMessage({ type: 'WARM_ROUTES', routes: routes });
        });
      }
    }).catch(function () {});
  });
  document.querySelectorAll('form[action="/logout"]').forEach(function (form) {
    form.addEventListener('submit', function () {
      try { sessionStorage.removeItem(WARM_KEY); } catch (e) {}
      if (navigator.serviceWorker && navigator.serviceWorker.controller) {
        navigator.serviceWorker.controller.postMessage({ type: 'CLEAR_PAGES' });
      }
    });
  });
})();
</script>"#;

const SW_JS: &str = include_str!("../../static/sw.js");
const MANIFEST: &str = include_str!("../../static/manifest.webmanifest");

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/sw.js", get(service_worker))
        .route("/manifest.webmanifest", get(manifest))
}

async fn service_worker() -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/javascript; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .header("service-worker-allowed", "/")
        .body(Body::from(SW_JS))
        .expect("valid service worker response")
}

async fn manifest() -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/manifest+json; charset=utf-8")
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .body(Body::from(MANIFEST))
        .expect("valid manifest response")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pwa_tags_and_assets_are_complete() {
        assert!(PWA_HEAD.contains("/manifest.webmanifest"), "manifest link missing");
        assert!(PWA_SCRIPT.contains("/sw.js"), "sw registration missing");
        assert!(PWA_SCRIPT.contains("WARM_ROUTES"), "route warming missing");
        assert!(SW_JS.contains("OFFLINE_HTML"), "offline fallback missing");
        assert!(SW_JS.contains("WARM_ROUTES"), "sw route warming missing");
        assert!(SW_JS.contains("CLEAR_PAGES"), "logout cache clearing missing");
        assert!(MANIFEST.contains("\"display\": \"standalone\""), "standalone display missing");
        assert!(MANIFEST.contains("app-icon-192.png"), "192 icon missing");
        assert!(MANIFEST.contains("app-icon-512.png"), "512 icon missing");
    }

    #[tokio::test]
    async fn sw_and_manifest_are_served_from_root() {
        use axum::body::to_bytes;
        use http_body_util::BodyExt;
        use tower::ServiceExt;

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
        let app = router().with_state(state);

        let sw = app
            .clone()
            .oneshot(axum::http::Request::builder().uri("/sw.js").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(sw.status(), StatusCode::OK);
        assert_eq!(
            sw.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
            Some("application/javascript; charset=utf-8")
        );
        assert_eq!(
            sw.headers().get("service-worker-allowed").and_then(|v| v.to_str().ok()),
            Some("/")
        );
        let body = sw.into_body().collect().await.unwrap().to_bytes();
        assert!(String::from_utf8_lossy(&body).contains("WARM_ROUTES"));

        let manifest = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/manifest.webmanifest")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(manifest.status(), StatusCode::OK);
        assert_eq!(
            manifest.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
            Some("application/manifest+json; charset=utf-8")
        );
        let manifest_body = to_bytes(manifest.into_body(), usize::MAX).await.unwrap();
        assert!(String::from_utf8_lossy(&manifest_body).contains("Surat Jalan"));
    }
}
