// Port of src/lib/delivery-note-template/paper-profiles.ts
use std::collections::BTreeMap;

pub const A5_WARNING: &str =
    "Ukuran A5 lebih ringkas. Periksa nama barang dan keterangan panjang sebelum mencetak.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperOrientation {
    Portrait,
    Landscape,
}
impl PaperOrientation {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Portrait => "PORTRAIT",
            Self::Landscape => "LANDSCAPE",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "PORTRAIT" => Some(Self::Portrait),
            "LANDSCAPE" => Some(Self::Landscape),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperSizeId {
    HalfFolio,
    A4,
    A5,
    B3,
    Custom,
}
impl PaperSizeId {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::HalfFolio => "HALF_FOLIO",
            Self::A4 => "A4",
            Self::A5 => "A5",
            Self::B3 => "B3",
            Self::Custom => "CUSTOM",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "HALF_FOLIO" => Some(Self::HalfFolio),
            "A4" => Some(Self::A4),
            "A5" => Some(Self::A5),
            "B3" => Some(Self::B3),
            "CUSTOM" => Some(Self::Custom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PaperProfile {
    pub id: &'static str,
    pub paper_size: PaperSizeId,
    pub label: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub default_orientation: PaperOrientation,
    pub orientation: PaperOrientation,
    pub page_padding_mm: f64,
    pub page_padding_inline_mm: f64,
    pub page_padding_bottom_mm: f64,
    pub font_scale: f64,
    pub logo_scale: f64,
    pub spacing_scale: f64,
    pub table_row_scale: f64,
    pub footer_scale: f64,
    pub warning: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct CustomPaperInput {
    pub width_mm: f64,
    pub height_mm: f64,
    pub margin_mm: f64,
    pub orientation: PaperOrientation,
}

#[derive(Debug, Clone)]
pub struct PaperProfileResolution {
    pub profile: PaperProfile,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub uses_fallback: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct CustomPaperLimits {
    pub min_dimension_mm: f64,
    pub max_dimension_mm: f64,
    pub min_content_dimension_mm: f64,
    pub min_margin_mm: f64,
    pub max_margin_mm: f64,
}
pub const CUSTOM_PAPER_LIMITS: CustomPaperLimits = CustomPaperLimits {
    min_dimension_mm: 148.0,
    max_dimension_mm: 1_000.0,
    min_content_dimension_mm: 128.0,
    min_margin_mm: 0.0,
    max_margin_mm: 40.0,
};

pub const PAPER_SIZE_OPTIONS: &[(&str, &str)] = &[
    ("HALF_FOLIO", "Setengah Folio — 210 × 165 mm"),
    ("A4", "A4 — 210 × 297 mm"),
    ("A5", "A5 — 148 × 210 mm"),
    ("B3", "B3 ISO — 353 × 500 mm"),
    ("CUSTOM", "Custom"),
];

fn p(
    id: &'static str,
    paper_size: PaperSizeId,
    label: &str,
    w: f64,
    h: f64,
    def: PaperOrientation,
    ori: PaperOrientation,
    pad: f64,
    pad_i: f64,
    pad_b: f64,
    font: f64,
    logo: f64,
    spacing: f64,
    row: f64,
    footer: f64,
    warning: Option<&'static str>,
) -> PaperProfile {
    PaperProfile {
        id,
        paper_size,
        label: label.to_string(),
        width_mm: w,
        height_mm: h,
        default_orientation: def,
        orientation: ori,
        page_padding_mm: pad,
        page_padding_inline_mm: pad_i,
        page_padding_bottom_mm: pad_b,
        font_scale: font,
        logo_scale: logo,
        spacing_scale: spacing,
        table_row_scale: row,
        footer_scale: footer,
        warning,
    }
}

use PaperOrientation::{Landscape as L, Portrait as P};

pub fn paper_profiles() -> std::collections::HashMap<&'static str, PaperProfile> {
    use std::collections::HashMap;
    let mut m = HashMap::new();
    let mut add = |prof: PaperProfile| {
        m.insert(prof.id, prof);
    };
    add(p("HALF_FOLIO_LANDSCAPE", PaperSizeId::HalfFolio, "Setengah Folio — Landscape", 210.0, 165.0, L, L, 7.0, 11.0, 6.0, 1.0, 1.0, 1.0, 1.0, 1.0, None));
    add(p("A4_PORTRAIT", PaperSizeId::A4, "A4 — Portrait", 210.0, 297.0, P, P, 12.0, 12.0, 12.0, 1.12, 1.05, 1.55, 1.7, 1.5, None));
    add(p("A4_LANDSCAPE", PaperSizeId::A4, "A4 — Landscape", 297.0, 210.0, P, L, 10.0, 14.0, 10.0, 1.16, 1.25, 1.2, 1.22, 1.18, None));
    add(p("A5_PORTRAIT", PaperSizeId::A5, "A5 — Portrait", 148.0, 210.0, P, P, 7.0, 7.0, 7.0, 0.92, 0.72, 1.18, 1.32, 1.18, Some(A5_WARNING)));
    add(p("A5_LANDSCAPE", PaperSizeId::A5, "A5 — Landscape", 210.0, 148.0, P, L, 6.0, 9.0, 5.0, 0.9, 0.92, 0.86, 0.88, 0.85, Some(A5_WARNING)));
    add(p("B3_PORTRAIT", PaperSizeId::B3, "B3 ISO — Portrait", 353.0, 500.0, P, P, 22.0, 22.0, 22.0, 1.35, 1.5, 2.3, 2.5, 2.1, None));
    add(p("B3_LANDSCAPE", PaperSizeId::B3, "B3 ISO — Landscape", 500.0, 353.0, P, L, 20.0, 24.0, 20.0, 1.42, 1.65, 2.0, 2.1, 1.9, None));
    add(p("CUSTOM", PaperSizeId::Custom, "Custom — Landscape", 210.0, 165.0, L, L, 7.0, 7.0, 7.0, 1.0, 1.0, 1.0, 1.0, 1.0, None));
    m
}

pub fn default_paper_profile() -> PaperProfile {
    paper_profiles()["HALF_FOLIO_LANDSCAPE"].clone()
}

fn finite_number(value: f64) -> f64 {
    value
}
fn round_token(value: f64) -> f64 {
    (value * 1_000.0).round() / 1_000.0
}
fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.min(max).max(min)
}
fn oriented_dimensions(w: f64, h: f64, o: PaperOrientation) -> (f64, f64) {
    match o {
        PaperOrientation::Portrait => (w.min(h), w.max(h)),
        PaperOrientation::Landscape => (w.max(h), w.min(h)),
    }
}

/// CustomPaperInput whose dims may be non-finite (TS `number | string` via Number()).
/// Callers pass NaN for missing/invalid, mirroring `finiteNumber`.
pub fn validate_custom_paper(input: &CustomPaperInput) -> Vec<String> {
    let width_mm = finite_number(input.width_mm);
    let height_mm = finite_number(input.height_mm);
    let margin_mm = finite_number(input.margin_mm);
    let l = CUSTOM_PAPER_LIMITS;
    let mut errors: Vec<String> = Vec::new();
    if !width_mm.is_finite() {
        errors.push("Lebar custom wajib berupa angka.".into());
    }
    if !height_mm.is_finite() {
        errors.push("Tinggi custom wajib berupa angka.".into());
    }
    if !margin_mm.is_finite() {
        errors.push("Margin custom wajib berupa angka.".into());
    }
    if width_mm.is_finite() && width_mm <= 0.0 {
        errors.push("Lebar custom harus lebih besar dari 0 mm.".into());
    }
    if height_mm.is_finite() && height_mm <= 0.0 {
        errors.push("Tinggi custom harus lebih besar dari 0 mm.".into());
    }
    if margin_mm.is_finite() && margin_mm < l.min_margin_mm {
        errors.push("Margin custom tidak boleh negatif.".into());
    }
    if width_mm.is_finite() && width_mm > 0.0 && width_mm < l.min_dimension_mm {
        errors.push(format!("Lebar custom minimal {} mm.", l.min_dimension_mm as i64));
    }
    if height_mm.is_finite() && height_mm > 0.0 && height_mm < l.min_dimension_mm {
        errors.push(format!("Tinggi custom minimal {} mm.", l.min_dimension_mm as i64));
    }
    if width_mm > l.max_dimension_mm {
        errors.push(format!("Lebar custom maksimal {} mm.", l.max_dimension_mm as i64));
    }
    if height_mm > l.max_dimension_mm {
        errors.push(format!("Tinggi custom maksimal {} mm.", l.max_dimension_mm as i64));
    }
    if margin_mm > l.max_margin_mm {
        errors.push(format!("Margin custom maksimal {} mm.", l.max_margin_mm as i64));
    }
    if errors.is_empty()
        && (width_mm - margin_mm * 2.0 < l.min_content_dimension_mm
            || height_mm - margin_mm * 2.0 < l.min_content_dimension_mm)
    {
        errors.push(
            "Ukuran dan margin custom menyisakan area konten yang terlalu kecil untuk Surat Jalan."
                .into(),
        );
    }
    errors
}

fn custom_profile(input: &CustomPaperInput) -> PaperProfile {
    let raw_w = finite_number(input.width_mm);
    let raw_h = finite_number(input.height_mm);
    let margin = finite_number(input.margin_mm);
    let (width_mm, height_mm) = oriented_dimensions(raw_w, raw_h, input.orientation);
    let def = default_paper_profile();
    let width_ratio = width_mm / def.width_mm;
    let height_ratio = height_mm / def.height_mm;
    let area_ratio = (width_mm * height_mm) / (def.width_mm * def.height_mm);
    let mut prof = paper_profiles()["CUSTOM"].clone();
    prof.label = format!(
        "Custom {} × {} mm — {}",
        fmt_num(width_mm),
        fmt_num(height_mm),
        if input.orientation == PaperOrientation::Portrait {
            "Portrait"
        } else {
            "Landscape"
        }
    );
    prof.width_mm = width_mm;
    prof.height_mm = height_mm;
    prof.orientation = input.orientation;
    prof.default_orientation = input.orientation;
    prof.page_padding_mm = margin;
    prof.page_padding_inline_mm = margin;
    prof.page_padding_bottom_mm = margin;
    prof.font_scale = round_token(clamp(area_ratio.sqrt(), 0.88, 1.45));
    prof.logo_scale = round_token(clamp(width_ratio, 0.72, 1.65));
    prof.spacing_scale = round_token(clamp(height_ratio, 0.8, 2.5));
    prof.table_row_scale = round_token(clamp(height_ratio, 0.8, 2.6));
    prof.footer_scale = round_token(clamp(height_ratio, 0.8, 2.3));
    prof
}

/// TS template interpolation of a number: integral values print without ".0".
fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() <= 9.0e15 {
        format!("{}", v as i64)
    } else {
        // JS Number#toString shortest round-trip; Rust {} matches for typical values.
        format!("{v}")
    }
}

pub fn resolve_paper_profile(
    paper_size: PaperSizeId,
    orientation: PaperOrientation,
    custom_input: &CustomPaperInput,
) -> PaperProfileResolution {
    let profiles = paper_profiles();
    let default = profiles["HALF_FOLIO_LANDSCAPE"].clone();
    if paper_size == PaperSizeId::HalfFolio {
        return PaperProfileResolution {
            profile: default,
            errors: vec![],
            warnings: vec![],
            uses_fallback: false,
        };
    }
    if paper_size == PaperSizeId::Custom {
        let errors = validate_custom_paper(custom_input);
        if !errors.is_empty() {
            return PaperProfileResolution {
                profile: default,
                errors,
                warnings: vec![],
                uses_fallback: true,
            };
        }
        return PaperProfileResolution {
            profile: custom_profile(custom_input),
            errors: vec![],
            warnings: vec![],
            uses_fallback: false,
        };
    }
    let id = match (paper_size, orientation) {
        (PaperSizeId::A4, PaperOrientation::Portrait) => "A4_PORTRAIT",
        (PaperSizeId::A4, PaperOrientation::Landscape) => "A4_LANDSCAPE",
        (PaperSizeId::A5, PaperOrientation::Portrait) => "A5_PORTRAIT",
        (PaperSizeId::A5, PaperOrientation::Landscape) => "A5_LANDSCAPE",
        (PaperSizeId::B3, PaperOrientation::Portrait) => "B3_PORTRAIT",
        (PaperSizeId::B3, PaperOrientation::Landscape) => "B3_LANDSCAPE",
        _ => "HALF_FOLIO_LANDSCAPE",
    };
    let profile = profiles[id].clone();
    PaperProfileResolution {
        warnings: profile.warning.map(|w| w.to_string()).into_iter().collect(),
        profile,
        errors: vec![],
        uses_fallback: false,
    }
}

pub fn get_paper_css_variables(profile: &PaperProfile) -> BTreeMap<String, String> {
    let def_w = 210.0;
    let width_scale = clamp(profile.width_mm / def_w, 0.7, 1.65);
    let mm = |v: f64| format!("{}mm", fmt_num(round_token(v)));
    let font = |v: f64| mm(v * profile.font_scale);
    let mut m: BTreeMap<String, String> = BTreeMap::new();
    let mut ins = |k: &str, v: String| {
        m.insert(k.to_string(), v);
    };
    ins("--paper-width", format!("{}mm", fmt_num(profile.width_mm)));
    ins("--paper-height", format!("{}mm", fmt_num(profile.height_mm)));
    ins("--page-padding-top", format!("{}mm", fmt_num(profile.page_padding_mm)));
    ins("--page-padding-inline", format!("{}mm", fmt_num(profile.page_padding_inline_mm)));
    ins("--page-padding-bottom", format!("{}mm", fmt_num(profile.page_padding_bottom_mm)));
    ins("--document-font-scale", fmt_num(profile.font_scale));
    ins("--logo-scale", fmt_num(profile.logo_scale));
    ins("--spacing-scale", fmt_num(profile.spacing_scale));
    ins("--table-row-scale", fmt_num(profile.table_row_scale));
    ins("--footer-scale", fmt_num(profile.footer_scale));
    ins("--layout-width-scale", fmt_num(round_token(width_scale)));
    ins("--section-gap", format!("{}mm", fmt_num(round_token(clamp(profile.spacing_scale, 0.75, 2.2)))));
    ins("--header-track", format!("{}fr", fmt_num(round_token(29.0 * profile.spacing_scale))));
    ins("--information-track", format!("{}fr", fmt_num(round_token(18.0 * profile.spacing_scale))));
    ins("--table-track", format!("{}fr", fmt_num(round_token(78.0 * profile.table_row_scale))));
    ins("--footer-track", format!("{}fr", fmt_num(round_token(24.0 * profile.footer_scale))));
    ins("--font-2-5", font(2.5));
    ins("--font-2-75", font(2.75));
    ins("--font-3", font(3.0));
    ins("--font-3-2", font(3.2));
    ins("--font-3-25", font(3.25));
    ins("--font-3-3", font(3.3));
    ins("--font-3-35", font(3.35));
    ins("--font-3-4", font(3.4));
    ins("--font-3-5", font(3.5));
    ins("--font-3-7", font(3.7));
    ins("--font-4-4", font(4.4));
    ins("--logo-width", mm(92.0 * profile.logo_scale));
    ins("--logo-max-height", mm(27.0 * profile.logo_scale));
    ins("--header-gap", mm(9.0 * width_scale));
    ins("--date-main-field-min-width", mm(25.0 * width_scale));
    ins("--date-year-field-width", mm(13.0 * width_scale));
    ins("--date-field-height", mm(4.8 * profile.spacing_scale));
    ins("--recipient-label-width", mm(22.0 * width_scale));
    ins("--branch-label-width", mm(23.0 * width_scale));
    ins("--branch-indent", mm(8.0 * width_scale));
    ins("--recipient-blank-height", mm(4.5 * profile.spacing_scale));
    ins("--information-po-width", mm(62.0 * width_scale));
    ins("--information-gap", mm(4.0 * width_scale));
    ins("--table-cell-padding-block", mm(0.5 * profile.spacing_scale));
    ins("--table-cell-padding-inline", mm(1.6 * width_scale));
    ins("--footer-gap", mm(3.0 * width_scale));
    ins(
        "--rule-width",
        mm(clamp(0.35 * profile.font_scale.sqrt(), 0.3, 0.55)),
    );
    m
}



fn safe_millimetres(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        let s = format!("{value:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub const CSS_PIXELS_PER_MM: f64 = 96.0 / 25.4;

/// TS `calculatePreviewScale(containerWidthPx, paperWidthMm, horizontalPaddingPx=48)`.
pub fn calculate_preview_scale(
    container_width_px: f64,
    paper_width_mm: f64,
    horizontal_padding_px: f64,
) -> f64 {
    if !container_width_px.is_finite()
        || !paper_width_mm.is_finite()
        || container_width_px <= 0.0
        || paper_width_mm <= 0.0
    {
        return 1.0;
    }
    let available_width = (container_width_px - horizontal_padding_px).max(1.0);
    let physical_width_px = paper_width_mm * CSS_PIXELS_PER_MM;
    round_token((available_width / physical_width_px).min(1.0))
}

pub fn calculate_preview_scale_default(container_width_px: f64, paper_width_mm: f64) -> f64 {
    calculate_preview_scale(container_width_px, paper_width_mm, 48.0)
}

pub fn paper_millimetres_to_pixels(value: f64) -> f64 {
    value * CSS_PIXELS_PER_MM
}

pub fn build_print_page_css(profile: &PaperProfile) -> String {
    format!(
        "@page {{ size: {}mm {}mm; margin: 0; }}",
        safe_millimetres(profile.width_mm),
        safe_millimetres(profile.height_mm)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cust(w: f64, h: f64, m: f64, o: PaperOrientation) -> CustomPaperInput {
        CustomPaperInput { width_mm: w, height_mm: h, margin_mm: m, orientation: o }
    }

    #[test]
    fn fixed_profiles_exact() {
        let r = resolve_paper_profile(PaperSizeId::A4, PaperOrientation::Portrait, &cust(250.0, 180.0, 7.0, L));
        assert_eq!((r.profile.width_mm, r.profile.height_mm), (210.0, 297.0));
        assert!(r.warnings.is_empty() && !r.uses_fallback);
        let r = resolve_paper_profile(PaperSizeId::A5, PaperOrientation::Landscape, &cust(250.0, 180.0, 7.0, L));
        assert_eq!((r.profile.width_mm, r.profile.height_mm), (210.0, 148.0));
        assert_eq!(r.warnings, vec![A5_WARNING]);
        let r = resolve_paper_profile(PaperSizeId::B3, PaperOrientation::Landscape, &cust(250.0, 180.0, 7.0, L));
        assert_eq!((r.profile.width_mm, r.profile.height_mm), (500.0, 353.0));
        // HALF_FOLIO ignores orientation/custom.
        let r = resolve_paper_profile(PaperSizeId::HalfFolio, PaperOrientation::Portrait, &cust(f64::NAN, f64::NAN, f64::NAN, P));
        assert_eq!(r.profile.id, "HALF_FOLIO_LANDSCAPE");
        assert!(r.errors.is_empty());
    }

    #[test]
    fn custom_validation_messages() {
        assert_eq!(
            validate_custom_paper(&cust(f64::NAN, f64::NAN, f64::NAN, L)),
            vec![
                "Lebar custom wajib berupa angka.",
                "Tinggi custom wajib berupa angka.",
                "Margin custom wajib berupa angka."
            ]
        );
        assert!(validate_custom_paper(&cust(0.0, 200.0, 5.0, L))
            .contains(&"Lebar custom harus lebih besar dari 0 mm.".to_string()));
        assert!(validate_custom_paper(&cust(200.0, 200.0, -1.0, L))
            .contains(&"Margin custom tidak boleh negatif.".to_string()));
        assert!(validate_custom_paper(&cust(100.0, 200.0, 5.0, L))
            .contains(&"Lebar custom minimal 148 mm.".to_string()));
        assert!(validate_custom_paper(&cust(200.0, 2000.0, 5.0, L))
            .contains(&"Tinggi custom maksimal 1000 mm.".to_string()));
        assert!(validate_custom_paper(&cust(200.0, 200.0, 41.0, L))
            .contains(&"Margin custom maksimal 40 mm.".to_string()));
        // 150 - 2*20 = 110 < 128 content.
        assert!(validate_custom_paper(&cust(150.0, 200.0, 20.0, L))
            .contains(&"Ukuran dan margin custom menyisakan area konten yang terlalu kecil untuk Surat Jalan.".to_string()));
        assert!(validate_custom_paper(&cust(250.0, 180.0, 7.0, L)).is_empty());
    }

    #[test]
    fn custom_resolution_orients_and_falls_back() {
        let r = resolve_paper_profile(PaperSizeId::Custom, PaperOrientation::Portrait, &cust(300.0, 200.0, 10.0, P));
        assert_eq!((r.profile.width_mm, r.profile.height_mm), (200.0, 300.0));
        assert_eq!(r.profile.label, "Custom 200 × 300 mm — Portrait");
        assert_eq!(r.profile.page_padding_mm, 10.0);
        let r = resolve_paper_profile(PaperSizeId::Custom, PaperOrientation::Landscape, &cust(10.0, 200.0, 5.0, L));
        assert!(r.uses_fallback);
        assert_eq!(r.profile.id, "HALF_FOLIO_LANDSCAPE");
        assert!(!r.errors.is_empty());
    }

    #[test]
    fn preview_scale() {
        assert_eq!(calculate_preview_scale_default(0.0, 210.0), 1.0);
        assert_eq!(calculate_preview_scale_default(1000.0, 210.0), 1.0);
        // 248px avail / (210mm*96/25.4=793.7px) = 0.312...
        let s = calculate_preview_scale_default(296.0, 210.0);
        assert!((s - 0.312).abs() < 0.001, "got {s}");
        assert!((paper_millimetres_to_pixels(25.4) - 96.0).abs() < 1e-9);
    }

    #[test]
    fn print_css_and_vars() {
        let prof = resolve_paper_profile(PaperSizeId::A4, PaperOrientation::Portrait, &cust(250.0, 180.0, 7.0, L)).profile;
        assert_eq!(build_print_page_css(&prof), "@page { size: 210mm 297mm; margin: 0; }");
        let vars = get_paper_css_variables(&prof);
        assert_eq!(vars["--paper-width"], "210mm");
        assert_eq!(vars["--document-font-scale"], "1.12");
    }
}
