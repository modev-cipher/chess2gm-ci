use super::{
    auth::{self, AuthContext},
    client_ip::ClientIp,
    error::ApiError,
    limits,
};
use crate::{AppState, settings, storage::Repository};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
};
use serde_json::{Value, json};

pub(super) async fn create(
    State(state): State<AppState>,
    repository: Repository,
    ClientIp(client_ip): ClientIp,
    headers: HeaderMap,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let invalid_request = || ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false);
    let Json(input) = input.map_err(|_| invalid_request())?;
    let object = input
        .as_object()
        .filter(|fields| fields.len() == 1)
        .ok_or_else(invalid_request)?;
    let cookie = match object.get("transport").and_then(Value::as_str) {
        Some("cookie") => true,
        Some("bearer") => false,
        _ => return Err(invalid_request()),
    };
    if cookie {
        state.guest.require_origin(&headers)?;
    }
    let has_auth_hdr = headers.contains_key(header::AUTHORIZATION);
    let has_auth_cookie = auth::extract_cookie(&headers, state.guest.cookie_name())?.is_some()
        || auth::extract_cookie(&headers, state.guest.session_cookie_name())?.is_some()
        || auth::extract_cookie(&headers, state.guest.parked_cookie_name())?.is_some()
        || auth::extract_cookie(&headers, state.guest.handoff_cookie_name())?.is_some();
    if has_auth_hdr && has_auth_cookie {
        return Err(auth::unauthorized());
    }
    // T-037-09: A signed-in or parked-guest device cannot mint a second guest history.
    match AuthContext::resolve(&headers, &Method::GET, &state, true).await {
        Ok(existing)
            if existing.session.is_some()
                || existing.parked.as_ref().is_some_and(|p| !p.expired) =>
        {
            return Err(ApiError::new(StatusCode::CONFLICT, "SESSION_ACTIVE", false));
        }
        Ok(_) => {}
        Err(err) if err.status() == StatusCode::SERVICE_UNAVAILABLE => return Err(err),
        Err(_) => {}
    }
    let spec = settings::current_spec(repository.pool())
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
    let ip_key = client_ip.to_string();
    let quota = limits::enforce_rate_limit(
        repository.pool(),
        "guest_create",
        &ip_key,
        60,
        spec.limits.guest_create_per_minute,
    )
    .await?;
    let guest = repository.create_guest(state.guest.ttl_days).await?;
    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    quota.apply_headers(&mut response_headers);
    let body = if cookie {
        let max_age = state.guest.ttl_days * 86_400;
        let secure = if state.guest.insecure_cookie {
            ""
        } else {
            "; Secure"
        };
        let mut value = HeaderValue::from_str(&format!(
            "{}={}; Max-Age={max_age}; Path=/; HttpOnly; SameSite=Strict{secure}",
            state.guest.cookie_name(),
            guest.secret
        ))
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "CREDENTIAL_ERROR", false))?;
        value.set_sensitive(true);
        response_headers.insert(header::SET_COOKIE, value);
        json!({"principalId":guest.principal_id})
    } else {
        json!({"principalId":guest.principal_id,"secret":guest.secret})
    };
    Ok((StatusCode::CREATED, response_headers, Json(body)))
}
