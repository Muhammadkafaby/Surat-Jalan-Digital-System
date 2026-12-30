// Port of src/lib/delivery-note-template/pagination.ts
use super::mapper::{DeliveryNoteDocumentItem, DELIVERY_NOTE_ROWS_PER_PAGE};
use serde::Serialize;

pub const ESTIMATED_CHARACTERS_PER_VISUAL_ROW_QUANTITY: usize = 12;
pub const ESTIMATED_CHARACTERS_PER_VISUAL_ROW_PRODUCT_NAME: usize = 64;
pub const ESTIMATED_CHARACTERS_PER_VISUAL_ROW_DESCRIPTION: usize = 30;

#[derive(Debug, Clone, Serialize)]
pub struct DeliveryNoteDocumentRow {
    pub item: Option<DeliveryNoteDocumentItem>,
    pub visual_row_span: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeliveryNoteDocumentPage {
    pub page_number: usize,
    pub total_pages: usize,
    pub rows: Vec<DeliveryNoteDocumentRow>,
}

/// TS `estimatedLines`: trimmed empty -> 1 (not 0); else ceil(len/cpl), min 1.
/// JS `String.length` counts UTF-16 units; Rust chars().count() differs only
/// for astral chars. ponytail: char count used to stay on UTF-8 boundaries.
fn estimated_lines(value: &str, characters_per_line: usize) -> usize {
    let normalized = value.trim();
    if normalized.is_empty() {
        1
    } else {
        let len = normalized.chars().count();
        len.div_ceil(characters_per_line).max(1)
    }
}

pub fn estimate_delivery_note_item_row_span(
    item: &DeliveryNoteDocumentItem,
    rows_per_page: usize,
) -> usize {
    let lines = estimated_lines(
        &item.quantity,
        ESTIMATED_CHARACTERS_PER_VISUAL_ROW_QUANTITY,
    )
    .max(estimated_lines(
        &item.product_name,
        ESTIMATED_CHARACTERS_PER_VISUAL_ROW_PRODUCT_NAME,
    ))
    .max(estimated_lines(
        &item.description,
        ESTIMATED_CHARACTERS_PER_VISUAL_ROW_DESCRIPTION,
    ));
    lines.min(rows_per_page)
}

/// TS throws on non-positive-integer rowsPerPage; Rust returns Err with same text.
pub fn paginate_delivery_note_items(
    items: &[DeliveryNoteDocumentItem],
    rows_per_page: usize,
) -> Result<Vec<DeliveryNoteDocumentPage>, String> {
    if rows_per_page < 1 {
        return Err("Kapasitas baris Surat Jalan harus berupa bilangan positif.".into());
    }
    let mut page_rows: Vec<Vec<DeliveryNoteDocumentRow>> = Vec::new();
    let mut current_rows: Vec<DeliveryNoteDocumentRow> = Vec::new();
    let mut used_visual_rows: usize = 0;

    fn finish_page(
        page_rows: &mut Vec<Vec<DeliveryNoteDocumentRow>>,
        current_rows: &mut Vec<DeliveryNoteDocumentRow>,
        used_visual_rows: &mut usize,
        rows_per_page: usize,
    ) {
        while *used_visual_rows < rows_per_page {
            current_rows.push(DeliveryNoteDocumentRow {
                item: None,
                visual_row_span: 1,
            });
            *used_visual_rows += 1;
        }
        page_rows.push(std::mem::take(current_rows));
        *used_visual_rows = 0;
    }

    for item in items {
        let visual_row_span = estimate_delivery_note_item_row_span(item, rows_per_page);
        if used_visual_rows > 0 && used_visual_rows + visual_row_span > rows_per_page {
            finish_page(&mut page_rows, &mut current_rows, &mut used_visual_rows, rows_per_page);
        }
        current_rows.push(DeliveryNoteDocumentRow {
            item: Some(item.clone()),
            visual_row_span,
        });
        used_visual_rows += visual_row_span;
        if used_visual_rows == rows_per_page {
            finish_page(&mut page_rows, &mut current_rows, &mut used_visual_rows, rows_per_page);
        }
    }
    if !current_rows.is_empty() || page_rows.is_empty() {
        finish_page(&mut page_rows, &mut current_rows, &mut used_visual_rows, rows_per_page);
    }
    let total_pages = page_rows.len();
    Ok(page_rows
        .into_iter()
        .enumerate()
        .map(|(idx, rows)| DeliveryNoteDocumentPage {
            page_number: idx + 1,
            total_pages,
            rows,
        })
        .collect())
}

pub fn paginate_default(
    items: &[DeliveryNoteDocumentItem],
) -> Vec<DeliveryNoteDocumentPage> {
    paginate_delivery_note_items(items, DELIVERY_NOTE_ROWS_PER_PAGE)
        .expect("default rows per page positive")
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::mapper::{DeliveryNoteDocumentItem, DELIVERY_NOTE_ROWS_PER_PAGE};

    fn items(count: usize) -> Vec<DeliveryNoteDocumentItem> {
        (0..count)
            .map(|i| DeliveryNoteDocumentItem {
                id: format!("item-{}", i + 1),
                quantity: format!("{}", i + 1),
                product_name: format!("Barang {}", i + 1),
                description: String::new(),
                sort_order: i as i32,
            })
            .collect()
    }

    #[test]
    fn fills_few_items_with_empty_rows() {
        let pages = paginate_delivery_note_items(&items(3), DELIVERY_NOTE_ROWS_PER_PAGE).unwrap();
        assert_eq!(pages.len(), 1);
        let total: usize = pages[0].rows.iter().map(|r| r.visual_row_span).sum();
        assert_eq!(total, DELIVERY_NOTE_ROWS_PER_PAGE);
        assert_eq!(
            pages[0].rows.iter().filter(|r| r.item.is_some()).count(),
            3
        );
        assert_eq!((pages[0].page_number, pages[0].total_pages), (1, 1));
    }

    #[test]
    fn exact_capacity_one_page() {
        let pages =
            paginate_delivery_note_items(&items(DELIVERY_NOTE_ROWS_PER_PAGE), DELIVERY_NOTE_ROWS_PER_PAGE)
                .unwrap();
        assert_eq!(pages.len(), 1);
    }

    #[test]
    fn many_items_no_loss_or_duplication() {
        let source = items(DELIVERY_NOTE_ROWS_PER_PAGE * 2 + 3);
        let pages = paginate_delivery_note_items(&source, DELIVERY_NOTE_ROWS_PER_PAGE).unwrap();
        assert_eq!(pages.len(), 3);
        let mut rendered: Vec<String> = Vec::new();
        for page in &pages {
            for row in &page.rows {
                if let Some(it) = &row.item {
                    rendered.push(it.id.clone());
                }
            }
        }
        let expected: Vec<String> = source.iter().map(|i| i.id.clone()).collect();
        assert_eq!(rendered, expected);
    }

    #[test]
    fn long_text_spans_multiple_visual_rows() {
        let mut long = items(1);
        long[0].product_name = "X".repeat(200); // ceil(200/64)=4
        assert_eq!(
            estimate_delivery_note_item_row_span(&long[0], DELIVERY_NOTE_ROWS_PER_PAGE),
            4
        );
        long[0].description = "Y".repeat(65); // ceil(65/30)=3, max stays 4
        assert_eq!(
            estimate_delivery_note_item_row_span(&long[0], DELIVERY_NOTE_ROWS_PER_PAGE),
            4
        );
        // Span clamped to rowsPerPage.
        long[0].product_name = "X".repeat(10_000);
        assert_eq!(
            estimate_delivery_note_item_row_span(&long[0], DELIVERY_NOTE_ROWS_PER_PAGE),
            DELIVERY_NOTE_ROWS_PER_PAGE
        );
    }

    #[test]
    fn empty_items_one_blank_page_and_invalid_capacity() {
        let pages = paginate_delivery_note_items(&[], DELIVERY_NOTE_ROWS_PER_PAGE).unwrap();
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].rows.len(), DELIVERY_NOTE_ROWS_PER_PAGE);
        assert!(pages[0].rows.iter().all(|r| r.item.is_none()));
        assert_eq!(
            paginate_delivery_note_items(&items(1), 0).unwrap_err(),
            "Kapasitas baris Surat Jalan harus berupa bilangan positif."
        );
    }
}
