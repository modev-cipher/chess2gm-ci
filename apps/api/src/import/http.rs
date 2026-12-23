use std::{fmt::Write as _, sync::Arc, time::Duration};

use reqwest::header::{ACCEPT, HeaderMap, RETRY_AFTER};
use serde::de::DeserializeOwned;
use sqlx::PgPool;
use tokio::sync::Semaphore;

use super::{source::SourceError, valid_username};

pub const MAX_HTTP_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const USER_AGENT: &str = "chess2gm-import/0.1";
const LICHESS_ORIGIN: &str = "https://lichess.org";
const CHESSCOM_ORIGIN: &str = "https://api.chess.com";
const DEFAULT_RETRY_AFTER_SECONDS: u32 = 60;
const MIN_RETRY_AFTER_SECONDS: u32 = 5;
const MAX_RETRY_AFTER_SECONDS: u32 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportProvider {
    Lichess,
    ChessCom,
}

impl ImportProvider {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Lichess => "LICHESS",
            Self::ChessCom => "CHESS_COM",
        }
    }
}

#[derive(Clone)]
pub struct ProviderHttpClient {
    pool: PgPool,
    client: reqwest::Client,
    lichess_origin: String,
    chesscom_origin: String,
    allow_loopback: bool,
    lichess_semaphore: Arc<Semaphore>,
    chesscom_semaphore: Arc<Semaphore>,
    max_response_bytes: usize,
}

impl ProviderHttpClient {
    pub fn production(pool: PgPool) -> Result<Self, &'static str> {
        Self::build(
            pool,
            LICHESS_ORIGIN.to_owned(),
            CHESSCOM_ORIGIN.to_owned(),
            false,
        )
    }

    pub fn new_for_loopback_test(
        pool: PgPool,
        lichess_origin: &str,
        chesscom_origin: &str,
    ) -> Result<Self, &'static str> {
        let lichess = validate_loopback_origin(lichess_origin)?;
        let chesscom = validate_loopback_origin(chesscom_origin)?;
        Self::build(pool, lichess, chesscom, true)
    }

    fn build(
        pool: PgPool,
        lichess_origin: String,
        chesscom_origin: String,
        allow_loopback: bool,
    ) -> Result<Self, &'static str> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(REQUEST_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()
            .map_err(|_| "IMPORT_HTTP_CLIENT_FAILED")?;
        Ok(Self {
            pool,
            client,
            lichess_origin,
            chesscom_origin,
            allow_loopback,
            lichess_semaphore: Arc::new(Semaphore::new(1)),
            chesscom_semaphore: Arc::new(Semaphore::new(1)),
            max_response_bytes: MAX_HTTP_RESPONSE_BYTES,
        })
    }

    pub(crate) fn is_loopback_test(&self) -> bool {
        self.allow_loopback
    }

    pub(crate) fn origin_for(&self, provider: ImportProvider) -> &str {
        match provider {
            ImportProvider::Lichess => &self.lichess_origin,
            ImportProvider::ChessCom => &self.chesscom_origin,
        }
    }

    fn semaphore(&self, provider: ImportProvider) -> &Semaphore {
        match provider {
            ImportProvider::Lichess => &self.lichess_semaphore,
            ImportProvider::ChessCom => &self.chesscom_semaphore,
        }
    }

    pub async fn get_text(
        &self,
        provider: ImportProvider,
        path_and_query: &str,
        accept: &str,
    ) -> Result<String, SourceError> {
        let bytes = self.request_bytes(provider, path_and_query, accept).await?;
        String::from_utf8(bytes).map_err(|_| SourceError::Unavailable)
    }

    pub async fn get_json<T: DeserializeOwned>(
        &self,
        provider: ImportProvider,
        path_and_query: &str,
    ) -> Result<T, SourceError> {
        let bytes = self
            .request_bytes(provider, path_and_query, "application/json")
            .await?;
        serde_json::from_slice(&bytes).map_err(|_| SourceError::Unavailable)
    }

    async fn request_bytes(
        &self,
        provider: ImportProvider,
        path_and_query: &str,
        accept: &str,
    ) -> Result<Vec<u8>, SourceError> {
        if !path_and_query.starts_with('/')
            || path_and_query.starts_with("//")
            || path_and_query.contains('@')
            || path_and_query
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(SourceError::Unavailable);
        }

        let origin = self.origin_for(provider);
        let expected_origin = url::Url::parse(origin).map_err(|_| SourceError::Unavailable)?;
        let full_url = format!("{origin}{path_and_query}");
        let parsed = url::Url::parse(&full_url).map_err(|_| SourceError::Unavailable)?;

        if parsed.scheme() != expected_origin.scheme()
            || parsed.host_str() != expected_origin.host_str()
            || parsed.port() != expected_origin.port()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(SourceError::Unavailable);
        }
        if self.allow_loopback {
            if !matches!(parsed.host_str(), Some("127.0.0.1" | "[::1]")) {
                return Err(SourceError::Unavailable);
            }
        } else if parsed.scheme() != "https"
            || !matches!(parsed.host_str(), Some("lichess.org" | "api.chess.com"))
        {
            return Err(SourceError::Unavailable);
        }

        let _permit = self
            .semaphore(provider)
            .acquire()
            .await
            .map_err(|_| SourceError::Unavailable)?;

        let remaining_secs: Option<i64> = sqlx::query_scalar(
            "SELECT GREATEST(1::bigint, CEIL(EXTRACT(EPOCH FROM (not_before - clock_timestamp())))::bigint)
             FROM c2gm.provider_cooldowns
             WHERE provider = $1 AND not_before > clock_timestamp()",
        )
        .bind(provider.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| SourceError::Unavailable)?;

        if let Some(secs) = remaining_secs {
            return Err(SourceError::RateLimited {
                retry_after_seconds: secs.clamp(1, i64::from(MAX_RETRY_AFTER_SECONDS)) as u32,
            });
        }

        let mut response = self
            .client
            .get(parsed)
            .header(ACCEPT, accept)
            .send()
            .await
            .map_err(|_| SourceError::Unavailable)?;

        let status = response.status();
        if status.is_redirection() {
            return Err(SourceError::RedirectRefused);
        }
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(SourceError::UnknownHandle);
        }
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS
            || status == reqwest::StatusCode::SERVICE_UNAVAILABLE
        {
            let retry_after_seconds = parse_retry_after(response.headers());
            sqlx::query(
                "INSERT INTO c2gm.provider_cooldowns(provider, not_before)
                 VALUES ($1, clock_timestamp() + make_interval(secs => $2))
                 ON CONFLICT (provider) DO UPDATE
                 SET not_before = GREATEST(c2gm.provider_cooldowns.not_before, EXCLUDED.not_before)",
            )
            .bind(provider.as_str())
            .bind(i32::try_from(retry_after_seconds).unwrap_or(MAX_RETRY_AFTER_SECONDS as i32))
            .execute(&self.pool)
            .await
            .map_err(|_| SourceError::Unavailable)?;
            return Err(SourceError::RateLimited {
                retry_after_seconds,
            });
        }
        if !status.is_success() {
            return Err(SourceError::Unavailable);
        }

        if let Some(len) = response.content_length()
            && len > self.max_response_bytes as u64
        {
            return Err(SourceError::ResponseTooLarge);
        }

        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| SourceError::Unavailable)?
        {
            if body.len().saturating_add(chunk.len()) > self.max_response_bytes {
                return Err(SourceError::ResponseTooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}

pub(crate) fn encode_validated_username(username: &str) -> Result<String, SourceError> {
    if !valid_username(username) {
        return Err(SourceError::UnknownHandle);
    }
    Ok(percent_encode_segment(username))
}

pub(crate) fn percent_encode_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn validate_loopback_origin(raw: &str) -> Result<String, &'static str> {
    let parsed = url::Url::parse(raw).map_err(|_| "INVALID_LOOPBACK_ORIGIN")?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || !matches!(parsed.path(), "" | "/")
    {
        return Err("INVALID_LOOPBACK_ORIGIN");
    }
    if !matches!(parsed.host_str(), Some("127.0.0.1" | "[::1]")) {
        return Err("NON_LOOPBACK_ORIGIN_REJECTED");
    }
    Ok(raw.trim_end_matches('/').to_owned())
}

fn parse_retry_after(headers: &HeaderMap) -> u32 {
    headers
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .map(|secs| {
            secs.clamp(
                u64::from(MIN_RETRY_AFTER_SECONDS),
                u64::from(MAX_RETRY_AFTER_SECONDS),
            ) as u32
        })
        .unwrap_or(DEFAULT_RETRY_AFTER_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;
    use sqlx::postgres::PgPoolOptions;

    #[tokio::test]
    async fn loopback_constructor_rejects_non_loopback_and_malformed_origins() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://user:pass@127.0.0.1:5432/db")
            .unwrap();
        assert!(
            ProviderHttpClient::new_for_loopback_test(
                pool.clone(),
                "http://127.0.0.1:8080",
                "http://[::1]:8081"
            )
            .is_ok()
        );
        for bad in [
            "https://lichess.org",
            "http://localhost:8080",
            "http://10.0.0.1:8080",
            "http://user@127.0.0.1:8080",
            "http://127.0.0.1:8080/path",
        ] {
            assert!(
                ProviderHttpClient::new_for_loopback_test(pool.clone(), bad, "http://127.0.0.1:1")
                    .is_err(),
                "expected {bad} to be rejected"
            );
        }
    }

    #[test]
    fn retry_after_parser_bounds_and_defaults_correctly() {
        let mut headers = HeaderMap::new();
        assert_eq!(parse_retry_after(&headers), 60);

        headers.insert(RETRY_AFTER, HeaderValue::from_static("1"));
        assert_eq!(parse_retry_after(&headers), 5);

        headers.insert(RETRY_AFTER, HeaderValue::from_static("120"));
        assert_eq!(parse_retry_after(&headers), 120);

        headers.insert(RETRY_AFTER, HeaderValue::from_static("99999"));
        assert_eq!(parse_retry_after(&headers), 3600);

        headers.insert(
            RETRY_AFTER,
            HeaderValue::from_static("Wed, 21 Oct 2026 07:28:00 GMT"),
        );
        assert_eq!(parse_retry_after(&headers), 60);
    }

    #[test]
    fn percent_encoding_escapes_non_unreserved_bytes() {
        assert_eq!(percent_encode_segment("gm_user-1"), "gm_user-1");
        assert_eq!(percent_encode_segment("../evil"), "..%2Fevil");
    }
}
