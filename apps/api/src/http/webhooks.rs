use super::{client_ip::ClientIp, error::ApiError, limits};
use crate::{
    AppState,
    billing::{
        inbox::ingest_and_process,
        webhook_verify::{WebhookVerifyError, unix_now_secs, verify_polar_webhook},
    },
    settings,
    storage::Repository,
};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
};
use serde_json::{Value, json};

pub(super) async fn polar_webhook(
    State(state): State<AppState>,
    repository: Repository,
    ClientIp(client_ip): ClientIp,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let secret = state
        .billing
        .webhook_secret
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "WEBHOOK_NOT_CONFIGURED",
                true,
            )
        })?;

    let verified = verify_polar_webhook(secret, &headers, &raw_body, unix_now_secs()).map_err(
        |err| match err {
            WebhookVerifyError::NotConfigured => ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "WEBHOOK_NOT_CONFIGURED",
                true,
            ),
            WebhookVerifyError::MissingHeaders
            | WebhookVerifyError::InvalidTimestamp
            | WebhookVerifyError::TimestampOutOfWindow
            | WebhookVerifyError::InvalidSignature => {
                ApiError::new(StatusCode::UNAUTHORIZED, "INVALID_WEBHOOK_SIGNATURE", false)
            }
            WebhookVerifyError::InvalidPayload => {
                ApiError::new(StatusCode::BAD_REQUEST, "INVALID_WEBHOOK_PAYLOAD", false)
            }
        },
    )?;

    let spec = settings::current_spec(repository.pool())
        .await
        .unwrap_or_default();
    let quota = limits::enforce_rate_limit(
        repository.pool(),
        "webhook_polar",
        &client_ip.to_string(),
        60,
        spec.limits.webhook_per_minute,
    )
    .await?;

    let outcome = ingest_and_process(repository.pool(), &verified, &raw_body).await?;
    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    quota.apply_headers(&mut response_headers);
    Ok((
        StatusCode::OK,
        response_headers,
        Json(json!({
            "received": true,
            "duplicate": matches!(outcome, crate::billing::inbox::IngestOutcome::Duplicate),
        })),
    ))
}
