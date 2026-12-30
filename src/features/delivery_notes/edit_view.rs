//! Leptos DN edit page (route `GET/POST /surat-jalan/{id}/edit`).
//! Port of `templates/delivery_notes/edit.html`; handler in `super`
//! delegates here. Form field names (`documentNumber`, `documentDate`,
//! `poNumber`, `recipientCompanyName`, `branchName`, `recipientName`,
//! `vehicleName`, `vehicleNumber`, `additionalPoNumber`, hidden
//! `updatedAt`, `destination`, `item_{idx}_*`) and the two submit buttons
//! (`Simpan Perubahan` / `Simpan & Lihat Preview`) unchanged — the
//! `destination` onclick toggle is kept verbatim.

use leptos::prelude::*;

use crate::features::layout::{layout_view, CrumbView, NavItemView};

const CSS: &str = r#"
.form-message{border-radius:12px;padding:12px 14px;font-size:.9rem;line-height:1.5}
.form-message-error{border:1px solid #f0c2c5;background:var(--danger-soft);color:var(--danger)}
.form-actions{display:flex;gap:10px;flex-wrap:wrap;align-items:center}
.brand-form-grid{display:grid;gap:16px}
@media(min-width:768px){.brand-form-grid{grid-template-columns:1fr 1fr}}
"#;

#[derive(Clone)]
pub struct DnEditData {
    pub id: String,
    pub document_number: String,
    pub document_date: String,
    pub recipient_company_name: String,
    pub branch_name: String,
    pub recipient_name: String,
    pub vehicle_name: String,
    pub vehicle_number: String,
    pub additional_po_number: String,
    pub updated_at_iso: String,
}

#[derive(Clone)]
pub struct DnEditItem {
    pub idx: usize,
    pub id: String,
    pub quantity: String,
    pub unit: String,
    pub display_product_name: String,
    pub description: String,
    pub sort_order: i64,
}

#[component]
pub fn DnEditPage(
    dn: DnEditData,
    po_number: String,
    items: Vec<DnEditItem>,
    error: Option<String>,
) -> impl IntoView {
    view! {
        <div class="brand-page">
            <p class="brand-eyebrow">"Edit Surat Jalan"</p>
            <h1>"Edit Data"</h1>
            {layout_view::ErrorAlert(layout_view::ErrorAlertProps { error })}
            <form method="post" action=format!("/surat-jalan/{}/edit", dn.id)>
                <input type="hidden" name="updatedAt" value=dn.updated_at_iso.clone() />
                <section class="editor-section">
                    <div class="editor-section-heading"><h2>"Informasi Surat"</h2><p>"Identitas dokumen dan tanggal pengiriman."</p></div>
                    <div class="brand-form-grid">
                        <div class="form-field">
                            <label for="documentNumber">"Nomor Surat Jalan"</label>
                            <input id="documentNumber" name="documentNumber" type="text" value=dn.document_number.clone() />
                        </div>
                        <div class="form-field">
                            <label for="documentDate">"Tanggal Surat Jalan"</label>
                            <input id="documentDate" name="documentDate" type="date" value=dn.document_date.clone() />
                        </div>
                        <div class="form-field">
                            <label for="poNumber">"Nomor PO"</label>
                            <input id="poNumber" name="poNumber" type="text" value=po_number required />
                        </div>
                    </div>
                </section>
                <section class="editor-section">
                    <div class="editor-section-heading"><h2>"Informasi Penerima"</h2><p>"Tujuan perusahaan, cabang, dan penerima barang."</p></div>
                    <div class="brand-form-grid">
                        <div class="form-field">
                            <label for="recipientCompanyName">"Perusahaan Penerima"</label>
                            <input id="recipientCompanyName" name="recipientCompanyName" type="text" value=dn.recipient_company_name.clone() required />
                        </div>
                        <div class="form-field">
                            <label for="branchName">"Nama Cabang"</label>
                            <input id="branchName" name="branchName" type="text" value=dn.branch_name.clone() required />
                        </div>
                        <div class="form-field">
                            <label for="recipientName">"Nama Penerima"</label>
                            <input id="recipientName" name="recipientName" type="text" value=dn.recipient_name.clone() />
                        </div>
                    </div>
                </section>
                <section class="editor-section">
                    <div class="editor-section-heading"><h2>"Informasi Pengiriman"</h2><p>"Data kendaraan dan nomor PO tambahan bersifat opsional."</p></div>
                    <div class="brand-form-grid">
                        <div class="form-field">
                            <label for="vehicleName">"Kendaraan"</label>
                            <input id="vehicleName" name="vehicleName" type="text" value=dn.vehicle_name.clone() />
                        </div>
                        <div class="form-field">
                            <label for="vehicleNumber">"Nomor Kendaraan"</label>
                            <input id="vehicleNumber" name="vehicleNumber" type="text" value=dn.vehicle_number.clone() />
                        </div>
                        <div class="form-field">
                            <label for="additionalPoNumber">"Nomor PO Tambahan"</label>
                            <input id="additionalPoNumber" name="additionalPoNumber" type="text" value=dn.additional_po_number.clone() />
                        </div>
                    </div>
                </section>
                <section class="editor-section">
                    <div class="editor-section-heading"><h2>"Daftar Barang"</h2><p>"Atur isi dan urutan barang pada dokumen."</p></div>
                    <table class="brand-table">
                        <tbody>
                            {items.into_iter().map(|item| {
                                let n = item.idx + 1;
                                view! {
                                    <tr>
                                        <td>{n}<input type="hidden" name=format!("item_{}_id", item.idx) value=item.id.clone() /><input type="hidden" name=format!("item_{}_sort_order", item.idx) value=item.sort_order.to_string() /></td>
                                        <td><input aria-label=format!("Kuantitas barang {}", n) type="number" step="0.001" required name=format!("item_{}_quantity", item.idx) value=item.quantity.clone() /></td>
                                        <td><input aria-label=format!("Satuan barang {}", n) type="text" name=format!("item_{}_unit", item.idx) value=item.unit.clone() /></td>
                                        <td><input aria-label=format!("Nama barang {}", n) type="text" required name=format!("item_{}_name", item.idx) value=item.display_product_name.clone() /></td>
                                        <td><input aria-label=format!("Keterangan barang {}", n) type="text" name=format!("item_{}_description", item.idx) value=item.description.clone() /></td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </section>
                <div class="form-actions">
                    <a class="brand-secondary-button" href=format!("/surat-jalan/{}", dn.id)>"Batal"</a>
                    <input type="hidden" name="destination" value="detail" id="destination-detail" />
                    <button type="submit" class="brand-primary-button" onclick="document.getElementById('destination-detail').value='detail'">"Simpan Perubahan"</button>
                    <button type="submit" class="brand-secondary-button" onclick="document.getElementById('destination-detail').value='preview'">"Simpan & Lihat Preview"</button>
                </div>
            </form>
        </div>
    }
}

/// Full HTML document for `GET /surat-jalan/{id}/edit` (and error re-renders
/// via the `?error=` redirect from failed POST).
pub fn render_dn_edit_page(
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    dn: DnEditData,
    po_number: String,
    items: Vec<DnEditItem>,
    error: Option<String>,
) -> String {
    let body = DnEditPage(DnEditPageProps {
        dn,
        po_number,
        items,
        error,
    })
    .to_html();
    layout_view::render_workspace_page(
        "Surat Jalan - Edit",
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
    fn render_dn_edit_page_with_error_has_fields_alert_destination_and_no_template_syntax() {
        let html = render_dn_edit_page(
            "budi".to_string(),
            vec![],
            vec![],
            DnEditData {
                id: "dn-1".to_string(),
                document_number: "SJ-1".to_string(),
                document_date: "2026-01-01".to_string(),
                recipient_company_name: "PT Penerima".to_string(),
                branch_name: "Bandung".to_string(),
                recipient_name: String::new(),
                vehicle_name: String::new(),
                vehicle_number: String::new(),
                additional_po_number: String::new(),
                updated_at_iso: "2026-01-01T00:00:00Z".to_string(),
            },
            "PO-001".to_string(),
            vec![DnEditItem {
                idx: 0,
                id: "item-1".to_string(),
                quantity: "2".to_string(),
                unit: "PCS".to_string(),
                display_product_name: "Barang A".to_string(),
                description: String::new(),
                sort_order: 1,
            }],
            Some("Nomor PO wajib diisi.".to_string()),
        );
        assert!(html.contains("Nomor PO wajib diisi."), "missing error alert: {html}");
        assert!(html.contains(r#"name="documentNumber""#), "missing field: {html}");
        assert!(html.contains(r#"name="item_0_quantity""#), "missing item field: {html}");
        assert!(html.contains(r#"name="destination""#), "missing destination field: {html}");
        assert!(html.contains("Simpan &amp; Lihat Preview"), "missing preview submit: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }
}
