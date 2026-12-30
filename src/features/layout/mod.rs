//! Workspace layout guard + sidebar/header context.
//!
//! Port of TS `(workspace)/layout.tsx` (`requireAdmin` → redirect `/login`),
//! `components/layout/{AppLayout,Sidebar,Header}.tsx` data needs.
//! Other workspace workers call [`require_workspace`] then
//! [`workspace_context`] to render `partials/sidebar.html` /
//! `partials/header.html` inside their pages (extend `base.html`, include
//! partials in `{% block content %}`), or copy dashboard's shell markup.

use axum::extract::State;
use axum_extra::extract::cookie::CookieJar;
use axum::response::{IntoResponse, Redirect, Response};
use serde::{Deserialize, Serialize};

use crate::auth;
use crate::error::AppError;
use crate::models::{Session, User};
use crate::state::AppState;

/// Nav entries exactly as TS Sidebar `navigation` (order + labels + hrefs).
pub const NAV_ITEMS: &[(&str, &str)] = &[
    ("Dashboard", "/dashboard"),
    ("Data PO", "/po"),
    ("History", "/history"),
    ("Recycle Bin", "/recycle-bin"),
];

/// Header breadcrumb labels mirroring Header.tsx `pathLabels`.
/// Unknown segments fall back to the raw segment (TS: `?? path`).
pub fn path_label(segment: &str) -> &str {
    match segment {
        "dashboard" => "Dashboard",
        "po" => "Data PO",
        "surat-jalan" => "Surat Jalan",
        "edit" => "Edit",
        "preview" => "Preview",
        "settings" => "Pengaturan",
        other => other,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavItemView {
    pub name: String,
    pub href: String,
    pub active: bool,
    pub icon_svg: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrumbView {
    pub title: String,
    pub href: String,
    pub is_last: bool,
}

/// Guard helper: returns `(Session, User)` for admin workspace pages —
/// the Rust port of TS `requireAdmin()` + `(workspace)/layout.tsx`
/// redirect. On missing/expired/non-admin session returns a redirect
/// response to `/login` (as `Err` carrying ready `Response` via `AppError`
/// Unauthorized semantics handled by caller: use [`require_workspace_or_redirect`]
/// in handlers that want auto-redirect).
pub async fn require_workspace(
    state: &AppState,
    jar: &CookieJar,
) -> Result<(Session, User), AppError> {
    let (session, user) = auth::require_admin(&state.pool, jar).await?;
    Ok((session, user))
}

/// Handler-friendly guard: `Ok((session, user))` or a redirect to `/login`
/// response (use `?` cannot be used; match in handler).
pub async fn require_workspace_or_redirect(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(Session, User), Response> {
    match auth::require_admin(&state.pool, &jar).await {
        Ok(pair) => Ok(pair),
        Err(_) => Err(Redirect::to("/login").into_response()),
    }
}

/// Build minijinja context values for sidebar/header partials.
/// `active_path` = request path (e.g. `"/dashboard"`); active rule mirrors
/// Sidebar.tsx: `pathname.startsWith(href) || (href === "/po" && pathname.startsWith("/surat-jalan"))`.
/// Breadcrumb href/title logic mirrors Header.tsx.
pub fn workspace_context(user: &User, active_path: &str) -> (Vec<NavItemView>, Vec<CrumbView>) {
    let _ = user;
    let nav_items = NAV_ITEMS
        .iter()
        .map(|(name, href)| {
            let active = active_path.starts_with(href)
                || (*href == "/po" && active_path.starts_with("/surat-jalan"));
            NavItemView {
                name: (*name).to_string(),
                href: (*href).to_string(),
                active,
                icon_svg: nav_icon(href),
            }
        })
        .collect();

    let segments: Vec<&str> = active_path.split('/').filter(|s| !s.is_empty()).collect();
    let last = segments.len().saturating_sub(1);
    let breadcrumbs = segments
        .iter()
        .enumerate()
        .map(|(i, seg)| CrumbView {
            title: path_label(seg).to_string(),
            href: format!("/{}", segments[..=i].join("/")),
            is_last: i == last,
        })
        .collect();

    (nav_items, breadcrumbs)
}

fn nav_icon(href: &str) -> &'static str {
    // Lucide icons from Sidebar.tsx, inline SVG (stroke=currentColor aria-hidden size 19).
    match href {
        "/dashboard" => r#"<svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect width="7" height="9" x="3" y="3" rx="1"/><rect width="7" height="5" x="14" y="3" rx="1"/><rect width="7" height="9" x="14" y="12" rx="1"/><rect width="7" height="5" x="3" y="16" rx="1"/></svg>"#,
        "/po" => r#"<svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="M3.3 7 12 12l8.7-5"/><path d="M12 22V12"/></svg>"#,
        "/history" => r#"<svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/></svg>"#,
        "/recycle-bin" => r#"<svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>"#,
        _ => "",
    }
}

pub fn router() -> axum::Router<AppState> {
    axum::Router::new()
}

pub mod layout_view;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_matches_ts_sidebar() {
        assert_eq!(NAV_ITEMS.len(), 4);
        assert_eq!(NAV_ITEMS[0], ("Dashboard", "/dashboard"));
        assert_eq!(NAV_ITEMS[1], ("Data PO", "/po"));
        assert_eq!(NAV_ITEMS[2], ("History", "/history"));
        assert_eq!(NAV_ITEMS[3], ("Recycle Bin", "/recycle-bin"));
    }

    #[test]
    fn path_labels_match_header() {
        assert_eq!(path_label("dashboard"), "Dashboard");
        assert_eq!(path_label("po"), "Data PO");
        assert_eq!(path_label("surat-jalan"), "Surat Jalan");
        assert_eq!(path_label("edit"), "Edit");
        assert_eq!(path_label("preview"), "Preview");
        assert_eq!(path_label("settings"), "Pengaturan");
        assert_eq!(path_label("unknown-seg"), "unknown-seg");
    }
}
