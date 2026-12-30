//! Leptos PO edit page.
//!
//! Port of `templates/po/edit.html`; handler in `super` delegates here.
//! Routes, fields, validation, redirect flow unchanged. Page shell
//! (sidebar/header) mirrors `partials/sidebar.html` + `partials/header.html`
//! with context from `layout::workspace_context`. Shared classes come from
//! `/static/globals.css` (linked like `base.html`); only the small
//! page-specific block lives here.

use leptos::prelude::*;

/// Page-specific style; shared classes live in `/static/globals.css`.
const CSS: &str = r#"
.form-message{border-radius:12px;padding:12px 14px;font-size:.9rem;line-height:1.5}
.form-message-error{border:1px solid #f0c2c5;background:var(--danger-soft);color:var(--danger)}
.form-warning{border:1px solid #efe0b3;background:#fdf6e0;color:#7a5c00;border-radius:12px;padding:12px 14px;font-size:.9rem;line-height:1.55}
.form-actions{display:flex;gap:10px;flex-wrap:wrap;align-items:center}
.brand-form-grid{display:grid;gap:16px}
@media(min-width:768px){.brand-form-grid{grid-template-columns:1fr 1fr}}
"#;

const X_ICON: &str = r#"<svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"#;
const MENU_ICON: &str = r#"<svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="4" x2="20" y1="6" y2="6"/><line x1="4" x2="20" y1="12" y2="12"/><line x1="4" x2="20" y1="18" y2="18"/></svg>"#;
const HOME_ICON: &str = r#"<svg aria-hidden="true" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 9 9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><polyline points="9 22 9 12 15 12 15 22"/></svg>"#;
const CHEVRON_ICON: &str = r#"<svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"#;
const USER_ICON: &str = r#"<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>"#;
const LOGOUT_ICON: &str = r#"<svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><polyline points="16 17 10 11 16 5"/><line x1="10" x2="21" y1="11" y2="11"/></svg>"#;

#[derive(Clone)]
pub struct PoEditData {
    pub id: String,
    pub po_number: String,
    pub company_code: String,
    pub company_name: String,
    pub period: Option<String>,
    pub updated_at_iso: String,
    pub dn_count: i64,
}

#[derive(Clone)]
pub struct NavEntry {
    pub name: String,
    pub href: String,
    pub active: bool,
    pub icon_svg: &'static str,
}

#[derive(Clone)]
pub struct Crumb {
    pub title: String,
    pub href: String,
    pub is_last: bool,
}

/// PO edit page mirroring `templates/po/edit.html` + sidebar/header partials.
///
/// `error`: `None`/empty = no alert (handler only sets it from the `?error=`
/// query value after a failed POST redirect).
#[component]
pub fn PoEditPage(
    user_name: String,
    nav_items: Vec<NavEntry>,
    breadcrumbs: Vec<Crumb>,
    po: PoEditData,
    error: Option<String>,
) -> impl IntoView {
    let initial = user_name.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    let has_error = error.as_deref().is_some_and(|e| !e.is_empty());
    view! {
        <div class="application-shell" data-app-shell>
            <button aria-label="Tutup menu navigasi" class="sidebar-backdrop" data-open="false" data-close-sidebar tabindex="-1" type="button">
                {X_ICON}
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
                        {X_ICON}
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
                                    {item.icon_svg}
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
                            {LOGOUT_ICON}
                            <span>"Keluar"</span>
                        </button>
                    </form>
                </div>
            </aside>
            <div class="application-workspace" data-app-content>
                <header class="application-header" data-app-header>
                    <button aria-label="Buka menu navigasi" class="header-menu-button" data-open-sidebar type="button">
                        {MENU_ICON}
                    </button>
                    <div class="header-inner">
                        <div class="header-breadcrumb-wrap">
                            <nav class="header-breadcrumb" aria-label="Breadcrumb">
                                <ol role="list">
                                    <li>
                                        <div class="breadcrumb-home">
                                            <a href="/dashboard" aria-label="Dashboard">
                                                {HOME_ICON}
                                                <span class="sr-only">"Home"</span>
                                            </a>
                                        </div>
                                    </li>
                                    {breadcrumbs.into_iter().map(|crumb| view! {
                                        <li>
                                            <div class="breadcrumb-item">
                                                {CHEVRON_ICON}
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
                                {USER_ICON}
                                <span class="sr-only">{initial}</span>
                            </div>
                        </div>
                    </div>
                </header>
                <main class="application-main" data-app-main>
                    <div class="brand-page po-edit-page">
                        <header class="brand-page-header">
                            <div>
                                <a class="detail-back-link" href=format!("/po/{}", po.id)>"Kembali ke Data PO"</a>
                                <p class="brand-eyebrow">{po.company_code.clone()} " · Edit Purchase Order"</p>
                                <h1>"Edit PO"</h1>
                            </div>
                        </header>
                        {has_error.then(|| view! {
                            <div class="form-message form-message-error" role="alert">{error.clone().unwrap_or_default()}</div>
                        })}
                        <div class="form-warning" role="note">
                            <p>
                                "Perubahan akan diterapkan pada "
                                <strong>{format!("{} surat jalan", po.dn_count)}</strong>
                                " di PO ini. Surat jalan berstatus \"Sudah Dicetak\" akan kembali menjadi \"Belum Dicetak\", sementara audit waktu dan jumlah cetak tetap dipertahankan."
                            </p>
                        </div>
                        <form method="post" action=format!("/po/{}/edit", po.id)>
                            <input type="hidden" name="expectedUpdatedAt" value=po.updated_at_iso.clone() />
                            <div class="brand-form-grid">
                                <div class="form-field">
                                    <label for="poNumber">"Nomor PO"</label>
                                    <input id="poNumber" name="poNumber" type="text" value=po.po_number.clone() required />
                                </div>
                                <div class="form-field">
                                    <label for="period">"Periode"</label>
                                    <input id="period" name="period" type="text" value=po.period.clone().unwrap_or_default() />
                                </div>
                                <div class="form-field">
                                    <label for="companyCode">"Kode Perusahaan"</label>
                                    <input id="companyCode" name="companyCode" type="text" value=po.company_code.clone() required />
                                </div>
                                <div class="form-field">
                                    <label for="companyName">"Nama Perusahaan"</label>
                                    <input id="companyName" name="companyName" type="text" value=po.company_name.clone() required />
                                </div>
                            </div>
                            <div class="form-actions">
                                <a class="brand-secondary-button" href=format!("/po/{}", po.id)>"Batal"</a>
                                <button type="submit" class="brand-primary-button">"Simpan Perubahan"</button>
                            </div>
                        </form>
                    </div>
                </main>
            </div>
        </div>
    }
}

/// Full HTML document for `GET /po/{id}/edit` (and error re-renders via
/// the `?error=` redirect from failed POST).
pub fn render_po_edit_page(
    user_name: String,
    nav_items: Vec<NavEntry>,
    breadcrumbs: Vec<Crumb>,
    po: PoEditData,
    error: Option<String>,
) -> String {
    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"/><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/><meta name=\"color-scheme\" content=\"light\"/><meta name=\"theme-color\" content=\"#b90f15\"/><title>Edit PO - Sistem Surat Jalan</title><meta name=\"description\" content=\"Aplikasi internal CV. Pramudya Putra untuk pengelolaan surat jalan berbasis data purchase order.\"/><link rel=\"stylesheet\" href=\"/static/globals.css\"/><style>{CSS}</style></head><body class=\"antialiased bg-gray-50\">{}</body></html>",
        PoEditPage(PoEditPageProps { user_name, nav_items, breadcrumbs, po, error }).to_html()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_po() -> PoEditData {
        PoEditData {
            id: "po-1".to_string(),
            po_number: "678/PPU SOF CCM/VII/2026".to_string(),
            company_code: "PPU".to_string(),
            company_name: "PT Contoh".to_string(),
            period: Some("VII/2026".to_string()),
            updated_at_iso: "2026-07-01T00:00:00+00:00".to_string(),
            dn_count: 3,
        }
    }

    #[test]
    fn render_po_edit_page_with_error_has_fields_alert_and_no_template_syntax() {
        let html = render_po_edit_page(
            "budi".to_string(),
            vec![NavEntry { name: "Data PO".to_string(), href: "/po".to_string(), active: true, icon_svg: "" }],
            vec![Crumb { title: "Data PO".to_string(), href: "/po".to_string(), is_last: false }],
            sample_po(),
            Some("Nomor PO wajib diisi.".to_string()),
        );
        assert!(html.contains(r#"name="poNumber""#), "missing poNumber field: {html}");
        assert!(html.contains(r#"name="period""#), "missing period field: {html}");
        assert!(html.contains(r#"name="companyCode""#), "missing companyCode field: {html}");
        assert!(html.contains(r#"name="companyName""#), "missing companyName field: {html}");
        assert!(html.contains(r#"name="expectedUpdatedAt""#), "missing expectedUpdatedAt field: {html}");
        assert!(html.contains(r#"action="/po/po-1/edit""#), "missing form action: {html}");
        assert!(html.contains(r#"method="post""#), "missing form method: {html}");
        assert!(html.contains(r#"role="alert""#), "missing role=alert: {html}");
        assert!(html.contains("Nomor PO wajib diisi."), "missing error text: {html}");
        assert!(html.contains(r#"value="678/PPU SOF CCM/VII/2026""#), "po number not refilled: {html}");
        assert!(html.contains("3 surat jalan"), "dn count missing: {html}");
        assert!(!html.contains("{{"), "unrendered template syntax: {html}");
        assert!(!html.contains("{%"), "unrendered template syntax: {html}");

        let plain = render_po_edit_page("budi".to_string(), vec![], vec![], sample_po(), None);
        assert!(plain.contains(r#"name="poNumber""#), "missing poNumber field: {plain}");
        assert!(!plain.contains(r#"role="alert""#), "unexpected alert: {plain}");
        assert!(!plain.contains("{{"), "unrendered template syntax: {plain}");
        assert!(!plain.contains("{%"), "unrendered template syntax: {plain}");
    }
}
