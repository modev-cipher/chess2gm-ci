use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};
use unicode_normalization::UnicodeNormalization;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IdentityProvider {
    MagicLink,
    GoogleOidc,
    Test,
}

impl IdentityProvider {
    pub fn from_route(raw: &str) -> Option<Self> {
        match raw {
            "magic-link" | "MAGIC_LINK" => Some(Self::MagicLink),
            "google" | "GOOGLE_OIDC" => Some(Self::GoogleOidc),
            "test" | "TEST" => Some(Self::Test),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MagicLink => "MAGIC_LINK",
            Self::GoogleOidc => "GOOGLE_OIDC",
            Self::Test => "TEST",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VerifiedIdentity {
    pub provider: IdentityProvider,
    pub subject: String,
    pub email_normalized: Option<String>,
    pub email_verified: bool,
}

#[derive(Debug, Clone)]
pub enum StartSignInRequest {
    MagicLink {
        email: String,
        transport: String,
        redirect_path: Option<String>,
    },
    GoogleOidc {
        transport: String,
        redirect_path: Option<String>,
    },
    Test {
        subject: String,
        email: Option<String>,
        transport: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartSignInResult {
    pub accepted: bool,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authorization_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CompleteSignInRequest {
    pub provider: IdentityProvider,
    pub state: String,
    pub token_or_code: String,
    pub expected_transport: Option<String>,
}

#[derive(Debug)]
pub enum IdentityError {
    InvalidInput(&'static str),
    Throttled,
    InvalidOrExpired,
    ProviderUnavailable,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for IdentityError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

pub trait MailerPort: Send + Sync {
    fn send_magic_link<'a>(
        &'a self,
        email: &'a str,
        token: &'a str,
    ) -> BoxFuture<'a, Result<(), IdentityError>>;
}

#[derive(Default)]
pub struct InMemoryMailer {
    sent: Mutex<Vec<(String, String)>>,
}

impl InMemoryMailer {
    pub fn take_last(&self, email: &str) -> Option<String> {
        let normalized = normalize_email(email).ok()?;
        let mut guard = self.sent.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .iter()
            .rposition(|(addr, _)| addr == &normalized)
            .map(|idx| guard.remove(idx).1)
    }
}

impl MailerPort for InMemoryMailer {
    fn send_magic_link<'a>(
        &'a self,
        email: &'a str,
        token: &'a str,
    ) -> BoxFuture<'a, Result<(), IdentityError>> {
        let email = email.to_owned();
        let token = token.to_owned();
        Box::pin(async move {
            let mut guard = self.sent.lock().unwrap_or_else(|e| e.into_inner());
            if guard.len() >= 256 {
                guard.remove(0);
            }
            guard.push((email, token));
            Ok(())
        })
    }
}

pub trait GoogleOidcPort: Send + Sync {
    fn exchange_code<'a>(
        &'a self,
        code: &'a str,
        code_verifier: &'a str,
        expected_nonce: &'a str,
    ) -> BoxFuture<'a, Result<VerifiedIdentity, IdentityError>>;
}

#[derive(Clone)]
pub struct GoogleOidcConfig {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub auth_endpoint: String,
    pub token_endpoint: String,
}

impl Default for GoogleOidcConfig {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            client_secret: String::new(),
            redirect_uri: String::new(),
            auth_endpoint: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
            token_endpoint: "https://oauth2.googleapis.com/token".to_owned(),
        }
    }
}

#[derive(Clone)]
pub struct HttpGoogleOidcPort {
    config: GoogleOidcConfig,
    http: reqwest::Client,
}

impl HttpGoogleOidcPort {
    pub fn new(config: GoogleOidcConfig) -> Result<Self, &'static str> {
        if config.client_id.trim().is_empty()
            || config.client_secret.trim().is_empty()
            || config.redirect_uri.trim().is_empty()
        {
            return Err("GOOGLE_OIDC_INCOMPLETE_CONFIG");
        }
        let auth_url =
            url::Url::parse(&config.auth_endpoint).map_err(|_| "GOOGLE_OIDC_INVALID_ENDPOINT")?;
        let token_url =
            url::Url::parse(&config.token_endpoint).map_err(|_| "GOOGLE_OIDC_INVALID_ENDPOINT")?;
        let redirect_url =
            url::Url::parse(&config.redirect_uri).map_err(|_| "GOOGLE_OIDC_INVALID_ENDPOINT")?;
        let loopback = |u: &url::Url| {
            u.host_str().is_some_and(|h| {
                let bare = h.trim_matches(['[', ']']);
                bare.eq_ignore_ascii_case("localhost")
                    || bare
                        .parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
            })
        };
        if auth_url.scheme() != "https"
            || token_url.scheme() != "https"
            || (redirect_url.scheme() != "https"
                && !(redirect_url.scheme() == "http" && loopback(&redirect_url)))
        {
            return Err("GOOGLE_OIDC_HTTPS_REQUIRED");
        }
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "GOOGLE_HTTP_CLIENT_FAILED")?;
        Ok(Self { config, http })
    }
}

impl GoogleOidcPort for HttpGoogleOidcPort {
    fn exchange_code<'a>(
        &'a self,
        code: &'a str,
        code_verifier: &'a str,
        expected_nonce: &'a str,
    ) -> BoxFuture<'a, Result<VerifiedIdentity, IdentityError>> {
        let code = code.to_owned();
        let verifier = code_verifier.to_owned();
        let nonce = expected_nonce.to_owned();
        Box::pin(async move {
            #[derive(Deserialize)]
            struct TokenResponse {
                id_token: String,
            }
            let form_body = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs([
                    ("grant_type", "authorization_code"),
                    ("code", code.as_str()),
                    ("client_id", self.config.client_id.as_str()),
                    ("client_secret", self.config.client_secret.as_str()),
                    ("redirect_uri", self.config.redirect_uri.as_str()),
                    ("code_verifier", verifier.as_str()),
                ])
                .finish();
            let response = self
                .http
                .post(&self.config.token_endpoint)
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/x-www-form-urlencoded",
                )
                .body(form_body)
                .send()
                .await
                .map_err(|_| IdentityError::ProviderUnavailable)?;
            if !response.status().is_success() {
                return Err(IdentityError::InvalidOrExpired);
            }
            let payload: TokenResponse = response
                .json()
                .await
                .map_err(|_| IdentityError::ProviderUnavailable)?;
            verify_unverified_google_id_token(&payload.id_token, &self.config.client_id, &nonce)
        })
    }
}

#[derive(Deserialize)]
struct OidcClaims {
    iss: String,
    aud: String,
    sub: String,
    nonce: Option<String>,
    email: Option<String>,
    #[serde(default)]
    email_verified: bool,
    exp: i64,
}

fn verify_unverified_google_id_token(
    id_token: &str,
    expected_aud: &str,
    expected_nonce: &str,
) -> Result<VerifiedIdentity, IdentityError> {
    use base64::Engine as _;
    let mut segments = id_token.split('.');
    let header_b64 = segments.next().ok_or(IdentityError::InvalidOrExpired)?;
    let claims_b64 = segments.next().ok_or(IdentityError::InvalidOrExpired)?;
    let sig_b64 = segments.next().ok_or(IdentityError::InvalidOrExpired)?;
    if segments.next().is_some() || header_b64.is_empty() || sig_b64.is_empty() {
        return Err(IdentityError::InvalidOrExpired);
    }
    #[derive(Deserialize)]
    struct JwtHeader {
        #[serde(default)]
        alg: String,
    }
    let header_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(header_b64)
        .map_err(|_| IdentityError::InvalidOrExpired)?;
    let header: JwtHeader =
        serde_json::from_slice(&header_bytes).map_err(|_| IdentityError::InvalidOrExpired)?;
    if header.alg.is_empty() || header.alg.eq_ignore_ascii_case("none") {
        return Err(IdentityError::InvalidOrExpired);
    }
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(claims_b64)
        .map_err(|_| IdentityError::InvalidOrExpired)?;
    let claims: OidcClaims =
        serde_json::from_slice(&decoded).map_err(|_| IdentityError::InvalidOrExpired)?;
    let iss_ok = claims.iss == "https://accounts.google.com" || claims.iss == "accounts.google.com";
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0);
    if !iss_ok || claims.aud != expected_aud || claims.sub.is_empty() || claims.exp <= now_secs {
        return Err(IdentityError::InvalidOrExpired);
    }
    let Some(nonce_hash) = claims.nonce.as_deref().map(sha256_hex) else {
        return Err(IdentityError::InvalidOrExpired);
    };
    if !constant_time_eq_str(&nonce_hash, expected_nonce) {
        return Err(IdentityError::InvalidOrExpired);
    }
    if !claims.email_verified {
        return Err(IdentityError::InvalidOrExpired);
    }
    let email = claims.email.as_deref().map(normalize_email).transpose()?;
    Ok(VerifiedIdentity {
        provider: IdentityProvider::GoogleOidc,
        subject: claims.sub,
        email_normalized: email,
        email_verified: true,
    })
}

pub trait IdentityPort: Send + Sync {
    fn start_sign_in<'a>(
        &'a self,
        pool: &'a PgPool,
        challenge_ttl_minutes: u32,
        magic_link_ttl_minutes: u32,
        req: StartSignInRequest,
    ) -> BoxFuture<'a, Result<StartSignInResult, IdentityError>>;

    fn complete_sign_in<'a>(
        &'a self,
        pool: &'a PgPool,
        throttle_window_seconds: u32,
        throttle_max_failures: u32,
        req: CompleteSignInRequest,
    ) -> BoxFuture<'a, Result<VerifiedIdentity, IdentityError>>;
}

#[derive(Clone, Default)]
pub struct CompositeIdentityPort {
    mailer: Option<Arc<dyn MailerPort>>,
    google: Option<Arc<dyn GoogleOidcPort>>,
    google_auth_endpoint: String,
    google_client_id: String,
    google_redirect_uri: String,
    allow_test_provider: bool,
}

impl CompositeIdentityPort {
    pub fn new(allow_test_provider: bool) -> Self {
        Self {
            allow_test_provider,
            google_auth_endpoint: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
            ..Self::default()
        }
    }

    pub fn with_mailer(mut self, mailer: Arc<dyn MailerPort>) -> Self {
        self.mailer = Some(mailer);
        self
    }

    pub fn with_google(mut self, config: GoogleOidcConfig, port: Arc<dyn GoogleOidcPort>) -> Self {
        self.google_auth_endpoint = config.auth_endpoint;
        self.google_client_id = config.client_id;
        self.google_redirect_uri = config.redirect_uri;
        self.google = Some(port);
        self
    }
}

impl IdentityPort for CompositeIdentityPort {
    fn start_sign_in<'a>(
        &'a self,
        pool: &'a PgPool,
        challenge_ttl_minutes: u32,
        magic_link_ttl_minutes: u32,
        req: StartSignInRequest,
    ) -> BoxFuture<'a, Result<StartSignInResult, IdentityError>> {
        Box::pin(async move {
            let state = random_hex(32)?;
            let state_sha = sha256_hex(&state);
            let challenge_mins = i32::try_from(challenge_ttl_minutes.clamp(1, 60)).unwrap_or(15);
            let magic_mins = i32::try_from(magic_link_ttl_minutes.clamp(1, 60)).unwrap_or(15);

            match req {
                StartSignInRequest::MagicLink {
                    email,
                    transport,
                    redirect_path,
                } => {
                    validate_transport(&transport)?;
                    let normalized = normalize_email(&email)?;
                    if self.mailer.is_none() {
                        return Err(IdentityError::ProviderUnavailable);
                    }
                    let subject = format!("email:{normalized}");
                    let subject_sha = sha256_hex(&subject);
                    let addr_throttle = format!("addr:{subject_sha}");
                    if is_throttled(pool, &addr_throttle).await? {
                        return Err(IdentityError::Throttled);
                    }
                    let token = format!("c2gm.ml.v1.{}", random_hex(32)?);
                    let token_sha = sha256_hex(&token);

                    let mut tx = pool.begin().await?;
                    sqlx::query(
                        "INSERT INTO c2gm.sign_in_challenges(
                           state_sha256, provider, transport, subject_sha256, redirect_path, expires_at
                         ) VALUES ($1, 'MAGIC_LINK', $2, $3, $4, clock_timestamp() + make_interval(mins => $5))",
                    )
                    .bind(&state_sha)
                    .bind(&transport)
                    .bind(&subject_sha)
                    .bind(sanitize_redirect_path(redirect_path.as_deref())?)
                    .bind(challenge_mins)
                    .execute(&mut *tx)
                    .await?;

                    sqlx::query(
                        "INSERT INTO c2gm.email_magic_tokens(
                           token_sha256, state_sha256, subject_sha256, email_normalized, expires_at
                         ) VALUES ($1, $2, $3, $4, clock_timestamp() + make_interval(mins => $5))",
                    )
                    .bind(&token_sha)
                    .bind(&state_sha)
                    .bind(&subject_sha)
                    .bind(&normalized)
                    .bind(magic_mins)
                    .execute(&mut *tx)
                    .await?;
                    tx.commit().await?;

                    if let Some(mailer) = &self.mailer
                        && let Err(err) = mailer.send_magic_link(&normalized, &token).await
                    {
                        let _ = sqlx::query(
                            "DELETE FROM c2gm.email_magic_tokens WHERE token_sha256 = $1",
                        )
                        .bind(&token_sha)
                        .execute(pool)
                        .await;
                        let _ = sqlx::query(
                            "DELETE FROM c2gm.sign_in_challenges WHERE state_sha256 = $1",
                        )
                        .bind(&state_sha)
                        .execute(pool)
                        .await;
                        return Err(err);
                    }
                    Ok(StartSignInResult {
                        accepted: true,
                        state,
                        authorization_url: None,
                    })
                }
                StartSignInRequest::GoogleOidc {
                    transport,
                    redirect_path,
                } => {
                    validate_transport(&transport)?;
                    if self.google.is_none() || self.google_client_id.is_empty() {
                        return Err(IdentityError::ProviderUnavailable);
                    }
                    let verifier = random_hex(32)?;
                    let nonce = random_hex(32)?;
                    let nonce_sha = sha256_hex(&nonce);
                    let challenge = pkce_s256(&verifier);

                    sqlx::query(
                        "INSERT INTO c2gm.sign_in_challenges(
                           state_sha256, provider, transport, code_verifier, nonce_sha256, redirect_path, expires_at
                         ) VALUES ($1, 'GOOGLE_OIDC', $2, $3, $4, $5, clock_timestamp() + make_interval(mins => $6))",
                    )
                    .bind(&state_sha)
                    .bind(&transport)
                    .bind(&verifier)
                    .bind(&nonce_sha)
                    .bind(sanitize_redirect_path(redirect_path.as_deref())?)
                    .bind(challenge_mins)
                    .execute(pool)
                    .await?;

                    let mut auth_url = url::Url::parse(&self.google_auth_endpoint)
                        .map_err(|_| IdentityError::ProviderUnavailable)?;
                    auth_url
                        .query_pairs_mut()
                        .append_pair("client_id", &self.google_client_id)
                        .append_pair("redirect_uri", &self.google_redirect_uri)
                        .append_pair("response_type", "code")
                        .append_pair("scope", "openid email")
                        .append_pair("state", &state)
                        .append_pair("nonce", &nonce)
                        .append_pair("code_challenge", &challenge)
                        .append_pair("code_challenge_method", "S256");

                    Ok(StartSignInResult {
                        accepted: true,
                        state,
                        authorization_url: Some(auth_url.into()),
                    })
                }
                StartSignInRequest::Test {
                    subject,
                    email,
                    transport,
                } => {
                    if !self.allow_test_provider {
                        return Err(IdentityError::InvalidInput("PROVIDER_DISABLED"));
                    }
                    validate_transport(&transport)?;
                    if subject.is_empty()
                        || subject.len() > 200
                        || subject.chars().any(char::is_control)
                    {
                        return Err(IdentityError::InvalidInput("INVALID_SUBJECT"));
                    }
                    let normalized = email.as_deref().map(normalize_email).transpose()?;
                    let subject_sha = sha256_hex(&format!("TEST:{subject}"));
                    if is_throttled(pool, &format!("subj:{subject_sha}")).await? {
                        return Err(IdentityError::Throttled);
                    }
                    sqlx::query(
                        "INSERT INTO c2gm.sign_in_challenges(
                           state_sha256, provider, transport, subject_sha256, code_verifier, redirect_path, expires_at
                         ) VALUES ($1, 'TEST', $2, $3, $4, $5, clock_timestamp() + make_interval(mins => $6))",
                    )
                    .bind(&state_sha)
                    .bind(&transport)
                    .bind(&subject_sha)
                    .bind(&subject)
                    .bind(normalized)
                    .bind(challenge_mins)
                    .execute(pool)
                    .await?;
                    Ok(StartSignInResult {
                        accepted: true,
                        state,
                        authorization_url: None,
                    })
                }
            }
        })
    }

    fn complete_sign_in<'a>(
        &'a self,
        pool: &'a PgPool,
        throttle_window_seconds: u32,
        throttle_max_failures: u32,
        req: CompleteSignInRequest,
    ) -> BoxFuture<'a, Result<VerifiedIdentity, IdentityError>> {
        Box::pin(async move {
            if req.state.is_empty()
                || req.state.len() > 128
                || req.state.contains('\0')
                || req.token_or_code.is_empty()
                || req.token_or_code.len() > 4096
                || req.token_or_code.chars().any(char::is_control)
            {
                return Err(IdentityError::InvalidOrExpired);
            }
            let state_sha = sha256_hex(&req.state);

            type ChallengeRow = (
                String,
                String,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
            );
            let challenge: Option<ChallengeRow> = sqlx::query_as(
                    "UPDATE c2gm.sign_in_challenges
                     SET consumed_at = clock_timestamp()
                     WHERE state_sha256 = $1
                       AND provider = $2
                       AND consumed_at IS NULL
                       AND expires_at > clock_timestamp()
                       AND ($3::text IS NULL OR transport = $3)
                     RETURNING provider, transport, subject_sha256, code_verifier, nonce_sha256, redirect_path",
                )
                .bind(&state_sha)
                .bind(req.provider.as_str())
                .bind(req.expected_transport.as_deref())
                .fetch_optional(pool)
                .await?;

            let Some((_prov, _transport, subject_sha_opt, verifier_opt, nonce_sha_opt, extra_opt)) =
                challenge
            else {
                // Unknown or mismatched browser state; check if subject key exists on an unconsumed expired record for failure throttle only safely.
                return Err(IdentityError::InvalidOrExpired);
            };

            if let Some(ref subject_sha) = subject_sha_opt
                && (is_throttled(pool, &format!("addr:{subject_sha}")).await?
                    || is_throttled(pool, &format!("subj:{subject_sha}")).await?)
            {
                return Err(IdentityError::Throttled);
            }

            match req.provider {
                IdentityProvider::MagicLink => {
                    let token_sha = sha256_hex(&req.token_or_code);
                    let row: Option<(String, String)> = sqlx::query_as(
                        "UPDATE c2gm.email_magic_tokens
                         SET consumed_at = clock_timestamp()
                         WHERE token_sha256 = $1
                           AND state_sha256 = $2
                           AND consumed_at IS NULL
                           AND expires_at > clock_timestamp()
                         RETURNING subject_sha256, email_normalized",
                    )
                    .bind(&token_sha)
                    .bind(&state_sha)
                    .fetch_optional(pool)
                    .await?;
                    let Some((sub_hash, email)) = row else {
                        if let Some(ref subject_sha) = subject_sha_opt {
                            record_failure(
                                pool,
                                &format!("addr:{subject_sha}"),
                                throttle_window_seconds,
                                throttle_max_failures,
                            )
                            .await?;
                        }
                        return Err(IdentityError::InvalidOrExpired);
                    };
                    clear_throttle(pool, &format!("addr:{sub_hash}")).await?;
                    Ok(VerifiedIdentity {
                        provider: IdentityProvider::MagicLink,
                        subject: format!("email:{sub_hash}"),
                        email_normalized: Some(email),
                        email_verified: true,
                    })
                }
                IdentityProvider::GoogleOidc => {
                    let Some(google) = &self.google else {
                        return Err(IdentityError::ProviderUnavailable);
                    };
                    let (Some(verifier), Some(nonce_sha)) = (verifier_opt, nonce_sha_opt) else {
                        return Err(IdentityError::InvalidOrExpired);
                    };
                    match google
                        .exchange_code(&req.token_or_code, &verifier, &nonce_sha)
                        .await
                    {
                        Ok(identity) => {
                            let subj_key = format!(
                                "subj:{}",
                                sha256_hex(&format!("GOOGLE_OIDC:{}", identity.subject))
                            );
                            clear_throttle(pool, &subj_key).await?;
                            Ok(identity)
                        }
                        Err(err) => {
                            if let Some(ref subject_sha) = subject_sha_opt {
                                record_failure(
                                    pool,
                                    &format!("subj:{subject_sha}"),
                                    throttle_window_seconds,
                                    throttle_max_failures,
                                )
                                .await?;
                            }
                            Err(err)
                        }
                    }
                }
                IdentityProvider::Test => {
                    if !self.allow_test_provider {
                        return Err(IdentityError::InvalidInput("PROVIDER_DISABLED"));
                    }
                    let Some(subject) = verifier_opt else {
                        return Err(IdentityError::InvalidOrExpired);
                    };
                    let subj_hash = sha256_hex(&format!("TEST:{subject}"));
                    let subj_key = format!("subj:{subj_hash}");
                    if !constant_time_eq_str(&req.token_or_code, &subject) {
                        record_failure(
                            pool,
                            &subj_key,
                            throttle_window_seconds,
                            throttle_max_failures,
                        )
                        .await?;
                        return Err(IdentityError::InvalidOrExpired);
                    }
                    clear_throttle(pool, &subj_key).await?;
                    Ok(VerifiedIdentity {
                        provider: IdentityProvider::Test,
                        subject,
                        email_normalized: extra_opt,
                        email_verified: true,
                    })
                }
            }
        })
    }
}

pub fn normalize_email(raw: &str) -> Result<String, IdentityError> {
    let nfkc: String = raw.trim().nfkc().collect();
    let lower = nfkc.to_ascii_lowercase();
    if lower.is_empty()
        || lower.len() > 320
        || lower.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(IdentityError::InvalidInput("INVALID_EMAIL"));
    }
    let Some((local, domain)) = lower.split_once('@') else {
        return Err(IdentityError::InvalidInput("INVALID_EMAIL"));
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') || domain.contains('@') {
        return Err(IdentityError::InvalidInput("INVALID_EMAIL"));
    }
    Ok(lower)
}

fn validate_transport(transport: &str) -> Result<(), IdentityError> {
    if matches!(transport, "cookie" | "bearer") {
        Ok(())
    } else {
        Err(IdentityError::InvalidInput("INVALID_TRANSPORT"))
    }
}

fn sanitize_redirect_path(path: Option<&str>) -> Result<Option<String>, IdentityError> {
    let Some(raw) = path else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    // Strict relative-path only rule to prevent open redirects after OAuth callback.
    if trimmed.is_empty()
        || !trimmed.starts_with('/')
        || trimmed.starts_with("//")
        || trimmed.starts_with("/\\")
        || trimmed.chars().any(char::is_control)
        || trimmed.len() > 256
    {
        return Err(IdentityError::InvalidInput("INVALID_REDIRECT_PATH"));
    }
    Ok(Some(trimmed.to_owned()))
}

pub fn sha256_hex(input: &str) -> String {
    format!("{:x}", Sha256::digest(input.as_bytes()))
}

fn pkce_s256(verifier: &str) -> String {
    use base64::Engine as _;
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

pub fn random_hex(num_bytes: usize) -> Result<String, IdentityError> {
    let mut buf = vec![0u8; num_bytes];
    getrandom::fill(&mut buf).map_err(|_| IdentityError::ProviderUnavailable)?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

fn constant_time_eq_str(a: &str, b: &str) -> bool {
    use subtle::ConstantTimeEq as _;
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

async fn is_throttled(pool: &PgPool, key: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.sign_in_throttle
           WHERE throttle_key = $1 AND locked_until IS NOT NULL AND locked_until > clock_timestamp()
         )",
    )
    .bind(key)
    .fetch_one(pool)
    .await
}

async fn record_failure(
    pool: &PgPool,
    key: &str,
    window_secs: u32,
    max_failures: u32,
) -> Result<(), sqlx::Error> {
    let window = i32::try_from(window_secs.clamp(60, 86_400)).unwrap_or(900);
    let max_f = i32::try_from(max_failures.clamp(1, 100)).unwrap_or(5);
    sqlx::query(
        "INSERT INTO c2gm.sign_in_throttle(throttle_key, window_start, failures, locked_until)
         VALUES ($1, clock_timestamp(), 1, CASE WHEN 1 >= $3 THEN clock_timestamp() + make_interval(secs => $2) ELSE NULL END)
         ON CONFLICT (throttle_key) DO UPDATE SET
           window_start = CASE
             WHEN c2gm.sign_in_throttle.window_start + make_interval(secs => $2) <= clock_timestamp()
             THEN clock_timestamp()
             ELSE c2gm.sign_in_throttle.window_start
           END,
           failures = CASE
             WHEN c2gm.sign_in_throttle.window_start + make_interval(secs => $2) <= clock_timestamp()
             THEN 1
             ELSE c2gm.sign_in_throttle.failures + 1
           END,
           locked_until = CASE
             WHEN (CASE WHEN c2gm.sign_in_throttle.window_start + make_interval(secs => $2) <= clock_timestamp() THEN 1 ELSE c2gm.sign_in_throttle.failures + 1 END) >= $3
             THEN clock_timestamp() + make_interval(secs => $2)
             ELSE NULL
           END",
    )
    .bind(key)
    .bind(window)
    .bind(max_f)
    .execute(pool)
    .await?;
    Ok(())
}

async fn clear_throttle(pool: &PgPool, key: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM c2gm.sign_in_throttle WHERE throttle_key = $1")
        .bind(key)
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;

    fn encode_b64(val: serde_json::Value) -> String {
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(val.to_string().as_bytes())
    }

    #[test]
    fn google_oidc_port_requires_https_endpoints() {
        let bad_token = GoogleOidcConfig {
            client_id: "cid".into(),
            client_secret: "csec".into(),
            redirect_uri: "https://app.example/cb".into(),
            token_endpoint: "http://oauth2.googleapis.com/token".into(),
            ..Default::default()
        };
        assert_eq!(
            HttpGoogleOidcPort::new(bad_token).err(),
            Some("GOOGLE_OIDC_HTTPS_REQUIRED")
        );

        let local_cb = GoogleOidcConfig {
            client_id: "cid".into(),
            client_secret: "csec".into(),
            redirect_uri: "http://127.0.0.1:5173/cb".into(),
            ..Default::default()
        };
        assert!(HttpGoogleOidcPort::new(local_cb).is_ok());
    }

    #[test]
    fn google_id_token_rejects_unsigned_alg_none_and_empty_signature() {
        let claims = encode_b64(serde_json::json!({
            "iss": "https://accounts.google.com",
            "aud": "cid-1",
            "sub": "sub-1",
            "nonce": "raw-nonce",
            "email": "gm@example.com",
            "email_verified": true,
            "exp": i64::MAX / 2,
        }));
        let nonce_hash = sha256_hex("raw-nonce");

        let alg_none = format!(
            "{}.{}.sig",
            encode_b64(serde_json::json!({"alg": "none"})),
            claims
        );
        assert!(matches!(
            verify_unverified_google_id_token(&alg_none, "cid-1", &nonce_hash),
            Err(IdentityError::InvalidOrExpired)
        ));

        let empty_sig = format!(
            "{}.{}.",
            encode_b64(serde_json::json!({"alg": "RS256"})),
            claims
        );
        assert!(matches!(
            verify_unverified_google_id_token(&empty_sig, "cid-1", &nonce_hash),
            Err(IdentityError::InvalidOrExpired)
        ));

        let valid = format!(
            "{}.{}.c2ln",
            encode_b64(serde_json::json!({"alg": "RS256"})),
            claims
        );
        let parsed = verify_unverified_google_id_token(&valid, "cid-1", &nonce_hash).unwrap();
        assert_eq!(parsed.subject, "sub-1");
        assert_eq!(parsed.email_normalized.as_deref(), Some("gm@example.com"));
    }
}
