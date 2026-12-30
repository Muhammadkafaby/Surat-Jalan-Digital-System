//! Shared workspace shell: full HTML document + sidebar/header mirroring
//! `templates/base.html` + `partials/sidebar.html` + `partials/header.html`.
//! Extracted from `features/po/edit_view.rs` (batch 1); `workspace_context`
//! types (`super::NavItemView`/`CrumbView`) are used directly. Settings/login
//! stay standalone — do not route them through here.
//! Routes, fields, Indonesian copy, pagination hrefs unchanged from the
//! minijinja templates. Ponytail: batch-1 pages keep their own shell copy;
//! migrate them here only when touched.

use leptos::prelude::*;

use crate::features::offline::{PWA_HEAD, PWA_SCRIPT};

use super::{CrumbView, NavItemView};

#[component]
pub fn IconX() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M18 6 6 18"/>
            <path d="m6 6 12 12"/>
        </svg>
    }
}

#[component]
pub fn IconMenu() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <line x1="4" x2="20" y1="6" y2="6"/>
            <line x1="4" x2="20" y1="12" y2="12"/>
            <line x1="4" x2="20" y1="18" y2="18"/>
        </svg>
    }
}

#[component]
pub fn IconHome() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="m3 9 9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>
            <polyline points="9 22 9 12 15 12 15 22"/>
        </svg>
    }
}

#[component]
pub fn IconChevron() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="m9 18 6-6-6-6"/>
        </svg>
    }
}

#[component]
pub fn IconUser() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/>
            <circle cx="12" cy="7" r="4"/>
        </svg>
    }
}

#[component]
pub fn IconLogout() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/>
            <polyline points="16 17 10 11 16 5"/>
            <line x1="10" x2="21" y1="11" y2="11"/>
        </svg>
    }
}

/// Sidebar nav icon (Lucide icons from Sidebar.tsx), keyed by href.
/// Rendered as real SVG nodes — never interpolate markup strings as text.
#[component]
pub fn NavIcon(href: String) -> impl IntoView {
    match href.as_str() {
        "/dashboard" => view! {
            <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <rect width="7" height="9" x="3" y="3" rx="1"/>
                <rect width="7" height="5" x="14" y="3" rx="1"/>
                <rect width="7" height="9" x="14" y="12" rx="1"/>
                <rect width="7" height="5" x="3" y="16" rx="1"/>
            </svg>
        }.into_any(),
        "/po" => view! {
            <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/>
                <path d="M3.3 7 12 12l8.7-5"/>
                <path d="M12 22V12"/>
            </svg>
        }.into_any(),
        "/history" => view! {
            <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/>
                <path d="M3 3v5h5"/>
                <path d="M12 7v5l4 2"/>
            </svg>
        }.into_any(),
        "/recycle-bin" => view! {
            <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3 6h18"/>
                <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
                <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
            </svg>
        }.into_any(),
        _ => ().into_any(),
    }
}

/// Sidebar toggle script, verbatim from `templates/dashboard/index.html`
/// `{% block scripts %}` (batch-2 pages previously carried it per-template).
const SIDEBAR_SCRIPT: &str = r#"<script>
  // Sidebar open/close (AppLayout.tsx isNavigationOpen state; data-open attrs).
  document.querySelectorAll('[data-open-sidebar]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      document.querySelectorAll('[data-app-sidebar],[data-close-sidebar]').forEach(function (el) {
        if (el.dataset) el.dataset.open = 'true';
      });
      var backdrop = document.querySelector('.sidebar-backdrop');
      if (backdrop) { backdrop.dataset.open = 'true'; backdrop.tabIndex = 0; }
    });
  });
  document.querySelectorAll('[data-close-sidebar]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      document.querySelectorAll('[data-app-sidebar]').forEach(function (el) { el.dataset.open = 'false'; });
      var backdrop = document.querySelector('.sidebar-backdrop');
      if (backdrop) { backdrop.dataset.open = 'false'; backdrop.tabIndex = -1; }
    });
  });
</script>"#;

pub fn initial_of(user_name: &str) -> String {
    user_name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default()
}

/// Full HTML document wrapping a workspace page body (`<main>` content).
/// `css` is the page-specific `<style>` block (shared classes live in
/// `/static/globals.css`, linked like `base.html`).
pub fn render_workspace_page(
    title: &str,
    css: &str,
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    body: String,
) -> String {
    let initial = initial_of(&user_name);
    #[component]
    fn Shell(
        user_name: String,
        initial: String,
        nav_items: Vec<NavItemView>,
        breadcrumbs: Vec<CrumbView>,
        body_html: String,
    ) -> impl IntoView {
        view! {
            <div class="application-shell" data-app-shell>
                <button aria-label="Tutup menu navigasi" class="sidebar-backdrop" data-open="false" data-close-sidebar tabindex="-1" type="button">
                    <IconX />
                </button>
                <aside aria-label="Navigasi utama" class="application-sidebar" data-app-sidebar data-open="false">
                    <div class="sidebar-brand">
                        <a href="/dashboard">
                            <span class="sidebar-logo">
                                <img alt="Logo PP CV. Pramudya Putra" class="sidebar-logo-img" src="/static/brand/logo-pp-transparent.png" />
                            </span>
                            <span class="sidebar-brand-copy">
                                <strong>"Sistem Surat Jalan"</strong>
                                <small>"CV. Pramudya Putra"</small>
                            </span>
                        </a>
                        <button aria-label="Tutup menu" data-close-sidebar type="button">
                            <IconX />
                        </button>
                    </div>
                    <div class="sidebar-content">
                        <div class="sidebar-nav-heading">
                            <span>"Ruang Kerja"</span>
                            <small>"Operasional pengiriman"</small>
                        </div>
                        <nav>
                            {nav_items.into_iter().map(|item| {
                                let current = if item.active { Some("page") } else { None };
                                view! {
                                    <a aria-current=current data-active=if item.active { "true" } else { "false" } href=item.href.clone()>
                                        <NavIcon href=item.href.clone() />
                                        <span>{item.name}</span>
                                    </a>
                                }
                            }).collect_view()}
                        </nav>
                    </div>
                    <div class="sidebar-footer">
                        <div class="sidebar-user">
                            <span>{initial.clone()}</span>
                            <p><strong>{user_name.clone()}</strong><small>"Administrator"</small></p>
                        </div>
                        <form action="/logout" method="post" style="display:contents">
                            <button aria-label="Keluar dari aplikasi" type="submit">
                                <IconLogout />
                                <span>"Keluar"</span>
                            </button>
                        </form>
                    </div>
                </aside>
                <div class="application-workspace" data-app-content>
                    <header class="application-header" data-app-header>
                        <button aria-label="Buka menu navigasi" class="header-menu-button" data-open-sidebar type="button">
                            <IconMenu />
                        </button>
                        <div class="header-inner">
                            <div class="header-breadcrumb-wrap">
                                <nav class="header-breadcrumb" aria-label="Breadcrumb">
                                    <ol role="list">
                                        <li>
                                            <div class="breadcrumb-home">
                                                <a href="/dashboard" aria-label="Dashboard">
                                                    <IconHome />
                                                    <span class="sr-only">"Home"</span>
                                                </a>
                                            </div>
                                        </li>
                                        {breadcrumbs.into_iter().map(|crumb| view! {
                                            <li>
                                                <div class="breadcrumb-item">
                                                    <IconChevron />
                                                    {if crumb.is_last {
                                                        view! { <a href=crumb.href.clone() data-current="true" aria-current="page">{crumb.title}</a> }.into_any()
                                                    } else {
                                                        view! { <a href=crumb.href.clone() data-current="false">{crumb.title}</a> }.into_any()
                                                    }}
                                                </div>
                                            </li>
                                        }).collect_view()}
                                    </ol>
                                </nav>
                            </div>
                            <div class="header-user">
                                <div class="header-user-copy">
                                    <span>"Administrator"</span>
                                    <a href="/settings">{user_name.clone()}</a>
                                </div>
                                <div class="header-avatar" aria-hidden="true">
                                    <IconUser />
                                    <span class="sr-only">{initial}</span>
                                </div>
                            </div>
                        </div>
                    </header>
                    <main class="application-main" data-app-main>
                        {view! { <span inner_html=body_html></span> }}
                    </main>
                </div>
            </div>
        }
    }
    let shell_html = Shell(ShellProps {
        user_name,
        initial,
        nav_items,
        breadcrumbs,
        body_html: body,
    })
    .to_html();
    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"/><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/><meta name=\"color-scheme\" content=\"light\"/><meta name=\"theme-color\" content=\"#b90f15\"/><title>{title}</title><meta name=\"description\" content=\"Aplikasi internal CV. Pramudya Putra untuk pengelolaan surat jalan berbasis data purchase order.\"/><link rel=\"stylesheet\" href=\"/static/globals.css\"/>{PWA_HEAD}<style>{css}</style></head><body class=\"antialiased bg-gray-50\">{shell_html}{SIDEBAR_SCRIPT}{PWA_SCRIPT}</body></html>"
    )
}

/// Prev/next pagination matching the minijinja templates byte-for-byte in
/// href shape: `<a ... href="{base}?page={n}&limit={limit}&q={q}&status={status}">`.
/// Disabled side renders the plain `<span>` of the old templates.
/// Error alert used by pages whose handler passes `?error=` (same markup as
/// batch 1: `po/edit_view.rs`).
#[component]
pub fn ErrorAlert(error: Option<String>) -> impl IntoView {
    let has_error = error.as_deref().is_some_and(|e| !e.is_empty());
    view! {
        {has_error.then(|| view! {
            <div class="form-message form-message-error" role="alert">{error.clone().unwrap_or_default()}</div>
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_nav() -> Vec<NavItemView> {
        vec![NavItemView {
            name: "Dashboard".to_string(),
            href: "/dashboard".to_string(),
            active: true,
        }]
    }

    #[test]
    fn workspace_shell_renders_sidebar_header_and_no_template_syntax() {
        let html = render_workspace_page(
            "Dashboard - Sistem Surat Jalan",
            "",
            "budi".to_string(),
            sample_nav(),
            vec![CrumbView {
                title: "Dashboard".to_string(),
                href: "/dashboard".to_string(),
                is_last: true,
            }],
            "<p>isi</p>".to_string(),
        );
        assert!(html.contains("Sistem Surat Jalan"), "missing brand: {html}");
        assert!(html.contains("/dashboard"), "missing nav href: {html}");
        assert!(html.contains("budi"), "missing user_name: {html}");
        assert!(html.contains("isi"), "missing body: {html}");
        assert!(html.contains("<svg aria-hidden=\"true\""), "icons must render as SVG nodes: {html}");
        assert!(!html.contains("&lt;svg"), "raw SVG markup leaked as text: {html}");
        assert!(html.contains("/manifest.webmanifest"), "missing manifest link: {html}");
        assert!(html.contains("navigator.serviceWorker.register('/sw.js')"), "missing sw registration: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }
}
