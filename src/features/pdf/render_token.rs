// Port of src/features/pdf/lib/render-token.ts
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::config::pdf_render_secret;

pub const TOKEN_TTL_MS: i64 = 60_000;

pub type RenderTokenPayloadInput = RenderTokenPayload;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderTokenPayload {
    #[serde(rename = "deliveryNoteId")]
    pub delivery_note_id: String,
    pub paper: String,
    pub orientation: String,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "ser_num")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "ser_num")]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "ser_num")]
    pub margin: Option<f64>,
    pub exp: i64,
}

/// Payload to create (without `exp`); set `exp = 0`, replaced server-side.
/// Field order/serialization matches TS `JSON.stringify({...payload, exp})`:
/// note TS spreads caller object, so key order is caller order. Callers in
/// `generate` pass deliveryNoteId, paper, orientation, width, height, margin.
#[derive(Debug, Clone)]
pub struct CreateRenderTokenInput {
    pub delivery_note_id: String,
    pub paper: String,
    pub orientation: String,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub margin: Option<f64>,
}

// TS JSON.stringify emits integral numbers without ".0" (e.g. 210, not 210.0).
fn ser_num<S>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let x = v.unwrap_or(0.0);
    if x.fract() == 0.0 && x.is_finite() && x.abs() <= 9.0e15 {
        s.serialize_i64(x as i64)
    } else {
        s.serialize_f64(x)
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn sign(data: &str, secret: &str) -> Result<String, String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
        .map_err(|e| e.to_string())?;
    mac.update(data.as_bytes());
    Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

fn serialize(payload: &RenderTokenPayload) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(payload).expect("payload serializes"))
}

/// Creates internal render token. `exp` computed from server time.
/// Missing secret -> exact error from `config::pdf_render_secret()`.
pub fn create_render_token(payload: &CreateRenderTokenInput) -> Result<String, String> {
    let secret = pdf_render_secret()?;
    create_render_token_with_secret(payload, &secret, now_ms() + TOKEN_TTL_MS)
}

pub fn create_render_token_with_secret(
    payload: &CreateRenderTokenInput,
    secret: &str,
    exp: i64,
) -> Result<String, String> {
    let full = RenderTokenPayload {
        delivery_note_id: payload.delivery_note_id.clone(),
        paper: payload.paper.clone(),
        orientation: payload.orientation.clone(),
        width: payload.width,
        height: payload.height,
        margin: payload.margin,
        exp,
    };
    let body = serialize(&full);
    let sig = sign(&body, secret)?;
    Ok(format!("{body}.{sig}"))
}

fn safe_equal(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    // Timing-safe: constant-time fold over all bytes (no early exit).
    let mut diff: u8 = 0;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Validates/parses token. Returns payload or None on any mismatch.
/// Missing secret also yields None (verify never leaks secret errors),
/// matching TS where `sign()` throws — callers treat as invalid token.
/// Note: to preserve TS throw-on-missing-secret for create path, use
/// `create_render_token`. For verify, use `verify_render_token_result`
/// if the exact secret error must surface.
pub fn verify_render_token(token: &str) -> Option<RenderTokenPayload> {
    let secret = pdf_render_secret().ok()?;
    verify_render_token_with_secret(token, &secret, now_ms())
}

/// Like TS verify: propagates the exact missing-secret error, else None on mismatch.
pub fn verify_render_token_result(
    token: &str,
) -> Result<Option<RenderTokenPayload>, String> {
    let secret = pdf_render_secret()?;
    Ok(verify_render_token_with_secret(token, &secret, now_ms()))
}

pub fn verify_render_token_with_secret(
    token: &str,
    secret: &str,
    now: i64,
) -> Option<RenderTokenPayload> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 2 {
        return None;
    }
    let (body, sig) = (parts[0], parts[1]);
    let expected = sign(body, secret).ok()?;
    if !safe_equal(&expected, sig) {
        return None;
    }
    let json = URL_SAFE_NO_PAD.decode(body).ok()?;
    let payload: RenderTokenPayload = serde_json::from_slice(&json).ok()?;
    if payload.exp < now {
        return None;
    }
    if payload.delivery_note_id.is_empty()
        || payload.paper.is_empty()
        || payload.orientation.is_empty()
    {
        return None;
    }
    Some(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> CreateRenderTokenInput {
        CreateRenderTokenInput {
            delivery_note_id: "dn1".into(),
            paper: "A4".into(),
            orientation: "PORTRAIT".into(),
            width: Some(210.0),
            height: None,
            margin: None,
        }
    }

    #[test]
    fn roundtrip_and_serialization_order() {
        let tok = create_render_token_with_secret(&input(), "s3cret", 9_999_999_999_999).unwrap();
        let (body, _) = tok.split_once('.').unwrap();
        let json = URL_SAFE_NO_PAD.decode(body).unwrap();
        // TS: {...payload, exp} with payload keys inserted in caller order.
        assert_eq!(
            String::from_utf8(json).unwrap(),
            r#"{"deliveryNoteId":"dn1","paper":"A4","orientation":"PORTRAIT","width":210,"exp":9999999999999}"#
        );
        let v = verify_render_token_with_secret(&tok, "s3cret", 1_000).unwrap();
        assert_eq!(v.delivery_note_id, "dn1");
        assert_eq!(v.exp, 9_999_999_999_999);
    }

    #[test]
    fn rejects_tamper_wrong_secret_expired_malformed() {
        let tok = create_render_token_with_secret(&input(), "s3cret", 2_000).unwrap();
        assert!(verify_render_token_with_secret(&tok, "wrong", 1_000).is_none());
        assert!(verify_render_token_with_secret(&tok, "s3cret", 3_000).is_none());
        assert!(verify_render_token_with_secret("abc", "s3cret", 1_000).is_none());
        assert!(verify_render_token_with_secret("a.b.c", "s3cret", 1_000).is_none());
        assert!(verify_render_token_with_secret("", "s3cret", 1_000).is_none());
        let tampered = format!("{}x{}",
            &tok[..tok.len() - 1],
            &tok[tok.len() - 1..]);
        assert!(verify_render_token_with_secret(&tampered, "s3cret", 1_000).is_none());
    }

    #[test]
    fn rejects_empty_required_fields() {
        let mut inp = input();
        inp.paper = String::new();
        let tok = create_render_token_with_secret(&inp, "s3cret", 9_999).unwrap();
        assert!(verify_render_token_with_secret(&tok, "s3cret", 1_000).is_none());
    }
}
