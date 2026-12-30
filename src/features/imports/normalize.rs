//! Port of `features/imports/normalization/*.ts` + `config/product-display-mappings.ts`.
//! ponytail: no unicode-normalization crate in Cargo.toml, so NFKC is approximated
//! by whitespace collapse (same ceilings as po/shared.rs). Upgrade when a unicode
//! crate is approved. `\p{L}` regexes replaced with `char::is_alphabetic`.

use crate::features::imports::types::{CellValue, WorkbookCell};

// ---------------------------------------------------------------------------
// normalize-key.ts
// ---------------------------------------------------------------------------

pub fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn normalize_lookup_key(value: &str) -> String {
    let lowered = collapse_whitespace(value).to_lowercase();
    // JS: replace(/\s*([()[\]/-])\s*/gu, "$1") — note: class is () [ ] / -
    let boundary = |c: &char| matches!(c, '(' | ')' | '[' | ']' | '/' | '-');
    let chars: Vec<char> = lowered.chars().collect();
    let mut out = String::with_capacity(lowered.len());
    for (i, c) in chars.iter().enumerate() {
        if *c == ' ' {
            let prev = out.chars().last();
            let next = chars.get(i + 1).copied();
            if prev.map(|p| boundary(&p)).unwrap_or(false)
                || next.map(|n| boundary(&n)).unwrap_or(false)
            {
                continue;
            }
        }
        out.push(*c);
    }
    out
}

pub fn normalize_header_value_cell(value: &CellValue) -> String {
    match value {
        CellValue::Str(s) => normalize_header_value_str(s),
        CellValue::Number(n) => normalize_header_value_str(&js_number_to_string(*n)),
        _ => String::new(),
    }
}

pub fn normalize_header_value_str(value: &str) -> String {
    let collapsed = collapse_whitespace(value).to_lowercase();
    let stripped: String = collapsed.chars().filter(|c| *c != '.' && *c != ':').collect();
    collapse_whitespace(&stripped)
}

// ---------------------------------------------------------------------------
// normalize-branch-name.ts / normalize-po-number.ts / normalize-product-name.ts
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedBranchName {
    pub branch_name: String,
    pub normalized_branch_name: String,
    pub original_branch_name: String,
}

pub fn normalize_branch_name(value: &str) -> NormalizedBranchName {
    let branch_name = collapse_whitespace(value);
    NormalizedBranchName {
        normalized_branch_name: normalize_lookup_key(&branch_name),
        branch_name,
        original_branch_name: value.to_string(),
    }
}

pub fn normalize_po_number(value: &str) -> String {
    let upper = collapse_whitespace(value).to_uppercase();
    let chars: Vec<char> = upper.chars().collect();
    let mut out = String::with_capacity(upper.len());
    for (i, c) in chars.iter().enumerate() {
        if *c == ' ' {
            if matches!(out.chars().last(), Some('/') | Some('-')) {
                continue;
            }
            if matches!(chars.get(i + 1), Some('/') | Some('-')) {
                continue;
            }
        }
        out.push(*c);
    }
    out
}

pub fn normalize_product_name(value: &str) -> String {
    normalize_lookup_key(value)
}

// ---------------------------------------------------------------------------
// format-product-display-name.ts (+ product-display-mappings.ts config)
// ---------------------------------------------------------------------------

pub fn product_display_mapping(normalized: &str) -> Option<&'static str> {
    match normalized {
        "stiker label kendaraan tarikan(inventory)" => {
            Some("Stiker Label Kendaraan Tarikan")
        }
        _ => None,
    }
}

fn is_acronym(upper: &str) -> bool {
    matches!(upper, "BASTK" | "HVS" | "PO" | "SOF")
}

fn map_letter_words(value: &str, f: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(value.len());
    let mut word = String::new();
    for c in value.chars() {
        if c.is_alphabetic() {
            word.push(c);
        } else {
            if !word.is_empty() {
                out.push_str(&f(&word));
                word.clear();
            }
            out.push(c);
        }
    }
    if !word.is_empty() {
        out.push_str(&f(&word));
    }
    out
}

fn normalize_parenthesis_spacing(value: &str) -> String {
    // JS: value.replace(/\(\s+/gu, "(").replace(/\s+\)/gu, ")")
    let mut step1 = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        step1.push(c);
        if c == '(' {
            while matches!(chars.peek(), Some(ch) if ch.is_whitespace()) {
                chars.next();
            }
        }
    }
    let mut out = String::with_capacity(step1.len());
    let mut pending_space = false;
    for c in step1.chars() {
        if c.is_whitespace() {
            pending_space = true;
            continue;
        }
        if c == ')' {
            pending_space = false;
            out.push(c);
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(c);
        }
    }
    // trailing whitespace already collapsed upstream; trim to be safe
    out.trim_end().to_string()
}

fn apply_configured_acronyms(value: &str) -> String {
    map_letter_words(value, |word| {
        let upper = word.to_uppercase();
        if is_acronym(&upper) {
            upper
        } else {
            word.to_string()
        }
    })
}

fn to_readable_title_case(value: &str) -> String {
    map_letter_words(value, |word| {
        let upper = word.to_uppercase();
        if is_acronym(&upper) {
            return upper;
        }
        let mut chs = word.chars();
        match chs.next() {
            None => String::new(),
            Some(first) => {
                let mut s: String = first.to_uppercase().collect();
                s.push_str(&chs.as_str().to_lowercase());
                s
            }
        }
    })
}

pub fn format_product_display_name(value: &str) -> String {
    let cleaned = normalize_parenthesis_spacing(&collapse_whitespace(value));
    let normalized = normalize_product_name(&cleaned);
    if let Some(mapped) = product_display_mapping(&normalized) {
        return mapped.to_string();
    }
    let letters: String = cleaned.chars().filter(|c| c.is_alphabetic()).collect();
    let is_all_uppercase = !letters.is_empty()
        && letters == letters.to_uppercase()
        && letters != letters.to_lowercase();
    if is_all_uppercase {
        to_readable_title_case(&cleaned)
    } else {
        apply_configured_acronyms(&cleaned)
    }
}

// ---------------------------------------------------------------------------
// normalize-quantity.ts
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum NormalizedQuantity {
    Valid(String),
    Skip(&'static str), // "empty" | "zero" | "dash"
    Error {
        code: &'static str,
        message: &'static str,
    },
}

impl NormalizedQuantity {
    pub fn is_valid(&self) -> bool {
        matches!(self, NormalizedQuantity::Valid(_))
    }
    pub fn error_code(&self) -> Option<&'static str> {
        match self {
            NormalizedQuantity::Error { code, .. } => Some(code),
            _ => None,
        }
    }
    pub fn value_str(&self) -> Option<&str> {
        match self {
            NormalizedQuantity::Valid(v) => Some(v.as_str()),
            _ => None,
        }
    }
}

/// JS `Number#toString` for the magnitudes Excel quantities take.
/// Rust `{}` for f64 matches JS for integers < 1e21 and plain decimals;
/// exponents differ (JS switches at 1e21 / 1e-7) — quantities never reach that.
pub fn js_number_to_string(n: f64) -> String {
    if n == 0.0 {
        return "0".to_string();
    }
    if n.fract() == 0.0 && n.abs() < 1e21 {
        format!("{}", n as i64)
    } else {
        let mut s = format!("{}", n);
        if s.contains('e') || s.contains('E') {
            // JS uses plain decimal for 1e-6..1e21; expand small exponents.
            s = format!("{:.15}", n);
            while s.contains('.') && s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
        s
    }
}

fn canonicalize_decimal(value: &str) -> Option<String> {
    let compact: String = value.chars().filter(|c| !c.is_whitespace()).collect();
    if !is_decimal_like(&compact) {
        return None;
    }
    let unsigned = compact.strip_prefix('+').unwrap_or(&compact);
    let has_dot = unsigned.contains('.');
    let has_comma = unsigned.contains(',');
    let canonical: String;
    if has_dot && has_comma {
        let decimal_sep = if unsigned.rfind('.').unwrap() > unsigned.rfind(',').unwrap() {
            '.'
        } else {
            ','
        };
        let thousands_sep = if decimal_sep == '.' { ',' } else { '.' };
        let pieces: Vec<&str> = unsigned.split(decimal_sep).collect();
        if pieces.len() != 2 {
            return None;
        }
        let integer_part: Vec<&str> = pieces[0].split(thousands_sep).collect();
        let fraction_part = pieces[1];
        let valid_thousands = (1..=3).contains(&integer_part[0].len())
            && integer_part[1..].iter().all(|p| p.len() == 3);
        if !valid_thousands || !fraction_part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        canonical = format!("{}.{}", integer_part.concat(), fraction_part);
    } else if has_dot || has_comma {
        let separator = if has_dot { '.' } else { ',' };
        let is_thousands = {
            let parts: Vec<&str> = unsigned.split(separator).collect();
            // ^\d{1,3}(?:SEP\d{3})+$
            parts.len() >= 2
                && (1..=3).contains(&parts[0].len())
                && parts[0].bytes().all(|b| b.is_ascii_digit())
                && parts[1..]
                    .iter()
                    .all(|p| p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()))
        };
        if is_thousands {
            canonical = unsigned.replace(separator, "");
        } else {
            canonical = unsigned.replacen(separator, ".", 1);
        }
        if canonical.matches('.').count() > 1 {
            return None;
        }
    } else {
        canonical = unsigned.to_string();
    }
    if !is_canonical_decimal(&canonical) {
        return None;
    }
    let (integer_part, fraction_part) = match canonical.find('.') {
        Some(i) => (&canonical[..i], Some(&canonical[i + 1..])),
        None => (canonical.as_str(), None),
    };
    let normalized_integer = {
        let t = integer_part.trim_start_matches('0');
        if t.is_empty() {
            "0"
        } else {
            t
        }
    };
    let normalized_fraction = fraction_part.map(|f| f.trim_end_matches('0'));
    match normalized_fraction {
        Some(f) if !f.is_empty() => Some(format!("{}.{}", normalized_integer, f)),
        _ => Some(normalized_integer.to_string()),
    }
}

fn is_decimal_like(s: &str) -> bool {
    // /^[+]?\d+(?:[.,]\d+)*$/
    let rest = s.strip_prefix('+').unwrap_or(s);
    if rest.is_empty() {
        return false;
    }
    rest.split(['.', ','])
        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn is_canonical_decimal(s: &str) -> bool {
    // /^\d+(?:\.\d+)?$/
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

fn is_zero_canonical(c: &str) -> bool {
    // /^0(?:\.0+)?$/
    c == "0" || (c.starts_with("0.") && c[2..].bytes().all(|b| b == b'0') && c.len() > 2)
}

fn invalid_quantity() -> NormalizedQuantity {
    NormalizedQuantity::Error {
        code: "INVALID_QUANTITY",
        message: "Kuantitas harus berupa angka yang valid.",
    }
}

/// `has_formula` + cached value, mirroring the TS WorkbookCell branch.
/// Plain values pass a synthetic cell with has_formula=false.
pub fn normalize_quantity_cell(cell: &WorkbookCell) -> NormalizedQuantity {
    normalize_quantity_value(&cell.value, cell.has_formula)
}

pub fn normalize_quantity_value(value: &CellValue, has_formula: bool) -> NormalizedQuantity {
    if has_formula && (matches!(value, CellValue::Null) || matches!(value, CellValue::Str(s) if s.is_empty())) {
        return NormalizedQuantity::Error {
            code: "FORMULA_RESULT_MISSING",
            message: "Formula Excel tidak memiliki hasil tersimpan yang dapat dibaca.",
        };
    }
    match value {
        CellValue::Null => NormalizedQuantity::Skip("empty"),
        CellValue::Str(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return NormalizedQuantity::Skip("empty");
            }
            if matches!(trimmed, "-" | "–" | "—") {
                return NormalizedQuantity::Skip("dash");
            }
            if trimmed.starts_with('-') {
                return NormalizedQuantity::Error {
                    code: "NEGATIVE_QUANTITY",
                    message: "Kuantitas tidak boleh bernilai negatif.",
                };
            }
            match canonicalize_decimal(trimmed) {
                None => invalid_quantity(),
                Some(c) if is_zero_canonical(&c) => NormalizedQuantity::Skip("zero"),
                Some(c) => NormalizedQuantity::Valid(c),
            }
        }
        CellValue::Number(n) => {
            if !n.is_finite() {
                return invalid_quantity();
            }
            if *n < 0.0 {
                return NormalizedQuantity::Error {
                    code: "NEGATIVE_QUANTITY",
                    message: "Kuantitas tidak boleh bernilai negatif.",
                };
            }
            if *n == 0.0 {
                return NormalizedQuantity::Skip("zero");
            }
            NormalizedQuantity::Valid(js_number_to_string(*n))
        }
        _ => invalid_quantity(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_str(s: &str) -> WorkbookCell {
        WorkbookCell {
            address: "A1".into(),
            value: CellValue::Str(s.to_string()),
            has_formula: false,
        }
    }
    fn cell_num(n: f64) -> WorkbookCell {
        WorkbookCell {
            address: "A1".into(),
            value: CellValue::Number(n),
            has_formula: false,
        }
    }
    fn formula_cell(value: CellValue) -> WorkbookCell {
        WorkbookCell {
            address: "C8".into(),
            value,
            has_formula: true,
        }
    }

    #[test]
    fn quantity_valid_cases() {
        // ported normalization.test.ts it.each valid rows
        assert_eq!(normalize_quantity_cell(&cell_num(1000.0)), NormalizedQuantity::Valid("1000".into()));
        assert_eq!(normalize_quantity_cell(&cell_str("1000")), NormalizedQuantity::Valid("1000".into()));
        assert_eq!(normalize_quantity_cell(&cell_str("1.000")), NormalizedQuantity::Valid("1000".into()));
        assert_eq!(normalize_quantity_cell(&cell_str("1,000")), NormalizedQuantity::Valid("1000".into()));
        assert_eq!(normalize_quantity_cell(&cell_str("1.234,50")), NormalizedQuantity::Valid("1234.5".into()));
        assert_eq!(normalize_quantity_cell(&cell_str("1,234.50")), NormalizedQuantity::Valid("1234.5".into()));
    }

    #[test]
    fn quantity_skip_cases() {
        assert_eq!(normalize_quantity_cell(&cell_str("")), NormalizedQuantity::Skip("empty"));
        assert_eq!(normalize_quantity_cell(&cell_str("   ")), NormalizedQuantity::Skip("empty"));
        assert_eq!(normalize_quantity_cell(&cell_str("-")), NormalizedQuantity::Skip("dash"));
        assert_eq!(normalize_quantity_cell(&cell_num(0.0)), NormalizedQuantity::Skip("zero"));
        assert_eq!(normalize_quantity_cell(&cell_str("0")), NormalizedQuantity::Skip("zero"));
    }

    #[test]
    fn quantity_error_cases() {
        assert_eq!(normalize_quantity_cell(&cell_num(-1.0)).error_code(), Some("NEGATIVE_QUANTITY"));
        assert_eq!(normalize_quantity_cell(&cell_str("seribu")).error_code(), Some("INVALID_QUANTITY"));
    }

    #[test]
    fn quantity_formula_cases() {
        // ported: cached result valid, missing result rejected
        assert_eq!(
            normalize_quantity_cell(&formula_cell(CellValue::Number(25.0))),
            NormalizedQuantity::Valid("25".into())
        );
        assert_eq!(
            normalize_quantity_cell(&formula_cell(CellValue::Null)).error_code(),
            Some("FORMULA_RESULT_MISSING")
        );
    }

    #[test]
    fn branch_and_po_normalization() {
        let b = normalize_branch_name("  ST   Berau  ");
        assert_eq!(b.branch_name, "ST Berau");
        assert_eq!(b.normalized_branch_name, "st berau");
        assert_eq!(b.original_branch_name, "  ST   Berau  ");

        assert_eq!(
            normalize_po_number(" 678 / ppu  sof / VII / 2026 "),
            "678/PPU SOF/VII/2026"
        );
        assert_eq!(
            normalize_product_name(" Kop  Surat SOF ( HVS ) "),
            "kop surat sof(hvs)"
        );
    }

    #[test]
    fn product_display_names() {
        assert_eq!(
            format_product_display_name("Stiker Label Kendaraan Tarikan ( Inventory )"),
            "Stiker Label Kendaraan Tarikan"
        );
        assert_eq!(
            format_product_display_name("Kop Surat sof ( hvs )"),
            "Kop Surat SOF (HVS)"
        );
        assert_eq!(
            format_product_display_name("KOP SURAT SOF (HVS)"),
            "Kop Surat SOF (HVS)"
        );
    }
}
