//! Port of `features/imports/parser/*.ts` (calamine-backed read path).
//! ponytail: calamine SILENT (no formula/eval) — formula cells whose XML
//! carries no cached `<v>` read as `Data::Empty`, exactly like XLSX with
//! `cellNF` off. `address` reproduced via A1 encoding; `type`/`numberFormat`
//! dropped (only `formula` presence + `value` are consumed downstream).

use std::collections::HashSet;
use std::io::Cursor;

use calamine::{open_workbook_from_rs, Data, Reader, SheetVisible, Xlsx, Xls};

use crate::features::imports::normalize::{
    collapse_whitespace, format_product_display_name, normalize_branch_name,
    normalize_header_value_cell, normalize_header_value_str, normalize_po_number,
    normalize_product_name, normalize_quantity_cell, NormalizedQuantity,
};
use crate::features::imports::types::*;
use crate::features::imports::validation::{
    company_name_for, known_company_codes, validate_parsed_import,
    BRANCH_HEADER_ALIASES, EXCLUDED_PRODUCT_HEADER_MARKERS, HEADER_AMBIGUITY_MARGIN,
    MAX_HEADER_SCAN_ROWS, MIN_IMPORT_CONFIDENCE, NUMBER_HEADER_ALIASES, QUANTITY_SAMPLE_ROWS,
    SHEET_AMBIGUITY_MARGIN, SUMMARY_ROW_MARKERS,
};

// ---------------------------------------------------------------------------
// is-summary-row.ts
// ---------------------------------------------------------------------------

pub fn is_summary_row(value: &CellValue) -> bool {
    let normalized = normalize_header_value_cell(value);
    if normalized.is_empty() {
        return false;
    }
    SUMMARY_ROW_MARKERS.iter().any(|marker| {
        normalized == *marker
            || normalized.starts_with(&format!("{} ", marker))
            || normalized.ends_with(&format!(" {}", marker))
    })
}

// ---------------------------------------------------------------------------
// calculate-confidence.ts
// ---------------------------------------------------------------------------

pub struct ConfidenceSignals {
    pub branch_header_found: bool,
    pub data_row_count: i64,
    pub po_number_found: bool,
    pub product_column_count: i64,
    pub quantity_error_count: i64,
    pub quantity_value_count: i64,
    pub row_consistency: f64,
}

pub fn calculate_confidence(s: &ConfidenceSignals) -> i64 {
    let mut confidence: i64 = 0;
    if s.branch_header_found {
        confidence += 20;
    }
    if s.product_column_count > 0 {
        confidence += (10 + s.product_column_count).min(20);
    }
    if s.data_row_count > 0 {
        confidence += (10 + s.data_row_count / 10).min(15);
    }
    if s.po_number_found {
        confidence += 20;
    }
    let observed = s.quantity_value_count + s.quantity_error_count;
    if observed > 0 {
        confidence += ((s.quantity_value_count as f64 / observed as f64) * 15.0).round() as i64;
    }
    let clamped = s.row_consistency.max(0.0).min(1.0);
    confidence += (clamped * 10.0).round() as i64;
    confidence.clamp(0, 100)
}

// ---------------------------------------------------------------------------
// detect-columns.ts
// ---------------------------------------------------------------------------

pub struct DetectedColumns {
    pub ambiguity_errors: Vec<ImportIssue>,
    pub data_row_count: i64,
    pub product_columns: Vec<ProductColumn>,
    pub quantity_error_count: i64,
    pub quantity_value_count: i64,
}

fn is_excluded_product_header(value: &str) -> bool {
    let normalized = normalize_header_value_str(value);
    EXCLUDED_PRODUCT_HEADER_MARKERS.iter().any(|marker| {
        normalized == *marker
            || normalized.starts_with(&format!("{} ", marker))
            || normalized.ends_with(&format!(" {}", marker))
    })
}

fn is_potential_branch(value: &CellValue) -> bool {
    (matches!(value, CellValue::Str(_) | CellValue::Number(_)))
        && value
            .to_display_string()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
        && !is_summary_row(value)
}

pub fn detect_columns(
    branch_column_index: usize,
    header_row_index: usize,
    number_column_index: usize,
    rows: &[Vec<WorkbookCell>],
    sheet_name: &str,
) -> DetectedColumns {
    let sample_end = (rows.len()).min(header_row_index + 1 + QUANTITY_SAMPLE_ROWS);
    let mut product_columns: Vec<ProductColumn> = Vec::new();
    let mut ambiguity_errors: Vec<ImportIssue> = Vec::new();
    let mut quantity_error_count: i64 = 0;
    let mut quantity_value_count: i64 = 0;

    let candidate_branch_rows: Vec<&Vec<WorkbookCell>> = rows[header_row_index + 1..sample_end]
        .iter()
        .filter(|row| {
            row.get(branch_column_index)
                .map(|c| is_potential_branch(&c.value))
                .unwrap_or(false)
        })
        .collect();

    let header_row: &[WorkbookCell] = rows.get(header_row_index).map(|v| v.as_slice()).unwrap_or(&[]);
    for column_index in 0..header_row.len() {
        if column_index == branch_column_index || column_index == number_column_index {
            continue;
        }
        let raw_header = match &header_row[column_index].value {
            CellValue::Str(s) => s.clone(),
            _ => continue,
        };
        if raw_header.trim().is_empty() || is_excluded_product_header(&raw_header) {
            continue;
        }
        let mut positive_value_count: i64 = 0;
        let mut observed_quantity_count: i64 = 0;
        for row in &candidate_branch_rows {
            let cell = row.get(column_index);
            let result = match cell {
                Some(c) => normalize_quantity_cell(c),
                None => NormalizedQuantity::Skip("empty"),
            };
            match result {
                NormalizedQuantity::Valid(_) => {
                    positive_value_count += 1;
                    observed_quantity_count += 1;
                }
                NormalizedQuantity::Error { .. } => {
                    quantity_error_count += 1;
                    observed_quantity_count += 1;
                }
                _ => {}
            }
        }
        if positive_value_count == 0 {
            continue;
        }
        quantity_value_count += observed_quantity_count;
        let sort_order = product_columns.len() as i64;
        product_columns.push(ProductColumn {
            column_index,
            display_product_name: format_product_display_name(&raw_header),
            normalized_product_name: normalize_product_name(&raw_header),
            original_product_name: raw_header.clone(),
            positive_value_count,
            sort_order,
        });
    }

    let mut by_name: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for p in &product_columns {
        *by_name.entry(p.normalized_product_name.clone()).or_insert(0) += 1;
    }
    for (name, count) in &by_name {
        if *count > 1 {
            ambiguity_errors.push(ImportIssue {
                code: "DUPLICATE_PRODUCT_COLUMN".into(),
                column: None,
                message: format!(
                    "Lebih dari satu kolom produk memiliki identitas yang sama: {}.",
                    name
                ),
                row: None,
                sheet: Some(sheet_name.to_string()),
            });
        }
    }

    let data_row_count = candidate_branch_rows
        .iter()
        .filter(|row| {
            product_columns.iter().any(|product| {
                row.get(product.column_index)
                    .map(|c| normalize_quantity_cell(c).is_valid())
                    .unwrap_or(false)
            })
        })
        .count() as i64;

    DetectedColumns {
        ambiguity_errors,
        data_row_count,
        product_columns,
        quantity_error_count,
        quantity_value_count,
    }
}

// ---------------------------------------------------------------------------
// detect-header-row.ts
// ---------------------------------------------------------------------------

fn find_alias_column(row: &[WorkbookCell], aliases: &HashSet<String>) -> Option<usize> {
    row.iter()
        .position(|cell| aliases.contains(&normalize_header_value_cell(&cell.value)))
}

fn calculate_header_score(c: &HeaderCandidate) -> i64 {
    let product_score = (c.product_columns.len() as i64 * 3).min(20);
    let data_score = c.data_row_count.min(20);
    let observed = c.quantity_value_count + c.quantity_error_count;
    let consistency = if observed == 0 {
        0
    } else {
        ((c.quantity_value_count as f64 / observed as f64) * 10.0).round() as i64
    };
    50 + product_score + data_score + consistency
}

pub fn find_header_candidates(
    rows: &[Vec<WorkbookCell>],
    sheet_name: &str,
) -> Vec<HeaderCandidate> {
    let number_aliases: HashSet<String> = NUMBER_HEADER_ALIASES
        .iter()
        .map(|a| normalize_header_value_str(a))
        .collect();
    let branch_aliases: HashSet<String> = BRANCH_HEADER_ALIASES
        .iter()
        .map(|a| normalize_header_value_str(a))
        .collect();
    let mut candidates = Vec::new();
    let scan_limit = rows.len().min(MAX_HEADER_SCAN_ROWS);
    for row_index in 0..scan_limit {
        let row: &[WorkbookCell] = rows.get(row_index).map(|v| v.as_slice()).unwrap_or(&[]);
        let (Some(number_column_index), Some(branch_column_index)) = (
            find_alias_column(row, &number_aliases),
            find_alias_column(row, &branch_aliases),
        ) else {
            continue;
        };
        let detected = detect_columns(
            branch_column_index,
            row_index,
            number_column_index,
            rows,
            sheet_name,
        );
        if detected.product_columns.is_empty() || detected.data_row_count == 0 {
            continue;
        }
        let candidate = HeaderCandidate {
            ambiguity_errors: detected.ambiguity_errors,
            branch_column_index,
            data_row_count: detected.data_row_count,
            header_row_index: row_index,
            number_column_index,
            product_columns: detected.product_columns,
            quantity_error_count: detected.quantity_error_count,
            quantity_value_count: detected.quantity_value_count,
            score: 0,
        };
        let score = calculate_header_score(&candidate);
        candidates.push(HeaderCandidate { score, ..candidate });
    }
    candidates.sort_by(|a, b| b.score.cmp(&a.score));
    candidates
}

pub fn detect_header_row(
    candidates: &[HeaderCandidate],
    sheet_name: &str,
) -> Result<HeaderCandidate, ImportPipelineError> {
    let best = match candidates.first() {
        Some(b) => b.clone(),
        None => {
            return Err(ImportPipelineError::with_issues(
                "HEADER_NOT_FOUND",
                "Header nomor, cabang, dan kolom produk tidak ditemukan.",
                vec![ImportIssue::with_sheet(
                    "HEADER_NOT_FOUND",
                    "Header nomor, cabang, dan kolom produk tidak ditemukan.",
                    sheet_name,
                )],
            ));
        }
    };
    let second = candidates.get(1);
    if let Some(second) = second {
        if best.score - second.score <= HEADER_AMBIGUITY_MARGIN {
            return Err(ImportPipelineError::with_issues(
                "AMBIGUOUS_HEADER",
                "Struktur Excel ambigu karena lebih dari satu baris header memiliki tingkat kecocokan yang sama.",
                vec![{
                    let mut issue = ImportIssue::new(
                        "AMBIGUOUS_HEADER",
                        "Lebih dari satu baris header memiliki tingkat kecocokan yang hampir sama.",
                    );
                    issue.sheet = Some(sheet_name.to_string());
                    issue
                }],
            ));
        }
    }
    if !best.ambiguity_errors.is_empty() {
        return Err(ImportPipelineError::with_issues(
            "AMBIGUOUS_PRODUCT_COLUMNS",
            "Struktur Excel ambigu karena kolom produk tidak dapat dibedakan secara aman.",
            best.ambiguity_errors.clone(),
        ));
    }
    Ok(best)
}

// ---------------------------------------------------------------------------
// extract-po-metadata.ts
// ---------------------------------------------------------------------------

fn roman_month(roman: &str) -> Option<&'static str> {
    Some(match roman.to_uppercase().as_str() {
        "I" => "01",
        "II" => "02",
        "III" => "03",
        "IV" => "04",
        "V" => "05",
        "VI" => "06",
        "VII" => "07",
        "VIII" => "08",
        "IX" => "09",
        "X" => "10",
        "XI" => "11",
        "XII" => "12",
        _ => return None,
    })
}

fn named_month(name: &str) -> Option<&'static str> {
    Some(match name.to_lowercase().as_str() {
        "januari" | "january" => "01",
        "februari" | "february" => "02",
        "maret" | "march" => "03",
        "april" => "04",
        "mei" | "may" => "05",
        "juni" | "june" => "06",
        "juli" | "july" => "07",
        "agustus" | "august" => "08",
        "september" => "09",
        "oktober" | "october" => "10",
        "november" => "11",
        "desember" | "december" => "12",
        _ => return None,
    })
}

/// Manual scan for `/ROMAN/YYYY` and `MonthName YYYY` (no regex crate).
fn extract_period(text: &str) -> Option<String> {
    // roman: /(XII|XI|IX|VIII|VII|VI|IV|V|III|II|I)\/(20\d{2})\b/iu
    let romans = ["XII", "XI", "IX", "VIII", "VII", "VI", "IV", "V", "III", "II", "I"];
    for (pos, _) in text.match_indices('/') {
        let after = &text[pos + 1..];
        for roman in romans {
            if after.len() >= roman.len() && after[..roman.len()].eq_ignore_ascii_case(roman) {
                let rest = &after[roman.len()..];
                if let Some(year_part) = rest.strip_prefix('/') {
                    if year_part.len() >= 4 {
                        let year = &year_part[..4];
                        let year_ok = year.starts_with("20")
                            && year.bytes().all(|b| b.is_ascii_digit());
                        let boundary_ok = year_part.len() == 4
                            || !year_part.as_bytes()[4].is_ascii_alphanumeric();
                        if year_ok && boundary_ok {
                            if let Some(mm) = roman_month(roman) {
                                return Some(format!("{}-{}", year, mm));
                            }
                        }
                    }
                }
            }
        }
    }
    // named: /\b(month)\s+(20\d{2})\b/iu
    let lowered = text.to_lowercase();
    let month_names = [
        "januari", "january", "februari", "february", "maret", "march", "april", "mei", "may",
        "juni", "june", "juli", "july", "agustus", "august", "september", "oktober", "october",
        "november", "desember", "december",
    ];
    for name in month_names {
        let mut search_from = 0usize;
        while let Some(rel) = lowered[search_from..].find(name) {
            let start = search_from + rel;
            let word_before_ok = start == 0
                || !lowered.as_bytes()[start - 1].is_ascii_alphanumeric();
            let after = &lowered[start + name.len()..];
            let trimmed = after.trim_start();
            if word_before_ok && year_at_start(trimmed) {
                let year = &trimmed[..4];
                if let Some(mm) = named_month(name) {
                    return Some(format!("{}-{}", year, mm));
                }
            }
            search_from = start + name.len();
        }
    }
    None
}

fn year_at_start(s: &str) -> bool {
    s.len() >= 4
        && s[..4].starts_with("20")
        && s[..4].bytes().all(|b| b.is_ascii_digit())
        && (s.len() == 4 || !s.as_bytes()[4].is_ascii_alphanumeric())
}

fn collect_metadata_text(
    worksheet: &WorksheetInspection,
    header: &HeaderCandidate,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for row in worksheet.rows.iter().take(header.header_row_index) {
        for cell in row {
            if let CellValue::Str(s) = &cell.value {
                if !s.trim().is_empty() && seen.insert(s.clone()) {
                    out.push(s.clone());
                }
            }
        }
    }
    for c in &worksheet.metadata_candidates {
        if seen.insert(c.clone()) {
            out.push(c.clone());
        }
    }
    out
}

struct ExtractedRaw {
    company_code: String,
    po_number: String,
}

/// Manual scan for `/\b(?:lampiran\s+)?po\b\s*[:#-]?\s*([a-z0-9]{2,10})\s+(.+)$/iu`.
fn direct_po_match(normalized_text: &str) -> Option<(String, String)> {
    let lowered = normalized_text.to_lowercase();
    let bytes = lowered.as_bytes();
    let mut search_from = 0usize;
    while let Some(rel) = lowered[search_from..].find("po") {
        let start = search_from + rel;
        let before_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        if !before_ok {
            search_from = start + 2;
            continue;
        }
        let mut idx = start + 2;
        // \b after "po": next char must be non-word (or end)
        if idx < bytes.len() && (bytes[idx].is_ascii_alphanumeric() || bytes[idx] == b'_') {
            search_from = start + 2;
            continue;
        }
        // optional "lampiran " prefix handling is prefix-only; the match can
        // start at the "po" itself regardless.
        if idx < bytes.len() && bytes[idx] == b' ' {
            // \s* before separator: allow spaces (already collapsed to single)
            while idx < bytes.len() && bytes[idx] == b' ' {
                idx += 1;
            }
        }
        if idx < bytes.len() && matches!(bytes[idx], b':' | b'#' | b'-') {
            idx += 1;
            if idx < bytes.len() && bytes[idx] == b' ' {
                idx += 1;
            }
        }
        // ([a-z0-9]{2,10})\s+(.+)$
        let code_start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_alphanumeric() {
            idx += 1;
        }
        let code_len = idx - code_start;
        if (2..=10).contains(&code_len) {
            if idx < bytes.len() && bytes[idx] == b' ' {
                let rest_start = idx + 1;
                let rest = &normalized_text[rest_start..];
                if !rest.is_empty() {
                    // JS regex is greedy-from-first-match: \s+ then .+ to end.
                    let code = &normalized_text[code_start..idx];
                    return Some((code.to_string(), rest.to_string()));
                }
            }
        }
        search_from = start + 2;
    }
    None
}

/// Manual scan for `/\bpo\b(?:\s+(?:no|nomor|number))?\s*[:#-]?\s*(.+)$/iu`.
fn generic_po_match(normalized_text: &str) -> Option<String> {
    let lowered = normalized_text.to_lowercase();
    let bytes = lowered.as_bytes();
    let mut search_from = 0usize;
    while let Some(rel) = lowered[search_from..].find("po") {
        let start = search_from + rel;
        let before_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        if !before_ok {
            search_from = start + 2;
            continue;
        }
        let mut idx = start + 2;
        if idx < bytes.len() && (bytes[idx].is_ascii_alphanumeric() || bytes[idx] == b'_') {
            search_from = start + 2;
            continue;
        }
        // optional (no|nomor|number)
        let after_spaces = skip_spaces(&lowered, idx);
        let mut consumed = idx;
        for word in ["nomor", "number", "no"] {
            if lowered[after_spaces..].starts_with(word) {
                let end = after_spaces + word.len();
                if end >= bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                    consumed = end;
                    break;
                }
            }
        }
        idx = skip_spaces(&lowered, consumed);
        if idx < bytes.len() && matches!(bytes[idx], b':' | b'#' | b'-') {
            idx += 1;
            idx = skip_spaces(&lowered, idx);
        }
        let rest = &normalized_text[idx..];
        if !rest.is_empty() {
            return Some(rest.to_string());
        }
        search_from = start + 2;
    }
    None
}

fn skip_spaces(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes();
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    i
}

fn find_known_code(text: &str) -> Option<String> {
    let lowered = text.to_lowercase();
    for code in known_company_codes() {
        let needle = code.to_lowercase();
        let mut from = 0usize;
        while let Some(rel) = lowered[from..].find(&needle) {
            let start = from + rel;
            let before_ok = start == 0
                || !lowered.as_bytes()[start - 1].is_ascii_alphanumeric();
            let end = start + needle.len();
            let after_ok = end >= lowered.len()
                || !lowered.as_bytes()[end].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return Some(code.to_string());
            }
            from = start + needle.len();
        }
    }
    None
}

fn extract_from_text(text: &str) -> Option<ExtractedRaw> {
    let normalized_text = collapse_whitespace(text);
    if let Some((code_raw, rest)) = direct_po_match(&normalized_text) {
        let candidate_code = code_raw.to_uppercase();
        if !["NO", "NOMOR", "NUMBER"].contains(&candidate_code.as_str()) {
            return Some(ExtractedRaw {
                company_code: candidate_code,
                po_number: rest.trim().to_string(),
            });
        }
    }
    let known_code = find_known_code(&normalized_text)?;
    let generic = generic_po_match(&normalized_text)?;
    let prefix = format!("{} ", known_code);
    let without = if generic.len() >= prefix.len()
        && generic[..prefix.len()].eq_ignore_ascii_case(&prefix)
    {
        generic[prefix.len()..].trim().to_string()
    } else {
        generic.trim().to_string()
    };
    Some(ExtractedRaw {
        company_code: known_code,
        po_number: without,
    })
}

pub fn extract_purchase_order_metadata(
    worksheet: &WorksheetInspection,
    header: &HeaderCandidate,
) -> Result<ExtractedPurchaseOrderMetadata, ImportPipelineError> {
    let candidates = collect_metadata_text(worksheet, header);
    for candidate in &candidates {
        let extracted = match extract_from_text(candidate) {
            Some(e) => e,
            None => continue,
        };
        if extracted.po_number.is_empty() {
            continue;
        }
        let company_code = extracted.company_code.to_uppercase();
        let mapped = company_name_for(&company_code);
        let warnings = match mapped {
            Some(_) => Vec::new(),
            None => vec![{
                let mut w = ImportIssue::new(
                    "COMPANY_MAPPING_NOT_FOUND",
                    &format!(
                        "Mapping nama perusahaan untuk kode {} belum tersedia; kode digunakan sebagai nama sementara.",
                        company_code
                    ),
                );
                w.sheet = Some(worksheet.sheet_name.clone());
                w
            }],
        };
        return Ok(ExtractedPurchaseOrderMetadata {
            company_name: mapped
                .map(|s| s.to_string())
                .unwrap_or_else(|| company_code.clone()),
            company_code,
            normalized_po_number: normalize_po_number(&extracted.po_number),
            period: extract_period(&format!("{} {}", candidate, extracted.po_number)),
            po_number: collapse_whitespace(&extracted.po_number),
            warnings,
        });
    }
    Err(ImportPipelineError::with_issues(
        "PO_METADATA_NOT_FOUND",
        "Nomor PO tidak ditemukan.",
        vec![ImportIssue::with_sheet(
            "PO_METADATA_NOT_FOUND",
            "Nomor PO tidak ditemukan pada area metadata workbook.",
            &worksheet.sheet_name,
        )],
    ))
}

// ---------------------------------------------------------------------------
// transform-matrix.ts
// ---------------------------------------------------------------------------

pub struct MatrixTransformation {
    pub delivery_notes: Vec<ParsedDeliveryNote>,
    pub errors: Vec<ImportIssue>,
    pub skipped_cells: Vec<SkippedCell>,
    pub skipped_rows: Vec<SkippedRow>,
    pub warnings: Vec<ImportIssue>,
}

pub fn transform_matrix(
    worksheet: &WorksheetInspection,
    header: &HeaderCandidate,
) -> MatrixTransformation {
    let mut delivery_notes: Vec<ParsedDeliveryNote> = Vec::new();
    let mut errors: Vec<ImportIssue> = Vec::new();
    let mut warnings: Vec<ImportIssue> = Vec::new();
    let mut skipped_rows: Vec<SkippedRow> = Vec::new();
    let mut skipped_cells: Vec<SkippedCell> = Vec::new();
    let mut branch_keys: HashSet<String> = HashSet::new();

    let mut row_index = header.header_row_index + 1;
    while row_index < worksheet.rows.len() {
        let row = &worksheet.rows[row_index];
        let branch_cell = row.get(header.branch_column_index);
        let branch_value: Option<CellValue> = branch_cell.map(|c| c.value.clone());
        let excel_row = worksheet.origin_row_index + row_index as i64 + 1;

        let skip_empty = match &branch_value {
            None => true,
            Some(CellValue::Null) => true,
            Some(v) => v
                .to_display_string()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true),
        };
        if skip_empty {
            row_index += 1;
            continue;
        }
        let branch_val = branch_value.clone().unwrap();
        if is_summary_row(&branch_val) {
            skipped_rows.push(SkippedRow {
                reason: "Baris ringkasan atau total tidak di-import.".into(),
                row: excel_row,
                sheet: worksheet.sheet_name.clone(),
            });
            row_index += 1;
            continue;
        }
        let branch_display = branch_val.to_display_string().unwrap_or_default();
        let normalized_branch = normalize_branch_name(&branch_display);

        let mut items: Vec<ParsedDeliveryNoteItem> = Vec::new();
        for product in &header.product_columns {
            let cell = row.get(product.column_index);
            let quantity = match cell {
                Some(c) => normalize_quantity_cell(c),
                None => NormalizedQuantity::Skip("empty"),
            };
            match &quantity {
                NormalizedQuantity::Valid(v) => {
                    items.push(ParsedDeliveryNoteItem {
                        display_product_name: product.display_product_name.clone(),
                        normalized_product_name: product.normalized_product_name.clone(),
                        original_product_name: product.original_product_name.clone(),
                        quantity: v.clone(),
                        sort_order: product.sort_order,
                    });
                    continue;
                }
                NormalizedQuantity::Error { code, message } => {
                    errors.push(ImportIssue {
                        code: code.to_string(),
                        column: cell.map(|c| c.address.clone()),
                        message: format!(
                            "{} Cabang: {}.",
                            message, normalized_branch.branch_name
                        ),
                        row: Some(excel_row),
                        sheet: Some(worksheet.sheet_name.clone()),
                    });
                    continue;
                }
                NormalizedQuantity::Skip(reason) => {
                    if *reason != "empty" && skipped_cells.len() < 250 {
                        if let Some(c) = cell {
                            skipped_cells.push(SkippedCell {
                                column: c.address.clone(),
                                reason: if *reason == "zero" {
                                    "Kuantitas nol diabaikan.".into()
                                } else {
                                    "Tanda strip diabaikan.".into()
                                },
                                row: excel_row,
                                sheet: worksheet.sheet_name.clone(),
                            });
                        }
                    }
                }
            }
        }

        if items.is_empty() {
            skipped_rows.push(SkippedRow {
                reason: "Cabang tidak memiliki barang dengan kuantitas lebih dari 0.".into(),
                row: excel_row,
                sheet: worksheet.sheet_name.clone(),
            });
            warnings.push(ImportIssue {
                code: "EMPTY_BRANCH_SKIPPED".into(),
                column: None,
                message: format!(
                    "Cabang {} tidak memiliki barang dengan kuantitas lebih dari 0 dan tidak dibuatkan surat jalan.",
                    normalized_branch.branch_name
                ),
                row: Some(excel_row),
                sheet: Some(worksheet.sheet_name.clone()),
            });
            row_index += 1;
            continue;
        }
        if branch_keys.contains(&normalized_branch.normalized_branch_name) {
            errors.push(ImportIssue {
                code: "DUPLICATE_BRANCH".into(),
                column: None,
                message: format!(
                    "Nama cabang {} muncul lebih dari sekali setelah normalisasi.",
                    normalized_branch.branch_name
                ),
                row: Some(excel_row),
                sheet: Some(worksheet.sheet_name.clone()),
            });
            row_index += 1;
            continue;
        }
        branch_keys.insert(normalized_branch.normalized_branch_name.clone());
        delivery_notes.push(ParsedDeliveryNote {
            branch_name: normalized_branch.branch_name,
            items,
            normalized_branch_name: normalized_branch.normalized_branch_name,
            original_branch_name: normalized_branch.original_branch_name,
        });
        row_index += 1;
    }

    MatrixTransformation {
        delivery_notes,
        errors,
        skipped_cells,
        skipped_rows,
        warnings,
    }
}

// ---------------------------------------------------------------------------
// parse-worksheet.ts
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct SelectedWorksheet {
    pub header: HeaderCandidate,
    pub worksheet: WorksheetInspection,
}

pub fn parse_worksheet(selected: SelectedWorksheet) -> Result<ParsedImport, ImportPipelineError> {
    let SelectedWorksheet { header, worksheet } = selected;
    let metadata = extract_purchase_order_metadata(&worksheet, &header)?;
    let transformed = transform_matrix(&worksheet, &header);
    let row_consistency = if header.data_row_count == 0 {
        0.0
    } else {
        transformed.delivery_notes.len() as f64 / header.data_row_count as f64
    };
    let confidence = calculate_confidence(&ConfidenceSignals {
        branch_header_found: (header.branch_column_index as i64) >= 0,
        data_row_count: transformed.delivery_notes.len() as i64,
        po_number_found: !metadata.po_number.is_empty(),
        product_column_count: header.product_columns.len() as i64,
        quantity_error_count: header.quantity_error_count,
        quantity_value_count: header.quantity_value_count,
        row_consistency,
    });

    let diagnostics = ParsedImportDiagnostics {
        errors: transformed.errors.clone(),
        header_row: worksheet.origin_row_index + header.header_row_index as i64 + 1,
        skipped_cells: transformed.skipped_cells.clone(),
        skipped_rows: transformed.skipped_rows.clone(),
        warnings: [
            metadata.warnings.clone(),
            transformed.warnings.clone(),
        ]
        .concat(),
    };
    let item_count: i64 = transformed
        .delivery_notes
        .iter()
        .map(|n| n.items.len() as i64)
        .sum();
    let parsed_import = ParsedImport {
        company_code: metadata.company_code,
        company_name: metadata.company_name,
        confidence,
        delivery_notes: transformed.delivery_notes,
        detected_sheet: worksheet.sheet_name.clone(),
        diagnostics,
        normalized_po_number: metadata.normalized_po_number,
        period: metadata.period,
        po_number: metadata.po_number,
        summary: ParsedImportSummary {
            delivery_note_count: 0, // filled below (struct moved fields)
            item_count,
            product_column_count: header.product_columns.len() as i64,
        },
    };
    // summary counts derived from delivery notes (TS builds them inline)
    let mut parsed_import = parsed_import;
    parsed_import.summary.delivery_note_count = parsed_import.delivery_notes.len() as i64;

    if let Some(zod_message) = validate_parsed_import(&parsed_import) {
        let code = if confidence < MIN_IMPORT_CONFIDENCE {
            "LOW_IMPORT_CONFIDENCE"
        } else {
            "PARSED_RESULT_INVALID"
        };
        let message = if confidence < MIN_IMPORT_CONFIDENCE {
            "Tingkat keyakinan deteksi struktur terlalu rendah untuk import otomatis."
        } else {
            "Hasil pembacaan Excel tidak memenuhi aturan data surat jalan."
        };
        let mut validation_issues = vec![ImportIssue::with_sheet(
            code,
            &zod_message,
            &parsed_import.detected_sheet,
        )];
        let mut all_issues = transformed.errors.clone();
        all_issues.append(&mut validation_issues);
        return Err(ImportPipelineError::with_diagnostics(
            code,
            message,
            parsed_import.diagnostics.clone(),
            all_issues,
        ));
    }
    Ok(parsed_import)
}

// ---------------------------------------------------------------------------
// inspect-workbook.ts (calamine) + find-candidate-sheets.ts
// ---------------------------------------------------------------------------

fn visibility_of(v: SheetVisible) -> Visibility {
    match v {
        SheetVisible::Visible => Visibility::Visible,
        SheetVisible::Hidden => Visibility::Hidden,
        SheetVisible::VeryHidden => Visibility::VeryHidden,
    }
}

fn visibility_bonus(v: Visibility) -> i64 {
    match v {
        Visibility::Visible => 15,
        Visibility::Hidden => 3,
        Visibility::VeryHidden => 0,
    }
}

pub fn encode_cell_address(row: u32, col: u32) -> String {
    // XLSX.utils.encode_cell: A1 notation, row is 1-based in output.
    let mut col_name = String::new();
    let mut c = col;
    loop {
        let rem = (c % 26) as u8;
        col_name.push((b'A' + rem) as char);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    let reversed: String = col_name.chars().rev().collect();
    format!("{}{}", reversed, row + 1)
}

fn data_to_cell_value(data: &Data) -> CellValue {
    match data {
        Data::Empty => CellValue::Null,
        Data::String(s) => CellValue::Str(s.clone()),
        Data::Int(i) => CellValue::Number(*i as f64),
        Data::Float(f) => CellValue::Number(*f),
        Data::Bool(b) => CellValue::Bool(*b),
        Data::DateTime(dt) => CellValue::DateTime(dt.as_f64()),
        Data::DateTimeIso(s) => CellValue::Str(s.clone()),
        Data::DurationIso(s) => CellValue::Str(s.clone()),
        Data::Error(_) => CellValue::Null,
    }
}

fn inspect_range<R: Reader<std::io::Cursor<Vec<u8>>>>(
    workbook: &mut R,
    sheet_name: &str,
    visibility: Visibility,
) -> WorksheetInspection {
    let range = match workbook.worksheet_range(sheet_name) {
        Ok(r) => r,
        Err(_) => return WorksheetInspection::empty(sheet_name.to_string(), visibility),
    };
    let start = range.start().unwrap_or((0, 0));
    let (origin_row, origin_col) = (start.0 as i64, start.1 as i64);
    let width = range.width();
    let mut rows: Vec<Vec<WorkbookCell>> = Vec::new();
    for (r_offset, row) in range.rows().enumerate() {
        let abs_row = start.0 + r_offset as u32;
        let mut cells: Vec<WorkbookCell> = Vec::with_capacity(width);
        for (c_offset, data) in row.iter().enumerate() {
            let abs_col = start.1 + c_offset as u32;
            cells.push(WorkbookCell {
                address: encode_cell_address(abs_row, abs_col),
                value: data_to_cell_value(data),
                has_formula: false,
            });
        }
        rows.push(cells);
    }
    let mut metadata_candidates: Vec<String> = Vec::new();
    for row in &rows {
        for cell in row {
            if let CellValue::Str(s) = &cell.value {
                if contains_metadata_keyword(s) {
                    metadata_candidates.push(s.clone());
                    if metadata_candidates.len() >= 100 {
                        break;
                    }
                }
            }
        }
        if metadata_candidates.len() >= 100 {
            break;
        }
    }
    let header_candidates = find_header_candidates(&rows, sheet_name);
    WorksheetInspection {
        column_count: width as i64,
        header_candidates,
        metadata_candidates,
        origin_column_index: origin_col,
        origin_row_index: origin_row,
        rows,
        sheet_name: sheet_name.to_string(),
        visibility,
    }
}

fn contains_metadata_keyword(s: &str) -> bool {
    // /\b(?:po|purchase\s+order|periode|lampiran)\b/iu (manual scan)
    let lowered = s.to_lowercase();
    for kw in ["po", "purchase order", "periode", "lampiran"] {
        let mut from = 0usize;
        while let Some(rel) = lowered[from..].find(kw) {
            let start = from + rel;
            let before_ok = start == 0
                || !lowered.as_bytes()[start - 1].is_ascii_alphanumeric();
            let end = start + kw.len();
            let after_ok = end >= lowered.len()
                || !lowered.as_bytes()[end].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
            from = start + kw.len();
        }
    }
    false
}

pub struct WorkbookInspection {
    pub sheets: Vec<WorksheetInspection>,
}

pub fn inspect_workbook(buffer: &[u8]) -> Result<WorkbookInspection, ImportPipelineError> {
    let unreadable = || {
        ImportPipelineError::new("WORKBOOK_UNREADABLE", "File tidak dapat dibaca sebagai Excel.")
    };
    // Try xlsx (zip) then xls (ole), mirroring XLSX.read sniffing.
    let mut by_names: Vec<(String, Visibility)> = Vec::new();
    let mut sheets: Vec<WorksheetInspection> = Vec::new();

    if let Ok(mut wb) = open_workbook_from_rs::<Xlsx<_>, _>(Cursor::new(buffer.to_vec())) {
        by_names = wb
            .sheets_metadata()
            .iter()
            .map(|s| (s.name.clone(), visibility_of(s.visible)))
            .collect();
        for (name, vis) in &by_names {
            sheets.push(inspect_range(&mut wb, name, *vis));
        }
        return Ok(WorkbookInspection { sheets });
    }
    if let Ok(mut wb) = open_workbook_from_rs::<Xls<_>, _>(Cursor::new(buffer.to_vec())) {
        by_names = wb
            .sheets_metadata()
            .iter()
            .map(|s| (s.name.clone(), visibility_of(s.visible)))
            .collect();
        for (name, vis) in &by_names {
            sheets.push(inspect_range(&mut wb, name, *vis));
        }
        return Ok(WorkbookInspection { sheets });
    }
    Err(unreadable())
}

pub fn find_candidate_sheets(
    inspection: &WorkbookInspection,
) -> Result<SelectedWorksheet, ImportPipelineError> {
    let mut candidates: Vec<(i64, WorksheetInspection)> = inspection
        .sheets
        .iter()
        .filter(|s| !s.header_candidates.is_empty())
        .map(|s| (s.header_candidates[0].score + visibility_bonus(s.visibility), s.clone()))
        .collect();
    candidates.sort_by(|a, b| b.0.cmp(&a.0));

    let (best_score, best_sheet) = match candidates.first() {
        Some(c) => c.clone(),
        None => {
            return Err(ImportPipelineError::new(
                "SHEET_NOT_FOUND",
                "Sheet data utama tidak ditemukan.",
            ));
        }
    };
    if let Some((second_score, second_sheet)) = candidates.get(1) {
        if best_score - second_score <= SHEET_AMBIGUITY_MARGIN {
            return Err(ImportPipelineError::with_issues(
                "AMBIGUOUS_SHEET",
                "Struktur Excel ambigu dan belum dapat di-import otomatis.",
                vec![ImportIssue::new(
                    "AMBIGUOUS_SHEET",
                    &format!(
                        "Sheet \"{}\" dan \"{}\" memiliki tingkat kecocokan yang hampir sama.",
                        best_sheet.sheet_name, second_sheet.sheet_name
                    ),
                )],
            ));
        }
    }
    let header = detect_header_row(&best_sheet.header_candidates, &best_sheet.sheet_name)?;
    Ok(SelectedWorksheet {
        header,
        worksheet: best_sheet,
    })
}

/// Port of `parseWorkbookBuffer`.
pub fn parse_workbook_buffer(buffer: &[u8]) -> Result<ParsedImport, ImportPipelineError> {
    let inspection = inspect_workbook(buffer)?;
    let selected = find_candidate_sheets(&inspection)?;
    parse_worksheet(selected)
}

// ---------------------------------------------------------------------------
// Test fixtures (port of __tests__/fixtures.ts makeWorksheet/makeInspection)
// ---------------------------------------------------------------------------

#[cfg(test)]
pub fn make_cell(value: CellValue, col: u32, row: u32) -> WorkbookCell {
    WorkbookCell {
        address: encode_cell_address(row, col),
        value,
        has_formula: false,
    }
}

#[cfg(test)]
pub fn cell_value_str(s: &str) -> CellValue {
    CellValue::Str(s.to_string())
}

#[cfg(test)]
pub fn make_worksheet(
    rows_in: &[&[CellValue]],
    name: &str,
    visibility: Visibility,
    origin_col: i64,
    origin_row: i64,
) -> WorksheetInspection {
    let width = rows_in.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut rows: Vec<Vec<WorkbookCell>> = Vec::new();
    for (ri, row) in rows_in.iter().enumerate() {
        let mut cells: Vec<WorkbookCell> = Vec::new();
        for ci in 0..width {
            let v = row.get(ci).cloned().unwrap_or(CellValue::Null);
            cells.push(WorkbookCell {
                address: encode_cell_address(
                    (origin_row as u32) + ri as u32,
                    (origin_col as u32) + ci as u32,
                ),
                value: v,
                has_formula: false,
            });
        }
        rows.push(cells);
    }
    let mut metadata_candidates = Vec::new();
    for row in &rows {
        for cell in row {
            if let CellValue::Str(s) = &cell.value {
                if contains_metadata_keyword(s) && metadata_candidates.len() < 100 {
                    metadata_candidates.push(s.clone());
                }
            }
        }
    }
    let header_candidates = find_header_candidates(&rows, name);
    WorksheetInspection {
        column_count: width as i64,
        header_candidates,
        metadata_candidates,
        origin_column_index: origin_col,
        origin_row_index: origin_row,
        rows,
        sheet_name: name.to_string(),
        visibility,
    }
}

#[cfg(test)]
pub fn make_inspection(sheets: Vec<WorksheetInspection>) -> WorkbookInspection {
    WorkbookInspection { sheets }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> CellValue {
        CellValue::Str(v.to_string())
    }
    fn n(v: f64) -> CellValue {
        CellValue::Number(v)
    }
    fn z() -> CellValue {
        CellValue::Null
    }

    #[test]
    fn detection_dynamic_sheet() {
        // ported detection.test.ts case 1
        let hidden = make_worksheet(
            &[&[s("Catatan internal")], &[s("Tidak ada struktur data")]],
            "Sheet Pertama",
            Visibility::Hidden,
            0,
            0,
        );
        let dynamic = make_worksheet(
            &[
                &[s("Lampiran PO SOF 999/PPU SOF CCM/VIII/2026")],
                &[],
                &[],
                &[s("Produk Awal"), s("Nomor"), s("Nama Cabang"), s("Produk Tambahan")],
                &[n(10.0), n(1.0), s("Cianjur"), n(5.0)],
                &[],
                &[z(), z(), s("Grand Total"), n(15.0)],
            ],
            "Nama Sheet Berbeda",
            Visibility::Visible,
            2,
            4,
        );
        let selected = find_candidate_sheets(&make_inspection(vec![hidden, dynamic]))
            .expect("selected");
        assert_eq!(selected.worksheet.sheet_name, "Nama Sheet Berbeda");
        assert_eq!(selected.header.header_row_index, 3);
        assert_eq!(selected.header.branch_column_index, 2);
        assert_eq!(selected.header.product_columns.len(), 2);
    }

    #[test]
    fn detection_ambiguous_header_rejected() {
        let sheet = make_worksheet(
            &[
                &[s("PO SOF 100/ABC/VII/2026")],
                &[s("No"), s("Cabang"), s("Produk A")],
                &[n(1.0), s("Cabang A"), n(5.0)],
                &[],
                &[s("No"), s("Cabang"), s("Produk A")],
                &[n(2.0), s("Cabang B"), n(7.0)],
            ],
            "Data",
            Visibility::Visible,
            0,
            0,
        );
        let err = detect_header_row(&sheet.header_candidates, &sheet.sheet_name).unwrap_err();
        assert!(err.message.to_lowercase().contains("ambigu"));
    }

    #[test]
    fn detection_ambiguous_sheets_rejected() {
        let mk = |name: &str| {
            make_worksheet(
                &[
                    &[s("PO SOF 100/ABC/VII/2026")],
                    &[s("No"), s("Cabang"), s("Produk A")],
                    &[n(1.0), s("Cabang A"), n(5.0)],
                ],
                name,
                Visibility::Visible,
                0,
                0,
            )
        };
        let err = find_candidate_sheets(&make_inspection(vec![mk("Kandidat A"), mk("Kandidat B")]))
            .unwrap_err();
        assert!(err.message.to_lowercase().contains("ambigu"));
    }

    #[test]
    fn metadata_extraction() {
        let sheet = make_worksheet(
            &[
                &[s("Lampiran PO SOF 678/PPU SOF CCM/VII/2026")],
                &[s("No"), s("Cabang"), s("Kartu Pembayaran")],
                &[n(1.0), s("Cianjur"), n(1000.0)],
            ],
            "Data",
            Visibility::Visible,
            0,
            0,
        );
        let header = detect_header_row(&sheet.header_candidates, &sheet.sheet_name).expect("header");
        let meta = extract_purchase_order_metadata(&sheet, &header).expect("meta");
        assert_eq!(meta.company_code, "SOF");
        assert_eq!(meta.company_name, "PT. SUMMIT OTO FINANCE");
        assert_eq!(meta.normalized_po_number, "678/PPU SOF CCM/VII/2026");
        assert_eq!(meta.period.as_deref(), Some("2026-07"));
        assert_eq!(meta.po_number, "678/PPU SOF CCM/VII/2026");
    }

    #[test]
    fn summary_rows() {
        for v in ["Total", "GRAND TOTAL", "Subtotal Cabang", "Jumlah keseluruhan"] {
            assert!(is_summary_row(&s(v)), "{}", v);
        }
        assert!(!is_summary_row(&s("Cianjur")));
    }

    #[test]
    fn confidence_bounds() {
        let c = calculate_confidence(&ConfidenceSignals {
            branch_header_found: true,
            data_row_count: 92,
            po_number_found: true,
            product_column_count: 15,
            quantity_error_count: 0,
            quantity_value_count: 462,
            row_consistency: 1.0,
        });
        assert_eq!(c, 100);
    }

    #[test]
    fn transform_matrix_happy_path() {
        // ported transform-validation.test.ts happy path
        let sheet = make_worksheet(
            &[
                &[s("PO SOF 101/ABC/VII/2026")],
                &[s("No"), s("Cabang"), s("Produk A"), s("Produk B")],
                &[n(1.0), s(" Cianjur "), s("1.000"), s("-")],
                &[n(2.0), s("Cabang Kosong"), n(0.0), z()],
                &[z(), s("Grand Total"), n(1000.0), n(0.0)],
            ],
            "Data",
            Visibility::Visible,
            0,
            0,
        );
        let header = detect_header_row(&sheet.header_candidates, &sheet.sheet_name).expect("header");
        let result = transform_matrix(&sheet, &header);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert_eq!(result.delivery_notes.len(), 1);
        let note = &result.delivery_notes[0];
        assert_eq!(note.branch_name, "Cianjur");
        assert_eq!(note.original_branch_name, " Cianjur ");
        assert_eq!(note.normalized_branch_name, "cianjur");
        assert_eq!(note.items.len(), 1);
        assert_eq!(note.items[0].quantity, "1000");
        assert_eq!(note.items[0].display_product_name, "Produk A");
        assert_eq!(result.skipped_rows.len(), 2);
    }

    #[test]
    fn transform_matrix_invalid_quantity() {
        let sheet = make_worksheet(
            &[
                &[s("PO SOF 101/ABC/VII/2026")],
                &[s("No"), s("Cabang"), s("Produk A")],
                &[n(1.0), s("Cianjur"), s("invalid")],
                &[n(2.0), s("Bandung"), n(5.0)],
            ],
            "Data",
            Visibility::Visible,
            0,
            0,
        );
        let header = detect_header_row(&sheet.header_candidates, &sheet.sheet_name).expect("header");
        let result = transform_matrix(&sheet, &header);
        assert_eq!(result.errors.len(), 1);
        assert_eq!(result.errors[0].code, "INVALID_QUANTITY");
        assert_eq!(result.errors[0].row, Some(3));
    }
}
