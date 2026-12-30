use bcrypt::{hash, DEFAULT_COST};
use sqlx::PgPool;

/// Mirrors prisma/seed.ts: upsert admin from ADMIN_USERNAME/ADMIN_PASSWORD (min 12 chars).
pub async fn provision_admin(pool: &PgPool) -> Result<String, String> {
    let username = std::env::var("ADMIN_USERNAME")
        .map(|v| v.trim().to_string())
        .unwrap_or_default();
    let password = std::env::var("ADMIN_PASSWORD").unwrap_or_default();
    if username.is_empty() || password.chars().count() < 12 {
        return Err("ADMIN_USERNAME dan ADMIN_PASSWORD (minimal 12 karakter) wajib diisi.".into());
    }
    let password_hash = hash(password, DEFAULT_COST).map_err(|e| e.to_string())?;
    let id = cuid2::create_id();
    sqlx::query(
        r#"INSERT INTO "User" (id, username, "passwordHash", role, "isActive", "createdAt", "updatedAt")
           VALUES ($1, $2, $3, 'ADMIN', true, now(), now())
           ON CONFLICT (username) DO UPDATE SET "passwordHash" = EXCLUDED."passwordHash", role = 'ADMIN', "updatedAt" = now()"#,
    )
    .bind(id)
    .bind(&username)
    .bind(&password_hash)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(username)
}
