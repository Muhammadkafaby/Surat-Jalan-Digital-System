use std::env;

/// Validated server environment, mirroring src/lib/env.ts.
#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub app_origin: String,
    pub chrome_path: Option<String>,
    pub bind_addr: String,
    pub secure_cookies: bool,
}

fn required(key: &str) -> Result<String, String> {
    match env::var(key) {
        Ok(v) if !v.trim().is_empty() => Ok(v),
        _ => Err(format!("{key} wajib diisi.")),
    }
}

impl Config {
    /// Loads and validates the environment the same way env.ts does:
    /// every invalid field is collected, then one error is raised.
    pub fn from_env() -> Result<Config, String> {
        let mut invalid: Vec<&str> = Vec::new();

        let database_url = env::var("DATABASE_URL").unwrap_or_default();
        if !(database_url.starts_with("postgresql://") || database_url.starts_with("postgres://")) {
            invalid.push("DATABASE_URL");
        }

        let port = env::var("POSTGRES_PORT").unwrap_or_default();
        if access_secret_ok(&port) {
            // valid integer in range
        } else {
            invalid.push("POSTGRES_PORT");
        }

        let app_origin = required("APP_ORIGIN").unwrap_or_default();
        if app_origin.is_empty() {
            invalid.push("APP_ORIGIN");
        }

        if !invalid.is_empty() {
            return Err(format!(
                "Konfigurasi environment server tidak valid. Periksa: {}.",
                invalid.join(", ")
            ));
        }

        Ok(Config {
            database_url,
            app_origin,
            chrome_path: env::var("CHROME_PATH").ok().filter(|s| !s.is_empty()),
            bind_addr: env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".into()),
            secure_cookies: env::var("NODE_ENV").map(|v| v == "production").unwrap_or(false),
        })
    }
}

/// Mirrors getSecret(): read on demand, no default. Exact message kept.
pub fn pdf_render_secret() -> Result<String, String> {
    match env::var("PDF_RENDER_SECRET") {
        Ok(v) if !v.trim().is_empty() => Ok(v),
        _ => Err("PDF_RENDER_SECRET belum dikonfigurasi.".into()),
    }
}

fn access_secret_ok(port: &str) -> bool {
    match port.parse::<u32>() {
        Ok(p) => (1..=65_535).contains(&p),
        Err(_) => false,
    }
}
