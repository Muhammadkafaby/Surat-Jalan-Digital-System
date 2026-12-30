// Port of src/features/pdf/schemas/index.ts
use super::paper_profiles::{CustomPaperLimits, PaperOrientation, PaperSizeId};

pub const PDF_CUSTOM_PAPER_LIMITS: CustomPaperLimits = CustomPaperLimits {
    min_dimension_mm: 148.0,
    max_dimension_mm: 1000.0,
    min_content_dimension_mm: 128.0,
    min_margin_mm: 0.0,
    max_margin_mm: 40.0,
};

#[derive(Debug, Clone)]
pub struct PdfDownloadQuery {
    pub id: String,
    pub paper: PaperSizeId,
    pub orientation: PaperOrientation,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub margin: Option<f64>,
}

fn finite_positive(v: Option<f64>) -> bool {
    matches!(v, Some(x) if x.is_finite() && x > 0.0)
}

/// TS `validateCustomPaperDimensions(widthMm: unknown, ...)`.
/// None = missing/invalid (not a finite number).
pub fn validate_custom_paper_dimensions(
    width_mm: Option<f64>,
    height_mm: Option<f64>,
    margin_mm: Option<f64>,
) -> Vec<String> {
    let l = PDF_CUSTOM_PAPER_LIMITS;
    let mut errors: Vec<String> = Vec::new();
    if !finite_positive(width_mm) {
        errors.push("Lebar custom wajib berupa angka positif.".into());
    } else {
        let w = width_mm.unwrap();
        if w < l.min_dimension_mm {
            errors.push(format!("Lebar custom minimal {} mm.", l.min_dimension_mm as i64));
        } else if w > l.max_dimension_mm {
            errors.push(format!("Lebar custom maksimal {} mm.", l.max_dimension_mm as i64));
        }
    }
    if !finite_positive(height_mm) {
        errors.push("Tinggi custom wajib berupa angka positif.".into());
    } else {
        let h = height_mm.unwrap();
        if h < l.min_dimension_mm {
            errors.push(format!("Tinggi custom minimal {} mm.", l.min_dimension_mm as i64));
        } else if h > l.max_dimension_mm {
            errors.push(format!("Tinggi custom maksimal {} mm.", l.max_dimension_mm as i64));
        }
    }
    match margin_mm {
        Some(m) if m.is_finite() && m >= l.min_margin_mm => {
            if m > l.max_margin_mm {
                errors.push(format!("Margin custom maksimal {} mm.", l.max_margin_mm as i64));
            }
        }
        _ => errors.push(format!("Margin custom minimal {} mm.", l.min_margin_mm as i64)),
    }
    if finite_positive(width_mm)
        && finite_positive(height_mm)
        && margin_mm.is_some_and(|m| m.is_finite())
    {
        let (w, h, m) = (width_mm.unwrap(), height_mm.unwrap(), margin_mm.unwrap());
        if w - m * 2.0 < l.min_content_dimension_mm || h - m * 2.0 < l.min_content_dimension_mm {
            errors.push(
                "Ukuran dan margin custom menyisakan area konten yang terlalu kecil.".into(),
            );
        }
    }
    errors
}

/// Zod coerces query strings via `z.coerce.number()`; JS `Number("")===0`,
/// `Number("abc")===NaN`, `Number(undefined)` is handled by `.optional()`
/// absent here. Empty string -> Some(0.0) to mirror Number("").
fn coerce_number(raw: Option<&str>) -> Option<f64> {
    raw.map(|s| {
        let t = s.trim();
        if t.is_empty() {
            0.0
        } else {
            t.parse::<f64>().unwrap_or(f64::NAN)
        }
    })
}

/// `pdfDownloadQuerySchema.safeParse`: defaults paper=HALF_FOLIO,
/// orientation=LANDSCAPE. Any invalid enum/coercion shape -> None
/// (route maps to "Parameter download PDF tidak valid.").
/// NaN width/height/margin: Zod `z.coerce.number()` accepts NaN? Zod number
/// rejects NaN by default in v3/v4 (`invalid_type`)? Route must mirror TS
/// behavior — safest: NaN -> invalid (None), finite or inf accepted like JS.
/// ponytail: NaN from non-numeric string rejected here; TS validate treats
/// missing custom dims as "wajib berupa angka positif" only for CUSTOM.
pub fn parse_pdf_download_query(
    id: &str,
    paper: Option<&str>,
    orientation: Option<&str>,
    width: Option<&str>,
    height: Option<&str>,
    margin: Option<&str>,
) -> Option<PdfDownloadQuery> {
    if id.is_empty() {
        return None;
    }
    let paper = match paper {
        None => PaperSizeId::HalfFolio,
        Some(s) => PaperSizeId::parse(s)?,
    };
    let orientation = match orientation {
        None => PaperOrientation::Landscape,
        Some(s) => PaperOrientation::parse(s)?,
    };
    let (width, height, margin) = (
        coerce_number(width),
        coerce_number(height),
        coerce_number(margin),
    );
    // Zod number fails on NaN.
    for v in [width, height, margin] {
        if v.is_some_and(|x| x.is_nan()) {
            return None;
        }
    }
    Some(PdfDownloadQuery {
        id: id.to_string(),
        paper,
        orientation,
        width,
        height,
        margin,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_invalid() {
        let q = parse_pdf_download_query("dn1", None, None, None, None, None).unwrap();
        assert_eq!(q.paper, PaperSizeId::HalfFolio);
        assert_eq!(q.orientation, PaperOrientation::Landscape);
        assert!(parse_pdf_download_query("", None, None, None, None, None).is_none());
        assert!(parse_pdf_download_query("dn1", Some("ZZZ"), None, None, None, None).is_none());
        assert!(parse_pdf_download_query("dn1", None, Some("SIDEWAYS"), None, None, None).is_none());
        assert!(parse_pdf_download_query("dn1", None, None, Some("abc"), None, None).is_none());
        let q = parse_pdf_download_query("dn1", Some("CUSTOM"), Some("PORTRAIT"), Some("250"), Some("180.5"), Some("7")).unwrap();
        assert_eq!((q.width, q.height, q.margin), (Some(250.0), Some(180.5), Some(7.0)));
    }

    #[test]
    fn dimension_messages() {
        assert_eq!(
            validate_custom_paper_dimensions(None, None, None),
            vec![
                "Lebar custom wajib berupa angka positif.",
                "Tinggi custom wajib berupa angka positif.",
                "Margin custom minimal 0 mm."
            ]
        );
        assert!(validate_custom_paper_dimensions(Some(100.0), Some(200.0), Some(5.0))
            .contains(&"Lebar custom minimal 148 mm.".to_string()));
        assert!(validate_custom_paper_dimensions(Some(200.0), Some(2000.0), Some(5.0))
            .contains(&"Tinggi custom maksimal 1000 mm.".to_string()));
        assert!(validate_custom_paper_dimensions(Some(200.0), Some(200.0), Some(41.0))
            .contains(&"Margin custom maksimal 40 mm.".to_string()));
        assert!(validate_custom_paper_dimensions(Some(200.0), Some(200.0), Some(-1.0))
            .contains(&"Margin custom minimal 0 mm.".to_string()));
        // Note: message differs from paper-profiles.ts variant (no "untuk Surat Jalan").
        assert!(validate_custom_paper_dimensions(Some(150.0), Some(200.0), Some(20.0))
            .contains(&"Ukuran dan margin custom menyisakan area konten yang terlalu kecil.".to_string()));
        assert!(validate_custom_paper_dimensions(Some(250.0), Some(180.0), Some(7.0)).is_empty());
        assert!(validate_custom_paper_dimensions(Some(0.0), Some(180.0), Some(7.0))
            .contains(&"Lebar custom wajib berupa angka positif.".to_string()));
    }
}
