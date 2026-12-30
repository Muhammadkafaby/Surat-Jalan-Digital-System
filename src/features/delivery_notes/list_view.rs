//! Leptos DN list page (route `GET /surat-jalan`).
//! Port of `templates/delivery_notes/list.html`; handler in `super`
//! delegates here. Query params `q`/`status`/`page`/`limit`, filter fields
//! and pagination hrefs unchanged. Shell + pagination from
//! `crate::features::layout::layout_view`.

use leptos::prelude::*;

use crate::features::layout::{layout_view, CrumbView, NavItemView};

const CSS: &str = r#"
.empty-state{text-align:center;padding:32px 16px}
.pagination{display:flex;gap:12px;align-items:center;justify-content:space-between;margin-top:16px}
.pagination-disabled{opacity:.5;pointer-events:none}
"#;

#[derive(Clone)]
pub struct DnListItemView {
    pub id: String,
    pub unique_code: String,
    pub po_number: String,
    pub company_name: String,
    pub branch_name: String,
    pub print_status_class: String,
    pub print_status_label: String,
    pub updated_at_label: String,
}

fn page_href(page: i64, limit: i64, q: &str, status: &str) -> String {
    format!(
        "/surat-jalan?page={}&limit={}&q={}&status={}",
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
pub fn DnListPage(
    q: String,
    status: String,
    items: Vec<DnListItemView>,
    page: i64,
    limit: i64,
    total_pages: i64,
) -> impl IntoView {
    let has_items = !items.is_empty();
    let has_filter = !q.trim().is_empty() || status != "all";
    let has_prev = page > 1;
    let has_next = page < total_pages;
    let prev_href = page_href(page - 1, limit, &q, &status);
    let next_href = page_href(page + 1, limit, &q, &status);
    let q_val = q.clone();
    let status_all = if status == "all" { Some("") } else { None };
    let status_not = if status == "not-printed" { Some("") } else { None };
    let status_printed = if status == "printed" { Some("") } else { None };
    view! {
        <div class="page-stack">
            <section class="page-heading" aria-labelledby="page-title">
                <div>
                    <p class="eyebrow">"Pengelolaan dokumen"</p>
                    <h1 id="page-title">"Surat Jalan"</h1>
                    <p class="page-description">"Cari, periksa, dan kelola surat jalan yang dibuat dari data purchase order."</p>
                </div>
                <a class="primary-button" href="/upload">"Buka halaman upload"</a>
            </section>
            <section class="workspace-card" aria-labelledby="search-title">
                <div class="card-heading">
                    <div>
                        <h2 id="search-title">"Cari surat jalan"</h2>
                        <p>"Gunakan pencarian untuk menemukan data yang spesifik."</p>
                    </div>
                </div>
                <form method="get" action="/surat-jalan">
                    <label>"Pencarian" <input type="text" name="q" placeholder="Cari cabang, nomor PO, perusahaan, atau kode unik" value=q_val /></label>
                    <label>"Status cetak"
                        <select name="status">
                            <option value="all" selected=status_all>"Semua"</option>
                            <option value="not-printed" selected=status_not>"Belum Dicetak"</option>
                            <option value="printed" selected=status_printed>"Sudah Dicetak"</option>
                        </select>
                    </label>
                    <button type="submit" class="primary-button">"Cari"</button>
                </form>
            </section>
            <section class="workspace-card" aria-labelledby="list-title">
                <div class="card-heading"><h2 id="list-title">"Daftar Surat Jalan"</h2></div>
                {if has_items {
                    view! {
                        <div class="table-container">
                            <table class="data-table">
                                <thead><tr><th>"Kode Unik"</th><th>"PO / Perusahaan"</th><th>"Cabang"</th><th>"Status"</th><th>"Diperbarui"</th><th>"Aksi"</th></tr></thead>
                                <tbody>
                                    {items.into_iter().map(|dn| view! {
                                        <tr>
                                            <td>{dn.unique_code.clone()}</td>
                                            <td>{dn.po_number.clone()}<div>{dn.company_name.clone()}</div></td>
                                            <td>{dn.branch_name.clone()}</td>
                                            <td><span class=dn.print_status_class.clone()>{dn.print_status_label.clone()}</span></td>
                                            <td>{dn.updated_at_label.clone()}</td>
                                            <td><a href=format!("/surat-jalan/{}", dn.id) class="secondary-button" style="padding: 0.25rem 0.5rem">"Detail"</a></td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any()
                } else if has_filter {
                    view! {
                        <div class="empty-state">
                            <p class="empty-state-title">"Data surat jalan tidak ditemukan"</p>
                            <p>"Coba gunakan nama cabang, nomor PO, perusahaan, atau kode lain."</p>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="empty-state">
                            <p class="empty-state-title">"Belum ada surat jalan"</p>
                            <p>"Upload file Excel untuk mulai membuat data surat jalan."</p>
                            <a class="primary-button" href="/upload">"Upload file Excel"</a>
                        </div>
                    }.into_any()
                }}
            </section>
            <nav class="pagination" aria-label="Pagination">
                <p>{format!("Halaman {} dari {}", page, total_pages)}</p>
                <div class="pagination-controls">
                    {if has_prev {
                        view! { <a class="secondary-button" href=prev_href>"Sebelumnya"</a> }.into_any()
                    } else {
                        view! { <span class="secondary-button">"Sebelumnya"</span> }.into_any()
                    }}
                    {if has_next {
                        view! { <a class="secondary-button" href=next_href>"Berikutnya"</a> }.into_any()
                    } else {
                        view! { <span class="secondary-button">"Berikutnya"</span> }.into_any()
                    }}
                </div>
            </nav>
        </div>
    }
}

/// Full HTML document for `GET /surat-jalan`.
pub fn render_dn_list_page(
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    q: String,
    status: String,
    items: Vec<DnListItemView>,
    page: i64,
    limit: i64,
    total_pages: i64,
) -> String {
    let body = DnListPage(DnListPageProps {
        q,
        status,
        items,
        page,
        limit,
        total_pages,
    })
    .to_html();
    layout_view::render_workspace_page(
        "Surat Jalan - Daftar",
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
    fn render_dn_list_page_empty_filter_shows_not_found_and_no_template_syntax() {
        let html = render_dn_list_page(
            "budi".to_string(),
            vec![],
            vec![],
            "cabang-x".to_string(),
            "all".to_string(),
            vec![],
            1,
            20,
            0,
        );
        assert!(html.contains("Data surat jalan tidak ditemukan"), "missing empty-state: {html}");
        assert!(html.contains(r#"name="q""#), "missing search field: {html}");
        assert!(html.contains(r#"name="status""#), "missing status field: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }

    #[test]
    fn render_dn_list_page_middle_page_pagination_links() {
        let html = render_dn_list_page(
            "budi".to_string(),
            vec![],
            vec![],
            String::new(),
            "all".to_string(),
            vec![DnListItemView {
                id: "dn-1".to_string(),
                unique_code: "SJ-001".to_string(),
                po_number: "PO-001".to_string(),
                company_name: "PT Contoh".to_string(),
                branch_name: "Bandung".to_string(),
                print_status_class: "badge-neutral".to_string(),
                print_status_label: "Belum Dicetak".to_string(),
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
