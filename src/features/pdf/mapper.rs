// Port of src/lib/delivery-note-template/mapper.ts (+ types/constants subset)
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;

use super::formatter::format_quantity;

pub const DELIVERY_NOTE_ROWS_PER_PAGE: usize = 12;
pub const DELIVERY_NOTE_PREVIEW_PAGE_GAP_MM: f64 = 8.0;
pub const DELIVERY_NOTE_PAGE_SIZE: (f64, f64) = (210.0, 165.0);

#[derive(Debug, Clone, Serialize)]
pub struct DeliveryNoteDocumentItem {
    pub id: String,
    pub quantity: String,
    pub product_name: String,
    pub description: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeliveryNoteDocumentData {
    pub id: String,
    pub purchase_order_id: String,
    pub unique_code: String,
    pub document_number: String,
    /// `YYYY-MM-DD` or None (realtime mode).
    pub document_date: Option<String>,
    pub recipient_company_name: String,
    pub company_code: String,
    pub branch_name: String,
    pub po_number: String,
    pub vehicle_name: String,
    pub vehicle_number: String,
    pub additional_po_number: String,
    pub recipient_name: String,
    pub updated_at: DateTime<Utc>,
    pub items: Vec<DeliveryNoteDocumentItem>,
}

/// Source item as loaded from DB (quantity pre-stringified via BigDecimal Display).
#[derive(Debug, Clone)]
pub struct SourceItem {
    pub id: String,
    pub quantity: String,
    pub unit: Option<String>,
    pub display_product_name: String,
    pub description: Option<String>,
    pub sort_order: i32,
}

#[derive(Debug, Clone)]
pub struct SourceDeliveryNote {
    pub id: String,
    pub purchase_order_id: String,
    pub unique_code: String,
    pub document_number: Option<String>,
    pub document_date: Option<DateTime<Utc>>,
    pub recipient_company_name: String,
    pub branch_name: String,
    pub vehicle_name: Option<String>,
    pub vehicle_number: Option<String>,
    pub additional_po_number: Option<String>,
    pub recipient_name: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub company_code: String,
    pub po_number: String,
    pub items: Vec<SourceItem>,
}

fn text(value: Option<&str>) -> String {
    value.map(|v| v.trim().to_string()).unwrap_or_default()
}

/// TS `dateKey`: Date -> UTC `YYYY-MM-DD`; string -> leading date part.
/// Rust source here is `Option<DateTime<Utc>>` (TIMESTAMP column): UTC date.
/// ponytail: string-input branch of TS dateKey has no Rust caller (DB typed);
/// kept behavior identical for DateTime source.
fn date_key(value: Option<DateTime<Utc>>) -> Option<String> {
    let v = value?;
    let d = NaiveDate::from_ymd_opt(v.format("%Y").to_string().parse().ok()?, v.format("%m").to_string().parse().ok()?, v.format("%d").to_string().parse().ok()?)?;
    Some(d.format("%Y-%m-%d").to_string())
}

/// TS `mapDeliveryNoteToDocument`: sort by (sortOrder, id localeCompare),
/// trim fields, quantity via formatQuantity, displayProductName trimmed.
pub fn map_delivery_note_to_document(source: &SourceDeliveryNote) -> DeliveryNoteDocumentData {
    let mut sorted: Vec<&SourceItem> = source.items.iter().collect();
    // JS localeCompare (ICU, default locale): for ASCII ids this is byte order;
    // Rust str Ord is byte order too. Matches TS tests (item-1 < item-2).
    sorted.sort_by(|a, b| {
        a.sort_order
            .cmp(&b.sort_order)
            .then_with(|| a.id.cmp(&b.id))
    });
    DeliveryNoteDocumentData {
        id: source.id.clone(),
        purchase_order_id: source.purchase_order_id.clone(),
        unique_code: source.unique_code.clone(),
        document_number: text(source.document_number.as_deref()),
        document_date: date_key(source.document_date),
        recipient_company_name: source.recipient_company_name.trim().to_string(),
        company_code: source.company_code.trim().to_string(),
        branch_name: source.branch_name.trim().to_string(),
        po_number: source.po_number.trim().to_string(),
        vehicle_name: text(source.vehicle_name.as_deref()),
        vehicle_number: text(source.vehicle_number.as_deref()),
        additional_po_number: text(source.additional_po_number.as_deref()),
        recipient_name: text(source.recipient_name.as_deref()),
        updated_at: source.updated_at,
        items: sorted
            .into_iter()
            .map(|item| DeliveryNoteDocumentItem {
                id: item.id.clone(),
                quantity: format_quantity(&item.quantity, item.unit.as_deref()),
                product_name: item.display_product_name.trim().to_string(),
                description: text(item.description.as_deref()),
                sort_order: item.sort_order,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn source() -> SourceDeliveryNote {
        SourceDeliveryNote {
            id: "dn-cianjur".into(),
            purchase_order_id: "po-sof".into(),
            unique_code: "SOF-CIANJUR".into(),
            document_number: Some("SJ-001".into()),
            document_date: Some(
                Utc.with_ymd_and_hms(2026, 8, 2, 1, 0, 0).unwrap(),
            ),
            recipient_company_name: "PT. SUMMIT OTO FINANCE".into(),
            branch_name: "Cianjur".into(),
            vehicle_name: None,
            vehicle_number: None,
            additional_po_number: None,
            recipient_name: None,
            updated_at: Utc.with_ymd_and_hms(2026, 8, 2, 1, 0, 0).unwrap(),
            company_code: "SOF".into(),
            po_number: "678/PPU SOF CCM/VII/2026".into(),
            items: vec![
                SourceItem {
                    id: "item-2".into(),
                    quantity: "5".into(),
                    unit: None,
                    display_product_name: "Kop Surat SOF (HVS)".into(),
                    description: None,
                    sort_order: 3,
                },
                SourceItem {
                    id: "item-1".into(),
                    quantity: "1000".into(),
                    unit: Some("pcs".into()),
                    display_product_name: "Kartu Pembayaran".into(),
                    description: Some(String::new()),
                    sort_order: 1,
                },
            ],
        }
    }

    #[test]
    fn maps_identity_and_date() {
        let m = map_delivery_note_to_document(&source());
        assert_eq!(m.po_number, "678/PPU SOF CCM/VII/2026");
        assert_eq!(m.company_code, "SOF");
        assert_eq!(m.branch_name, "Cianjur");
        assert_eq!(m.document_number, "SJ-001");
        assert_eq!(m.document_date.as_deref(), Some("2026-08-02"));
    }

    #[test]
    fn realtime_mode_null_date() {
        let mut s = source();
        s.document_date = None;
        assert_eq!(map_delivery_note_to_document(&s).document_date, None);
    }

    #[test]
    fn sorts_and_uses_display_name() {
        let m = map_delivery_note_to_document(&source());
        let names: Vec<&str> = m.items.iter().map(|i| i.product_name.as_str()).collect();
        assert_eq!(names, vec!["Kartu Pembayaran", "Kop Surat SOF (HVS)"]);
        assert_eq!(m.items[0].quantity, "1000 pcs");
        assert_eq!(m.items[1].quantity, "5");
    }

    #[test]
    fn optionals_become_empty_strings() {
        let m = map_delivery_note_to_document(&source());
        assert_eq!(m.vehicle_name, "");
        assert_eq!(m.vehicle_number, "");
        assert_eq!(m.additional_po_number, "");
        assert_eq!(m.recipient_name, "");
        let json = serde_json::to_string(&m).unwrap();
        assert!(!json.contains("null"));
        assert!(!json.contains("undefined"));
        assert!(!json.contains("NaN"));
    }
}
