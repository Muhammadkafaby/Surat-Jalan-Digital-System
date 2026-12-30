// DB loader + view model for DeliveryNoteDocument (TS getDeliveryNoteForPreview
// + mapDeliveryNoteToDocument + paginateDeliveryNoteItems).
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgPool, Row};

use super::formatter::{
    format_audit_date_time, resolve_print_date_parts, IndonesiaPrintDateParts,
};
use super::mapper::{
    map_delivery_note_to_document, DeliveryNoteDocumentData, SourceDeliveryNote, SourceItem,
    DELIVERY_NOTE_ROWS_PER_PAGE,
};
use super::pagination::{paginate_default, DeliveryNoteDocumentPage};
use super::paper_profiles::{get_paper_css_variables, PaperProfile};

#[derive(Debug, Clone)]
pub struct PreviewData {
    pub document: DeliveryNoteDocumentData,
    pub print_status: String,
    pub first_printed_at: Option<DateTime<Utc>>,
    pub last_printed_at: Option<DateTime<Utc>>,
    pub print_count: i32,
}

fn opt_str(row: &sqlx::postgres::PgRow, col: &str) -> Option<String> {
    row.try_get::<Option<String>, _>(col).ok().flatten()
}
fn req_str(row: &sqlx::postgres::PgRow, col: &str) -> String {
    row.try_get::<String, _>(col).unwrap_or_default()
}

/// TS `getDeliveryNoteForPreview`: active DN only (deletedAt IS NULL),
/// parent PO companyCode/poNumber, items ordered (sortOrder, id).
/// Note: TS preview query does NOT filter parent PO deletedAt (only the
/// PDF generate service checks parent active separately). Keep parity.
pub async fn load_delivery_note_for_preview(
    pool: &PgPool,
    id: &str,
) -> Result<Option<PreviewData>, sqlx::Error> {
    let dn = sqlx::query(
        r#"SELECT "id", "purchaseOrderId", "uniqueCode", "documentNumber",
                  "documentDate", "recipientCompanyName", "branchName",
                  "vehicleName", "vehicleNumber", "additionalPoNumber",
                  "recipientName", "printStatus", "firstPrintedAt",
                  "lastPrintedAt", "printCount", "updatedAt"
           FROM "DeliveryNote"
           WHERE "id" = $1 AND "deletedAt" IS NULL"#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some(dn) = dn else {
        return Ok(None);
    };
    let purchase_order_id = req_str(&dn, "purchaseOrderId");
    let po = sqlx::query(
        r#"SELECT "companyCode", "poNumber" FROM "PurchaseOrder" WHERE "id" = $1"#,
    )
    .bind(&purchase_order_id)
    .fetch_optional(pool)
    .await?;
    let Some(po) = po else {
        return Ok(None);
    };
    let items = sqlx::query(
        r#"SELECT "id", "quantity", "unit", "displayProductName", "description", "sortOrder"
           FROM "DeliveryNoteItem"
           WHERE "deliveryNoteId" = $1
           ORDER BY "sortOrder" ASC, "id" ASC"#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let source = SourceDeliveryNote {
        id: req_str(&dn, "id"),
        purchase_order_id,
        unique_code: req_str(&dn, "uniqueCode"),
        document_number: opt_str(&dn, "documentNumber"),
        document_date: dn.try_get::<Option<DateTime<Utc>>, _>("documentDate").ok().flatten(),
        recipient_company_name: req_str(&dn, "recipientCompanyName"),
        branch_name: req_str(&dn, "branchName"),
        vehicle_name: opt_str(&dn, "vehicleName"),
        vehicle_number: opt_str(&dn, "vehicleNumber"),
        additional_po_number: opt_str(&dn, "additionalPoNumber"),
        recipient_name: opt_str(&dn, "recipientName"),
        updated_at: dn
            .try_get::<DateTime<Utc>, _>("updatedAt")
            .unwrap_or_else(|_| Utc::now()),
        company_code: req_str(&po, "companyCode"),
        po_number: req_str(&po, "poNumber"),
        items: items
            .iter()
            .map(|r| SourceItem {
                id: req_str(r, "id"),
                quantity: r
                    .try_get::<sqlx::types::BigDecimal, _>("quantity")
                    .map(|q| q.to_string())
                    .unwrap_or_default(),
                unit: opt_str(r, "unit"),
                display_product_name: req_str(r, "displayProductName"),
                description: opt_str(r, "description"),
                sort_order: r.try_get::<i32, _>("sortOrder").unwrap_or(0),
            })
            .collect(),
    };
    let print_status = req_str(&dn, "printStatus");
    let first_printed_at = dn
        .try_get::<Option<DateTime<Utc>>, _>("firstPrintedAt")
        .ok()
        .flatten();
    let last_printed_at = dn
        .try_get::<Option<DateTime<Utc>>, _>("lastPrintedAt")
        .ok()
        .flatten();
    let print_count = dn.try_get::<i32, _>("printCount").unwrap_or(0);
    Ok(Some(PreviewData {
        document: map_delivery_note_to_document(&source),
        print_status,
        first_printed_at,
        last_printed_at,
        print_count,
    }))
}

/// TS `hasDeliveryNotePdfExport` (audit queries): any PDF_EXPORT AuditEvent.
pub async fn has_delivery_note_pdf_export(
    pool: &PgPool,
    delivery_note_id: &str,
) -> Result<bool, sqlx::Error> {
    let row = sqlx::query(
        r#"SELECT "id" FROM "AuditEvent"
           WHERE "entityType" = 'DELIVERY_NOTE' AND "entityId" = $1 AND "action" = 'PDF_EXPORT'
           LIMIT 1"#,
    )
    .bind(delivery_note_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.is_some())
}

#[derive(Debug, Clone, Serialize)]
pub struct DocumentPageView {
    pub page_number: usize,
    pub total_pages: usize,
    pub is_first_page: bool,
    pub is_last_page: bool,
    pub next_page: usize,
    pub rows: Vec<DocumentRowView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DocumentRowView {
    pub quantity: String,
    pub product_name: String,
    pub description: String,
    /// TS inline height %: (89.75 / ROWS_PER_PAGE) * visualRowSpan
    pub height_pct: f64,
    pub is_empty: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DocumentView {
    pub document_number: String,
    pub po_number: String,
    pub company_code: String,
    pub recipient_company_name: String,
    pub branch_name: String,
    pub vehicle_name: String,
    pub vehicle_number: String,
    pub additional_po_number: String,
    pub recipient_name_or_dots: String,
    pub paper_profile_id: String,
    pub paper_width_mm: f64,
    pub paper_height_mm: f64,
    pub paper_label: String,
    pub print_date: IndonesiaPrintDateParts,
    pub pages: Vec<DocumentPageView>,
    pub page_count: usize,
    pub print_css: String,
}

fn page_view(page: &DeliveryNoteDocumentPage) -> DocumentPageView {
    DocumentPageView {
        page_number: page.page_number,
        total_pages: page.total_pages,
        is_first_page: page.page_number == 1,
        is_last_page: page.page_number == page.total_pages,
        next_page: page.page_number + 1,
        rows: page
            .rows
            .iter()
            .map(|r| DocumentRowView {
                quantity: r.item.as_ref().map(|i| i.quantity.clone()).unwrap_or_default(),
                product_name: r
                    .item
                    .as_ref()
                    .map(|i| i.product_name.clone())
                    .unwrap_or_default(),
                description: r
                    .item
                    .as_ref()
                    .map(|i| i.description.clone())
                    .unwrap_or_default(),
                height_pct: (89.75 / DELIVERY_NOTE_ROWS_PER_PAGE as f64)
                    * r.visual_row_span as f64,
                is_empty: r.item.is_none(),
            })
            .collect(),
    }
}

/// Builds template context shared by render + preview templates.
/// `css_vars` serialized by caller into the wrapper style attribute
/// (minijinja dict rendering is unordered; caller builds deterministic string).
pub fn build_document_view(
    data: &DeliveryNoteDocumentData,
    profile: &PaperProfile,
    now: DateTime<Utc>,
) -> (DocumentView, Vec<(String, String)>) {
    let pages = paginate_default(&data.items);
    let page_count = pages.len();
    let view = DocumentView {
        document_number: data.document_number.clone(),
        po_number: data.po_number.clone(),
        company_code: data.company_code.clone(),
        recipient_company_name: data.recipient_company_name.clone(),
        branch_name: data.branch_name.clone(),
        vehicle_name: data.vehicle_name.clone(),
        vehicle_number: data.vehicle_number.clone(),
        additional_po_number: data.additional_po_number.clone(),
        recipient_name_or_dots: if data.recipient_name.trim().is_empty() {
            "................................".to_string()
        } else {
            data.recipient_name.clone()
        },
        paper_profile_id: profile.id.to_string(),
        paper_width_mm: profile.width_mm,
        paper_height_mm: profile.height_mm,
        paper_label: profile.label.clone(),
        print_date: resolve_print_date_parts(data.document_date.as_deref(), &now),
        pages: pages.iter().map(page_view).collect(),
        page_count,
        print_css: super::paper_profiles::build_print_page_css(profile),
    };
    let vars = get_paper_css_variables(profile)
        .into_iter()
        .collect::<Vec<_>>();
    (view, vars)
}

/// Deterministic `style="k:v;..."` for minijinja (BTreeMap already sorted).
pub fn css_vars_to_style(vars: &[(String, String)]) -> String {
    vars.iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>()
        .join(";")
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditView {
    pub is_printed: bool,
    pub status_label: String,
    pub first_printed_label: String,
    pub last_printed_label: String,
    pub print_count: i32,
    pub edited_after_print: bool,
}

/// TS DeliveryNotePreviewShell audit derivations.
pub fn build_audit_view(preview: &PreviewData) -> AuditView {
    let is_printed = preview.print_status == "PRINTED";
    AuditView {
        status_label: if is_printed {
            "Sudah Dicetak".to_string()
        } else {
            "Belum Dicetak".to_string()
        },
        first_printed_label: format_audit_date_time(preview.first_printed_at.as_ref()),
        last_printed_label: format_audit_date_time(preview.last_printed_at.as_ref()),
        print_count: preview.print_count,
        edited_after_print: !is_printed
            && (preview.print_count > 0 || preview.first_printed_at.is_some()),
        is_printed,
    }
}

#[cfg(test)]
mod tests {
    use super::super::mapper::SourceDeliveryNote;
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn audit_view_derivations() {
        let doc = map_delivery_note_to_document(&SourceDeliveryNote {
            id: "dn1".into(),
            purchase_order_id: "po1".into(),
            unique_code: "U1".into(),
            document_number: None,
            document_date: None,
            recipient_company_name: "PT X".into(),
            branch_name: "Cianjur".into(),
            vehicle_name: None,
            vehicle_number: None,
            additional_po_number: None,
            recipient_name: None,
            updated_at: Utc.with_ymd_and_hms(2026, 8, 2, 1, 0, 0).unwrap(),
            company_code: "SOF".into(),
            po_number: "PO-1".into(),
            items: vec![],
        });
        let now = Utc.with_ymd_and_hms(2026, 8, 2, 17, 0, 0).unwrap();
        let prof = super::super::paper_profiles::default_paper_profile();
        let (view, vars) = build_document_view(&doc, &prof, now);
        assert_eq!(view.pages.len(), 1);
        assert_eq!(view.recipient_name_or_dots, "................................");
        assert_eq!(view.print_date.label, "Bandung, 3 Agustus 2026");
        assert!(css_vars_to_style(&vars).contains("--paper-width:210mm"));

        let p = PreviewData {
            document: doc.clone(),
            print_status: "NOT_PRINTED".into(),
            first_printed_at: Some(Utc.with_ymd_and_hms(2026, 8, 1, 1, 0, 0).unwrap()),
            last_printed_at: None,
            print_count: 1,
        };
        let a = build_audit_view(&p);
        assert!(!a.is_printed && a.edited_after_print);
        assert_eq!(a.first_printed_label, "1 Agu 2026, 08.00");
        assert_eq!(a.last_printed_label, "Belum pernah dicetak");
    }
}
