//! Auth feature: login/logout routes + schemas.
//!
//! Port of TS `src/features/auth/{actions,components/LoginForm,schemas}`,
//! `src/app/login/page.tsx`, `src/lib/session.ts` (via `crate::auth`),
//! and root redirect logic from `src/middleware.ts`.
//!
//! Routes:
//! - `GET /` → redirect `/dashboard` if valid session else `/login`
//!   (TS middleware checks cookie presence only; here full DB-verified
//!   `get_session` — strictly safer, same destinations).
//! - `GET /login` → redirect `/dashboard` if valid session, else form.
//! - `POST /login` (form fields `username`, `password`) → bcrypt verify;
//!   on success `crate::auth::create_session` + redirect `/dashboard`;
//!   on failure re-render login template with exact TS error string.
//! - `POST /logout` → `crate::auth::destroy_session`, redirect `/login`.
pub mod schemas;

use axum::extract::State;
use axum_extra::extract::cookie::CookieJar;
// (CookieJar lives in axum-extra, matching crate::auth)
#[allow(unused_imports)]
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Form,
};
use minijinja::context;
use serde::Deserialize;

use crate::auth;
use crate::error::AppError;
use crate::state::AppState;

use schemas::LoginInput;

/// Form body for POST /login (field names identical to TS FormData).
#[derive(Debug, Deserialize)]
pub struct LoginFormBody {
    pub username: String,
    pub password: String,
}

pub fn router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/", get(root_redirect))
        .route("/login", get(login_page).post(login_submit))
        .route("/logout", post(logout_submit))
}

/// `GET /` — middleware.ts root branch.
pub async fn root_redirect(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Redirect, AppError> {
    match auth::get_session(&state.pool, &jar).await? {
        Some(_) => Ok(Redirect::to("/dashboard")),
        None => Ok(Redirect::to("/login")),
    }
}

/// `GET /login` — login/page.tsx: valid session → `/dashboard`.
pub async fn login_page(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    if auth::get_session(&state.pool, &jar).await?.is_some() {
        return Ok(Redirect::to("/dashboard").into_response());
    }
    render_login(&state, None, "").map(|html| Html(html).into_response())
}

fn render_login(state: &AppState, error: Option<&str>, username: &str) -> Result<String, AppError> {
    let tmpl = state
        .templates
        .get_template("auth/login.html")
        .map_err(|e| AppError::Internal(e.to_string()))?;
    tmpl.render(context! {
        error => error,
        username => username,
    })
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// `POST /login` — loginAction in TS actions/index.ts.
pub async fn login_submit(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<LoginFormBody>,
) -> Result<Response, AppError> {
    let input = LoginInput {
        username: form.username.clone(),
        password: form.password.clone(),
    };
    if let Err(message) = input.validate() {
        // TS: { error: "Email atau username dan password wajib diisi." }
        let html = render_login(&state, Some(message), &form.username)?;
        return Ok((StatusCode::OK, Html(html)).into_response());
    }

    let user = sqlx::query_as::<_, crate::models::User>(
        r#"SELECT id, username, "passwordHash" AS password_hash, role, "isActive" AS is_active, "createdAt" AS created_at, "updatedAt" AS updated_at FROM "User" WHERE username = $1"#,
    )
    .bind(&input.username)
    .fetch_optional(&state.pool)
    .await?;

    let invalid = || -> Response {
        let html = match render_login(&state, Some("Username atau password salah."), &input.username) {
            Ok(html) => html,
            Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Kesalahan server.").into_response(),
        };
        (StatusCode::OK, Html(html)).into_response()
    };

    let Some(user) = user else {
        return Ok(invalid());
    };
    if !user.is_active {
        return Ok(invalid());
    }
    // bcrypt verify (bcryptjs `compare` in TS).
    let valid = bcrypt::verify(&input.password, &user.password_hash).unwrap_or(false);
    if !valid {
        return Ok(invalid());
    }

    let (jar, _session) =
        auth::create_session(&state.pool, &user.id, jar, state.config.secure_cookies).await?;
    Ok((jar, Redirect::to("/dashboard")).into_response())
}

/// `POST /logout` — logoutAction: destroy session, redirect `/login`.
/// (TS also wrote an audit event; audit writer is owned by audit worker —
/// skipped here, see report deviations.)
pub async fn logout_submit(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    let jar = auth::destroy_session(&state.pool, jar).await?;
    Ok((jar, Redirect::to("/login")).into_response())
}
