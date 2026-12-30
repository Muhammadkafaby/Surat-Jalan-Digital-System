use axum::http::header;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{Session, User};

pub const SESSION_COOKIE_NAME: &str = "surat_jalan_session";
const SESSION_LIFETIME_DAYS: i64 = 7;

/// Mirrors createSession(): DB row + httpOnly lax cookie, 7 days.
pub async fn create_session(
    pool: &PgPool,
    user_id: &str,
    jar: CookieJar,
    secure: bool,
) -> Result<(CookieJar, Session), sqlx::Error> {
    let session = Session {
        id: Uuid::new_v4().to_string(),
        user_id: user_id.to_string(),
        expires_at: Utc::now() + Duration::days(SESSION_LIFETIME_DAYS),
    };
    sqlx::query("INSERT INTO \"Session\" (id, \"userId\", \"expiresAt\") VALUES ($1, $2, $3)")
        .bind(&session.id)
        .bind(&session.user_id)
        .bind(session.expires_at)
        .execute(pool)
        .await?;

    let expires = time::OffsetDateTime::from_unix_timestamp(session.expires_at.timestamp())
        .map_err(|err| sqlx::Error::Protocol(err.to_string()))?;
    let cookie = Cookie::build((SESSION_COOKIE_NAME, session.id.clone()))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .expires(expires)
        .path("/")
        .build();
    Ok((jar.add(cookie), session))
}

/// Mirrors getSession(): cookie -> DB row joined with user; expired rows are deleted.
pub async fn get_session(
    pool: &PgPool,
    jar: &CookieJar,
) -> Result<Option<(Session, User)>, sqlx::Error> {
    let Some(session_id) = jar.get(SESSION_COOKIE_NAME).map(|c| c.value().to_owned()) else {
        return Ok(None);
    };
    let row: Option<(String, String, chrono::DateTime<Utc>, String, String, String, String, bool, chrono::DateTime<Utc>, chrono::DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT s.id, s."userId", s."expiresAt",
                      u.id, u.username, u."passwordHash", u.role, u."isActive", u."createdAt", u."updatedAt"
               FROM "Session" s JOIN "User" u ON u.id = s."userId"
               WHERE s.id = $1"#,
        )
        .bind(&session_id)
        .fetch_optional(pool)
        .await?;

    let Some((sid, uid, expires_at, u_id, username, password_hash, role, is_active, created_at, updated_at)) = row else {
        return Ok(None);
    };
    if expires_at < Utc::now() {
        sqlx::query(r#"DELETE FROM "Session" WHERE id = $1"#)
            .bind(&sid)
            .execute(pool)
            .await?;
        return Ok(None);
    }
    Ok(Some((
        Session { id: sid, user_id: uid, expires_at },
        User { id: u_id, username, password_hash, role, is_active, created_at, updated_at },
    )))
}

/// Mirrors verifySession()/requireAdmin(): Unauthorized when absent, Forbidden for non-admin.
pub async fn require_admin(pool: &PgPool, jar: &CookieJar) -> Result<(Session, User), AuthError> {
    let Some((session, user)) = get_session(pool, jar).await? else {
        return Err(AuthError::Unauthorized);
    };
    if user.role != "ADMIN" || !user.is_active {
        return Err(AuthError::Forbidden);
    }
    Ok((session, user))
}

/// Mirrors destroySession(): delete row(s) and cookie.
pub async fn destroy_session(
    pool: &PgPool,
    jar: CookieJar,
) -> Result<CookieJar, sqlx::Error> {
    if let Some(session_id) = jar.get(SESSION_COOKIE_NAME).map(|c| c.value().to_owned()) {
        sqlx::query(r#"DELETE FROM "Session" WHERE id = $1"#)
            .bind(session_id)
            .execute(pool)
            .await?;
    }
    Ok(jar.remove(Cookie::from(SESSION_COOKIE_NAME)))
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("{0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Forbidden")]
    Forbidden,
}

impl From<AuthError> for axum::response::Response {
    fn from(value: AuthError) -> Self {
        use axum::response::IntoResponse;
        match value {
            AuthError::Unauthorized => {
                (axum::http::StatusCode::FOUND, [(header::LOCATION, "/login")]).into_response()
            }
            AuthError::Forbidden => axum::http::StatusCode::FORBIDDEN.into_response(),
            AuthError::Sqlx(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    }
}
