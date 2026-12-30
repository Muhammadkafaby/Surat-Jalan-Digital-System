//! Port of `validation/file-validation.ts` + `config/import-limits.ts`
//! + manual translation of `validation/parsed-import-schema.ts` (zod v4).
//! ponytail: schema validator returns the FIRST failing message only; TS zod
//! collects all issues. Callers only use messages, so first-failure is the
//! observable behavior. Upgrade if UI ever needs per-field paths.

use crate::features::imports::types::{ImportIssue, ParsedImport};

// --- import-limits.ts (exact numbers) ---
pub const MAX_IMPORT_FILES: usize = 10;
pub const MAX_IMPORT_FILE_BYTES: u64 = 10 * 1024 * 1024;
pub const SUPPORTED_EXCEL_EXTENSIONS: [&str; 2] = [".xls", ".xlsx"];
pub const EXCEL_MIME_TYPES: [&str; 3] = [
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/octet-stream",
];
pub const MAX_HEADER_SCAN_ROWS: usize = 200;
pub const QUANTITY_SAMPLE_ROWS: usize = 75;
pub const MIN_IMPORT_CONFIDENCE: i64 = 75;
pub const HEADER_AMBIGUITY_MARGIN: i64 = 4;
pub const SHEET_AMBIGUITY_MARGIN: i64 = 4;

// --- header-aliases.ts ---
pub const NUMBER_HEADER_ALIASES: [&str; 4] = ["no", "nomor", "no.", "number"];
pub const BRANCH_HEADER_ALIASES: [&str; 4] = ["cabang", "branch", "nama cabang", "kantor cabang"];
pub const EXCLUDED_PRODUCT_HEADER_MARKERS: [&str; 9] = [
    "total",
    "grand total",
    "subtotal",
    "berat",
    "harga",
    "biaya",
    "catatan",
    "keterangan",
    "metadata",
];
pub const SUMMARY_ROW_MARKERS: [&str; 4] = ["total", "grand total", "subtotal", "jumlah"];

// --- company-mappings.ts ---
pub fn company_name_for(company_code: &str) -> Option<&'static str> {
    match company_code.trim().to_uppercase().as_str() {
        "SOF" => Some("PT. SUMMIT OTO FINANCE"),
        _ => None,
    }
}
pub fn known_company_codes() -> [&'static str; 1] {
    ["SOF"]
}

// ---------------------------------------------------------------------------
// file-validation.ts
// ---------------------------------------------------------------------------

fn get_extension(file_name: &str) -> String {
    match file_name.rfind('.') {
        Some(i) => file_name[i..].to_lowercase(),
        None => String::new(),
    }
}

pub fn sanitize_file_name(file_name: &str) -> String {
    // ponytail: NFKC approximation (no unicode-normalization crate). Strips
    // path segments, maps non [letter digit . _ ( ) space -] to '_', trims
    // leading dots, caps at 180 chars.
    let base = file_name
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("file-excel");
    let mut sanitized = String::with_capacity(base.len());
    for c in base.chars() {
        if c.is_alphabetic() || c.is_numeric() || matches!(c, '.' | '_' | '(' | ')' | ' ' | '-') {
            sanitized.push(c);
        } else {
            sanitized.push('_');
        }
    }
    let no_leading_dots = sanitized.trim_start_matches('.');
    let truncated: String = no_leading_dots.chars().take(180).collect();
    let trimmed = truncated.trim();
    if trimmed.is_empty() {
        "file-excel".to_string()
    } else {
        trimmed.to_string()
    }
}

pub struct ImportFileDescriptor {
    pub name: String,
    pub size: u64,
    pub mime_type: String,
}

pub fn validate_file_descriptor(file: &ImportFileDescriptor) -> Vec<ImportIssue> {
    let mut issues = Vec::new();
    let extension = get_extension(&file.name);
    if !SUPPORTED_EXCEL_EXTENSIONS.contains(&extension.as_str()) {
        issues.push(ImportIssue::new(
            "UNSUPPORTED_FILE_EXTENSION",
            "Format file harus .xls atau .xlsx.",
        ));
    }
    if file.size == 0 {
        issues.push(ImportIssue::new(
            "EMPTY_FILE",
            "File Excel kosong dan tidak dapat di-import.",
        ));
    }
    if file.size > MAX_IMPORT_FILE_BYTES {
        issues.push(ImportIssue::new(
            "FILE_TOO_LARGE",
            "Ukuran file melebihi batas 10 MB.",
        ));
    }
    if !file.mime_type.is_empty() && !EXCEL_MIME_TYPES.contains(&file.mime_type.as_str()) {
        issues.push(ImportIssue::new(
            "UNSUPPORTED_MIME_TYPE",
            "Tipe file tidak dikenali sebagai workbook Excel.",
        ));
    }
    issues
}

pub fn validate_workbook_signature(buffer: &[u8], file_name: &str) -> Vec<ImportIssue> {
    let extension = get_extension(file_name);
    const OLE: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    let is_ole = buffer.len() >= 8 && buffer[..8] == OLE;
    let is_zip = buffer.len() >= 4 && buffer[0] == 0x50 && buffer[1] == 0x4b;
    let matches = (extension == ".xls" && is_ole) || (extension == ".xlsx" && is_zip);
    if matches {
        Vec::new()
    } else {
        vec![ImportIssue::new(
            "INVALID_WORKBOOK_SIGNATURE",
            "Isi file tidak sesuai dengan format Excel yang dipilih.",
        )]
    }
}

// ---------------------------------------------------------------------------
// parsed-import-schema.ts (manual translation)
// ---------------------------------------------------------------------------

fn trimmed_non_empty(s: &str) -> bool {
    !s.trim().is_empty()
}

fn is_positive_canonical_decimal(s: &str) -> bool {
    // /^\d+(?:\.\d+)?$/ and not zero-form
    if !crate::features::imports::validation::is_canonical(s) {
        return false;
    }
    !(s == "0" || (s.starts_with("0.") && s.len() > 2 && s[2..].bytes().all(|b| b == b'0')))
}

pub(crate) fn is_canonical(s: &str) -> bool {
    match s.find('.') {
        None => !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()),
        Some(i) => {
            let (a, b) = (&s[..i], &s[i + 1..]);
            !a.is_empty()
                && a.bytes().all(|x| x.is_ascii_digit())
                && !b.is_empty()
                && !b.contains('.')
                && b.bytes().all(|x| x.is_ascii_digit())
        }
    }
}

fn valid_period(p: &Option<String>) -> bool {
    match p {
        None => true,
        Some(s) => {
            // /^\d{4}-(?:0[1-9]|1[0-2])$/
            let b = s.as_bytes();
            b.len() == 7
                && b[0..4].iter().all(|x| x.is_ascii_digit())
                && b[4] == b'-'
                && ((b[5] == b'0' && (b'1'..=b'9').contains(&b[6]))
                    || (b[5] == b'1' && (b'0'..=b'2').contains(&b[6])))
        }
    }
}

/// Returns `Some(message)` for the first failing zod rule, mirroring zod v4
/// default messages where the TS schema gave no custom message.
pub fn validate_parsed_import(parsed: &ParsedImport) -> Option<String> {
    if !trimmed_non_empty(&parsed.company_code) {
        return Some("String must contain at least 1 character(s)".to_string());
    }
    if !trimmed_non_empty(&parsed.company_name) {
        return Some("String must contain at least 1 character(s)".to_string());
    }
    if parsed.confidence < MIN_IMPORT_CONFIDENCE {
        return Some(format!(
            "Number must be greater than or equal to {}",
            MIN_IMPORT_CONFIDENCE
        ));
    }
    if parsed.confidence > 100 {
        return Some("Number must be less than or equal to 100".to_string());
    }
    if parsed.delivery_notes.is_empty() {
        return Some("Array must contain at least 1 element(s)".to_string());
    }
    if !trimmed_non_empty(&parsed.detected_sheet) {
        return Some("String must contain at least 1 character(s)".to_string());
    }
    if !parsed.diagnostics.errors.is_empty() {
        return Some("Array must contain 0 element(s)".to_string());
    }
    if parsed.diagnostics.header_row < 1 {
        return Some("Number must be greater than or equal to 1".to_string());
    }
    for c in &parsed.diagnostics.skipped_cells {
        if c.column.is_empty() || c.reason.is_empty() || c.row < 1 || c.sheet.is_empty() {
            return Some("String must contain at least 1 character(s)".to_string());
        }
    }
    for r in &parsed.diagnostics.skipped_rows {
        if r.reason.is_empty() || r.row < 1 || r.sheet.is_empty() {
            return Some("String must contain at least 1 character(s)".to_string());
        }
    }
    if !trimmed_non_empty(&parsed.normalized_po_number) {
        return Some("String must contain at least 1 character(s)".to_string());
    }
    if !valid_period(&parsed.period) {
        return Some("Invalid pattern: must match /^\\d{4}-(?:0[1-9]|1[0-2])$/u".to_string());
    }
    if !trimmed_non_empty(&parsed.po_number) {
        return Some("String must contain at least 1 character(s)".to_string());
    }
    if parsed.summary.delivery_note_count < 1
        || parsed.summary.item_count < 1
        || parsed.summary.product_column_count < 1
    {
        return Some("Number must be greater than or equal to 1".to_string());
    }

    // deliveryNoteSchema items
    for note in &parsed.delivery_notes {
        if !trimmed_non_empty(&note.branch_name) {
            return Some("String must contain at least 1 character(s)".to_string());
        }
        if note.items.is_empty() {
            return Some("Array must contain at least 1 element(s)".to_string());
        }
        if !trimmed_non_empty(&note.normalized_branch_name) {
            return Some("String must contain at least 1 character(s)".to_string());
        }
        if note.original_branch_name.is_empty() {
            return Some("String must contain at least 1 character(s)".to_string());
        }
        let mut seen = std::collections::HashSet::new();
        for item in &note.items {
            if !trimmed_non_empty(&item.display_product_name)
                || !trimmed_non_empty(&item.normalized_product_name)
                || item.original_product_name.is_empty()
            {
                return Some("String must contain at least 1 character(s)".to_string());
            }
            if item.sort_order < 0 {
                return Some("Number must be greater than or equal to 0".to_string());
            }
            if !is_canonical(&item.quantity) {
                return Some("Kuantitas harus berupa angka desimal canonical.".to_string());
            }
            if !is_positive_canonical_decimal(&item.quantity) {
                return Some("Kuantitas harus lebih dari 0.".to_string());
            }
            if !seen.insert(item.normalized_product_name.clone()) {
                return Some("Produk duplicate ditemukan dalam satu cabang.".to_string());
            }
        }
    }

    // top-level superRefine
    let mut branches = std::collections::HashSet::new();
    for note in &parsed.delivery_notes {
        if !branches.insert(note.normalized_branch_name.clone()) {
            return Some("Cabang duplicate ditemukan dalam hasil parse.".to_string());
        }
    }
    let actual_items: i64 = parsed.delivery_notes.iter().map(|n| n.items.len() as i64).sum();
    if parsed.summary.delivery_note_count != parsed.delivery_notes.len() as i64
        || parsed.summary.item_count != actual_items
    {
        return Some("Ringkasan parser tidak konsisten dengan data hasil parse.".to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::imports::types::{
        ParsedDeliveryNote, ParsedDeliveryNoteItem, ParsedImportDiagnostics,
        ParsedImportSummary,
    };

    fn valid() -> ParsedImport {
        ParsedImport {
            company_code: "SOF".into(),
            company_name: "PT. SUMMIT OTO FINANCE".into(),
            confidence: 100,
            delivery_notes: vec![ParsedDeliveryNote {
                branch_name: "Cianjur".into(),
                items: vec![ParsedDeliveryNoteItem {
                    display_product_name: "Kartu Pembayaran".into(),
                    normalized_product_name: "kartu pembayaran".into(),
                    original_product_name: "Kartu Pembayaran".into(),
                    quantity: "1000".into(),
                    sort_order: 0,
                }],
                normalized_branch_name: "cianjur".into(),
                original_branch_name: "Cianjur".into(),
            }],
            detected_sheet: "Data".into(),
            diagnostics: ParsedImportDiagnostics {
                errors: vec![],
                header_row: 3,
                skipped_cells: vec![],
                skipped_rows: vec![],
                warnings: vec![],
            },
            normalized_po_number: "101/ABC/VII/2026".into(),
            period: Some("2026-07".into()),
            po_number: "101/ABC/VII/2026".into(),
            summary: ParsedImportSummary {
                delivery_note_count: 1,
                item_count: 1,
                product_column_count: 1,
            },
        }
    }

    #[test]
    fn accepts_valid_result() {
        assert!(validate_parsed_import(&valid()).is_none());
    }

    #[test]
    fn rejects_duplicate_branch_and_zero_quantity() {
        let mut v = valid();
        let dup = v.delivery_notes[0].clone();
        v.delivery_notes.push(dup);
        v.summary.delivery_note_count = 2;
        v.summary.item_count = 2;
        assert!(validate_parsed_import(&v).is_some());

        let mut v2 = valid();
        v2.delivery_notes[0].items[0].quantity = "0".into();
        assert_eq!(
            validate_parsed_import(&v2).as_deref(),
            Some("Kuantitas harus lebih dari 0.")
        );
    }

    #[test]
    fn file_descriptor_and_signature() {
        let d = ImportFileDescriptor {
            name: "po.csv".into(),
            size: 0,
            mime_type: "text/csv".into(),
        };
        let issues = validate_file_descriptor(&d);
        let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(
            codes,
            vec![
                "UNSUPPORTED_FILE_EXTENSION",
                "EMPTY_FILE",
                "UNSUPPORTED_MIME_TYPE"
            ]
        );

        let ole = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0, 0];
        assert!(validate_workbook_signature(&ole, "a.xls").is_empty());
        assert_eq!(
            validate_workbook_signature(&ole, "a.xlsx")[0].code,
            "INVALID_WORKBOOK_SIGNATURE"
        );
        let zip = [0x50, 0x4b, 0x03, 0x04];
        assert!(validate_workbook_signature(&zip, "a.xlsx").is_empty());

        assert_eq!(sanitize_file_name("../../etc/passwd.xlsx"), "passwd.xlsx");
        assert_eq!(company_name_for("sof"), Some("PT. SUMMIT OTO FINANCE"));
    }
}
