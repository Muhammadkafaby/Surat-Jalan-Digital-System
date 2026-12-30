use std::sync::Arc;

use minijinja::Environment;
use surat_jalan::{config::Config, db, state::AppState};
use tower_http::{services::ServeDir, trace::TraceLayer};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(message) => anyhow::bail!(message),
    };

    let pool = db::connect(&config.database_url).await?;

    // CLI subcommands mirror the npm scripts: migrate / admin:provision.
    match std::env::args().nth(1).as_deref() {
        Some("migrate") => {
            db::migrate(&pool).await?;
            println!("migrate selesai.");
            return Ok(());
        }
        Some("provision-admin") => {
            let username = surat_jalan::features::admin_provision::provision_admin(&pool)
                .await
                .map_err(|e| anyhow::anyhow!(e))?;
            println!("Admin user created/updated with username: {username}");
            return Ok(());
        }
        _ => {}
    }

    let mut templates = Environment::new();
    templates.set_loader(minijinja::path_loader("templates"));
    let templates = Arc::new(templates);

    let state = AppState {
        pool,
        config: config.clone(),
        templates,
    };

    let app = axum::Router::new()
        .merge(surat_jalan::features::router())
        .nest_service("/static", ServeDir::new("static"))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&config.bind_addr).await?;
    tracing::info!("listening on {}", config.bind_addr);
    axum::serve(listener, app).await?;
    Ok(())
}
