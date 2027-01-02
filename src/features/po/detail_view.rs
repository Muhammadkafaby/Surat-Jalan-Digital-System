//! Leptos PO detail page (route `GET /po/{id}`).
//! Port of `templates/po/detail.html`; handler in `super` delegates here.
//! Query `q`/`status`/`page`/`limit`, delete form fields
//! (`id`/`expectedUpdatedAt`/`confirmationPoNumber`/`acknowledgment`/
//! `deletionReason`) and pagination hrefs unchanged.

use leptos::prelude::*;

use crate::features::layout::{layout_view, CrumbView, NavItemView};

const CSS: &str = r#"
.form-message{border-radius:12px;padding:12px 14px;font-size:.9rem;line-height:1.5}
.form-message-error{border:1px solid #f0c2c5;background:var(--danger-soft);color:var(--danger)}
.brand-empty-state{text-align:center;padding:32px 16px}
.pagination{display:flex;gap:12px;align-items:center;justify-content:space-between;margin-top:16px}
.pagination-controls{display:flex;gap:8px}
"#;

#[derive(Clone)]
pub struct PoDetailData {
    pub id: String,
    pub po_number: String,
    pub company_code: String,
    pub period: Option<String>,
    pub dn_count: i64,
    pub updated_at_iso: String,
}

#[derive(Clone)]
pub struct PoDetailStats {
    pub status: String,
    pub total_count: i64,
    pub printed_count: i64,
    pub not_printed_count: i64,
    pub total_item_count: i64,
    pub printed_percentage: String,
    pub not_printed_percentage: String,
}

#[derive(Clone)]
pub struct PoDetailDn {
    pub id: String,
    pub unique_code: String,
    pub document_number: Option<String>,
    pub branch_name: String,
    pub item_count: i64,
    pub print_status_class: String,
    pub print_status_label: String,
    pub updated_at_label: String,
}

fn dash_or(v: &Option<String>, fallback: &str) -> String {
    match v {
        Some(s) if !s.trim().is_empty() => s.clone(),
        _ => fallback.to_string(),
    }
}

#[component]
pub fn PoDetailPage(
    po: PoDetailData,
    stats: PoDetailStats,
    q: String,
    status: String,
    delivery_notes: Vec<PoDetailDn>,
    page: i64,
    limit: i64,
    total_pages: i64,
    error: Option<String>,
) -> impl IntoView {
    let has_dns = !delivery_notes.is_empty();
    let has_prev = page > 1;
    let has_next = page < total_pages;
    let prev_href = format!(
        "/po/{}?page={}&limit={}&q={}&status={}",
        po.id,
        page - 1,
        limit,
        urlenc(&q),
        urlenc(&status)
    );
    let next_href = format!(
        "/po/{}?page={}&limit={}&q={}&status={}",
        po.id,
        page + 1,
        limit,
        urlenc(&q),
        urlenc(&status)
    );
    let q_val = q.clone();
    let po_id = po.id.clone();
    let po_number_label = po.po_number.clone();
    let dn_count = po.dn_count;
    view! {
        <div class="brand-page po-detail-page">
            <a class="detail-back-link" href="/po">"Kembali ke Data PO"</a>
            <div class="brand-page-header po-detail-header">
                <div class="po-detail-title">
                    <span class="po-detail-title-icon" aria-hidden="true">"PO"</span>
                    <div>
                        <p class="brand-eyebrow">{format!("{} · Detail Purchase Order", po.company_code)}</p>
                        <h1>{po.po_number.clone()}</h1>
                    </div>
                </div>
                <a class="brand-secondary-button" href=format!("/po/{}/edit", po.id)>"Edit PO"</a>
            </div>
            {layout_view::ErrorAlert(layout_view::ErrorAlertProps { error })}
            <section class="brand-card">
                <div class="brand-section-heading">
                    <div><h2>"Ringkasan Pencetakan"</h2><p>"Status seluruh Surat Jalan pada PO ini."</p></div>
                    <span class="brand-status-neutral">{stats.status.clone()}</span>
                </div>
                <div class="po-summary-grid">
                    <div class="po-stat" data-tone="neutral"><span class="po-stat-icon" aria-hidden="true">"SJ"</span><span class="po-stat-label">"Total SJ"</span><strong>{stats.total_count}</strong></div>
                    <div class="po-stat" data-tone="success"><span class="po-stat-icon" aria-hidden="true">"✓"</span><span class="po-stat-label">"Sudah Dicetak"</span><strong>{stats.printed_count}</strong><small>{format!("{}% dari total", stats.printed_percentage)}</small></div>
                    <div class="po-stat" data-tone="warning"><span class="po-stat-icon" aria-hidden="true">"!"</span><span class="po-stat-label">"Belum Dicetak"</span><strong>{stats.not_printed_count}</strong><small>{format!("{}% dari total", stats.not_printed_percentage)}</small></div>
                    <div class="po-stat" data-tone="neutral"><span class="po-stat-icon" aria-hidden="true">"IT"</span><span class="po-stat-label">"Total Item"</span><strong>{stats.total_item_count}</strong></div>
                </div>
                <div class="po-summary-progress">
                    <div class="po-summary-progress-head"><span>"Progres Keseluruhan"</span><strong>{format!("{}%", stats.printed_percentage)}</strong></div>
                    <div class="po-summary-progress-track">
                    <div class="brand-progress" role="progressbar" aria-valuenow=stats.printed_percentage.clone() aria-valuemin="0" aria-valuemax="100">
                        <div class="brand-progress-fill" style=format!("width: {}%", stats.printed_percentage) />
                    </div>
                    </div>
                    <div class="po-summary-progress-legend"><span>"Tercetak"</span><span>{format!("{} dari {} SJ", stats.printed_count, stats.total_count)}</span></div>
                </div>
            </section>
            <section class="brand-card po-notes-card">
                <div class="po-notes-toolbar">
                    <div class="brand-section-heading">
                        <div><h2>{format!("Surat Jalan ({})", dn_count)}</h2><p>"Cari dan kelola Surat Jalan dalam PO ini."</p></div>
                    </div>
                    <form class="po-detail-filter" method="get" action=format!("/po/{}", po.id)>
                        <div class="form-field po-filter-search">
                            <label for="po-dn-search">"Pencarian"</label>
                            <input id="po-dn-search" type="text" name="q" placeholder="Cari cabang, nomor PO, perusahaan, atau kode unik" value=q_val.clone() />
                        </div>
                        <div class="form-field po-filter-status">
                            <label for="po-dn-status">"Status cetak"</label>
                            <select id="po-dn-status" name="status">
                                <option value="all">"Semua"</option>
                                <option value="not-printed">"Belum Dicetak"</option>
                                <option value="printed">"Sudah Dicetak"</option>
                            </select>
                        </div>
                        <button type="submit" class="brand-primary-button po-filter-submit">"Cari"</button>
                    </form>
                </div>
                {if has_dns {
                    view! {
                        <div class="brand-table-wrap">
                            <table class="brand-table delivery-note-list-table">
                                <thead><tr><th scope="col">"Kode Unik"</th><th scope="col">"Nomor Surat Jalan"</th><th scope="col">"Cabang"</th><th scope="col">"Status"</th><th scope="col">"Diperbarui"</th><th scope="col"><span class="sr-only">"Aksi"</span></th></tr></thead>
                                <tbody>
                                    {delivery_notes.into_iter().map(|dn| view! {
                                        <tr>
                                            <td>{dn.unique_code.clone()}</td>
                                            <td>{dash_or(&dn.document_number, "-")}</td>
                                            <td><span class="dn-branch">{dn.branch_name.clone()}</span><span class="dn-branch-meta">{format!("{} barang", dn.item_count)}</span></td>
                                            <td><span class=dn.print_status_class.clone()>{dn.print_status_label.clone()}</span></td>
                                            <td class="dn-updated">{dn.updated_at_label.clone()}</td>
                                            <td>
                                                <div class="po-row-actions">
                                                    <a class="po-icon-action" href=format!("/surat-jalan/{}/preview", dn.id) title="Preview" aria-label="Preview Surat Jalan">"Lihat"</a>
                                                    <a class="po-icon-action po-icon-action-primary" href=format!("/surat-jalan/{}", dn.id) title="Buka" aria-label="Buka Surat Jalan">"Buka"</a>
                                                </div>
                                            </td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="brand-empty-state">
                            <h3>"Data tidak ditemukan"</h3>
                            <p>"Tidak ada surat jalan yang cocok dengan pencarian Anda."</p>
                        </div>
                    }.into_any()
                }}
                <nav class="pagination" aria-label="Pagination">
                    <p>{format!("Halaman {} dari {}", page, total_pages)}</p>
                    <div class="pagination-controls">
                        {if has_prev {
                            view! { <a class="brand-secondary-button" href=prev_href>"Sebelumnya"</a> }.into_any()
                        } else {
                            view! { <span class="brand-secondary-button is-disabled" aria-disabled="true">"Sebelumnya"</span> }.into_any()
                        }}
                        {if has_next {
                            view! { <a class="brand-secondary-button" href=next_href>"Selanjutnya"</a> }.into_any()
                        } else {
                            view! { <span class="brand-secondary-button is-disabled" aria-disabled="true">"Selanjutnya"</span> }.into_any()
                        }}
                    </div>
                </nav>
            </section>
            <section class="brand-card po-danger-zone">
                <div class="po-danger-head">
                    <span class="po-danger-icon" aria-hidden="true">"!"</span>
                    <div>
                        <h2>"Hapus Data PO"</h2>
                        <p>"Tindakan permanen. Hapus seluruh data PO, surat jalan, dan barang di dalamnya."</p>
                    </div>
                </div>
                <form method="post" action="/po/delete" class="delete-form">
                    <input type="hidden" name="id" value=po_id.clone() />
                    <input type="hidden" name="expectedUpdatedAt" value=po.updated_at_iso.clone() />
                    <div class="form-field">
                        <label for="confirmationPoNumber">{format!("Ketik nomor PO berikut untuk melanjutkan: {}", po_number_label)}</label>
                        <input class="input" id="confirmationPoNumber" name="confirmationPoNumber" type="text" placeholder="Masukkan nomor PO secara persis" autocomplete="off" required />
                    </div>
                    <label class="delete-acknowledgment">
                        <input type="checkbox" name="acknowledgment" value="true" />
                        <span>"Saya memahami seluruh data PO akan dihapus secara permanen."</span>
                    </label>
                    <div class="form-field">
                        <label for="deletionReason">"Alasan penghapusan (opsional)"</label>
                        <input class="input" id="deletionReason" name="deletionReason" type="text" />
                    </div>
                    <div class="delete-form-actions">
                        <a class="brand-secondary-button" href="/po">"Batal"</a>
                        <button type="submit" class="brand-danger-button">"Hapus Data PO"</button>
                    </div>
                </form>
            </section>
        </div>
    }
}

fn urlenc(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Full HTML document for `GET /po/{id}`.
pub fn render_po_detail_page(
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    po: PoDetailData,
    stats: PoDetailStats,
    q: String,
    status: String,
    delivery_notes: Vec<PoDetailDn>,
    page: i64,
    limit: i64,
    total_pages: i64,
    error: Option<String>,
) -> String {
    let body = PoDetailPage(PoDetailPageProps {
        po,
        stats,
        q,
        status,
        delivery_notes,
        page,
        limit,
        total_pages,
        error,
    })
    .to_html();
    layout_view::render_workspace_page(
        "Detail PO - Sistem Surat Jalan",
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

    fn sample() -> (PoDetailData, PoDetailStats) {
        (
            PoDetailData {
                id: "po-1".to_string(),
                po_number: "PO-001".to_string(),
                company_code: "C01".to_string(),
                period: None,
                dn_count: 0,
                updated_at_iso: "2026-01-01T00:00:00Z".to_string(),
            },
            PoDetailStats {
                status: "Kosong".to_string(),
                total_count: 0,
                printed_count: 0,
                not_printed_count: 0,
                total_item_count: 0,
                printed_percentage: "0".to_string(),
                not_printed_percentage: "0".to_string(),
            },
        )
    }

    #[test]
    fn render_po_detail_page_empty_shows_empty_state_delete_form_and_no_template_syntax() {
        let (po, stats) = sample();
        let html = render_po_detail_page(
            "budi".to_string(),
            vec![],
            vec![],
            po,
            stats,
            String::new(),
            "all".to_string(),
            vec![],
            2,
            20,
            3,
            Some("Nomor PO tidak cocok.".to_string()),
        );
        assert!(html.contains("Nomor PO tidak cocok."), "missing error alert: {html}");
        assert!(html.contains("Data tidak ditemukan"), "missing empty-state: {html}");
        assert!(html.contains(r#"name="confirmationPoNumber""#), "missing delete field: {html}");
        assert!(html.contains(r#"name="expectedUpdatedAt""#), "missing hidden field: {html}");
        assert!(html.contains("page=1"), "missing prev href: {html}");
        assert!(html.contains("page=3"), "missing next href: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }
}
