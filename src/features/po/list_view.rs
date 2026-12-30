//! Leptos PO list page.
//!
//! Port of `templates/po/list.html`; handler in `super` delegates here.
//! Route (`GET /po`, query `q`/`status`/`page`/`limit`/`upload`), filter
//! fields and pagination hrefs unchanged. Shell from
//! `crate::features::layout::layout_view`.

use leptos::prelude::*;

use crate::features::layout::{layout_view, CrumbView, NavItemView};

const CSS: &str = r#"
.form-message{border-radius:12px;padding:12px 14px;font-size:.9rem;line-height:1.5}
.form-message-error{border:1px solid #f0c2c5;background:var(--danger-soft);color:var(--danger)}
.pagination{display:flex;gap:12px;align-items:center;justify-content:space-between;margin-top:16px}
.pagination-controls{display:flex;gap:8px}
.brand-empty-state{text-align:center;padding:32px 16px}
"#;

#[derive(Clone)]
pub struct PoListItemView {
    pub id: String,
    pub po_number: String,
    pub company_code: String,
    pub company_name: String,
    pub total_count: i64,
    pub total_item_count: i64,
    pub printed_percentage: String,
    pub not_printed_percentage: String,
    pub status: String,
    pub status_class: String,
    pub updated_at_label: String,
}

pub fn status_options() -> Vec<String> {
    [
        "Semua",
        "Belum Dimulai",
        "Dalam Proses",
        "Selesai",
        "Kosong",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect()
}

fn page_href(page: i64, limit: i64, q: &str, status: &str) -> String {
    format!(
        "/po?page={}&limit={}&q={}&status={}",
        page,
        limit,
        urlencoding_simple(q),
        urlencoding_simple(status)
    )
}

fn urlencoding_simple(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[component]
pub fn PoListPage(
    q: String,
    status: String,
    show_upload: bool,
    pos: Vec<PoListItemView>,
    page: i64,
    limit: i64,
    total_pages: i64,
) -> impl IntoView {
    let has_pos = !pos.is_empty();
    let has_prev = page > 1;
    let has_next = page < total_pages;
    let options = status_options();
    let status_sel = status.clone();
    let q_val = q.clone();
    let prev_href = page_href(page - 1, limit, &q, &status);
    let next_href = page_href(page + 1, limit, &q, &status);
    view! {
        <div class="brand-page po-page">
            <header class="brand-page-header">
                <div>
                    <p class="brand-eyebrow">"Manajemen data"</p>
                    <h1>"Data Purchase Order"</h1>
                    <p>"Kelola PO dan import data surat jalan dari Excel"</p>
                </div>
                <a class="brand-primary-button" href="/po?upload=true">"Upload Excel Baru"</a>
            </header>
            {show_upload.then(|| view! {
                <section class="brand-card po-upload-banner" aria-label="Upload Excel">
                    <span class="po-upload-icon" aria-hidden="true">
                        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
                            <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
                            <polyline points="17 8 12 3 7 8"/>
                            <line x1="12" x2="12" y1="3" y2="15"/>
                        </svg>
                    </span>
                    <p>"Upload file Excel untuk membuat data PO dan surat jalan baru."</p>
                    <a class="brand-primary-button" href="/upload">"Buka halaman upload"</a>
                </section>
            })}
            <form method="get" action="/po" class="brand-card po-search">
                <div class="form-field">
                    <label for="q">"Cari Purchase Order"</label>
                    <input id="q" name="q" type="text" placeholder="Cari nomor PO, kode, perusahaan, atau periode..." value=q_val />
                </div>
                <div class="form-field">
                    <label for="status">"Filter status"</label>
                    <select id="status" name="status">
                        {options.into_iter().map(|opt| {
                            let selected = if opt == status_sel { Some("") } else { None };
                            view! { <option value=opt.clone() selected=selected>{opt.clone()}</option> }
                        }).collect_view()}
                    </select>
                </div>
                <button type="submit" class="brand-primary-button">"Cari"</button>
            </form>
            {if has_pos {
                view! {
                    <div class="brand-table-wrap">
                        <table class="brand-table po-table">
                            <thead>
                                <tr>
                                    <th scope="col">"Nomor PO"</th>
                                    <th scope="col">"Perusahaan"</th>
                                    <th scope="col">"SJ / Item"</th>
                                    <th scope="col">"Progres Pencetakan"</th>
                                    <th scope="col">"Status"</th>
                                    <th scope="col">"Diperbarui"</th>
                                    <th scope="col"><span class="sr-only">"Aksi"</span></th>
                                </tr>
                            </thead>
                            <tbody>
                                {pos.into_iter().map(|po| view! {
                                    <tr>
                                        <td><a href=format!("/po/{}", po.id)>{po.po_number.clone()}</a></td>
                                        <td>{po.company_name.clone()}<div>{format!("Kode: {}", po.company_code)}</div></td>
                                        <td><div>{format!("{} surat jalan", po.total_count)}</div><div>{format!("{} item", po.total_item_count)}</div></td>
                                        <td><div>{format!("Sudah {}%", po.printed_percentage)}</div><div>{format!("Belum {}%", po.not_printed_percentage)}</div></td>
                                        <td><span class=format!("brand-status {}", po.status_class)>{po.status.clone()}</span></td>
                                        <td>{po.updated_at_label.clone()}</td>
                                        <td><a class="brand-secondary-button" href=format!("/po/{}", po.id)>"Detail"</a></td>
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                }.into_any()
            } else {
                view! {
                    <div class="brand-empty-state">
                        <h2>"Tidak ada Purchase Order"</h2>
                        <p>"Belum ada Purchase Order yang sesuai dengan pencarian atau filter Anda. Silakan upload file Excel baru."</p>
                    </div>
                }.into_any()
            }}
            <nav class="pagination" aria-label="Pagination">
                <p>{format!("Halaman {} dari {}", page, total_pages)}</p>
                <div class="pagination-controls">
                    {if has_prev {
                        view! { <a class="brand-secondary-button" href=prev_href>"Sebelumnya"</a> }.into_any()
                    } else {
                        view! { <span class="brand-secondary-button">"Sebelumnya"</span> }.into_any()
                    }}
                    {if has_next {
                        view! { <a class="brand-secondary-button" href=next_href>"Selanjutnya"</a> }.into_any()
                    } else {
                        view! { <span class="brand-secondary-button">"Selanjutnya"</span> }.into_any()
                    }}
                </div>
            </nav>
        </div>
    }
}

/// Full HTML document for `GET /po`.
pub fn render_po_list_page(
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    q: String,
    status: String,
    show_upload: bool,
    pos: Vec<PoListItemView>,
    page: i64,
    limit: i64,
    total_pages: i64,
) -> String {
    let body = PoListPage(PoListPageProps {
        q,
        status,
        show_upload,
        pos,
        page,
        limit,
        total_pages,
    })
    .to_html();
    layout_view::render_workspace_page(
        "Data PO - Sistem Surat Jalan",
        CSS,
        user_name,
        nav_items,
        breadcrumbs,
        body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_po_list_page_empty_shows_empty_state_and_no_template_syntax() {
        let html = render_po_list_page(
            "budi".to_string(),
            vec![],
            vec![],
            String::new(),
            "Semua".to_string(),
            false,
            vec![],
            1,
            20,
            0,
        );
        assert!(html.contains("Tidak ada Purchase Order"), "missing empty-state: {html}");
        assert!(html.contains(r#"name="q""#), "missing search field: {html}");
        assert!(html.contains(r#"name="status""#), "missing status filter: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }

    #[test]
    fn render_po_list_page_middle_page_pagination_links() {
        let html = render_po_list_page(
            "budi".to_string(),
            vec![],
            vec![],
            String::new(),
            "Semua".to_string(),
            false,
            vec![PoListItemView {
                id: "po-1".to_string(),
                po_number: "PO-001".to_string(),
                company_code: "C01".to_string(),
                company_name: "PT Contoh".to_string(),
                total_count: 2,
                total_item_count: 5,
                printed_percentage: "50".to_string(),
                not_printed_percentage: "50".to_string(),
                status: "Dalam Proses".to_string(),
                status_class: "brand-status-progress".to_string(),
                updated_at_label: "1 Jan 2026".to_string(),
            }],
            2,
            20,
            3,
        );
        assert!(html.contains("Halaman 2 dari 3"), "missing pagination text: {html}");
        assert!(html.contains("page=1"), "missing prev href: {html}");
        assert!(html.contains("page=3"), "missing next href: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
    }
}
