//! Leptos login page.
//!
//! Port of PoC `/tmp/leptos-login-poc/src/main.rs` (`LoginPage`, inline
//! `CSS`, toggle-password `onclick`), adapted to the app contract:
//! handler `render_login(state, error, username)` in `super` delegates
//! here; routes, fields, and exact Indonesian error strings are unchanged
//! (`super::schemas::LOGIN_EMPTY_ERROR`, `"Username atau password salah."`
//! passed by the handler). No `.html`/`.css`/`.js` files — style and the
//! toggle script live in this component.

use leptos::prelude::*;

use crate::features::offline::{PWA_HEAD, PWA_SCRIPT};

pub use super::schemas::LOGIN_EMPTY_ERROR;

/// Inline styles ported verbatim from the PoC (`<style>{CSS}</style>`).
const CSS: &str = r#":root{--brand700:#b90f15;--brand800:#9f0c11;--ink950:#18181b;--ink700:#4e5157;--ink500:#767a82;--border:#e1e3e6;--surface:#ffffff;--muted:#f4f5f6;--danger:#b4232c;--danger-soft:#fff2f2;--shadow:0 18px 46px rgb(24 24 27/7%)}
*{box-sizing:border-box}html,body{margin:0;padding:0}
body{font-family:Inter,system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;color:var(--ink950);background:var(--muted)}
.login-page{min-height:100vh;min-height:100dvh;display:flex;align-items:center;justify-content:center;padding:20px 16px}
.login-card{width:min(100%,440px);border:1px solid var(--border);border-radius:24px;background:var(--surface);box-shadow:var(--shadow);padding:clamp(24px,4vw,40px)}
.login-logo{display:block;width:min(260px,72%);height:auto;object-fit:contain;margin:0 auto 18px}
.login-card-heading{text-align:center}
.login-card-heading>p:first-child{margin:0 0 8px;color:var(--brand700);font-size:.72rem;font-weight:800;letter-spacing:.14em;text-transform:uppercase}
.login-card-heading h1{margin:0;font-family:Georgia,"Times New Roman",serif;font-size:clamp(1.9rem,6vw,2.5rem);font-weight:600;letter-spacing:-.04em}
.heading-accent{display:block;width:46px;height:3px;margin:14px auto 0;border-radius:999px;background:var(--brand700)}
.login-card-heading>p:last-child{margin:16px 0 0;color:var(--ink500);font-size:.85rem;line-height:1.55}
.login-form{display:grid;gap:16px;margin-top:26px}
.login-form .form-message{margin:0}
.form-field{display:grid;gap:7px}
.form-field label{font-size:.8rem;font-weight:700;color:var(--ink700)}
.input-with-icon{position:relative;display:flex;align-items:center;color:var(--ink500)}
.input-with-icon svg{position:absolute;left:12px;pointer-events:none;flex:none}
.input-with-icon input{width:100%;min-height:46px;border:1px solid var(--border);border-radius:12px;background:#fff;color:var(--ink950);font:inherit;font-size:.92rem;padding:10px 44px 10px 38px;outline:none}
.input-with-icon input:focus{border-color:var(--brand700);box-shadow:0 0 0 3px rgb(185 15 21/15%)}
.input-with-icon button{position:absolute;right:6px;display:inline-flex;align-items:center;justify-content:center;width:36px;height:36px;border:0;border-radius:8px;background:transparent;color:var(--ink500);cursor:pointer}
.input-with-icon button:hover{color:var(--brand700)}
.form-message{border-radius:8px;font-size:.8rem;line-height:1.5;padding:12px 14px}
.form-message-error{border:1px solid #f0c2c5;background:var(--danger-soft);color:var(--danger)}
.login-submit{display:inline-flex;width:100%;min-height:48px;align-items:center;justify-content:center;gap:9px;border:0;border-radius:12px;background:var(--brand700);box-shadow:0 10px 20px rgb(185 15 21/18%);color:#fff;cursor:pointer;font-size:.88rem;font-weight:760}
.login-submit:hover{background:var(--brand800)}
.login-submit:focus-visible,.input-with-icon button:focus-visible{outline:2px solid var(--brand700);outline-offset:2px}
.login-footer{margin:20px 0 0;text-align:center;color:var(--ink500);font-size:.75rem}
@media (max-width:480px){.login-page{padding:12px}.login-card{padding:24px 18px}}
"#;

/// Password visibility toggle: same inline JS as the PoC button `onclick`
/// (existing template used a `data-toggle-password` script block).
const TOGGLE_PASSWORD_JS: &str = "var i=this.closest('.input-with-icon').querySelector('[data-password-input]');var s=i.type==='password';i.type=s?'text':'password';this.setAttribute('aria-label',s?'Sembunyikan password':'Tampilkan password');this.setAttribute('title',s?'Sembunyikan password':'Tampilkan password');";

/// Login page mirroring `templates/auth/login.html` + handler contract:
/// form action=/login method=post, fields username/password, Indonesian
/// copy, role=alert error, password visibility toggle
/// (data-toggle-password / data-password-input).
#[component]
pub fn LoginPage(error: Option<String>, username: String) -> impl IntoView {
    view! {
        <main class="login-page">
            <section class="login-card">
                <img
                    class="login-logo"
                    src="/static/brand/logo-cv-pramudya-putra.png"
                    alt="Logo CV. Pramudya Putra"
                    width="430"
                    height="170"
                />
                <div class="login-card-heading">
                    <p>"Selamat datang kembali"</p>
                    <h1>"Masuk ke Sistem"</h1>
                    <span class="heading-accent" aria-hidden="true"></span>
                    <p>"Sistem Surat Jalan Digital" <br/> "CV. Pramudya Putra"</p>
                </div>
                <form action="/login" method="post" class="login-form">
                    {error.map(|e| view! {
                        <div class="form-message form-message-error" role="alert">{e}</div>
                    })}
                    <div class="form-field">
                        <label for="username">"Username atau Email"</label>
                        <div class="input-with-icon">
                            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                <path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"></path>
                                <circle cx="12" cy="7" r="4"></circle>
                            </svg>
                            <input
                                id="username"
                                name="username"
                                type="text"
                                required
                                autocomplete="username"
                                value=username
                            />
                        </div>
                    </div>
                    <div class="form-field">
                        <label for="password">"Password"</label>
                        <div class="input-with-icon">
                            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                <rect width="18" height="11" x="3" y="11" rx="2" ry="2"></rect>
                                <path d="M7 11V7a5 5 0 0 1 10 0v4"></path>
                            </svg>
                            <input
                                id="password"
                                name="password"
                                type="password"
                                required
                                autocomplete="current-password"
                                data-password-input=true
                            />
                            <button
                                type="button"
                                data-toggle-password=true
                                aria-label="Tampilkan password"
                                title="Tampilkan password"
                                onclick=TOGGLE_PASSWORD_JS
                            >
                                <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                    <path d="M2.062 12.348a1 1 0 0 1 0-.696 1 1 0 0 1 .99-.797 10.88 10.88 0 0 1 10.288 0 1 1 0 0 1 .99.797 1 1 0 0 1 0 .696 10.88 10.88 0 0 1-10.288 0 1 1 0 0 1-.98-.797Z"></path>
                                    <circle cx="12" cy="12" r="3"></circle>
                                </svg>
                            </button>
                        </div>
                    </div>
                    <button type="submit" class="login-submit">"Masuk"</button>
                </form>
                <p class="login-footer">"Sistem Surat Jalan Digital · CV. Pramudya Putra"</p>
            </section>
        </main>
    }
}

/// Full HTML document for `GET /login` and failed `POST /login`
/// re-renders, ported from the PoC `render_login`.
pub fn render_login_page(error: Option<String>, username: String) -> String {
    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"/><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/><meta name=\"theme-color\" content=\"#b90f15\"/><title>Login - Sistem Surat Jalan</title>{PWA_HEAD}<style>{CSS}</style></head><body>{}{PWA_SCRIPT}</body></html>",
        LoginPage(LoginPageProps { error, username }).to_html()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_login_page_with_error_has_fields_alert_and_no_template_syntax() {
        let html = render_login_page(Some(LOGIN_EMPTY_ERROR.to_string()), "budi".to_string());
        assert!(html.contains(r#"name="username""#), "missing username field: {html}");
        assert!(html.contains(r#"name="password""#), "missing password field: {html}");
        assert!(html.contains(r#"action="/login""#), "missing form action: {html}");
        assert!(html.contains(r#"method="post""#), "missing form method: {html}");
        assert!(html.contains(r#"role="alert""#), "missing role=alert: {html}");
        assert!(
            html.contains("Email atau username dan password wajib diisi."),
            "missing LOGIN_EMPTY_ERROR text: {html}"
        );
        assert!(html.contains(r#"value="budi""#), "username not refilled: {html}");
        assert!(html.contains("data-toggle-password"), "missing toggle: {html}");
        assert!(html.contains("Sembunyikan password"), "toggle JS missing: {html}");
        assert!(html.contains("/manifest.webmanifest"), "manifest link missing: {html}");
        assert!(html.contains("navigator.serviceWorker.register('/sw.js')"), "sw registration missing: {html}");
        assert!(!html.contains("{{"), "unrendered template syntax: {html}");

        let plain = render_login_page(None, String::new());
        assert!(plain.contains(r#"name="username""#), "missing username field: {plain}");
        assert!(!plain.contains(r#"role="alert""#), "unexpected alert: {plain}");
        assert!(!plain.contains("{{"), "unrendered template syntax: {plain}");
    }
}
