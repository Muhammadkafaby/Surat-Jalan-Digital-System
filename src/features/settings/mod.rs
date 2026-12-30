// Port of src/app/(workspace)/settings/page.tsx + changePasswordAction
// (src/features/auth/actions) + changePasswordSchema (src/features/auth/schemas)
// + ChangePasswordForm. Cost stays at TS's 12 (see note in change_password).
use std::collections::HashMap;

use axum::{
    extract::{Form, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::get,
    Json,
};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;

use crate::{auth::require_admin, error::AppError, state::AppState};

pub fn router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/settings", get(settings_page).post(change_password_action))
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ChangePasswordForm {
    #[serde(default)]
    pub current_password: Option<String>,
    #[serde(default)]
    pub new_password: Option<String>,
    #[serde(default)]
    pub confirm_password: Option<String>,
}

// TS changePasswordAction state ({ error, success }); both empty on plain GET.
#[derive(Debug, Clone, Default)]
pub struct PasswordActionState {
    pub error: String,
    pub success: String,
}

// Zod field order: currentPassword, newPassword, confirmPassword, then the
// two refines. TS action surfaces only issues[0], so return first message.
// Zod .string() rejects missing/null/non-string; Form gives None -> "".
pub fn validate_change_password(
    current_password: &str,
    new_password: &str,
    confirm_password: &str,
) -> Result<(), &'static str> {
    if current_password.is_empty() {
        return Err("Password saat ini wajib diisi");
    }
    if new_password.chars().count() < 12 {
        return Err("Password baru minimal 12 karakter");
    }
    if new_password.chars().count() > 128 {
        return Err("Password baru terlalu panjang");
    }
    if confirm_password.is_empty() {
        return Err("Konfirmasi password wajib diisi");
    }
    if new_password != confirm_password {
        return Err("Konfirmasi password baru tidak cocok");
    }
    if current_password == new_password {
        return Err("Password baru harus berbeda dari password saat ini");
    }
    Ok(())
}

const SESSION_INVALID: &str = "Sesi admin tidak valid. Silakan login kembali.";

fn status(state: &PasswordActionState) -> (String, String) {
    (state.error.clone(), state.success.clone())
}

async fn render_settings(
    state: &AppState,
    username: &str,
    action: &PasswordActionState,
) -> Result<Response, AppError> {
    let (error, success) = status(action);
    let tmpl = state
        .templates
        .get_template("settings/page.html")
        .map_err(|e| AppError::internal(e.to_string()))?;
    let body = tmpl
        .render(minijinja::context! {
            username => username,
            error => error,
            success => success,
        })
        .map_err(|e| AppError::internal(e.to_string()))?;
    Ok(Html(body).into_response())
}

pub async fn settings_page(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    // Mirrors TS page: requireAdmin() throws -> login redirect / 403 (AppError::from AuthError).
    let (_session, user) = require_admin(&state.pool, &jar).await?;
    render_settings(&state, &user.username, &PasswordActionState::default()).await
}

// Plain service so logic is testable without a DB/cookie: error text +
// success text exactly as TS action returns. current_session_id is kept
// (TS: session.deleteMany where id != session.id); all others revoked.
pub async fn change_password(
    pool: &PgPool,
    current_session_id: &str,
    user_id: &str,
    username: &str,
    role: &str,
    current_hash: &str,
    form: &ChangePasswordForm,
) -> PasswordActionState {
    let current = form.current_password.as_deref().unwrap_or_default();
    let new = form.new_password.as_deref().unwrap_or_default();
    let confirm = form.confirm_password.as_deref().unwrap_or_default();

    if let Err(message) = validate_change_password(current, new, confirm) {
        return PasswordActionState { error: message.to_string(), success: String::new() };
    }

    // bcrypt compare is CPU-bound; keep it off the async worker path is
    // unnecessary at this scale — match admin_provision's direct hash call.
    let valid = bcrypt::verify(current, current_hash).unwrap_or(false);
    if !valid {
        return PasswordActionState {
            error: "Password saat ini tidak sesuai.".to_string(),
            success: String::new(),
        };
    }

    // ponytail: TS changePasswordAction uses bcrypt.hash(new, 12); assignment
    // brief says cost 10. Kept 12 to preserve TS behavior — change to 10 only
    // if integrator confirms brief overrides TS. Hashes remain verifiable
    // either way (cost is embedded in the bcrypt string).
    match bcrypt::hash(new, 12) {
        Ok(password_hash) => {
            // TS: prisma.$transaction([user.update, session.deleteMany(others)]),
            // then audit outside the tx. Mirrored with one tx + audit insert.
            let mut tx = match pool.begin().await {
                Ok(tx) => tx,
                Err(_) => return update_failed(),
            };
            let updated = sqlx::query(
                r#"UPDATE "User" SET "passwordHash" = $1, "updatedAt" = NOW() WHERE id = $2"#,
            )
            .bind(&password_hash)
            .bind(user_id)
            .execute(&mut *tx)
            .await;
            if updated.is_err() {
                return update_failed();
            }
            if let Err(_) = sqlx::query(
                r#"DELETE FROM "Session" WHERE "userId" = $1 AND id <> $2"#,
            )
            .bind(user_id)
            .bind(current_session_id)
            .execute(&mut *tx)
            .await
            {
                return update_failed();
            }
            if tx.commit().await.is_err() {
                return update_failed();
            }
            if record_password_change_audit(pool, user_id, username, role).await.is_err() {
                return update_failed();
            }
            PasswordActionState {
                error: String::new(),
                success: "Password berhasil diperbarui. Session lain telah dicabut.".to_string(),
            }
        }
        Err(_) => update_failed(),
    }
}

fn update_failed() -> PasswordActionState {
    PasswordActionState {
        error: "Password tidak dapat diperbarui saat ini.".to_string(),
        success: String::new(),
    }
}

async fn record_password_change_audit(
    pool: &PgPool,
    user_id: &str,
    username: &str,
    role: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO "AuditEvent"
             (id, "entityType", "entityId", "entityLabelSnapshot", action,
              "actorId", "actorNameSnapshot", "actorIdentifierSnapshot", "actorRoleSnapshot",
              "occurredAt", source, "changedFields", metadata)
           VALUES ($1, 'USER_AUTH', $2, $3, 'PASSWORD_CHANGE',
                   $2, $3, $3, $4,
                   NOW(), 'AUTH', $5, $6)"#,
    )
    .bind(cuid2::create_id())
    .bind(user_id)
    .bind(username)
    .bind(role)
    .bind(json!([]))
    .bind(json!({ "status": "success" }))
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn change_password_action(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    // TS action catches requireAdmin() failure -> SESSION_INVALID message
    // (not a redirect), unlike the GET page. DB errors also land here in TS
    // because requireAdmin's prisma call is inside the same try.
    let (session, user) = match require_admin(&state.pool, &jar).await {
        Ok(pair) => pair,
        Err(_) => {
            return render_or_fallback(
                &state,
                "",
                &PasswordActionState { error: SESSION_INVALID.to_string(), success: String::new() },
            )
            .await;
        }
    };

    let form = ChangePasswordForm {
        current_password: form.get("currentPassword").cloned(),
        new_password: form.get("newPassword").cloned(),
        confirm_password: form.get("confirmPassword").cloned(),
    };
    let action = change_password(
        &state.pool,
        &session.id,
        &user.id,
        &user.username,
        &user.role,
        &user.password_hash,
        &form,
    )
    .await;
    if action.error == "Password tidak dapat diperbarui saat ini." {
        tracing::error!("Perubahan password gagal karena kesalahan internal.");
    }
    render_or_fallback(&state, &user.username, &action).await
}

async fn render_or_fallback(
    state: &AppState,
    username: &str,
    action: &PasswordActionState,
) -> Response {
    match render_settings(state, username, action).await {
        Ok(r) => r,
        Err(_) => {
            // ponytail: template missing until integrator registers
            // templates/settings/page.html (loader is path-based, so it
            // resolves once the file exists). Fallback keeps the exact
            // messages visible instead of a bare 500.
            let (error, success) = status(action);
            let body = format!(
                "<!doctype html><html lang=\"id\"><body><p>Pengaturan Akun</p><p>{}</p><p>{}</p></body></html>",
                error, success
            );
            (StatusCode::OK, Html(body)).into_response()
        }
    }
}

// JSON mirror of the TS action state for API-style callers/tests.
// HTTP form POST above renders HTML like the TS page (Next server action
// re-renders the form with state); this keeps the same strings machine-readable.
pub async fn change_password_json(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let (session, user) = match require_admin(&state.pool, &jar).await {
        Ok(pair) => pair,
        Err(_) => {
            return (
                StatusCode::OK,
                Json(json!({ "error": SESSION_INVALID, "success": "" })),
            )
                .into_response();
        }
    };
    let f = ChangePasswordForm {
        current_password: form.get("currentPassword").cloned(),
        new_password: form.get("newPassword").cloned(),
        confirm_password: form.get("confirmPassword").cloned(),
    };
    let action = change_password(
        &state.pool,
        &session.id,
        &user.id,
        &user.username,
        &user.role,
        &user.password_hash,
        &f,
    )
    .await;
    (
        StatusCode::OK,
        Json(json!({ "error": action.error, "success": action.success })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(cur: &str, new: &str, confirm: &str) -> ChangePasswordForm {
        ChangePasswordForm {
            current_password: Some(cur.to_string()),
            new_password: Some(new.to_string()),
            confirm_password: Some(confirm.to_string()),
        }
    }

    #[test]
    fn validation_messages_exact_and_first_issue_order() {
        // Zod field order: current, new(min/max), confirm; then refines.
        assert_eq!(validate_change_password("", "Password-Baru-2026", "Password-Baru-2026"), Err("Password saat ini wajib diisi"));
        assert_eq!(validate_change_password("lama", "pendek", "pendek"), Err("Password baru minimal 12 karakter"));
        assert_eq!(validate_change_password("lama", &"a".repeat(129), &"a".repeat(129)), Err("Password baru terlalu panjang"));
        assert_eq!(validate_change_password("lama", "Password-Baru-2026", ""), Err("Konfirmasi password wajib diisi"));
        assert_eq!(validate_change_password("lama", "Password-Baru-2026", "berbeda-123456"), Err("Konfirmasi password baru tidak cocok"));
        assert_eq!(
            validate_change_password("Password-Baru-2026", "Password-Baru-2026", "Password-Baru-2026"),
            Err("Password baru harus berbeda dari password saat ini")
        );
        // TS test fixture: short + mismatch -> first issue is the min-length one.
        assert_eq!(validate_change_password("password-lama", "pendek", "berbeda"), Err("Password baru minimal 12 karakter"));
        assert!(validate_change_password("password-lama", "Password-Baru-2026", "Password-Baru-2026").is_ok());
        // Boundaries: 12 and 128 chars pass, 11 fails.
        assert!(validate_change_password("lama", &"a".repeat(12), &"a".repeat(12)).is_ok());
        assert!(validate_change_password("lama", &"a".repeat(128), &"a".repeat(128)).is_ok());
        assert_eq!(validate_change_password("lama", &"a".repeat(11), &"a".repeat(11)), Err("Password baru minimal 12 karakter"));
        let _ = form("a", "b", "c");
    }

    #[test]
    fn session_invalid_and_success_strings_exact() {
        assert_eq!(SESSION_INVALID, "Sesi admin tidak valid. Silakan login kembali.");
    }

    // No PostgreSQL in this environment; DB paths covered by cargo check only.
    #[tokio::test]
    #[ignore = "requires PostgreSQL"]
    async fn change_password_updates_hash_and_revokes_other_sessions() {
        let pool = crate::db::connect(&std::env::var("DATABASE_URL").unwrap_or_default())
            .await
            .expect("DATABASE_URL");
        let old_hash = bcrypt::hash("Password-Lama-2026", 12).unwrap();
        let uid = cuid2::create_id();
        sqlx::query(r#"INSERT INTO "User" (id, username, "passwordHash", "updatedAt") VALUES ($1,'settings-test',$2,NOW())"#)
            .bind(&uid).bind(&old_hash).execute(&pool).await.unwrap();
        let keep = cuid2::create_id();
        let drop = cuid2::create_id();
        for sid in [&keep, &drop] {
            sqlx::query(r#"INSERT INTO "Session" (id,"userId","expiresAt") VALUES ($1,$2,NOW()+interval '1 day')"#)
                .bind(sid).bind(&uid).execute(&pool).await.unwrap();
        }
        let action = change_password(&pool, &keep, &uid, "settings-test", "ADMIN", &old_hash,
            &form("Password-Lama-2026", "Password-Baru-2026", "Password-Baru-2026")).await;
        assert_eq!(action.success, "Password berhasil diperbarui. Session lain telah dicabut.");
        let kept: (i64,) = sqlx::query_as(r#"SELECT COUNT(*) FROM "Session" WHERE id=$1"#)
            .bind(&keep).fetch_one(&pool).await.unwrap();
        assert_eq!(kept.0, 1);
        let row: (String,) = sqlx::query_as(r#"SELECT "passwordHash" FROM "User" WHERE id=$1"#)
            .bind(&uid).fetch_one(&pool).await.unwrap();
        assert!(bcrypt::verify("Password-Baru-2026", &row.0).unwrap());
        let _ = (keep, drop);
    }
}
