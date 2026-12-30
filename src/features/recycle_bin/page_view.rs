//! Leptos Recycle Bin page (route `GET /recycle-bin`).
//! Port of `templates/recycle_bin/page.html`; handler in `super` delegates here.
//! Query `tab`/`page`/`q`, restore/permanent form fields
//! (`acknowledgment`/`phrase`/`identity`) and pagination hrefs unchanged.
//! Shell from `crate::features::layout::layout_view`.

use leptos::prelude::*;

use crate::features::layout::{
    layout_view,
    layout_view::ErrorAlertProps,
    {CrumbView, NavItemView},
};

const CSS: &str = r#"
.form-message{border-radius:12px;padding:12px 14px;font-size:.9rem;line-height:1.5}
.form-message-error{border:1px solid #f0c2c5;background:var(--danger-soft);color:var(--danger)}
.pagination-disabled{opacity:.5;pointer-events:none}
"#;

#[derive(Clone)]
pub struct DeletedPoView {
    pub id: String,
    pub po_number: String,
    pub company_name: String,
    pub delivery_note_count: i64,
    pub item_count: i64,
    pub deleted_by_username: String,
    pub deleted_date: String,
    pub deleted_age_days: i64,
}

#[derive(Clone)]
pub struct DeletedDnView {
    pub id: String,
    pub unique_code: String,
    pub branch_name: String,
    pub po_number: String,
    pub item_count: i64,
    pub parent_deleted: bool,
    pub deleted_by_username: String,
    pub deleted_date: String,
    pub deleted_age_days: i64,
}

#[component]
fn RecycleBinPage(
    q: String,
    page: i64,
    total: i64,
    total_pages: i64,
    is_po: bool,
    pos: Vec<DeletedPoView>,
    dns: Vec<DeletedDnView>,
    prev_href: String,
    next_href: String,
    po_tab_href: String,
    dn_tab_href: String,
    prev_disabled: bool,
    next_disabled: bool,
    error: Option<String>,
) -> impl IntoView {
    let has_pos = !pos.is_empty();
    let has_dns = !dns.is_empty();
    view! {
        <div class="brand-page recycle-bin-page">
            <header class="brand-page-header">
                <div>
                    <p class="brand-eyebrow">"Data yang dihapus"</p>
                    <h1>"Recycle Bin"</h1>
                    <p>"Kelola data Purchase Order dan Surat Jalan yang telah dihapus."</p>
                </div>
                <span class="history-header-count">{format!("{total} item")}</span>
            </header>
            {layout_view::ErrorAlert(ErrorAlertProps { error })}
            <div class="recycle-tabs" role="tablist" aria-label="Jenis data di Recycle Bin">
                <a href=po_tab_href.clone() role="tab" aria-selected=if is_po { "true" } else { "false" } class=if is_po { "recycle-tab active" } else { "recycle-tab" }>"Purchase Order"</a>
                <a href=dn_tab_href.clone() role="tab" aria-selected=if is_po { "false" } else { "true" } class=if is_po { "recycle-tab" } else { "recycle-tab active" }>"Surat Jalan"</a>
            </div>
            {if is_po {
                view! {
                    <section class="brand-card recycle-list-card">
                        <form class="recycle-search" method="get" action="/recycle-bin">
                            <input type="hidden" name="tab" value="purchase-order" />
                            <input name="q" type="search" value=q.clone() placeholder="Cari nomor PO, perusahaan, atau kode" />
                            <button class="brand-secondary-button" type="submit">"Cari"</button>
                        </form>
                        {if has_pos {
                            view! {
                                <div class="brand-table-wrap">
                                    <table class="brand-table">
                                        <thead>
                                            <tr>
                                                <th scope="col">"Nomor PO"</th>
                                                <th scope="col">"Perusahaan"</th>
                                                <th scope="col">"Surat Jalan"</th>
                                                <th scope="col">"Item"</th>
                                                <th scope="col">"Dihapus oleh"</th>
                                                <th scope="col">"Tanggal dihapus"</th>
                                                <th scope="col"><span class="sr-only">"Aksi"</span></th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {pos.into_iter().map(|po| {
                                                let restore_action = format!("/recycle-bin/purchase-order/{}/restore", po.id);
                                                let permanent_action = format!("/recycle-bin/purchase-order/{}/permanent", po.id);
                                                view! {
                                                    <tr>
                                                        <td class="po-primary-cell">{po.po_number.clone()}</td>
                                                        <td>{po.company_name.clone()}</td>
                                                        <td>{po.delivery_note_count}</td>
                                                        <td>{po.item_count}</td>
                                                        <td>{po.deleted_by_username.clone()}</td>
                                                        <td class="po-date-cell">{po.deleted_date.clone()}<span class="recycle-age">{format!("{} hari", po.deleted_age_days)}</span></td>
                                                        <td>
                                                            <div class="table-actions">
                                                                <form method="post" action=restore_action>
                                                                    <button class="po-open-link" title="Pulihkan data" type="submit">"Pulihkan"</button>
                                                                </form>
                                                                <form method="post" action=permanent_action>
                                                                    <button aria-label="Hapus permanen" class="recycle-permanent-trigger" type="submit">"Hapus Permanen"</button>
                                                                </form>
                                                            </div>
                                                            <p class="recycle-error" role="alert"></p>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="brand-empty-state">
                                    <div>
                                        <span class="empty-icon-tile"></span>
                                        <h3>"Tidak ada Purchase Order di Recycle Bin"</h3>
                                        <p>"Tidak ada data yang cocok dengan kriteria ini."</p>
                                    </div>
                                </div>
                            }.into_any()
                        }}
                        {if total_pages > 1 {
                            view! {
                                <div class="brand-pagination">
                                    <div>{format!("Halaman {page} dari {total_pages}")}</div>
                                    <div>
                                        <a href=prev_href.clone() class=if prev_disabled { "brand-secondary-button pagination-disabled" } else { "brand-secondary-button" } aria-disabled=prev_disabled.to_string()>"Sebelumnya"</a>
                                        <a href=next_href.clone() class=if next_disabled { "brand-secondary-button pagination-disabled" } else { "brand-secondary-button" } aria-disabled=next_disabled.to_string()>"Selanjutnya"</a>
                                    </div>
                                </div>
                            }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                    </section>
                }.into_any()
            } else {
                view! {
                    <section class="brand-card recycle-list-card">
                        <form class="recycle-search" method="get" action="/recycle-bin">
                            <input type="hidden" name="tab" value="delivery-note" />
                            <input name="q" type="search" value=q.clone() placeholder="Cari kode Surat Jalan, cabang, atau nomor PO" />
                            <button class="brand-secondary-button" type="submit">"Cari"</button>
                        </form>
                        {if has_dns {
                            view! {
                                <div class="brand-table-wrap">
                                    <table class="brand-table">
                                        <thead>
                                            <tr>
                                                <th scope="col">"Kode"</th>
                                                <th scope="col">"Cabang"</th>
                                                <th scope="col">"Nomor PO"</th>
                                                <th scope="col">"Item"</th>
                                                <th scope="col">"Status Parent"</th>
                                                <th scope="col">"Dihapus oleh"</th>
                                                <th scope="col">"Tanggal dihapus"</th>
                                                <th scope="col"><span class="sr-only">"Aksi"</span></th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {dns.into_iter().map(|dn| {
                                                let restore_action = format!("/recycle-bin/delivery-note/{}/restore", dn.id);
                                                let permanent_action = format!("/recycle-bin/delivery-note/{}/permanent", dn.id);
                                                let restore_title = if dn.parent_deleted { "Pulihkan Purchase Order terlebih dahulu" } else { "Pulihkan data" };
                                                view! {
                                                    <tr>
                                                        <td class="po-primary-cell">{dn.unique_code.clone()}</td>
                                                        <td>{dn.branch_name.clone()}</td>
                                                        <td>{dn.po_number.clone()}</td>
                                                        <td>{dn.item_count}</td>
                                                        <td>
                                                            {if dn.parent_deleted {
                                                                view! { <span class="brand-status brand-status-warning">"PO di Recycle Bin"</span> }.into_any()
                                                            } else {
                                                                view! { <span class="brand-status brand-status-success">"PO Aktif"</span> }.into_any()
                                                            }}
                                                        </td>
                                                        <td>{dn.deleted_by_username.clone()}</td>
                                                        <td class="po-date-cell">{dn.deleted_date.clone()}<span class="recycle-age">{format!("{} hari", dn.deleted_age_days)}</span></td>
                                                        <td>
                                                            <div class="table-actions">
                                                                <form method="post" action=restore_action>
                                                                    <button class="po-open-link" disabled=dn.parent_deleted title=restore_title type="submit">"Pulihkan"</button>
                                                                </form>
                                                                <form method="post" action=permanent_action>
                                                                    <button aria-label="Hapus permanen" class="recycle-permanent-trigger" type="submit">"Hapus Permanen"</button>
                                                                </form>
                                                            </div>
                                                            <p class="recycle-error" role="alert"></p>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="brand-empty-state">
                                    <div>
                                        <span class="empty-icon-tile"></span>
                                        <h3>"Tidak ada Surat Jalan di Recycle Bin"</h3>
                                        <p>"Tidak ada data yang cocok dengan kriteria ini."</p>
                                    </div>
                                </div>
                            }.into_any()
                        }}
                        {if total_pages > 1 {
                            view! {
                                <div class="brand-pagination">
                                    <div>{format!("Halaman {page} dari {total_pages}")}</div>
                                    <div>
                                        <a href=prev_href.clone() class=if prev_disabled { "brand-secondary-button pagination-disabled" } else { "brand-secondary-button" } aria-disabled=prev_disabled.to_string()>"Sebelumnya"</a>
                                        <a href=next_href.clone() class=if next_disabled { "brand-secondary-button pagination-disabled" } else { "brand-secondary-button" } aria-disabled=next_disabled.to_string()>"Selanjutnya"</a>
                                    </div>
                                </div>
                            }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                    </section>
                }.into_any()
            }}
        </div>
        <dialog aria-labelledby="permanent-delete-title" class="recycle-dialog" id="permanent-delete-dialog">
            <div class="recycle-dialog-content">
                <div class="recycle-dialog-header">
                    <div>
                        <p class="brand-eyebrow">"Hapus Permanen"</p>
                        <h2 id="permanent-delete-title">"Hapus Permanen"</h2>
                        <p class="audit-detail-subtitle"></p>
                    </div>
                    <button aria-label="Tutup" class="audit-detail-close" type="button">"✕"</button>
                </div>
                <div class="recycle-dialog-warning" role="alert">
                    <strong>"Tindakan ini tidak dapat dibatalkan."</strong>
                    <p>"Data akan dihapus permanen dari database dan tidak dapat dipulihkan. History audit akan tetap tersedia."</p>
                </div>
                <form method="post" action="">
                    <label class="recycle-confirm-field">
                        <input type="checkbox" name="acknowledgment" value="true" required />
                        <span>"Saya mengerti data ini akan dihapus permanen."</span>
                    </label>
                    <label class="brand-field">
                        <span>"Ketik HAPUS PERMANEN"</span>
                        <input name="phrase" placeholder="HAPUS PERMANEN" required />
                    </label>
                    <label class="brand-field">
                        <span>"Ketik identitas (nomor PO / kode Surat Jalan)"</span>
                        <input name="identity" placeholder="" required />
                    </label>
                    <p class="recycle-error" role="alert"></p>
                    <div class="recycle-dialog-actions">
                        <button class="brand-secondary-button" type="button">"Batal"</button>
                        <button class="brand-danger-button" type="submit">"Hapus Permanen"</button>
                    </div>
                </form>
            </div>
        </dialog>
    }
}

/// Full HTML document for `GET /recycle-bin`.
pub fn render_recycle_bin_page(
    tab: String,
    q: String,
    page: i64,
    total: i64,
    total_pages: i64,
    pos: Vec<DeletedPoView>,
    dns: Vec<DeletedDnView>,
    prev_href: String,
    next_href: String,
    po_tab_href: String,
    dn_tab_href: String,
    prev_disabled: bool,
    next_disabled: bool,
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    error: Option<String>,
) -> String {
    let is_po = tab == "purchase-order";
    let body = RecycleBinPage(RecycleBinPageProps {
        q,
        page,
        total,
        total_pages,
        is_po,
        pos,
        dns,
        prev_href,
        next_href,
        po_tab_href,
        dn_tab_href,
        prev_disabled,
        next_disabled,
        error,
    })
    .to_html();
    layout_view::render_workspace_page(
        "Recycle Bin - Sistem Surat Jalan",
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

    fn sample_po() -> DeletedPoView {
        DeletedPoView {
            id: "po-1".to_string(),
            po_number: "PO/001".to_string(),
            company_name: "PT Contoh".to_string(),
            delivery_note_count: 2,
            item_count: 5,
            deleted_by_username: "admin".to_string(),
            deleted_date: "01 Jan 2026 10.00".to_string(),
            deleted_age_days: 3,
        }
    }

    #[test]
    fn render_recycle_bin_po_tab_shows_rows_dialog_and_no_template_syntax() {
        let html = render_recycle_bin_page(
            "purchase-order".to_string(),
            "abc".to_string(),
            2,
            21,
            2,
            vec![sample_po()],
            vec![],
            "/recycle-bin?tab=purchase-order&q=abc&page=1".to_string(),
            "/recycle-bin?tab=purchase-order&q=abc&page=3".to_string(),
            "/recycle-bin?tab=purchase-order&q=abc&page=1".to_string(),
            "/recycle-bin?tab=delivery-note&q=abc&page=1".to_string(),
            false,
            true,
            "budi".to_string(),
            vec![],
            vec![],
            Some("Purchase Order tidak ditemukan di Recycle Bin.".to_string()),
        );
        assert!(html.contains("Purchase Order tidak ditemukan di Recycle Bin."), "missing error alert: {html}");
        assert!(html.contains(r#"name="q""#), "missing search field: {html}");
        assert!(html.contains("PO/001"), "missing po number: {html}");
        assert!(html.contains("/recycle-bin/purchase-order/po-1/restore"), "missing restore action: {html}");
        assert!(html.contains("/recycle-bin/purchase-order/po-1/permanent"), "missing permanent action: {html}");
        assert!(html.contains("3 hari"), "missing age label: {html}");
        assert!(html.contains("Halaman 2 dari 2"), "missing pagination text: {html}");
        assert!(html.contains(r#"name="acknowledgment""#), "missing acknowledgment field: {html}");
        assert!(html.contains(r#"name="phrase""#), "missing phrase field: {html}");
        assert!(html.contains(r#"name="identity""#), "missing identity field: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }

    #[test]
    fn render_recycle_bin_dn_tab_empty_shows_empty_state_and_no_template_syntax() {
        let html = render_recycle_bin_page(
            "delivery-note".to_string(),
            String::new(),
            1,
            0,
            0,
            vec![],
            vec![],
            "/recycle-bin?tab=delivery-note&page=0".to_string(),
            "/recycle-bin?tab=delivery-note&page=2".to_string(),
            "/recycle-bin?tab=purchase-order&page=1".to_string(),
            "/recycle-bin?tab=delivery-note&page=1".to_string(),
            true,
            true,
            "budi".to_string(),
            vec![],
            vec![],
            None,
        );
        assert!(html.contains("Tidak ada Surat Jalan di Recycle Bin"), "missing empty state: {html}");
        assert!(html.contains(r#"value="delivery-note""#), "missing tab filter field: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }
}
