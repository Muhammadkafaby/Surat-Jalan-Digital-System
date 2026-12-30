// Port of src/features/audit/lib/redact.ts (+ redact.test.ts cases below).
use serde_json::{json, Map, Value};

const SENSITIVE_KEYS: &[&str] = &[
    "password", "passwordhash", "passwordconfirmation", "currentpassword",
    "newpassword", "sessiontoken", "refreshtoken", "token", "apikey", "secret",
    "privatekey", "databaseurl", "authsecret", "sessionsecret", "cookie",
    "authorization", "credential", "accesskey", "clientsecret",
];

fn should_redact(key: &str) -> bool {
    SENSITIVE_KEYS.contains(&key.to_ascii_lowercase().as_str())
}

/// Recursive copy with sensitive fields replaced by "[REDACTED]"; input untouched.
pub fn redact_sensitive_data(input: &Value) -> Value {
    match input {
        Value::Array(items) => Value::Array(items.iter().map(redact_sensitive_data).collect()),
        Value::Object(map) => {
            let mut out = Map::new();
            for (key, value) in map {
                let v = if should_redact(key) {
                    json!("[REDACTED]")
                } else {
                    redact_sensitive_data(value)
                };
                out.insert(key.clone(), v);
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// TS `toSafeJson`: null/undefined -> null; serializable -> plain copy; the
/// function-value case has no Rust equivalent (Values always serialize) -> clone.
pub fn to_safe_json(value: &Value) -> Option<Value> {
    if value.is_null() { None } else { Some(value.clone()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_password_case_insensitive() {
        let result = redact_sensitive_data(&json!({"password": "abc", "Password": "def", "PASSWORD": "ghi"}));
        assert_eq!(result, json!({"password": "[REDACTED]", "Password": "[REDACTED]", "PASSWORD": "[REDACTED]"}));
    }

    #[test]
    fn redacts_nested_objects() {
        let result = redact_sensitive_data(&json!({
            "user": {"name": "Admin", "credentials": {"sessionToken": "tok", "refreshToken": "ref"}},
            "poNumber": "678/PPU"
        }));
        assert_eq!(result, json!({
            "user": {"name": "Admin", "credentials": {"sessionToken": "[REDACTED]", "refreshToken": "[REDACTED]"}},
            "poNumber": "678/PPU"
        }));
    }

    #[test]
    fn redacts_arrays() {
        let result = redact_sensitive_data(&json!([{"token": "a", "name": "x"}, {"token": "b", "name": "y"}]));
        assert_eq!(result, json!([{"token": "[REDACTED]", "name": "x"}, {"token": "[REDACTED]", "name": "y"}]));
    }

    #[test]
    fn does_not_mutate_input() {
        let input = json!({"password": "secret", "companyName": "PT A"});
        let snapshot = input.clone();
        let _ = redact_sensitive_data(&input);
        assert_eq!(input, snapshot);
    }

    #[test]
    fn redacts_other_sensitive_fields() {
        let result = redact_sensitive_data(&json!({
            "apiKey": "k", "authSecret": "s", "databaseUrl": "postgres://u:p@h/db",
            "cookie": "c", "authorization": "Bearer x", "privateKey": "pk", "sessionToken": "st"
        }));
        assert_eq!(result, json!({
            "apiKey": "[REDACTED]", "authSecret": "[REDACTED]", "databaseUrl": "[REDACTED]",
            "cookie": "[REDACTED]", "authorization": "[REDACTED]", "privateKey": "[REDACTED]",
            "sessionToken": "[REDACTED]"
        }));
    }

    #[test]
    fn to_safe_json_plain_and_null() {
        assert_eq!(to_safe_json(&json!({"a": 1, "b": "x"})), Some(json!({"a": 1, "b": "x"})));
        assert_eq!(to_safe_json(&Value::Null), None);
    }
}
