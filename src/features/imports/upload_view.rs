//! Leptos upload page (`GET /upload`).
//!
//! Port of `templates/imports/upload.html`; handler in `super` delegates
//! here. Routes, fields, and messages unchanged. Markup + styling
//! page-specific live in this component; shared classes come from
//! `/static/globals.css` (served as before, linked like `base.html`).

use leptos::prelude::*;

use crate::features::offline::{PWA_HEAD, PWA_SCRIPT};

/// Page-specific style copied from `static/globals.css` rules used only here.
const CSS: &str = r#"
.form-message-error{border:1px solid #f0c2c5;background:var(--danger-soft);color:var(--danger)}
.upload-error{border-radius:12px;padding:12px 14px;font-size:.9rem;line-height:1.5}
"#;

#[component]
pub fn UploadPage(
    user_name: String,
    nav_items: Vec<crate::features::layout::NavItemView>,
    breadcrumbs: Vec<crate::features::layout::CrumbView>,
    file_count_label: String,
    error_message: Option<String>,
) -> impl IntoView {
    let initial = user_name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default();
    let has_error = error_message.as_deref().is_some_and(|e| !e.is_empty());
    view! {
        <div class="application-shell" data-app-shell>
            <button
                aria-label="Tutup menu navigasi"
                class="sidebar-backdrop"
                data-open="false"
                data-close-sidebar
                tabindex="-1"
                type="button"
            >
                <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M18 6 6 18"></path>
                    <path d="m6 6 12 12"></path>
                </svg>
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
                        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <path d="M18 6 6 18"></path>
                            <path d="m6 6 12 12"></path>
                        </svg>
                    </button>
                </div>
                <div class="sidebar-content">
                    <div class="sidebar-nav-heading">
                        <span>"Ruang Kerja"</span>
                        <small>"Operasional pengiriman"</small>
                    </div>
                    <nav>
                        {nav_items
                            .into_iter()
                            .map(|item| {
                                let current = if item.active { Some("page") } else { None };
                                view! {
                                    <a aria-current=current data-active=if item.active { "true" } else { "false" } href=item.href.clone()>
                                        <crate::features::layout::layout_view::NavIcon href=item.href.clone() />
                                        <span>{item.name}</span>
                                    </a>
                                }
                            })
                            .collect_view()}
                    </nav>
                </div>
                <div class="sidebar-footer">
                    <div class="sidebar-user">
                        <span>{initial.clone()}</span>
                        <p><strong>{user_name.clone()}</strong><small>"Administrator"</small></p>
                    </div>
                    <form action="/logout" method="post" style="display:contents">
                        <button aria-label="Keluar dari aplikasi" type="submit">
                            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"></path>
                                <polyline points="16 17 10 11 16 5"></polyline>
                                <line x1="10" x2="21" y1="11" y2="11"></line>
                            </svg>
                            <span>"Keluar"</span>
                        </button>
                    </form>
                </div>
            </aside>
            <div class="application-workspace" data-app-content>
                <header class="application-header" data-app-header>
                    <button aria-label="Buka menu navigasi" class="header-menu-button" data-open-sidebar type="button">
                        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <line x1="4" x2="20" y1="6" y2="6"></line>
                            <line x1="4" x2="20" y1="12" y2="12"></line>
                            <line x1="4" x2="20" y1="18" y2="18"></line>
                        </svg>
                    </button>
                    <div class="header-inner">
                        <div class="header-breadcrumb-wrap">
                            <nav class="header-breadcrumb" aria-label="Breadcrumb">
                                <ol role="list">
                                    <li>
                                        <div class="breadcrumb-home">
                                            <a href="/dashboard" aria-label="Dashboard">
                                                <svg aria-hidden="true" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                                    <path d="m3 9 9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"></path>
                                                    <polyline points="9 22 9 12 15 12 15 22"></polyline>
                                                </svg>
                                                <span class="sr-only">"Home"</span>
                                            </a>
                                        </div>
                                    </li>
                                    {breadcrumbs
                                        .into_iter()
                                        .map(|crumb| {
                                            view! {
                                                <li>
                                                    <div class="breadcrumb-item">
                                                        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                                            <path d="m9 18 6-6-6-6"></path>
                                                        </svg>
                                                        {if crumb.is_last {
                                                            view! { <a href=crumb.href.clone() data-current="true" aria-current="page">{crumb.title}</a> }.into_any()
                                                        } else {
                                                            view! { <a href=crumb.href.clone() data-current="false">{crumb.title}</a> }.into_any()
                                                        }}
                                                    </div>
                                                </li>
                                            }
                                        })
                                        .collect_view()}
                                </ol>
                            </nav>
                        </div>
                        <div class="header-user">
                            <div class="header-user-copy">
                                <span>"Administrator"</span>
                                <a href="/settings">{user_name.clone()}</a>
                            </div>
                            <div class="header-avatar" aria-hidden="true">
                                <svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                    <path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"></path>
                                    <circle cx="12" cy="7" r="4"></circle>
                                </svg>
                                <span class="sr-only">{initial}</span>
                            </div>
                        </div>
                    </div>
                </header>
                <main class="application-main" data-app-main>
                    <ol class="import-workflow" aria-label="Tahapan import Purchase Order">
                        <li>
                            <span>"1"</span>
                            <div><strong>"Pilih File"</strong><small>"Excel PO"</small></div>
                        </li>
                        <li>
                            <span>"2"</span>
                            <div><strong>"Validasi"</strong><small>"Struktur & duplikat"</small></div>
                        </li>
                        <li>
                            <span>"3"</span>
                            <div><strong>"Review"</strong><small>"Konfirmasi data"</small></div>
                        </li>
                        <li>
                            <span>"4"</span>
                            <div><strong>"Import"</strong><small>"Simpan ke sistem"</small></div>
                        </li>
                    </ol>

                    <section class="upload-workspace" aria-labelledby="upload-form-title">
                        <form class="upload-form" method="post" action="/api/imports" enctype="multipart/form-data">
                            <div class="upload-form-heading">
                                <div>
                                    <p class="section-kicker">"File purchase order"</p>
                                    <h2 id="upload-form-title">"Pilih file untuk di-import"</h2>
                                </div>
                                <span class="file-count">{file_count_label}</span>
                            </div>

                            <label class="drop-zone" for="import-files">
                                <input id="import-files" name="files" type="file" accept=".xls,.xlsx" multiple hidden />
                                <span class="upload-file-mark" aria-hidden="true">"Excel"</span>
                                <span class="drop-zone-title">"Tarik file Excel ke area ini"</span>
                                <span class="drop-zone-description">"atau klik untuk memilih file dari komputer"</span>
                                <span class="file-picker-action">"Pilih file Excel"</span>
                            </label>

                            <p>"Maksimal 10 file (.xls, .xlsx), ukuran maksimal 10 MB per file."</p>

                            <p class="upload-template-link"><a href="/static/template-import-po.xlsx" download>"Unduh template Excel PO"</a></p>
                            <p class="upload-template-link"><a href="/static/template-import-po-bulk.xlsx" download>"Unduh template Excel PO (bulk, 25 cabang)"</a></p>

                            {has_error.then(|| view! {
                                <p class="upload-error form-message-error" role="alert">{error_message.clone().unwrap_or_default()}</p>
                            })}

                            <div class="upload-actions">
                                <button class="brand-secondary-button" type="submit" name="mode" value="preview">"Validasi"</button>
                                <button class="brand-primary-button" type="submit" name="mode" value="commit">"Import"</button>
                            </div>
                        </form>
                    </section>
                </main>
            </div>
        </div>
    }
}

/// Full HTML document for `GET /upload`.
pub fn render_upload_page(
    user_name: String,
    nav_items: Vec<crate::features::layout::NavItemView>,
    breadcrumbs: Vec<crate::features::layout::CrumbView>,
    file_count_label: String,
    error_message: Option<String>,
) -> String {
    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"/><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/><meta name=\"color-scheme\" content=\"light\"/><meta name=\"theme-color\" content=\"#b90f15\"/><title>Upload Excel PO - Sistem Surat Jalan</title><meta name=\"description\" content=\"Aplikasi internal CV. Pramudya Putra untuk pengelolaan surat jalan berbasis data purchase order.\"/><link rel=\"stylesheet\" href=\"/static/globals.css\"/>{PWA_HEAD}<style>{CSS}</style></head><body class=\"antialiased bg-gray-50\">{}{PWA_SCRIPT}</body></html>",
        UploadPage(UploadPageProps { user_name, nav_items, breadcrumbs, file_count_label, error_message }).to_html()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_upload_page_with_error_has_fields_alert_and_no_template_syntax() {
        let html = render_upload_page(
            "budi".to_string(),
            vec![],
            vec![],
            "0/10 file".to_string(),
            Some("Berkas tidak valid.".to_string()),
        );
        assert!(html.contains(r#"name="files""#), "missing files field: {html}");
        assert!(html.contains(r#"action="/api/imports""#), "missing form action: {html}");
        assert!(html.contains(r#"method="post""#), "missing form method: {html}");
        assert!(html.contains("multipart/form-data"), "missing enctype: {html}");
        assert!(html.contains(r#"name="mode""#), "missing mode buttons: {html}");
        assert!(html.contains(r#"value="preview""#), "missing preview mode: {html}");
        assert!(html.contains(r#"value="commit""#), "missing commit mode: {html}");
        assert!(html.contains(r#"role="alert""#), "missing role=alert: {html}");
        assert!(html.contains("Berkas tidak valid."), "missing error text: {html}");
        assert!(html.contains("0/10 file"), "file count label missing: {html}");
        assert!(!html.contains("{{"), "unrendered template syntax: {html}");
        assert!(!html.contains("{%"), "unrendered template syntax: {html}");

        let plain = render_upload_page("budi".to_string(), vec![], vec![], "0/10 file".to_string(), None);
        assert!(plain.contains(r#"name="files""#), "missing files field: {plain}");
        assert!(!plain.contains(r#"role="alert""#), "unexpected alert: {plain}");
        assert!(!plain.contains("{{"), "unrendered template syntax: {plain}");
        assert!(!plain.contains("{%"), "unrendered template syntax: {plain}");
    }
}
