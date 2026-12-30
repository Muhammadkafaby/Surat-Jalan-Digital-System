// Port of src/features/pdf/lib/filename.ts
const MAX_LENGTH: usize = 120;

fn normalize_segment(value: &str) -> String {
    // JS: trim, forbidden->-, control removed, \s+ -> -, -+ -> -, strip leading -, strip trailing [-. ], trim.
    let trimmed = value.trim();
    let replaced: String = trimmed
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '-'
            } else if (c as u32) < 0x20 || (c as u32) == 0x7f {
                '\0' // marker removed below
            } else {
                c
            }
        })
        .filter(|c| *c != '\0')
        .collect();
    // \s+ -> single '-'
    let mut collapsed = String::with_capacity(replaced.len());
    let mut in_ws = false;
    for c in replaced.chars() {
        if c.is_whitespace() {
            if !in_ws {
                collapsed.push('-');
            }
            in_ws = true;
        } else {
            collapsed.push(c);
            in_ws = false;
        }
    }
    // -+ -> single '-'
    let mut deduped = String::with_capacity(collapsed.len());
    let mut prev_dash = false;
    for c in collapsed.chars() {
        if c == '-' {
            if prev_dash {
                continue;
            }
            prev_dash = true;
        } else {
            prev_dash = false;
        }
        deduped.push(c);
    }
    let no_lead = deduped.trim_start_matches('-');
    let no_trail = no_lead.trim_end_matches(['-', '.', ' ']);
    no_trail.trim().to_string()
}

fn is_windows_reserved(s: &str) -> bool {
    matches!(
        s,
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8"
            | "COM9" | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7"
            | "LPT8" | "LPT9"
    )
}

/// Format: `Surat-Jalan_<Nomor-PO>_<Cabang>.pdf`
pub fn build_pdf_filename(po_number: &str, branch_name: &str) -> String {
    let po_segment = {
        let s = normalize_segment(po_number);
        if s.is_empty() {
            "PO".to_string()
        } else {
            s
        }
    };
    let branch_segment = {
        let s = normalize_segment(branch_name);
        if s.is_empty() {
            "Cabang".to_string()
        } else {
            s
        }
    };
    let mut base = format!("Surat-Jalan_{po_segment}_{branch_segment}");
    // JS string length/slice are UTF-16 code units; byte/char slicing differs
    // only past 116 units with astral chars. Use char count to stay safe on
    // UTF-8 boundaries while matching ASCII behavior exactly.
    if base.chars().count() > MAX_LENGTH - 4 {
        base = base.chars().take(MAX_LENGTH - 4).collect();
        base = base.trim_end_matches(['.', ' ']).to_string();
    }
    let upper = base.to_uppercase();
    let first_segment = upper.split('_').next().unwrap_or("");
    if is_windows_reserved(first_segment) {
        base = format!("_{base}");
    }
    format!("{base}.pdf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_and_fallbacks() {
        assert_eq!(
            build_pdf_filename("PO/001", "Jakarta Pusat"),
            "Surat-Jalan_PO-001_Jakarta-Pusat.pdf"
        );
        assert_eq!(build_pdf_filename("", ""), "Surat-Jalan_PO_Cabang.pdf");
        assert_eq!(build_pdf_filename("  ", "  "), "Surat-Jalan_PO_Cabang.pdf");
    }

    #[test]
    fn sanitizes_forbidden_control_whitespace() {
        assert_eq!(
            build_pdf_filename("A:B?C*D", "X/Y\\Z"),
            "Surat-Jalan_A-B-C-D_X-Y-Z.pdf"
        );
        assert_eq!(
            build_pdf_filename("A  B--C", "D\u{1}E"),
            "Surat-Jalan_A-B-C_DE.pdf"
        );
        assert_eq!(
            build_pdf_filename("-PO-.", "-Branch-."),
            "Surat-Jalan_PO_Branch.pdf"
        );
    }

    #[test]
    fn truncates_to_120_including_pdf() {
        let name = build_pdf_filename(&"P".repeat(200), &"B".repeat(200));
        assert_eq!(name.chars().count(), 120);
        assert!(name.ends_with(".pdf"));
        assert!(!name.ends_with(" .pdf") && !name.ends_with("..pdf"));
    }
}
