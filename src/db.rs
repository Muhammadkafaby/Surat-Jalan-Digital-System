use sqlx::postgres::{PgPool, PgPoolOptions};

/// Opens the shared connection pool. Migrations mirror prisma/migrations.
pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
}

/// Applies the ported Prisma migrations once (same SQL, same table layout).
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
