//! Leptos settings page.
//!
//! Port of `templates/settings/page.html`; handler in `super` delegates here.
//! Routes, fields, messages, and admin guard unchanged. Markup + styling
//! page-specific live in this component; shared classes come from
//! `/static/globals.css` (served as before, linked like `base.html`).

use leptos::prelude::*;

use crate::features::offline::{PWA_HEAD, PWA_SCRIPT};

/// Page-specific style copied from `static/globals.css` rules used only here.
const CSS: &str = r#"
.settings-card{max-width:720px}
.settings-form-wrap{margin-top:20px}
.form-message{border-radius:12px;padding:12px 14px;font-size:.9rem;line-height:1.5}
.form-message-error{border:1px solid #f0c2c5;background:var(--danger-soft);color:var(--danger)}
.form-message-success{border:1px solid #bfe3c8;background:#eef9f1;color:#1c6b3a}
.brand-form{display:grid;gap:16px}
.form-actions{display:flex;gap:10px;flex-wrap:wrap;align-items:center}
"#;

/// Settings page mirroring `templates/settings/page.html`.
///
/// `error`/`success`: empty string = absent (handler `status()` contract:
/// both empty on plain GET), same as the old `{% if error %}` checks.
#[component]
pub fn SettingsPage(username: String, error: String, success: String) -> impl IntoView {
    let has_error = !error.is_empty();
    let has_success = !success.is_empty();
    view! {
        <div class="brand-page form-page">
            <header class="brand-page-header">
                <div>
                    <p class="brand-eyebrow">"Keamanan akun"</p>
                    <h1>"Pengaturan Akun"</h1>
                    <p>"Kelola keamanan akun admin " {username.clone()} "."</p>
                </div>
            </header>
            <section class="brand-card settings-card">
                <div class="brand-section-heading">
                    <div>
                        <h2>"Ubah Password"</h2>
                        <p>"Password tidak pernah ditampilkan kembali oleh aplikasi."</p>
                    </div>
                </div>
                <div class="settings-form-wrap">
                    <form method="post" action="/settings" class="brand-form">
                        {has_error.then(|| view! {
                            <div class="form-message form-message-error" role="alert">{error.clone()}</div>
                        })}
                        {has_success.then(|| view! {
                            <p class="form-message form-message-success" role="status">{success.clone()}</p>
                        })}
                        <div class="form-field">
                            <label for="currentPassword">"Password saat ini"</label>
                            <input autocomplete="current-password" class="brand-input" id="currentPassword" name="currentPassword" required type="password" />
                        </div>
                        <div class="form-field">
                            <label for="newPassword">"Password baru"</label>
                            <input autocomplete="new-password" class="brand-input" id="newPassword" name="newPassword" required type="password" />
                        </div>
                        <div class="form-field">
                            <label for="confirmPassword">"Konfirmasi password baru"</label>
                            <input autocomplete="new-password" class="brand-input" id="confirmPassword" name="confirmPassword" required type="password" />
                        </div>
                        <p class="field-help">"Gunakan minimal 12 karakter. Setelah password berubah, seluruh session lain akan dicabut."</p>
                        <div class="form-actions">
                            <a class="brand-secondary-button" href="/settings">"Muat Ulang"</a>
                            <button class="brand-primary-button" type="submit">"Ubah Password"</button>
                        </div>
                    </form>
                </div>
            </section>
        </div>
    }
}

/// Full HTML document for `GET /settings` and failed `POST /settings`.
pub fn render_settings_page(username: String, error: String, success: String) -> String {
    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"/><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/><meta name=\"color-scheme\" content=\"light\"/><meta name=\"theme-color\" content=\"#b90f15\"/><title>Pengaturan Akun</title><meta name=\"description\" content=\"Aplikasi internal CV. Pramudya Putra untuk pengelolaan surat jalan berbasis data purchase order.\"/><link rel=\"stylesheet\" href=\"/static/globals.css\"/>{PWA_HEAD}<style>{CSS}</style></head><body class=\"antialiased bg-gray-50\">{}{PWA_SCRIPT}</body></html>",
        SettingsPage(SettingsPageProps { username, error, success }).to_html()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_settings_page_with_error_has_fields_alert_and_no_template_syntax() {
        let html = render_settings_page(
            "budi".to_string(),
            "Password saat ini tidak sesuai.".to_string(),
            String::new(),
        );
        assert!(html.contains(r#"name="currentPassword""#), "missing currentPassword field: {html}");
        assert!(html.contains(r#"name="newPassword""#), "missing newPassword field: {html}");
        assert!(html.contains(r#"name="confirmPassword""#), "missing confirmPassword field: {html}");
        assert!(html.contains(r#"action="/settings""#), "missing form action: {html}");
        assert!(html.contains(r#"method="post""#), "missing form method: {html}");
        assert!(html.contains(r#"role="alert""#), "missing role=alert: {html}");
        assert!(html.contains("Password saat ini tidak sesuai."), "missing error text: {html}");
        assert!(html.contains("Muat Ulang"), "missing reload link: {html}");
        assert!(!html.contains("{{"), "unrendered template syntax: {html}");
        assert!(!html.contains("{%"), "unrendered template syntax: {html}");

        let plain = render_settings_page("budi".to_string(), String::new(), String::new());
        assert!(plain.contains(r#"name="currentPassword""#), "missing currentPassword field: {plain}");
        assert!(!plain.contains(r#"role="alert""#), "unexpected alert: {plain}");
        assert!(!plain.contains("{{"), "unrendered template syntax: {plain}");
        assert!(!plain.contains("{%"), "unrendered template syntax: {plain}");

        let ok = render_settings_page(
            "budi".to_string(),
            String::new(),
            "Password berhasil diperbarui. Session lain telah dicabut.".to_string(),
        );
        assert!(ok.contains(r#"role="status""#), "missing success status: {ok}");
        assert!(ok.contains("Password berhasil diperbarui. Session lain telah dicabut."), "missing success text: {ok}");
        assert!(!ok.contains(r#"role="alert""#), "unexpected alert: {ok}");
    }
}
