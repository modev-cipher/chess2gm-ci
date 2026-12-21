use super::error::ApiError;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};

pub struct RateLimitQuota {
    pub limit: i32,
    pub remaining: i32,
    pub reset_after_seconds: i32,
}

impl RateLimitQuota {
    pub fn apply_headers(&self, headers: &mut HeaderMap) {
        if let Ok(v) = HeaderValue::from_str(&self.limit.to_string()) {
            headers.insert(HeaderName::from_static("x-ratelimit-limit"), v);
        }
        if let Ok(v) = HeaderValue::from_str(&self.remaining.max(0).to_string()) {
            headers.insert(HeaderName::from_static("x-ratelimit-remaining"), v);
        }
        if let Ok(v) = HeaderValue::from_str(&self.reset_after_seconds.max(1).to_string()) {
            headers.insert(HeaderName::from_static("x-ratelimit-reset"), v);
        }
    }
}

pub async fn enforce_rate_limit(
    pool: &PgPool,
    scope: &str,
    raw_key: &str,
    window_seconds: u32,
    max_hits: u32,
) -> Result<RateLimitQuota, ApiError> {
    let window = i32::try_from(window_seconds.clamp(1, 86_400)).unwrap_or(60);
    let limit = i32::try_from(max_hits.clamp(1, 100_000)).unwrap_or(60);
    let key_hash = format!("{:x}", Sha256::digest(raw_key.as_bytes()));
    let bucket_key = format!("{scope}:{key_hash}");

    let row = sqlx::query(
        "SELECT allowed, remaining, reset_after_seconds
         FROM c2gm.consume_rate_limit($1, $2, $3)",
    )
    .bind(bucket_key)
    .bind(window)
    .bind(limit)
    .fetch_one(pool)
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;

    let allowed: bool = row.get("allowed");
    let remaining: i32 = row.get("remaining");
    let reset_after_seconds: i32 = row.get("reset_after_seconds");
    if !allowed {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "RATE_LIMITED",
            true,
        ));
    }

    Ok(RateLimitQuota {
        limit,
        remaining,
        reset_after_seconds,
    })
}
