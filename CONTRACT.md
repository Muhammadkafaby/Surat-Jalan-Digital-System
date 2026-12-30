# Rust port contract (shared by all feature owners)

Project root: /tmp/sjl-rust. Original TS app: /tmp/sjl (read-only reference).
Stack: axum 0.8, sqlx 0.9 (Postgres), minijinja templates, tokio, tower-http.
Do NOT re-add dependencies; Cargo.toml already has: axum (with multipart),
axum-extra (cookie), sqlx (postgres/chrono/uuid/json/migrate/bigdecimal),
serde, serde_json, anyhow, thiserror, tracing, tracing-subscriber, tower-http,
minijinja (loader,json), calamine, bcrypt, chrono, dotenvy, sha2, hex, base64,
rand, rust_decimal, cuid2, hmac.

## Shared modules (owned by integrator; do not modify)

- `crate::state::AppState` { pool: PgPool, config: Config, templates: Arc<minijinja::Environment> }
- `crate::config::Config` { database_url, app_origin, chrome_path, bind_addr, secure_cookies }
  plus `config::pdf_render_secret() -> Result<String, String>` (exact error text kept).
- `crate::error::AppError` (implements IntoResponse):
  `Sqlx`, `Unauthorized` (redirect /login), `Forbidden` (403), `NotFound(String)`,
  `BadRequest(String)`, `Internal(String)`, `Json { status, message }`.
- `crate::auth`: `SESSION_COOKIE_NAME`, `create_session(pool, user_id, jar, secure)`,
  `get_session(pool, &jar)`, `require_admin(pool, &jar)`, `destroy_session(pool, jar)`, `AuthError`.
- `crate::models`: `User`, `Session`, `PurchaseOrder`, `DeliveryNote`, `DeliveryNoteItem`,
  `Upload`, `AuditEvent` (sqlx::FromRow, field names = snake_case of the Prisma columns).
- `crate::db::connect(url)`.

## Schema

The database schema is the existing Prisma migrations (copied under `prisma-migrations/`;
also /tmp/sjl/prisma/schema.prisma). Table and column names are the Prisma names:
tables `"Upload"`, `"PurchaseOrder"`, `"DeliveryNote"`, `"DeliveryNoteItem"`,
`"Session"`, `"AuditEvent"`, `"User"`; camelCase columns quoted, e.g. `"fileHash"`,
`"createdAt"`. Enums are Postgres enums `"ImportStatus"`, `"PrintStatus"`.
Use sqlx runtime queries (no compile-time DATABASE_URL): `sqlx::query(...)`, `query_as`.

## Feature ownership

Each feature lives in `src/features/<area>/` as a module `mod.rs` (+ submodules),
exposing:
- `pub fn router() -> axum::Router<AppState>` (page + API routes for that feature)
- services/actions as plain async fns taking `&AppState` (+ session/user args).
Templates: `templates/<area>/<page>.html` (minijinja, autoescape). Reuse the ported
CSS in `static/globals.css` and keep markup close to the original TSX pages.

## Rules

- Full parity with the TS app: every route, form, validation message, and Indonesian
  UI string from the original. Keep strings byte-identical.
- Verify with `cargo check` (fast, `check` only your crate) before finishing.
- One owner per file. Never edit files outside your area.
- No stubs, TODO, or narrowed behavior.
