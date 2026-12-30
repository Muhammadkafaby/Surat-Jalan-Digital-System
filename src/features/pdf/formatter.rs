// Port of src/lib/delivery-note-template/formatter.ts
use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc};

pub const INDONESIAN_MONTHS: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateParts {
    pub day: u32,
    pub month: u32,
    pub year: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct IndonesiaPrintDateParts {
    pub day_month: String,
    pub century: String,
    pub year_suffix: String,
    pub label: String,
}

/// TS `dateParts(Date|string)`: Date uses UTC fields; string must match
/// `YYYY-MM-DD` (optional `T...`) and be a real calendar date.
pub fn date_parts_str(value: &str) -> Option<DateParts> {
    let t = value.trim();
    let bytes = t.as_bytes();
    if bytes.len() < 10
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || !(bytes.len() == 10 || bytes.get(10) == Some(&b'T'))
    {
        return None;
    }
    let year: i32 = t.get(0..4)?.parse().ok()?;
    let month: u32 = t.get(5..7)?.parse().ok()?;
    let day: u32 = t.get(8..10)?.parse().ok()?;
    // Reject non-digits (parse alone would accept "+1" etc. in some slots).
    if !t[0..4].bytes().all(|b| b.is_ascii_digit())
        || !t[5..7].bytes().all(|b| b.is_ascii_digit())
        || !t[8..10].bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    NaiveDate::from_ymd_opt(year, month, day)?;
    Some(DateParts { day, month, year })
}

pub fn date_parts_dt(value: &DateTime<Utc>) -> DateParts {
    DateParts {
        day: value.day(),
        month: value.month(),
        year: value.year(),
    }
}

fn month_name(month: u32) -> &'static str {
    INDONESIAN_MONTHS
        .get((month.saturating_sub(1)) as usize)
        .copied()
        .unwrap_or("")
}

/// `formatBusinessDate(Date|string|null)` for a `YYYY-MM-DD` string (mapper dateKey).
pub fn format_business_date_str(value: Option<&str>) -> String {
    let Some(v) = value else { return String::new() };
    match date_parts_str(v) {
        Some(p) => format!(
            "{} {} {}",
            p.day,
            month_name(p.month),
            p.year
        ),
        None => String::new(),
    }
}

pub fn format_business_date_dt(value: &DateTime<Utc>) -> String {
    let p = date_parts_dt(value);
    format!("{} {} {}", p.day, month_name(p.month), p.year)
}

pub fn format_bandung_date_str(value: Option<&str>) -> String {
    let formatted = format_business_date_str(value);
    if formatted.is_empty() {
        "Bandung, ____________________".to_string()
    } else {
        format!("Bandung, {formatted}")
    }
}

fn print_date_parts(p: &DateParts) -> IndonesiaPrintDateParts {
    let day_month = format!("{} {}", p.day, month_name(p.month));
    let year_text = format!("{:04}", p.year);
    let century = if year_text.len() >= 2 {
        year_text[..year_text.len() - 2].to_string()
    } else {
        String::new()
    };
    let year_suffix = if year_text.len() >= 2 {
        year_text[year_text.len() - 2..].to_string()
    } else {
        year_text.clone()
    };
    IndonesiaPrintDateParts {
        label: format!("Bandung, {day_month} {year_text}"),
        day_month,
        century,
        year_suffix,
    }
}

/// `getBusinessDatePrintParts(string|null)`: no timezone shift.
pub fn get_business_date_print_parts_str(
    value: Option<&str>,
) -> Option<IndonesiaPrintDateParts> {
    let v = value?;
    let parts = date_parts_str(v)?;
    Some(print_date_parts(&parts))
}

/// Converts a UTC instant to Asia/Jakarta calendar date (UTC+7, no DST).
/// Mirrors Intl id-ID Asia/Jakarta formatting in TS.
pub fn jakarta_date_parts(value: &DateTime<Utc>) -> DateParts {
    let shifted = *value + chrono::Duration::hours(7);
    date_parts_dt(&shifted)
}

pub fn get_indonesia_print_date_parts(value: &DateTime<Utc>) -> IndonesiaPrintDateParts {
    print_date_parts(&jakarta_date_parts(value))
}

pub fn format_indonesia_print_date(value: &DateTime<Utc>) -> String {
    get_indonesia_print_date_parts(value).label
}

/// TS print-date fallback for missing documentDate in render path:
/// documentDate present -> business parts; absent -> realtime Jakarta today.
/// Returns parts. Invalid business string (Some but unparsable) -> realtime
/// (mirrors IndonesiaPrintDate `selectedDateParts ?? getIndonesiaPrintDateParts(now)`;
/// getBusinessDatePrintParts returns null for invalid too).
pub fn resolve_print_date_parts(
    document_date: Option<&str>,
    now: &DateTime<Utc>,
) -> IndonesiaPrintDateParts {
    if let Some(p) = get_business_date_print_parts_str(document_date) {
        return p;
    }
    get_indonesia_print_date_parts(now)
}

fn normalize_decimal_text(value: &str) -> String {
    let v = value.trim();
    if v.is_empty() || v.eq_ignore_ascii_case("NaN") || v.eq_ignore_ascii_case("Infinity") || v.eq_ignore_ascii_case("-Infinity") {
        return String::new();
    }
    // /^-?\d+\.\d+$/ : strip trailing zeros, then trailing dot.
    let body = v.strip_prefix('-').unwrap_or(v);
    let is_decimal = {
        let mut split = body.splitn(2, '.');
        let (a, b) = (split.next().unwrap_or(""), split.next());
        !a.is_empty()
            && a.bytes().all(|c| c.is_ascii_digit())
            && b.is_some_and(|b| !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit()))
    };
    if is_decimal {
        let stripped = v.trim_end_matches('0');
        stripped.trim_end_matches('.').to_string()
    } else {
        v.to_string()
    }
}

/// `formatQuantity(quantity, unit)`: quantity already stringified by caller
/// (BigDecimal Display in Rust ≙ TS Decimal toString).
pub fn format_quantity(quantity: &str, unit: Option<&str>) -> String {
    let value = normalize_decimal_text(quantity.trim());
    let normalized_unit = unit.map(|u| u.trim()).unwrap_or("");
    if value.is_empty() {
        return String::new();
    }
    if normalized_unit.is_empty() {
        value
    } else {
        format!("{value} {normalized_unit}")
    }
}

/// `formatAuditDateTime`: null -> "Belum pernah dicetak"; else id-ID
/// medium+short in Asia/Jakarta, e.g. "2 Agu 2026, 24.00" style.
/// ponytail: no ICU in Rust deps; approximate with "d MMM yyyy, HH.mm"
/// using Indonesian month abbreviations. Upgrade: icu crate if exact
/// Intl parity is ever required.
pub fn format_audit_date_time(value: Option<&DateTime<Utc>>) -> String {
    let Some(v) = value else {
        return "Belum pernah dicetak".to_string();
    };
    let p = jakarta_date_parts(v);
    let shifted = *v + chrono::Duration::hours(7);
    const ABBR: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    let mon = ABBR
        .get((p.month.saturating_sub(1)) as usize)
        .copied()
        .unwrap_or("");
    format!(
        "{} {} {}, {:02}.{:02}",
        p.day,
        mon,
        p.year,
        shifted.hour(),
        shifted.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dt(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn business_date_no_tz_shift() {
        assert_eq!(format_business_date_str(Some("2026-08-02")), "2 Agustus 2026");
        assert_eq!(format_business_date_str(Some("2026-08-02T99:99:99")), "2 Agustus 2026");
        assert_eq!(format_business_date_dt(&dt("2026-08-02T00:00:00Z")), "2 Agustus 2026");
        assert_eq!(format_business_date_str(Some("2026-02-30")), "");
        assert_eq!(format_business_date_str(Some("invalid")), "");
        assert_eq!(format_business_date_str(None), "");
        assert_eq!(format_business_date_str(Some("2026-8-2")), "");
    }

    #[test]
    fn bandung_fallback() {
        assert_eq!(format_bandung_date_str(None), "Bandung, ____________________");
        assert_eq!(format_bandung_date_str(Some("invalid")), "Bandung, ____________________");
        assert_eq!(format_bandung_date_str(Some("2026-08-02")), "Bandung, 2 Agustus 2026");
    }

    #[test]
    fn indonesia_print_date_jakarta() {
        assert_eq!(
            format_indonesia_print_date(&dt("2026-08-02T16:59:59Z")),
            "Bandung, 2 Agustus 2026"
        );
        assert_eq!(
            format_indonesia_print_date(&dt("2026-08-02T17:00:00Z")),
            "Bandung, 3 Agustus 2026"
        );
        assert_eq!(
            get_indonesia_print_date_parts(&dt("2026-08-02T17:00:00Z")),
            IndonesiaPrintDateParts {
                day_month: "3 Agustus".into(),
                century: "20".into(),
                year_suffix: "26".into(),
                label: "Bandung, 3 Agustus 2026".into(),
            }
        );
    }

    #[test]
    fn business_print_parts() {
        assert_eq!(
            get_business_date_print_parts_str(Some("2026-08-21")),
            Some(IndonesiaPrintDateParts {
                day_month: "21 Agustus".into(),
                century: "20".into(),
                year_suffix: "26".into(),
                label: "Bandung, 21 Agustus 2026".into(),
            })
        );
        assert_eq!(get_business_date_print_parts_str(None), None);
        assert_eq!(get_business_date_print_parts_str(Some("junk")), None);
    }

    #[test]
    fn quantity_formatting() {
        assert_eq!(format_quantity("1000.000", Some("pcs")), "1000 pcs");
        assert_eq!(format_quantity("2.500", Some("rim")), "2.5 rim");
        assert_eq!(format_quantity("5", None), "5");
        assert_eq!(format_quantity("5", Some("  ")), "5");
        assert_eq!(format_quantity("NaN", Some("pcs")), "");
        assert_eq!(format_quantity("Infinity", Some("pcs")), "");
        assert_eq!(format_quantity("", Some("pcs")), "");
        assert_eq!(format_quantity("-2.50", Some("kg")), "-2.5 kg");
        assert_eq!(format_quantity("1000", Some("pcs")), "1000 pcs");
    }

    #[test]
    fn audit_datetime_fallback() {
        assert_eq!(format_audit_date_time(None), "Belum pernah dicetak");
        assert_eq!(
            format_audit_date_time(Some(&dt("2026-08-02T01:00:00Z"))),
            "2 Agu 2026, 08.00"
        );
    }
}
