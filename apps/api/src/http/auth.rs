use super::{error::ApiError, required_repository};
use crate::{
    AppState,
    observe::RequestObserveSlot,
    storage::accounts::{
        ParkedGuestInfo, SessionAuthInfo, authenticate_parked, authenticate_session,
        ensure_primary_principal, is_session_secret,
    },
};
use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts, uri::Authority},
};
use std::{net::IpAddr, sync::Arc};

#[derive(Clone)]
pub struct GuestConfig {
    pub(super) ttl_days: i32,
    origins: Arc<[HeaderValue]>,
    pub(super) insecure_cookie: bool,
}

impl Default for GuestConfig {
    fn default() -> Self {
        Self {
            ttl_days: 30,
            origins: Arc::new([]),
            insecure_cookie: false,
        }
    }
}

impl GuestConfig {
    pub fn new(ttl_days: i32, origins: &str, insecure_cookie: bool) -> Result<Self, &'static str> {
        if !(1..=90).contains(&ttl_days) {
            return Err("CHESS2GM_GUEST_TTL_DAYS must be between 1 and 90");
        }
        let origins = origins
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(|origin| {
                if valid_origin(origin, insecure_cookie)
                    && let Ok(value) = HeaderValue::from_str(origin)
                {
                    return Ok(value);
                }
                Err("Invalid origin in CHESS2GM_ALLOWED_ORIGINS")
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            ttl_days,
            origins,
            insecure_cookie,
        })
    }

    pub(super) fn cookie_name(&self) -> &'static str {
        if self.insecure_cookie {
            "c2gm_guest"
        } else {
            "__Host-c2gm_guest"
        }
    }

    pub(super) fn session_cookie_name(&self) -> &'static str {
        if self.insecure_cookie {
            "c2gm_session"
        } else {
            "__Host-c2gm_session"
        }
    }

    pub(super) fn parked_cookie_name(&self) -> &'static str {
        if self.insecure_cookie {
            "c2gm_guest_parked"
        } else {
            "__Host-c2gm_guest_parked"
        }
    }

    pub(super) fn handoff_cookie_name(&self) -> &'static str {
        if self.insecure_cookie {
            "c2gm_handoff"
        } else {
            "__Host-c2gm_handoff"
        }
    }

    pub(super) fn build_cookie(
        &self,
        name: &str,
        value: &str,
        max_age_seconds: i64,
    ) -> Result<HeaderValue, ApiError> {
        let secure = if self.insecure_cookie { "" } else { "; Secure" };
        let mut hv = HeaderValue::from_str(&format!(
            "{name}={value}; Max-Age={max_age_seconds}; Path=/; HttpOnly; SameSite=Strict{secure}"
        ))
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "CREDENTIAL_ERROR", false))?;
        hv.set_sensitive(true);
        Ok(hv)
    }

    pub(super) fn clear_cookie(&self, name: &str) -> HeaderValue {
        let secure = if self.insecure_cookie { "" } else { "; Secure" };
        HeaderValue::from_str(&format!(
            "{name}=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict{secure}"
        ))
        .expect("valid clear cookie header")
    }

    pub fn matched_allowed_origin(&self, headers: &HeaderMap) -> Option<HeaderValue> {
        let mut origins = headers.get_all(header::ORIGIN).iter();
        let origin = origins.next()?;
        if origins.next().is_some() {
            return None;
        }
        self.origins
            .iter()
            .find(|allowed| *allowed == origin)
            .cloned()
    }

    pub fn has_allowed_origins(&self) -> bool {
        !self.origins.is_empty()
    }

    pub(super) fn require_origin(&self, headers: &HeaderMap) -> Result<(), ApiError> {
        if self.matched_allowed_origin(headers).is_some() {
            Ok(())
        } else {
            Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "ORIGIN_FORBIDDEN",
                false,
            ))
        }
    }

    pub(super) fn is_allowed_redirect_url(&self, raw: &str) -> bool {
        let Ok(parsed) = url::Url::parse(raw) else {
            return false;
        };
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return false;
        }
        if !self.insecure_cookie && parsed.scheme() != "https" {
            return false;
        }
        if !matches!(parsed.scheme(), "http" | "https") {
            return false;
        }
        let origin = parsed.origin().ascii_serialization();
        self.origins
            .iter()
            .any(|allowed| allowed.to_str().is_ok_and(|a| a == origin))
    }
}

fn valid_origin(origin: &str, insecure_cookie: bool) -> bool {
    let Some((scheme, host)) = origin.split_once("://") else {
        return false;
    };
    if host.contains(['@', '*', '/', '?', '#', '\\']) || host.ends_with(':') {
        return false;
    }
    let Ok(authority) = host.parse::<Authority>() else {
        return false;
    };
    if authority.as_str() != host || authority.host().is_empty() {
        return false;
    }
    if authority.host().bytes().any(|b| b.is_ascii_uppercase()) {
        return false;
    }
    if (scheme == "https" && authority.port_u16() == Some(443))
        || (scheme == "http" && authority.port_u16() == Some(80))
    {
        return false;
    }
    if insecure_cookie {
        let host = authority.host().trim_matches(['[', ']']);
        (scheme == "http" || scheme == "https")
            && (host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()))
    } else {
        scheme == "https"
    }
}

pub(crate) struct Principal(pub(crate) String);

fn record_request_principal(parts: &Parts, principal_id: &str) {
    if let Some(slot) = parts.extensions.get::<Arc<RequestObserveSlot>>() {
        slot.set_principal_id(principal_id);
    }
}

impl FromRequestParts<AppState> for Principal {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth = AuthContext::resolve(&parts.headers, &parts.method, state, false).await?;
        let principal = if let Some(session) = auth.session {
            if auth.guest.is_some() {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "GUEST_DECISION_PENDING",
                    false,
                ));
            }
            if let Some(primary) = session.primary_principal_id {
                primary
            } else {
                let repo = required_repository(state)?;
                ensure_primary_principal(repo.pool(), &session.account_id).await?
            }
        } else if let Some((_, guest_principal)) = auth.guest {
            guest_principal
        } else {
            return Err(unauthorized());
        };
        record_request_principal(parts, &principal);
        Ok(Self(principal))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthTransport {
    Cookie,
    Bearer,
    None,
}

pub(crate) struct AuthContext {
    pub(crate) transport: AuthTransport,
    pub(crate) session: Option<SessionAuthInfo>,
    pub(crate) guest: Option<(String, String)>,
    pub(crate) parked: Option<ParkedGuestInfo>,
    pub(crate) handoff_cookie: Option<String>,
}

impl AuthContext {
    pub(crate) async fn resolve(
        headers: &HeaderMap,
        method: &Method,
        state: &AppState,
        allow_unauthenticated: bool,
    ) -> Result<Self, ApiError> {
        let guest_cookie = extract_cookie(headers, state.guest.cookie_name())?;
        let session_cookie = extract_cookie(headers, state.guest.session_cookie_name())?;
        let parked_cookie = extract_cookie(headers, state.guest.parked_cookie_name())?;
        let handoff_cookie =
            extract_cookie(headers, state.guest.handoff_cookie_name())?.map(str::to_owned);

        let mut authorization = headers.get_all(header::AUTHORIZATION).iter();
        let bearer_hdr = authorization.next();
        if authorization.next().is_some() {
            return Err(unauthorized());
        }
        let has_any_auth_cookie =
            guest_cookie.is_some() || session_cookie.is_some() || parked_cookie.is_some();

        if let Some(hdr) = bearer_hdr {
            if has_any_auth_cookie || handoff_cookie.is_some() {
                return Err(unauthorized());
            }
            let secret = bearer_secret(hdr).ok_or_else(unauthorized)?;
            let repo = required_repository(state)?;
            if is_session_secret(secret) {
                let sess = authenticate_session(repo.pool(), secret)
                    .await?
                    .ok_or_else(unauthorized)?;
                return Ok(Self {
                    transport: AuthTransport::Bearer,
                    session: Some(sess),
                    guest: None,
                    parked: None,
                    handoff_cookie: None,
                });
            }
            if let Some(guest_principal) = repo.authenticate_guest(secret).await? {
                return Ok(Self {
                    transport: AuthTransport::Bearer,
                    session: None,
                    guest: Some((secret.to_owned(), guest_principal)),
                    parked: None,
                    handoff_cookie: None,
                });
            }
            return Err(unauthorized());
        }

        if !has_any_auth_cookie && handoff_cookie.is_none() {
            if allow_unauthenticated {
                return Ok(Self {
                    transport: AuthTransport::None,
                    session: None,
                    guest: None,
                    parked: None,
                    handoff_cookie: None,
                });
            }
            return Err(unauthorized());
        }

        if !matches!(method, &Method::GET | &Method::HEAD) {
            state.guest.require_origin(headers)?;
        }

        let repo = required_repository(state)?;
        let spec = crate::settings::current_spec(repo.pool())
            .await
            .unwrap_or_default();

        let mut valid_signout_handoff = None;
        let mut is_valid_signout_handoff = async |pool: &sqlx::PgPool| -> Result<bool, ApiError> {
            if let Some(cached) = valid_signout_handoff {
                return Ok(cached);
            }
            let ok = if let Some(ref proof) = handoff_cookie {
                matches!(
                    crate::storage::accounts::handoff_status(pool, proof, None).await?,
                    Some((_, ref kind, true, _)) if kind == "SIGN_OUT_RESTORE"
                )
            } else {
                false
            };
            valid_signout_handoff = Some(ok);
            Ok(ok)
        };

        let session = match session_cookie {
            Some(sec) => match authenticate_session(repo.pool(), sec).await? {
                Some(s) => Some(s),
                None => {
                    // Tolerate an already-revoked session only alongside a committed, unexpired
                    // SIGN_OUT_RESTORE proof so lost sign-out responses can finish recovery.
                    if is_valid_signout_handoff(repo.pool()).await? {
                        None
                    } else {
                        return Err(unauthorized());
                    }
                }
            },
            None => None,
        };

        let guest = match guest_cookie {
            Some(sec) => match repo.authenticate_guest(sec).await? {
                Some(p) => Some((sec.to_owned(), p)),
                None => {
                    if session.is_none() && !is_valid_signout_handoff(repo.pool()).await? {
                        return Err(unauthorized());
                    }
                    None
                }
            },
            None => None,
        };

        let parked = match parked_cookie {
            Some(sec) => {
                authenticate_parked(repo.pool(), sec, spec.auth.parked_cookie_days).await?
            }
            None => None,
        };

        Ok(Self {
            transport: AuthTransport::Cookie,
            session,
            guest,
            parked,
            handoff_cookie,
        })
    }

    pub(crate) fn guest_decision_pending(&self) -> bool {
        self.session.is_some() && self.guest.is_some()
    }

    pub(crate) fn observation_principal_id(&self) -> Option<&str> {
        if let Some(ref session) = self.session {
            session
                .primary_principal_id
                .as_deref()
                .or(Some(session.account_id.as_str()))
        } else if let Some((_, ref guest_principal)) = self.guest {
            Some(guest_principal.as_str())
        } else if let Some(ref parked) = self.parked {
            Some(parked.principal_id.as_str())
        } else {
            None
        }
    }
}

impl FromRequestParts<AppState> for AuthContext {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let ctx = Self::resolve(&parts.headers, &parts.method, state, false).await?;
        if ctx.session.is_none() && ctx.guest.is_none() && ctx.parked.is_none() {
            return Err(unauthorized());
        }
        if let Some(principal) = ctx.observation_principal_id() {
            record_request_principal(parts, principal);
        }
        Ok(ctx)
    }
}

pub(crate) fn bearer_secret(header: &HeaderValue) -> Option<&str> {
    let (scheme, secret) = header.to_str().ok()?.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| secret.trim_start_matches(' '))
}

pub(crate) fn extract_cookie<'a>(
    headers: &'a HeaderMap,
    name: &str,
) -> Result<Option<&'a str>, ApiError> {
    let mut found = None;
    for header in headers.get_all(header::COOKIE) {
        for cookie in header.to_str().map_err(|_| unauthorized())?.split(';') {
            let cookie = cookie.trim();
            if cookie == name {
                return Err(unauthorized());
            }
            if let Some((cookie_name, secret)) = cookie.split_once('=')
                && cookie_name.trim_end() == name
                && found.replace(secret).is_some()
            {
                return Err(unauthorized());
            }
        }
    }
    Ok(found)
}

pub(crate) fn unauthorized() -> ApiError {
    ApiError::new(StatusCode::UNAUTHORIZED, "UNAUTHORIZED", false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{Repository, migrate};
    use axum::{Router, body::Body, extract::Request, routing::post};
    use sqlx::PgPool;
    use tower::ServiceExt;

    #[test]
    fn cookie_origin_configuration_is_exact_and_local_http_is_opt_in() {
        for invalid in [
            "*",
            "https://*",
            "http://practice.example",
            "https://practice.example/",
            "https://practice.example/path",
            "https://practice.example?a=1",
            "https://practice.example#frag",
            "https://practice.example:",
            "https://*.example",
            "https://legitimate.example@other.example",
        ] {
            assert!(
                GuestConfig::new(30, invalid, false).is_err(),
                "expected rejection for {invalid}"
            );
        }
        assert!(GuestConfig::new(30, "http://other.example", true).is_err());
        assert!(GuestConfig::new(30, "http://[::1]:5173", true).is_ok());
        assert!(GuestConfig::new(0, "", false).is_err());
        assert!(GuestConfig::new(91, "", false).is_err());
    }

    #[tokio::test]
    #[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
    async fn cookie_mutations_require_one_allowed_origin_and_bearer_mutations_do_not() {
        let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
            .await
            .unwrap();
        migrate(&pool).await.unwrap();
        let repository = Repository::new(pool, 2, 4, 64).unwrap();
        let credentials = repository.create_guest(1).await.unwrap();
        let origin = "https://practice.example";
        let app: Router = Router::new()
            .route("/", post(|_: Principal| async { StatusCode::NO_CONTENT }))
            .with_state(AppState {
                repository: Some(repository),
                guest: GuestConfig::new(1, origin, false).unwrap(),
                ..AppState::default()
            });
        for (origins, expected) in [
            (vec![], StatusCode::FORBIDDEN),
            (
                vec!["https://practice.example.evil.example"],
                StatusCode::FORBIDDEN,
            ),
            (vec![origin, origin], StatusCode::FORBIDDEN),
            (vec![origin], StatusCode::NO_CONTENT),
        ] {
            let mut request = Request::post("/").header(
                header::COOKIE,
                format!("__Host-c2gm_guest={}", credentials.secret),
            );
            for header in origins {
                request = request.header(header::ORIGIN, header);
            }
            let response = app
                .clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), expected);
        }
        let response = app
            .oneshot(
                Request::post("/")
                    .header(
                        header::AUTHORIZATION,
                        format!("Bearer {}", credentials.secret),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
}
