use axum::http::HeaderMap;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const MAX_TIMESTAMP_DRIFT_SECS: i64 = 300;
const MAX_SIGNATURES_PER_HEADER: usize = 5;

#[derive(Debug, Clone)]
pub struct VerifiedPolarWebhook {
    pub webhook_id: String,
    pub timestamp_secs: i64,
    pub event_type: String,
    pub event_timestamp: String,
    pub data: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookVerifyError {
    NotConfigured,
    MissingHeaders,
    InvalidTimestamp,
    TimestampOutOfWindow,
    InvalidSignature,
    InvalidPayload,
}

#[derive(Deserialize)]
struct PolarEnvelope {
    #[serde(rename = "type")]
    event_type: String,
    timestamp: String,
    data: Value,
}

pub fn verify_polar_webhook(
    secret: &str,
    headers: &HeaderMap,
    raw_body: &[u8],
    now_secs: i64,
) -> Result<VerifiedPolarWebhook, WebhookVerifyError> {
    let key_bytes = decode_whsec(secret)?;

    let webhook_id = headers
        .get("webhook-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && !s.contains('.')
                && s.is_ascii()
                && !s.bytes().any(|b| b.is_ascii_control())
        })
        .ok_or(WebhookVerifyError::MissingHeaders)?
        .to_owned();

    let ts_raw = headers
        .get("webhook-timestamp")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .ok_or(WebhookVerifyError::MissingHeaders)?;
    let timestamp_secs: i64 = ts_raw
        .parse()
        .map_err(|_| WebhookVerifyError::InvalidTimestamp)?;
    if (now_secs - timestamp_secs).abs() > MAX_TIMESTAMP_DRIFT_SECS {
        return Err(WebhookVerifyError::TimestampOutOfWindow);
    }

    let sig_header = headers
        .get("webhook-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or(WebhookVerifyError::MissingHeaders)?;

    let mut message = Vec::with_capacity(webhook_id.len() + ts_raw.len() + 2 + raw_body.len());
    message.extend_from_slice(webhook_id.as_bytes());
    message.push(b'.');
    message.extend_from_slice(ts_raw.as_bytes());
    message.push(b'.');
    message.extend_from_slice(raw_body);

    let expected_mac = hmac_sha256(&key_bytes, &message);

    let mut verified = false;
    let mut seen = 0usize;
    for part in sig_header.split_whitespace() {
        seen += 1;
        if seen > MAX_SIGNATURES_PER_HEADER {
            return Err(WebhookVerifyError::InvalidSignature);
        }
        if let Some(b64) = part.strip_prefix("v1,")
            && let Ok(candidate) = STANDARD.decode(b64)
            && candidate.len() == 32
            && bool::from(candidate.as_slice().ct_eq(&expected_mac))
        {
            verified = true;
        }
    }
    if !verified {
        return Err(WebhookVerifyError::InvalidSignature);
    }

    let env: PolarEnvelope =
        serde_json::from_slice(raw_body).map_err(|_| WebhookVerifyError::InvalidPayload)?;
    if env.event_type.is_empty()
        || env.event_type.len() > 128
        || env.event_type.chars().any(char::is_control)
        || !env.data.is_object()
        || value_contains_nul(&env.data)
        || time::OffsetDateTime::parse(
            env.timestamp.trim(),
            &time::format_description::well_known::Rfc3339,
        )
        .is_err()
    {
        return Err(WebhookVerifyError::InvalidPayload);
    }

    Ok(VerifiedPolarWebhook {
        webhook_id,
        timestamp_secs,
        event_type: env.event_type,
        event_timestamp: env.timestamp,
        data: env.data,
    })
}

fn value_contains_nul(value: &Value) -> bool {
    match value {
        Value::String(s) => s.contains('\0'),
        Value::Array(items) => items.iter().any(value_contains_nul),
        Value::Object(map) => map
            .iter()
            .any(|(k, v)| k.contains('\0') || value_contains_nul(v)),
        _ => false,
    }
}

pub fn decode_whsec(secret: &str) -> Result<Vec<u8>, WebhookVerifyError> {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return Err(WebhookVerifyError::NotConfigured);
    }
    let encoded = trimmed
        .strip_prefix("whsec_")
        .ok_or(WebhookVerifyError::NotConfigured)?;
    let decoded = STANDARD
        .decode(encoded)
        .map_err(|_| WebhookVerifyError::NotConfigured)?;
    if !(24..=64).contains(&decoded.len()) {
        return Err(WebhookVerifyError::NotConfigured);
    }
    Ok(decoded)
}

/// RFC-2104 HMAC-SHA256 implementation without external `hmac` crate conflicts.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k_pad = [0u8; 64];
    if key.len() > 64 {
        let digest = Sha256::digest(key);
        k_pad[..32].copy_from_slice(&digest);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_pad[i];
        opad[i] ^= k_pad[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

pub fn unix_now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn sign_header(secret_raw: &[u8], id: &str, ts: i64, body: &[u8]) -> String {
        let msg = format!("{id}.{ts}.").into_bytes();
        let mut full = msg;
        full.extend_from_slice(body);
        let mac = hmac_sha256(secret_raw, &full);
        format!("v1,{}", STANDARD.encode(mac))
    }

    #[test]
    fn standard_webhooks_kat_and_tamper_resistance() {
        let raw_key = b"0123456789abcdef0123456789abcdef";
        let secret = format!("whsec_{}", STANDARD.encode(raw_key));
        let body = br#"{"type":"subscription.active","timestamp":"2026-11-25T00:00:00Z","data":{"id":"sub_1"}}"#;
        let ts = 1_800_000_000i64;
        let id = "msg_kat_001";
        let sig = sign_header(raw_key, id, ts, body);

        let mut hdrs = HeaderMap::new();
        hdrs.insert("webhook-id", HeaderValue::from_static(id));
        hdrs.insert(
            "webhook-timestamp",
            HeaderValue::from_str(&ts.to_string()).unwrap(),
        );
        hdrs.insert(
            "webhook-signature",
            HeaderValue::from_str(&format!("v1,AAAA {sig}")).unwrap(),
        );

        let verified = verify_polar_webhook(&secret, &hdrs, body, ts + 10).unwrap();
        assert_eq!(verified.event_type, "subscription.active");

        // Tampered body refused.
        assert_eq!(
            verify_polar_webhook(&secret, &hdrs, br#"{"type":"subscription.active","timestamp":"2026-11-25T00:00:00Z","data":{"id":"sub_2"}}"#, ts + 10).unwrap_err(),
            WebhookVerifyError::InvalidSignature
        );
        // Stale or far-future timestamp refused.
        assert_eq!(
            verify_polar_webhook(&secret, &hdrs, body, ts + 301).unwrap_err(),
            WebhookVerifyError::TimestampOutOfWindow
        );
        assert_eq!(
            verify_polar_webhook(&secret, &hdrs, body, ts - 301).unwrap_err(),
            WebhookVerifyError::TimestampOutOfWindow
        );
        // Too many signature entries refused (DoS bound).
        hdrs.insert(
            "webhook-signature",
            HeaderValue::from_str(&format!("v1,a v1,b v1,c v1,d v1,e {sig}")).unwrap(),
        );
        assert_eq!(
            verify_polar_webhook(&secret, &hdrs, body, ts).unwrap_err(),
            WebhookVerifyError::InvalidSignature
        );
    }
}
