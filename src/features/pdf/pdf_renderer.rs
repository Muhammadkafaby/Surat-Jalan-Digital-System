// Port of src/features/pdf/services/pdf-renderer.ts (Chromium CLI variant).
// TS used Playwright `page.pdf({width,height,printBackground,preferCSSPageSize,
// pageRanges:"1-"})`. Rust has no Playwright; assignment requires spawning
// headless Chromium with `--print-to-pdf` + paper size/margins from profile.
// ponytail: CLI --print-to-pdf honors @page size (templates emit buildPrintPageCss);
// upgrade path is CDP (chromiumoxide) if exact CSS-page-size parity is needed.
use std::path::Path;
use std::process::Stdio;
use tokio::process::Command;
use tokio::time::timeout;

pub const RENDER_TIMEOUT_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy)]
pub struct PdfPageOptions {
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Clone)]
pub struct PdfRenderResult {
    pub buffer: Vec<u8>,
    pub page_count: usize,
}

pub fn resolve_executable_path(configured: Option<&str>) -> String {
    if let Some(p) = configured.filter(|s| !s.is_empty()) {
        return p.to_string();
    }
    // Common paths (assignment order); TS Playwright list also had macOS path.
    let candidates = [
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/google-chrome-stable",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ];
    for c in candidates {
        if Path::new(c).exists() {
            return c.to_string();
        }
    }
    // Fall back to first candidate so failure surfaces as
    // "Renderer PDF tidak tersedia..." (spawn NotFound), like TS launch fail.
    candidates[0].to_string()
}

pub fn count_pdf_pages(buffer: &[u8]) -> usize {
    let text = String::from_utf8_lossy(buffer);
    // TS: /\/Type\s*\/Page[^s]/g on latin1, min 1.
    let bytes = text.as_bytes();
    let mut count = 0usize;
    let mut i = 0;
    while i + 5 < bytes.len() {
        if &bytes[i..i + 5] == b"/Type" {
            let mut j = i + 5;
            while j < bytes.len() && (bytes[j] as char).is_whitespace() {
                j += 1;
            }
            if j + 5 <= bytes.len() && &bytes[j..j + 5] == b"/Page" {
                let after = bytes.get(j + 5).copied();
                if after.is_some_and(|b| b != b's') {
                    count += 1;
                    i = j + 5;
                    continue;
                }
            }
        }
        i += 1;
    }
    if count == 0 {
        1
    } else {
        count
    }
}

fn fmt_mm(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() <= 9.0e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// Renders `url` to PDF bytes via headless Chromium `--print-to-pdf`.
/// Errors carry exact TS Indonesian strings:
/// - timeout: "Proses PDF melebihi batas waktu. Silakan coba kembali atau hubungi administrator."
/// - missing executable: "Renderer PDF tidak tersedia. Pastikan Chromium terpasang."
/// - other failures: "PDF gagal dibuat. Silakan coba kembali."
pub async fn render_url_to_pdf(
    url: &str,
    options: &PdfPageOptions,
    chrome_path: Option<&str>,
) -> Result<PdfRenderResult, String> {
    let executable = resolve_executable_path(chrome_path);
    let tmp = std::env::temp_dir();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let out_pdf = tmp.join(format!("sjl-pdf-{}-{}.pdf", std::process::id(), nanos));
    let out_str = out_pdf.to_string_lossy().to_string();
    // Margins 0: profile padding lives in the rendered page (@page margin: 0 +
    // CSS vars), same as TS preferCSSPageSize with page.pdf width/height.
    let width = format!("{}mm", fmt_mm(options.width_mm));
    let height = format!("{}mm", fmt_mm(options.height_mm));
    let mut cmd = Command::new(&executable);
    cmd.args([
        "--headless=new",
        "--no-sandbox",
        "--disable-dev-shm-usage",
        "--font-render-hinting=none",
        "--disable-gpu",
        "--print-to-pdf-no-header",
        &format!("--print-to-pdf={out_str}"),
        &format!("--paper-width={width}"),
        &format!("--paper-height={height}"),
        "--paper-margin-top=0mm",
        "--paper-margin-bottom=0mm",
        "--paper-margin-left=0mm",
        "--paper-margin-right=0mm",
        url,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let run = timeout(
        std::time::Duration::from_millis(RENDER_TIMEOUT_MS),
        cmd.output(),
    )
    .await;
    let output = match run {
        Err(_) => {
            let _ = tokio::fs::remove_file(&out_pdf).await;
            return Err(
                "Proses PDF melebihi batas waktu. Silakan coba kembali atau hubungi administrator."
                    .into(),
            );
        }
        Ok(Err(e)) => {
            let _ = tokio::fs::remove_file(&out_pdf).await;
            if e.kind() == std::io::ErrorKind::NotFound {
                return Err("Renderer PDF tidak tersedia. Pastikan Chromium terpasang.".into());
            }
            return Err("PDF gagal dibuat. Silakan coba kembali.".into());
        }
        Ok(Ok(o)) => o,
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = tokio::fs::remove_file(&out_pdf).await;
        if stderr.contains("Failed to launch") || stderr.contains("Executable doesn't exist") {
            return Err("Renderer PDF tidak tersedia. Pastikan Chromium terpasang.".into());
        }
        return Err("PDF gagal dibuat. Silakan coba kembali.".into());
    }
    match tokio::fs::read(&out_pdf).await {
        Ok(buffer) if !buffer.is_empty() => {
            let _ = tokio::fs::remove_file(&out_pdf).await;
            let page_count = count_pdf_pages(&buffer);
            Ok(PdfRenderResult { buffer, page_count })
        }
        _ => {
            let _ = tokio::fs::remove_file(&out_pdf).await;
            Err("PDF gagal dibuat. Silakan coba kembali.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_pages_like_ts() {
        assert_eq!(count_pdf_pages(b"%PDF /Type /Page /Type /Page >>"), 2);
        assert_eq!(count_pdf_pages(b"/Type /Pages"), 1); // [^s] guard, min 1
        assert_eq!(count_pdf_pages(b"no pdf"), 1);
    }

    #[test]
    fn configured_path_wins() {
        assert_eq!(resolve_executable_path(Some("/x/chrome")), "/x/chrome");
        assert_eq!(resolve_executable_path(Some("")), "/usr/bin/google-chrome");
    }
}
