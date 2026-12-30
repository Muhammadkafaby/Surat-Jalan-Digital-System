//! Port of TS `src/features/auth/schemas/index.ts` (zod) validation logic.
//! Error strings byte-identical to TS. `validate()` for login returns the
//! single combined message TS loginAction uses; field-level messages are
//! kept in constants mirroring the zod schema.

pub const USERNAME_REQUIRED: &str = "Username atau email wajib diisi";
pub const PASSWORD_REQUIRED: &str = "Password wajib diisi";
/// Single message returned by loginAction when either field is empty.
pub const LOGIN_EMPTY_ERROR: &str = "Email atau username dan password wajib diisi.";

pub const CURRENT_PASSWORD_REQUIRED: &str = "Password saat ini wajib diisi";
pub const NEW_PASSWORD_MIN: &str = "Password baru minimal 12 karakter";
pub const NEW_PASSWORD_MAX: &str = "Password baru terlalu panjang";
pub const CONFIRM_PASSWORD_REQUIRED: &str = "Konfirmasi password wajib diisi";
pub const CONFIRM_MISMATCH: &str = "Konfirmasi password baru tidak cocok";
pub const NEW_SAME_AS_CURRENT: &str = "Password baru harus berbeda dari password saat ini";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginInput {
    pub username: String,
    pub password: String,
}

impl LoginInput {
    /// Mirrors `loginSchema` (min(1) on both) + loginAction combined error.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.username.trim().is_empty() || self.password.is_empty() {
            // TS zod min(1) does not trim; but loginAction is only reached
            // with form values. Keep exact zod semantics: empty string only.
            if self.username.is_empty() || self.password.is_empty() {
                return Err(LOGIN_EMPTY_ERROR);
            }
        }
        Ok(())
    }
}

/// Mirrors `changePasswordSchema` incl. both `.refine` checks.
/// Order matches zod: field constraints first (in schema order), then
/// refines in declaration order (confirm-match, then differs-from-current).
pub fn validate_change_password(
    current_password: &str,
    new_password: &str,
    confirm_password: &str,
) -> Result<(), &'static str> {
    if current_password.is_empty() {
        return Err(CURRENT_PASSWORD_REQUIRED);
    }
    if new_password.chars().count() < 12 {
        return Err(NEW_PASSWORD_MIN);
    }
    if new_password.chars().count() > 128 {
        return Err(NEW_PASSWORD_MAX);
    }
    if confirm_password.is_empty() {
        return Err(CONFIRM_PASSWORD_REQUIRED);
    }
    if new_password != confirm_password {
        return Err(CONFIRM_MISMATCH);
    }
    if current_password == new_password {
        return Err(NEW_SAME_AS_CURRENT);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Ported from schemas/index.test.ts (3 cases).

    #[test]
    fn login_requires_username_and_password() {
        assert!(LoginInput {
            username: "".into(),
            password: "".into()
        }
        .validate()
        .is_err());
        assert!(LoginInput {
            username: "admin".into(),
            password: "".into()
        }
        .validate()
        .is_err());
        assert!(LoginInput {
            username: "".into(),
            password: "secret".into()
        }
        .validate()
        .is_err());
        assert!(LoginInput {
            username: "admin".into(),
            password: "secret".into()
        }
        .validate()
        .is_ok());
        // Exact combined message from loginAction.
        assert_eq!(
            LoginInput {
                username: "".into(),
                password: "".into()
            }
            .validate(),
            Err("Email atau username dan password wajib diisi.")
        );
    }

    #[test]
    fn change_password_rejects_short_or_mismatched() {
        assert!(validate_change_password("password-lama", "pendek", "berbeda").is_err());
        assert_eq!(
            validate_change_password("password-lama", "pendek", "berbeda"),
            Err(NEW_PASSWORD_MIN)
        );
        assert_eq!(
            validate_change_password("password-lama", "Password-Baru-2026", "berbeda"),
            Err(CONFIRM_MISMATCH)
        );
    }

    #[test]
    fn change_password_accepts_strong_matching() {
        assert!(validate_change_password(
            "password-lama",
            "Password-Baru-2026",
            "Password-Baru-2026"
        )
        .is_ok());
    }

    #[test]
    fn change_password_rejects_same_as_current_and_too_long() {
        assert_eq!(
            validate_change_password("Password-Baru-2026", "Password-Baru-2026", "Password-Baru-2026"),
            Err(NEW_SAME_AS_CURRENT)
        );
        let long = "a".repeat(129);
        assert_eq!(
            validate_change_password("password-lama", &long, &long),
            Err(NEW_PASSWORD_MAX)
        );
        assert_eq!(
            validate_change_password("", "Password-Baru-2026", "Password-Baru-2026"),
            Err(CURRENT_PASSWORD_REQUIRED)
        );
        assert_eq!(
            validate_change_password("password-lama", "Password-Baru-2026", ""),
            Err(CONFIRM_PASSWORD_REQUIRED)
        );
    }
}
