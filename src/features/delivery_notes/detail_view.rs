//! Leptos DN detail page (route `GET /surat-jalan/{id}`).
//! Port of `templates/delivery_notes/detail.html`; handler in `super`
//! delegates here. Field labels, Indonesian copy, empty-items text
//! (`Data tidak ditemukan`) and `default("-", true)` fallbacks mirror the
//! old template exactly.

use leptos::prelude::*;

use crate::features::layout::{layout_view, CrumbView, NavItemView};

const CSS: &str = r#"
.detail-information-grid{display:grid;gap:12px}
@media(min-width:768px){.detail-information-grid{grid-template-columns:1fr 1fr 1fr}}
.audit-grid{display:grid;gap:12px}
@media(min-width:768px){.audit-grid{grid-template-columns:1fr 1fr 1fr}}
"#;

#[derive(Clone)]
pub struct DnDetailData {
    pub id: String,
    pub purchase_order_id: String,
    pub unique_code: String,
    pub document_number: Option<String>,
    pub document_date_label: Option<String>,
    pub recipient_company_name: String,
    pub branch_name: String,
    pub vehicle_name: Option<String>,
    pub vehicle_number: Option<String>,
    pub additional_po_number: Option<String>,
    pub recipient_name: Option<String>,
    pub print_status_class: String,
    pub print_status_label: String,
    pub created_at_label: String,
    pub updated_at_label: String,
    pub first_printed_at_label: Option<String>,
    pub last_printed_at_label: Option<String>,
    pub print_count: i64,
}

#[derive(Clone)]
pub struct DnDetailPo {
    pub company_code: String,
    pub po_number: String,
}

#[derive(Clone)]
pub struct DnDetailItem {
    pub quantity: String,
    pub unit: Option<String>,
    pub display_product_name: String,
    pub description: Option<String>,
}

fn dash_or(v: &Option<String>, fallback: &str) -> String {
    match v {
        Some(s) if !s.trim().is_empty() => s.clone(),
        _ => fallback.to_string(),
    }
}

#[component]
pub fn DnDetailPage(
    dn: DnDetailData,
    po: DnDetailPo,
    items: Vec<DnDetailItem>,
) -> impl IntoView {
    let has_items = !items.is_empty();
    view! {
        <div class="brand-page">
            <a class="detail-back-link" href=format!("/po/{}", dn.purchase_order_id)>"Kembali ke PO"</a>
            <p class="brand-eyebrow">{format!("{} · Surat Jalan", dn.unique_code)}</p>
            <h1 id="page-title">"Detail Surat Jalan"</h1>
            <a class="brand-secondary-button" href=format!("/surat-jalan/{}/edit", dn.id)>"Edit Data"</a>
            <a class="brand-secondary-button" href=format!("/surat-jalan/{}/preview", dn.id)>"Lihat Preview"</a>
            <a class="brand-primary-button" href=format!("/api/delivery-notes/{}/pdf", dn.id)>"Download PDF"</a>
            <section class="brand-card detail-information-card">
                <div class="brand-section-heading"><h2>"Informasi Utama"</h2><p>"Data surat jalan yang akan dicetak."</p></div>
                <dl class="detail-information-grid">
                    <div><dt>"Kode Unik"</dt><dd>{dn.unique_code.clone()}</dd></div>
                    <div><dt>"Nomor Surat Jalan"</dt><dd>{dash_or(&dn.document_number, "-")}</dd></div>
                    <div><dt>"Tanggal Surat Jalan"</dt><dd>{dash_or(&dn.document_date_label, "-")}</dd></div>
                    <div><dt>"Nama Cabang"</dt><dd>{dn.branch_name.clone()}</dd></div>
                    <div><dt>"Perusahaan Penerima"</dt><dd>{dn.recipient_company_name.clone()}</dd></div>
                    <div><dt>"Kode Perusahaan"</dt><dd>{po.company_code.clone()}</dd></div>
                    <div><dt>"Nomor PO"</dt><dd>{po.po_number.clone()}</dd></div>
                    <div><dt>"Kendaraan"</dt><dd>{dash_or(&dn.vehicle_name, "-")}</dd></div>
                    <div><dt>"Nomor Kendaraan"</dt><dd>{dash_or(&dn.vehicle_number, "-")}</dd></div>
                    <div><dt>"Nomor PO Tambahan"</dt><dd>{dash_or(&dn.additional_po_number, "-")}</dd></div>
                    <div><dt>"Nama Penerima"</dt><dd>{dash_or(&dn.recipient_name, "-")}</dd></div>
                </dl>
            </section>
            <section class="brand-card detail-items-card">
                <div class="brand-section-heading"><h2>"Daftar Barang"</h2></div>
                {if has_items {
                    view! {
                        <div class="brand-table-wrap">
                            <table class="brand-table detail-items-table">
                                <thead><tr><th>"Kuantitas"</th><th>"Satuan"</th><th>"Nama Barang"</th><th>"Keterangan"</th></tr></thead>
                                <tbody>
                                    {items.into_iter().map(|item| view! {
                                        <tr><td>{item.quantity.clone()}</td><td>{dash_or(&item.unit, "-")}</td><td>{item.display_product_name.clone()}</td><td>{dash_or(&item.description, "-")}</td></tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any()
                } else {
                    view! { <p>"Data tidak ditemukan"</p> }.into_any()
                }}
            </section>
            <section class="brand-card audit-card">
                <div class="brand-section-heading">
                    <div><h2>"Audit & Status Cetak"</h2><p>"Riwayat dokumen tersimpan oleh sistem."</p></div>
                    <span class="list-icon" aria-hidden="true"></span>
                </div>
                <dl class="audit-grid">
                    <div><dt>"Dibuat pada"</dt><dd>{dn.created_at_label.clone()}</dd></div>
                    <div><dt>"Terakhir diperbarui"</dt><dd>{dn.updated_at_label.clone()}</dd></div>
                    <div><dt>"Status Cetak"</dt><dd><span class=dn.print_status_class.clone()>{dn.print_status_label.clone()}</span></dd></div>
                    <div><dt>"Pertama dicetak"</dt><dd>{dash_or(&dn.first_printed_at_label, "Belum pernah dicetak")}</dd></div>
                    <div><dt>"Terakhir dicetak"</dt><dd>{dash_or(&dn.last_printed_at_label, "-")}</dd></div>
                    <div><dt>"Jumlah cetak"</dt><dd>{dn.print_count}</dd></div>
                </dl>
            </section>
        </div>
    }
}

/// Full HTML document for `GET /surat-jalan/{id}`.
pub fn render_dn_detail_page(
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    dn: DnDetailData,
    po: DnDetailPo,
    items: Vec<DnDetailItem>,
) -> String {
    let body = DnDetailPage(DnDetailPageProps { dn, po, items }).to_html();
    layout_view::render_workspace_page(
        "Surat Jalan - Detail",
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
    fn render_dn_detail_page_empty_items_shows_not_found_and_no_template_syntax() {
        let dn = DnDetailData {
            id: "dn-1".to_string(),
            purchase_order_id: "po-1".to_string(),
            unique_code: "SJ-001".to_string(),
            document_number: None,
            document_date_label: None,
            recipient_company_name: "PT Penerima".to_string(),
            branch_name: "Bandung".to_string(),
            vehicle_name: None,
            vehicle_number: None,
            additional_po_number: None,
            recipient_name: None,
            print_status_class: "badge-neutral".to_string(),
            print_status_label: "Belum Dicetak".to_string(),
            created_at_label: "1 Jan 2026".to_string(),
            updated_at_label: "1 Jan 2026".to_string(),
            first_printed_at_label: None,
            last_printed_at_label: None,
            print_count: 0,
        };
        let html = render_dn_detail_page(
            "budi".to_string(),
            vec![],
            vec![],
            dn,
            DnDetailPo {
                company_code: "C01".to_string(),
                po_number: "PO-001".to_string(),
            },
            vec![],
        );
        assert!(html.contains("Data tidak ditemukan"), "missing items empty-state: {html}");
        assert!(html.contains("Kode Unik"), "missing label: {html}");
        assert!(html.contains("Belum pernah dicetak"), "missing first-printed fallback: {html}");
        assert!(html.contains(r#"href="/surat-jalan/dn-1/edit""#), "missing edit link: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }
}
