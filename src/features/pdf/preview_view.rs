//! Leptos preview page (route `GET /surat-jalan/{id}/preview`).
//! Port of `templates/preview/page.html` (UI shell only). The printed
//! document fragment (`templates/pdf/document.html`, batch no.7) stays
//! minijinja and is passed in pre-rendered as `document_html`; paper
//! resolution, `doc.print_css` and `css_style` are unchanged. Print uses
//! the inline script below (`window.print()` + Ctrl/Cmd+P guard), same as
//! the old template `{% block scripts %}`.
use leptos::prelude::*;

use crate::features::layout::{layout_view, CrumbView, NavItemView};

use super::document::AuditView;

/// Browser print/clipboard handler, verbatim from the old template script
/// block (template lines 188-197). Rendered via `inner_html` on `<script>`
/// so it reaches the page byte-for-byte.
const PRINT_JS: &str = r#"var btn = document.getElementById("preview-print-button");
if (btn) { btn.addEventListener("click", function () { window.print(); }); }
document.addEventListener("keydown", function (event) {
  var tag = (event.target && event.target.tagName || "").toLowerCase();
  if (tag === "input" || tag === "textarea" || tag === "select" || (event.target && event.target.isContentEditable)) { return; }
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") {
    event.preventDefault();
    window.print();
  }
});"#;

#[derive(Clone)]
pub struct PaperOptionView {
    pub value: String,
    pub label: String,
}

/// Everything the preview shell needs besides the workspace chrome.
/// `doc` fields are copied by the handler from `DocumentView`;
/// `document_html` is the minijinja-rendered `pdf/document.html` fragment.
#[derive(Clone)]
pub struct PreviewPageData {
    pub branch_name: String,
    pub po_number: String,
    pub paper_profile_id: String,
    pub paper_label: String,
    pub paper_width_mm: f64,
    pub paper_height_mm: f64,
    pub page_count: usize,
    pub print_css: String,
    pub audit: AuditView,
    pub has_been_downloaded: bool,
    pub delivery_note_id: String,
    pub purchase_order_id: String,
    pub paper: String,
    pub orientation: String,
    pub width: String,
    pub height: String,
    pub margin: String,
    pub paper_options: Vec<PaperOptionView>,
    pub resolution_errors: Vec<String>,
    pub resolution_warnings: Vec<String>,
    pub default_label: String,
    pub is_half_folio: bool,
    pub is_custom: bool,
    pub dn_updated_at_iso: String,
    pub css_style: String,
    pub document_html: String,
}

/// Formats a paper dimension like the handler's `fmt_input`
/// (`210.0` -> `210`, `250.5` -> `250.5`).
fn fmt_mm(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

#[component]
fn PreviewPage(data: PreviewPageData) -> impl IntoView {
    let PreviewPageData {
        branch_name,
        po_number,
        paper_profile_id,
        paper_label,
        paper_width_mm,
        paper_height_mm,
        page_count,
        print_css: _,
        audit,
        has_been_downloaded,
        delivery_note_id,
        purchase_order_id,
        paper,
        orientation,
        width,
        height,
        margin,
        paper_options,
        resolution_errors,
        resolution_warnings,
        default_label,
        is_half_folio,
        is_custom,
        dn_updated_at_iso,
        css_style,
        document_html,
    } = data;
    let has_errors = !resolution_errors.is_empty();
    let has_warnings = !resolution_warnings.is_empty();
    let dims = format!(
        "{} × {} mm",
        fmt_mm(paper_width_mm),
        fmt_mm(paper_height_mm)
    );
    let active_line = format!(
        "Preview aktif: {paper_label}, {dims} · {page_count} halaman."
    );
    let summary_line = format!("{dims} · Scale preview 100%");
    let safe_profile_line =
        format!("Preview dan Ctrl + P sementara menggunakan profil aman {default_label}.");
    let status_badge_class = if audit.is_printed {
        "statusBadge statusPrinted"
    } else {
        "statusBadge statusNotPrinted"
    };
    let status_aria = format!("Status cetak: {}", audit.status_label);
    let print_count_label = format!("{} kali", audit.print_count);
    let preview_href = format!("/surat-jalan/{delivery_note_id}/preview");
    let po_href = format!("/po/{purchase_order_id}");
    let detail_href = format!("/surat-jalan/{delivery_note_id}");
    let edit_href = format!("/surat-jalan/{delivery_note_id}/edit");
    let download_href = {
        let mut href = format!(
            "/api/delivery-notes/{delivery_note_id}/pdf?paper={paper}&orientation={orientation}"
        );
        if is_custom {
            href.push_str(&format!("&width={width}&height={height}&margin={margin}"));
        }
        href
    };
    let confirm_action = format!("/surat-jalan/{delivery_note_id}/confirm-printed");
    let download_label = if has_been_downloaded {
        "Download PDF (sudah pernah diunduh)"
    } else {
        "Download PDF"
    };
    let orientation_disabled = if is_half_folio { Some("") } else { None };
    let print_disabled = if has_errors { Some("") } else { None };
    let portrait_selected = if orientation == "PORTRAIT" {
        Some("")
    } else {
        None
    };
    let landscape_selected = if orientation == "LANDSCAPE" {
        Some("")
    } else {
        None
    };
    view! {
        <div class="previewPage" data-active-paper-profile=paper_profile_id style=css_style>
            <div class="previewChrome">
                <nav aria-label="Breadcrumb" class="breadcrumb">
                    <a href="/dashboard">"Dashboard"</a>
                    <span>"/"</span>
                    <a href="/po">"Data PO"</a>
                    <span>"/"</span>
                    <a href=po_href>{po_number}</a>
                    <span>"/"</span>
                    <a href=detail_href.clone()>{branch_name.clone()}</a>
                    <span>"/"</span>
                    <span aria-current="page">"Preview"</span>
                </nav>
                <section class="previewHeading">
                    <div>
                        <p class="previewEyebrow">"Preview Surat Jalan"</p>
                        <h1>{branch_name}</h1>
                        <p>{active_line}</p>
                    </div>
                    <span aria-label=status_aria.clone() class=status_badge_class>
                        {audit.status_label.clone()}
                    </span>
                </section>
                <section aria-labelledby="paper-settings-title" class="paperSettings">
                    <div class="paperSettingsHeading">
                        <div>
                            <p class="previewEyebrow">"Pengaturan preview"</p>
                            <h2 id="paper-settings-title">"Pengaturan Kertas"</h2>
                            <p>
                                "Berlaku hanya untuk sesi preview dan cetak aktif. Data Surat Jalan tidak berubah."
                            </p>
                        </div>
                        <a class="brand-secondary-button" href=preview_href>"Kembalikan Default"</a>
                    </div>
                    <form method="get" action=detail_href.clone()>
                        <div class="paperControls">
                            <label class="paperControl">
                                <span>"Ukuran kertas"</span>
                                <select name="paper">
                                    {paper_options.into_iter().map(|opt| {
                                        let selected = if opt.value == paper { Some("") } else { None };
                                        view! {
                                            <option value=opt.value.clone() selected=selected>{opt.label.clone()}</option>
                                        }
                                    }).collect_view()}
                                </select>
                            </label>
                            <label class="paperControl">
                                <span>"Orientasi"</span>
                                <select name="orientation" disabled=orientation_disabled>
                                    <option value="PORTRAIT" selected=portrait_selected>"Portrait"</option>
                                    <option value="LANDSCAPE" selected=landscape_selected>"Landscape"</option>
                                </select>
                            </label>
                            <div class="activePaperSummary">
                                <div>
                                    <span>"Profil aktif"</span>
                                    <strong>{paper_label}</strong>
                                    <small>{summary_line}</small>
                                </div>
                                {is_half_folio.then(|| view! { <em>"Format Utama"</em> })}
                            </div>
                        </div>
                        {if is_custom {
                            view! {
                                <div class="customPaperControls">
                                    <label class="paperControl">
                                        <span>"Lebar (mm)"</span>
                                        <input inputmode="decimal" min="0" name="width" step="0.1" type="number" value=width />
                                    </label>
                                    <label class="paperControl">
                                        <span>"Tinggi (mm)"</span>
                                        <input inputmode="decimal" min="0" name="height" step="0.1" type="number" value=height />
                                    </label>
                                    <label class="paperControl">
                                        <span>"Margin internal (mm)"</span>
                                        <input inputmode="decimal" min="0" name="margin" step="0.1" type="number" value=margin />
                                    </label>
                                </div>
                            }.into_any()
                        } else {
                            view! {}.into_any()
                        }}
                        <button class="brand-primary-button" type="submit">"Terapkan"</button>
                    </form>
                    {if has_errors {
                        view! {
                            <div class="paperError" role="alert">
                                <strong>"Ukuran custom belum dapat digunakan."</strong>
                                <ul>
                                    {resolution_errors.into_iter().map(|message| view! { <li>{message}</li> }).collect_view()}
                                </ul>
                                <p>{safe_profile_line}</p>
                            </div>
                        }.into_any()
                    } else {
                        view! {}.into_any()
                    }}
                    {if has_warnings {
                        view! {
                            <div class="paperWarning" role="status">
                                {resolution_warnings.into_iter().map(|message| view! { <p>{message}</p> }).collect_view()}
                            </div>
                        }.into_any()
                    } else {
                        view! {}.into_any()
                    }}
                </section>
                <section class="previewToolbar">
                    <div class="toolbarActions">
                        <a class="brand-secondary-button" href=detail_href>"Kembali ke Detail"</a>
                        <a class="brand-secondary-button" href=edit_href>"Edit Data"</a>
                        {if has_errors {
                            view! {}.into_any()
                        } else {
                            view! {
                                <a class="brand-secondary-button" href=download_href>{download_label}</a>
                            }.into_any()
                        }}
                        <button class="brand-primary-button" disabled=print_disabled id="preview-print-button" type="button">"Cetak"</button>
                    </div>
                    <p class="toolbarHint">
                        "Pilih ukuran printer yang sama dengan profil aplikasi, gunakan Scale 100%/Actual Size, Margin None, dan matikan Headers and Footers. Jangan gunakan Fit to Page."
                    </p>
                </section>
                <section class="auditPanel" aria-label="Audit cetak">
                    <div>
                        <span>"Pertama dicetak"</span>
                        <strong>{audit.first_printed_label.clone()}</strong>
                    </div>
                    <div>
                        <span>"Terakhir dicetak"</span>
                        <strong>{audit.last_printed_label.clone()}</strong>
                    </div>
                    <div>
                        <span>"Jumlah cetak"</span>
                        <strong>{print_count_label}</strong>
                    </div>
                    {if audit.edited_after_print {
                        view! {
                            <p class="auditWarning" role="status">
                                "Data telah diubah setelah dicetak. Cetak ulang untuk memperbarui dokumen."
                            </p>
                        }.into_any()
                    } else {
                        view! {}.into_any()
                    }}
                    <form method="post" action=confirm_action>
                        <input type="hidden" name="expectedUpdatedAt" value=dn_updated_at_iso />
                        <button type="submit" class="brand-primary-button">"Konfirmasi Sudah Dicetak"</button>
                    </form>
                </section>
            </div>
            <div class="previewViewport">
                <div class="previewScaleFrame" data-preview-scale="1">
                    <div class="previewScaleContent" inner_html=document_html></div>
                </div>
            </div>
            <script inner_html=PRINT_JS></script>
        </div>
    }
}

/// Full HTML document for `GET /surat-jalan/{id}/preview`.
///
/// Head extras the shared shell cannot carry (delivery-note stylesheet +
/// the profile's `@page` print CSS from `doc.print_css`) are spliced in
/// before `</head>`, mirroring the old `base.html` + head-block order.
/// Page-specific preview classes live in `delivery-note-template.css`.
pub fn render_preview_page(
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    data: PreviewPageData,
) -> String {
    let print_css = data.print_css.clone();
    let body = PreviewPage(PreviewPageProps { data }).to_html();
    let html = layout_view::render_workspace_page(
        "Preview Surat Jalan",
        "",
        user_name,
        nav_items,
        breadcrumbs,
        body,
    );
    let head_extra = format!(
        "<link rel=\"stylesheet\" href=\"/static/delivery-note-template.css\"/><style>{print_css}</style>"
    );
    html.replacen("</head>", &format!("{head_extra}</head>"), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_data(resolution_errors: Vec<String>) -> PreviewPageData {
        PreviewPageData {
            branch_name: "Cianjur".to_string(),
            po_number: "PO-1".to_string(),
            paper_profile_id: "CUSTOM".to_string(),
            paper_label: "Custom 250 × 180 mm — Landscape".to_string(),
            paper_width_mm: 250.0,
            paper_height_mm: 180.0,
            page_count: 1,
            print_css: "@page{size:250mm 180mm}".to_string(),
            audit: AuditView {
                is_printed: false,
                status_label: "Belum Dicetak".to_string(),
                first_printed_label: "1 Agustus 2026, 10.00".to_string(),
                last_printed_label: "1 Agustus 2026, 10.00".to_string(),
                print_count: 3,
                edited_after_print: true,
            },
            has_been_downloaded: true,
            delivery_note_id: "dn1".to_string(),
            purchase_order_id: "po1".to_string(),
            paper: "CUSTOM".to_string(),
            orientation: "LANDSCAPE".to_string(),
            width: "250".to_string(),
            height: "180".to_string(),
            margin: "7".to_string(),
            paper_options: vec![
                PaperOptionView {
                    value: "HALF_FOLIO".to_string(),
                    label: "Setengah Folio — 210 × 165 mm".to_string(),
                },
                PaperOptionView {
                    value: "CUSTOM".to_string(),
                    label: "Custom".to_string(),
                },
            ],
            resolution_errors,
            resolution_warnings: vec!["Periksa keterangan panjang.".to_string()],
            default_label: "Setengah Folio — Landscape".to_string(),
            is_half_folio: false,
            is_custom: true,
            dn_updated_at_iso: "2026-08-02T01:00:00+00:00".to_string(),
            css_style: "--paper-width:250mm".to_string(),
            document_html: "<div data-delivery-note-document>ISI DOKUMEN</div>".to_string(),
        }
    }

    #[test]
    fn render_preview_page_has_controls_audit_and_no_template_syntax() {
        let html = render_preview_page(
            "Admin".to_string(),
            vec![],
            vec![],
            test_data(vec!["Lebar melebihi batas maksimum.".to_string()]),
        );
        // Paper form (GET to own route) with custom inputs + orientation.
        assert!(html.contains("Pengaturan Kertas"), "{html}");
        assert!(html.contains("name=\"paper\""), "{html}");
        assert!(html.contains("name=\"orientation\""), "{html}");
        assert!(html.contains("name=\"width\""), "{html}");
        assert!(html.contains("name=\"height\""), "{html}");
        assert!(html.contains("name=\"margin\""), "{html}");
        assert!(html.contains("value=\"250\""), "{html}");
        assert!(html.contains("Terapkan"), "{html}");
        assert!(html.contains("Kembalikan Default"), "{html}");
        assert!(html.contains("Profil aktif"), "{html}");
        assert!(html.contains("250 × 180 mm"), "{html}");
        // Resolution errors: alert blocks download link, disables print.
        assert!(html.contains("Ukuran custom belum dapat digunakan."), "{html}");
        assert!(html.contains("Lebar melebihi batas maksimum."), "{html}");
        assert!(html.contains("profil aman Setengah Folio — Landscape."), "{html}");
        assert!(html.contains("Periksa keterangan panjang."), "{html}");
        assert!(!html.contains("Download PDF"), "{html}");
        assert!(html.contains("id=\"preview-print-button\""), "{html}");
        assert!(html.contains("disabled"), "{html}");
        // Toolbar / audit / confirm-printed contract.
        assert!(html.contains("Kembali ke Detail"), "{html}");
        assert!(html.contains("Edit Data"), "{html}");
        assert!(html.contains("Pertama dicetak"), "{html}");
        assert!(html.contains("3 kali"), "{html}");
        assert!(html.contains("Data telah diubah setelah dicetak."), "{html}");
        assert!(html.contains("action=\"/surat-jalan/dn1/confirm-printed\""), "{html}");
        assert!(html.contains("name=\"expectedUpdatedAt\""), "{html}");
        assert!(html.contains("Konfirmasi Sudah Dicetak"), "{html}");
        // Print script + document fragment + head extras.
        assert!(html.contains("window.print()"), "{html}");
        assert!(html.contains("ISI DOKUMEN"), "{html}");
        assert!(html.contains("<title>Preview Surat Jalan</title>"), "{html}");
        assert!(html.contains("/static/delivery-note-template.css"), "{html}");
        assert!(html.contains("@page{size:250mm 180mm}"), "{html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");

        // Without resolution errors the download link (with current
        // paper params) reappears and the error alert is gone.
        let clean = render_preview_page("Admin".to_string(), vec![], vec![], test_data(vec![]));
        assert!(clean.contains("Download PDF (sudah pernah diunduh)"), "{clean}");
        assert!(clean.contains("/api/delivery-notes/dn1/pdf?paper=CUSTOM"), "{clean}");
        assert!(clean.contains("orientation=LANDSCAPE"), "{clean}");
        assert!(clean.contains("width=250"), "{clean}");
        assert!(!clean.contains("Ukuran custom belum dapat digunakan."), "{clean}");
    }
}
