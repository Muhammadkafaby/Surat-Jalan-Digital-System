// Feature modules are registered here. Each owns its routes and services.
pub mod delivery_notes;
pub mod fallback;
pub mod pdf;
pub mod po;
// Each feature exposes `router() -> axum::Router<AppState>`; merged below.

pub mod admin_provision;
pub mod audit;
pub mod auth;
pub mod dashboard;
pub mod health;
pub mod imports;
pub mod layout;
pub mod offline;
pub mod recycle_bin;
pub mod settings;

pub fn router() -> axum::Router<crate::state::AppState> {
    axum::Router::new()
        .route("/api/health", axum::routing::get(health::health))
        .merge(auth::router())
        .merge(dashboard::router())
        .merge(settings::router())
        .merge(imports::router())
        .merge(pdf::router())
        .merge(po::router())
        .merge(delivery_notes::router())
        .merge(audit::router())
        .merge(recycle_bin::router())
        .merge(offline::router())
        .fallback(fallback::not_found)
}

#[cfg(test)]
mod tests {
    /// Merging all feature routers must not panic (axum 0.8 panics on
    /// overlapping method+path). Lazy pool: no DB connection is made.
    /// `#[tokio::test]`: sqlx lazy pool spawns maintenance tasks on creation.
    #[tokio::test]
    async fn router_builds_without_duplicate_panic() {
        let pool = sqlx::PgPool::connect_lazy("postgres://unused:unused@127.0.0.1:1/unused")
            .expect("lazy pool");
        let mut templates = minijinja::Environment::new();
        templates.set_loader(minijinja::path_loader("templates"));
        let state = crate::state::AppState {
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
        let _router: axum::Router = super::router().with_state(state);
    }
}
