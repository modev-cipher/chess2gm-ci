use super::{
    auth::{AuthContext, AuthTransport, extract_cookie, unauthorized},
    client_ip::ClientIp,
    error::ApiError,
    limits, parse_optional_json_value, valid_identifier,
};
use crate::{
    AppState,
    erasure::{ERASURE_CONFIRMATION_PHRASE, initiate_account_erasure, initiate_guest_erasure},
    export::{create_export_job, get_export_one_time},
    identity::{
        CompleteSignInRequest, CompositeIdentityPort, IdentityError, IdentityPort,
        IdentityProvider, StartSignInRequest,
    },
    observe::RequestObserveSlot,
    settings,
    storage::{
        Repository, StorageError,
        accounts::{
            ack_handoff, commit_handoff, ensure_primary_principal, handoff_status,
            linked_principals, prepare_handoff, promote_or_claim_guest, revoke_all_sessions,
            revoke_session, upsert_account_and_create_session,
        },
    },
};
use axum::{
    Extension, Json,
    body::Bytes,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn identity_port(state: &AppState) -> Arc<dyn IdentityPort> {
    state
        .identity
        .clone()
        .unwrap_or_else(|| Arc::new(CompositeIdentityPort::new(false)))
}

fn serialize_err() -> ApiError {
    ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "SERIALIZE_ERROR", false)
}

fn identity_error(err: IdentityError) -> ApiError {
    match err {
        IdentityError::InvalidInput(code) => ApiError::new(StatusCode::BAD_REQUEST, code, false),
        IdentityError::Throttled => {
            ApiError::new(StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED", true)
        }
        IdentityError::InvalidOrExpired => ApiError::new(
            StatusCode::UNAUTHORIZED,
            "INVALID_OR_EXPIRED_CHALLENGE",
            false,
        ),
        IdentityError::ProviderUnavailable => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "IDENTITY_UNAVAILABLE",
            true,
        ),
        IdentityError::Database(_) => {
            ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true)
        }
    }
}

pub(super) async fn session(
    State(state): State<AppState>,
    observe_slot: Option<Extension<Arc<RequestObserveSlot>>>,
    headers: HeaderMap,
    method: Method,
) -> Result<(HeaderMap, Json<Value>), ApiError> {
    let auth = AuthContext::resolve(&headers, &method, &state, false).await?;
    if let (Some(Extension(slot)), Some(principal)) =
        (&observe_slot, auth.observation_principal_id())
    {
        slot.set_principal_id(principal);
    }
    let repository = super::required_repository(&state)?;
    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));

    let mut expired_parked = false;
    let mut guest_set_aside = false;

    if let Some(ref parked) = auth.parked {
        if parked.expired {
            expired_parked = true;
            response_headers.append(
                header::SET_COOKIE,
                state.guest.clear_cookie(state.guest.parked_cookie_name()),
            );
        } else {
            guest_set_aside = true;
            let spec = settings::current_spec(repository.pool())
                .await
                .unwrap_or_default();
            let max_age = i64::from(spec.auth.parked_cookie_days.clamp(1, 30)) * 86_400;
            if let Some(raw_parked) = extract_cookie(&headers, state.guest.parked_cookie_name())? {
                response_headers.append(
                    header::SET_COOKIE,
                    state.guest.build_cookie(
                        state.guest.parked_cookie_name(),
                        raw_parked,
                        max_age,
                    )?,
                );
            }
        }
    }

    let pending_handoff = if let Some(ref proof) = auth.handoff_cookie {
        match handoff_status(repository.pool(), proof, auth.session.as_ref()).await? {
            Some((handoff_id, kind, committed, has_replay)) => Some(json!({
                "handoffId": handoff_id,
                "kind": kind,
                "committed": committed,
                "hasReplay": has_replay,
            })),
            None => {
                response_headers.append(
                    header::SET_COOKIE,
                    state.guest.clear_cookie(state.guest.handoff_cookie_name()),
                );
                None
            }
        }
    } else {
        None
    };

    if let Some(ref sess) = auth.session {
        let guest_decision_pending = auth.guest.is_some();
        let primary_principal = if let Some(ref p) = sess.primary_principal_id {
            Some(p.clone())
        } else if !guest_decision_pending {
            Some(ensure_primary_principal(repository.pool(), &sess.account_id).await?)
        } else {
            None
        };

        let mut conn =
            repository.pool().acquire().await.map_err(|_| {
                ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true)
            })?;
        let links = linked_principals(&mut conn, &sess.account_id).await?;
        let linked_ids: Vec<String> = links.into_iter().map(|(id, _)| id).collect();

        let mut payload = json!({
            "kind": "ACCOUNT",
            "accountId": sess.account_id,
            "principalId": primary_principal,
            "linkedPrincipalIds": linked_ids,
            "expiresAt": sess.expires_at,
            "guestDecisionPending": guest_decision_pending,
            "guestSetAside": guest_set_aside,
        });
        if !guest_decision_pending && let Some(ref p) = primary_principal {
            let (tier, _, _, _) =
                crate::billing::entitlements::read_effective_tier_for_principal(&mut conn, p)
                    .await?;
            payload["tier"] = serde_json::to_value(tier).unwrap_or(json!("FREE"));
        }
        if expired_parked {
            payload["guestSetAsideExpired"] = json!(true);
        }
        if let Some((_, ref gp)) = auth.guest {
            payload["guestPrincipalId"] = json!(gp);
        }
        if let Some(hoff) = pending_handoff {
            payload["guestHandoffPending"] = hoff;
        }
        return Ok((response_headers, Json(payload)));
    }

    if let Some((_, guest_principal)) = auth.guest {
        let mut payload = json!({
            "principalId": guest_principal,
            "kind": "GUEST",
        });
        if let Some(hoff) = pending_handoff {
            payload["guestHandoffPending"] = hoff;
        }
        return Ok((response_headers, Json(payload)));
    }

    if pending_handoff.is_some() {
        return Ok((
            response_headers,
            json!({
                "kind": "GUEST",
                "guestHandoffPending": pending_handoff,
            })
            .into(),
        ));
    }

    Err(unauthorized())
}

pub(super) async fn start_sign_in(
    State(state): State<AppState>,
    repository: Repository,
    ClientIp(client_ip): ClientIp,
    provider: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let invalid = || ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false);
    let Path(provider) = provider.map_err(|_| invalid())?;
    let prov = IdentityProvider::from_route(&provider).ok_or_else(invalid)?;
    let Json(body) = input.map_err(|_| invalid())?;
    let obj = body.as_object().ok_or_else(invalid)?;
    let transport = obj
        .get("transport")
        .and_then(Value::as_str)
        .ok_or_else(invalid)?
        .to_owned();
    if !matches!(transport.as_str(), "cookie" | "bearer") {
        return Err(invalid());
    }
    if transport == "cookie" {
        state.guest.require_origin(&headers)?;
    }

    let spec = settings::current_spec(repository.pool())
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
    let quota = limits::enforce_rate_limit(
        repository.pool(),
        "sign_in_start",
        &client_ip.to_string(),
        60,
        spec.limits.sign_in_per_minute,
    )
    .await?;

    let redirect_path = obj
        .get("redirectPath")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let req = match prov {
        IdentityProvider::MagicLink => {
            let email = obj
                .get("email")
                .and_then(Value::as_str)
                .ok_or_else(invalid)?
                .to_owned();
            let normalized_email =
                crate::identity::normalize_email(&email).map_err(identity_error)?;
            limits::enforce_rate_limit(
                repository.pool(),
                "magic_link_email",
                &normalized_email,
                spec.auth.throttle_window_seconds,
                spec.limits.sign_in_per_minute.clamp(1, 5),
            )
            .await?;
            StartSignInRequest::MagicLink {
                email,
                transport,
                redirect_path,
            }
        }
        IdentityProvider::GoogleOidc => StartSignInRequest::GoogleOidc {
            transport,
            redirect_path,
        },
        IdentityProvider::Test => StartSignInRequest::Test {
            subject: obj
                .get("subject")
                .and_then(Value::as_str)
                .ok_or_else(invalid)?
                .to_owned(),
            email: obj.get("email").and_then(Value::as_str).map(str::to_owned),
            transport,
        },
    };

    let result = identity_port(&state)
        .start_sign_in(
            repository.pool(),
            spec.auth.challenge_ttl_minutes,
            spec.auth.magic_link_ttl_minutes,
            req,
        )
        .await
        .map_err(identity_error)?;

    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    quota.apply_headers(&mut response_headers);
    Ok((
        StatusCode::OK,
        response_headers,
        Json(serde_json::to_value(result).map_err(|_| invalid())?),
    ))
}

pub(super) async fn complete_sign_in(
    State(state): State<AppState>,
    repository: Repository,
    ClientIp(client_ip): ClientIp,
    provider: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let invalid = || ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false);
    let Path(provider) = provider.map_err(|_| invalid())?;
    let prov = IdentityProvider::from_route(&provider).ok_or_else(invalid)?;
    let Json(body) = input.map_err(|_| invalid())?;
    let obj = body.as_object().ok_or_else(invalid)?;
    let transport = obj
        .get("transport")
        .and_then(Value::as_str)
        .ok_or_else(invalid)?;
    if !matches!(transport, "cookie" | "bearer") {
        return Err(invalid());
    }
    if transport == "cookie" {
        state.guest.require_origin(&headers)?;
    }

    let spec = settings::current_spec(repository.pool())
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
    let quota = limits::enforce_rate_limit(
        repository.pool(),
        "sign_in_complete",
        &client_ip.to_string(),
        60,
        spec.limits.sign_in_per_minute,
    )
    .await?;

    let state_param = obj
        .get("state")
        .and_then(Value::as_str)
        .ok_or_else(invalid)?
        .to_owned();
    let token_or_code = obj
        .get("token")
        .or_else(|| obj.get("code"))
        .and_then(Value::as_str)
        .ok_or_else(invalid)?
        .to_owned();

    let verified = identity_port(&state)
        .complete_sign_in(
            repository.pool(),
            spec.auth.throttle_window_seconds,
            spec.auth.throttle_max_failures,
            CompleteSignInRequest {
                provider: prov,
                state: state_param,
                token_or_code,
                expected_transport: Some(transport.to_owned()),
            },
        )
        .await
        .map_err(identity_error)?;

    let session =
        upsert_account_and_create_session(repository.pool(), &verified, spec.auth.session_ttl_days)
            .await?;

    let has_guest_cookie = if transport == "cookie" {
        extract_cookie(&headers, state.guest.cookie_name())?.is_some()
    } else {
        false
    };
    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    quota.apply_headers(&mut response_headers);

    if transport == "cookie" {
        response_headers.append(
            header::SET_COOKIE,
            state.guest.build_cookie(
                state.guest.session_cookie_name(),
                &session.secret,
                session.max_age_seconds,
            )?,
        );
        Ok((
            StatusCode::OK,
            response_headers,
            Json(json!({
                "kind": "ACCOUNT",
                "accountId": session.account_id,
                "principalId": session.primary_principal_id,
                "expiresAt": session.expires_at,
                "guestDecisionPending": has_guest_cookie,
            })),
        ))
    } else {
        Ok((
            StatusCode::OK,
            response_headers,
            Json(json!({
                "kind": "ACCOUNT",
                "accountId": session.account_id,
                "principalId": session.primary_principal_id,
                "expiresAt": session.expires_at,
                "secret": session.secret,
            })),
        ))
    }
}

pub(super) async fn claim(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
    headers: HeaderMap,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    let (source_secret, clear_guest, clear_parked) = match auth.transport {
        AuthTransport::Cookie => {
            if let Some(guest_sec) = extract_cookie(&headers, state.guest.cookie_name())? {
                (Some(guest_sec.to_owned()), true, false)
            } else if let Some(parked_sec) =
                extract_cookie(&headers, state.guest.parked_cookie_name())?
            {
                (Some(parked_sec.to_owned()), false, true)
            } else {
                (None, false, false)
            }
        }
        AuthTransport::Bearer => {
            let Json(body) = input
                .map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
            let sec = body
                .get("guestSecret")
                .or_else(|| body.get("parkedSecret"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            (sec, false, false)
        }
        AuthTransport::None => (None, false, false),
    };
    let source_secret = source_secret
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "MISSING_GUEST_CREDENTIAL", false))?;

    let outcome =
        promote_or_claim_guest(repository.pool(), &sess.account_id, &source_secret).await?;
    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        if clear_guest {
            response_headers.append(
                header::SET_COOKIE,
                state.guest.clear_cookie(state.guest.cookie_name()),
            );
        }
        if clear_parked {
            response_headers.append(
                header::SET_COOKIE,
                state.guest.clear_cookie(state.guest.parked_cookie_name()),
            );
        }
    }
    Ok((
        StatusCode::OK,
        response_headers,
        Json(serde_json::to_value(outcome).map_err(|_| serialize_err())?),
    ))
}

pub(super) async fn prepare_set_aside(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    let input = parse_optional_json_value(&headers, &body)?;
    let source_secret = match auth.transport {
        AuthTransport::Cookie => auth.guest.as_ref().map(|(s, _)| s.clone()),
        AuthTransport::Bearer => input
            .as_ref()
            .and_then(|v| v.get("guestSecret"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        AuthTransport::None => None,
    }
    .ok_or_else(|| ApiError::new(StatusCode::CONFLICT, "GUEST_REQUIRED", false))?;

    let prepared = prepare_handoff(
        repository.pool(),
        &state.handoff_cipher,
        "SET_ASIDE",
        &sess.session_sha256,
        &sess.account_id,
        &source_secret,
    )
    .await?;

    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        response_headers.append(
            header::SET_COOKIE,
            state
                .guest
                .build_cookie(state.guest.handoff_cookie_name(), &prepared.proof, 900)?,
        );
        return Ok((
            StatusCode::OK,
            response_headers,
            Json(json!({
                "handoffId": prepared.handoff_id,
                "kind": prepared.kind,
                "expiresAt": prepared.expires_at,
                "committed": prepared.committed,
            })),
        ));
    }

    Ok((
        StatusCode::OK,
        response_headers,
        Json(serde_json::to_value(prepared).map_err(|_| serialize_err())?),
    ))
}

pub(super) async fn set_aside(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    let input = parse_optional_json_value(&headers, &body)?;
    let body_obj = input.as_ref().and_then(Value::as_object);
    let proof = match auth.transport {
        AuthTransport::Cookie => auth.handoff_cookie.clone().or_else(|| {
            body_obj
                .and_then(|o| o.get("proof"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        }),
        AuthTransport::Bearer => body_obj
            .and_then(|o| o.get("proof"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        AuthTransport::None => None,
    }
    .ok_or_else(|| ApiError::new(StatusCode::CONFLICT, "HANDOFF_PREPARATION_REQUIRED", false))?;

    let source_secret = match auth.transport {
        AuthTransport::Cookie => {
            extract_cookie(&headers, state.guest.cookie_name())?.map(str::to_owned)
        }
        AuthTransport::Bearer => body_obj
            .and_then(|o| o.get("guestSecret"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        AuthTransport::None => None,
    };

    let spec = settings::current_spec(repository.pool())
        .await
        .unwrap_or_default();
    let result = commit_handoff(
        repository.pool(),
        &state.handoff_cipher,
        "SET_ASIDE",
        &proof,
        Some(sess),
        source_secret.as_deref(),
        i32::try_from(spec.auth.parked_cookie_days).unwrap_or(7),
    )
    .await?;

    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        response_headers.append(
            header::SET_COOKIE,
            state.guest.build_cookie(
                state.guest.parked_cookie_name(),
                &result.replacement_secret,
                result.max_age_seconds,
            )?,
        );
        response_headers.append(
            header::SET_COOKIE,
            state.guest.clear_cookie(state.guest.cookie_name()),
        );
        response_headers.append(
            header::SET_COOKIE,
            state.guest.clear_cookie(state.guest.handoff_cookie_name()),
        );
        return Ok((
            StatusCode::OK,
            response_headers,
            Json(json!({
                "handoffId": result.handoff_id,
                "principalId": result.principal_id,
                "expiresAt": result.expires_at,
                "replayed": result.replayed,
            })),
        ));
    }

    Ok((
        StatusCode::OK,
        response_headers,
        Json(serde_json::to_value(result).map_err(|_| serialize_err())?),
    ))
}

pub(super) async fn set_aside_status(
    auth: AuthContext,
    repository: Repository,
    headers: HeaderMap,
) -> Result<(HeaderMap, Json<Value>), ApiError> {
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    let proof = auth
        .handoff_cookie
        .clone()
        .or_else(|| {
            headers
                .get("x-c2gm-handoff-proof")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        })
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", false))?;
    let Some((id, kind, committed, has_replay)) =
        handoff_status(repository.pool(), &proof, Some(sess)).await?
    else {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", false));
    };
    if kind != "SET_ASIDE" {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", false));
    }
    let mut headers_out = HeaderMap::new();
    headers_out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok((
        headers_out,
        Json(json!({
            "handoffId": id,
            "kind": kind,
            "committed": committed,
            "hasReplay": has_replay,
        })),
    ))
}

pub(super) async fn ack_set_aside(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    let input = parse_optional_json_value(&headers, &body)?;
    let proof = match auth.transport {
        AuthTransport::Cookie => auth.handoff_cookie.clone(),
        AuthTransport::Bearer => input
            .as_ref()
            .and_then(|v| v.get("proof"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        AuthTransport::None => None,
    }
    .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    let cleared = ack_handoff(repository.pool(), &proof, "SET_ASIDE", Some(sess)).await?;
    let mut headers_out = HeaderMap::new();
    headers_out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        headers_out.append(
            header::SET_COOKIE,
            state.guest.clear_cookie(state.guest.handoff_cookie_name()),
        );
    }
    Ok((
        StatusCode::OK,
        headers_out,
        Json(json!({ "acknowledged": cleared })),
    ))
}

pub(super) async fn prepare_sign_out_restore(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    let input = parse_optional_json_value(&headers, &body)?;
    let parked_secret = match auth.transport {
        AuthTransport::Cookie => {
            extract_cookie(&headers, state.guest.parked_cookie_name())?.map(str::to_owned)
        }
        AuthTransport::Bearer => input
            .as_ref()
            .and_then(|v| v.get("parkedSecret"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        AuthTransport::None => None,
    }
    .ok_or_else(|| ApiError::new(StatusCode::CONFLICT, "PARKED_GUEST_REQUIRED", false))?;

    let prepared = prepare_handoff(
        repository.pool(),
        &state.handoff_cipher,
        "SIGN_OUT_RESTORE",
        &sess.session_sha256,
        &sess.account_id,
        &parked_secret,
    )
    .await?;

    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        response_headers.append(
            header::SET_COOKIE,
            state
                .guest
                .build_cookie(state.guest.handoff_cookie_name(), &prepared.proof, 900)?,
        );
        return Ok((
            StatusCode::OK,
            response_headers,
            Json(json!({
                "handoffId": prepared.handoff_id,
                "kind": prepared.kind,
                "expiresAt": prepared.expires_at,
                "committed": prepared.committed,
            })),
        ));
    }
    Ok((
        StatusCode::OK,
        response_headers,
        Json(serde_json::to_value(prepared).map_err(|_| serialize_err())?),
    ))
}

pub(super) async fn sign_out(
    State(state): State<AppState>,
    observe_slot: Option<Extension<Arc<RequestObserveSlot>>>,
    headers: HeaderMap,
    method: Method,
    body: Bytes,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let input = parse_optional_json_value(&headers, &body)?;
    let body_obj = input.as_ref().and_then(Value::as_object);
    let auth = AuthContext::resolve(&headers, &method, &state, true).await?;
    if let (Some(Extension(slot)), Some(principal)) =
        (&observe_slot, auth.observation_principal_id())
    {
        slot.set_principal_id(principal);
    }
    let repository = super::required_repository(&state)?;

    let cookie_handoff = if auth.transport == AuthTransport::Cookie {
        auth.handoff_cookie.clone()
    } else {
        None
    };
    let explicit_proof = body_obj
        .and_then(|o| o.get("proof"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let parked_secret_opt = match auth.transport {
        AuthTransport::Cookie => {
            extract_cookie(&headers, state.guest.parked_cookie_name())?.map(str::to_owned)
        }
        _ => body_obj
            .and_then(|o| o.get("parkedSecret"))
            .and_then(Value::as_str)
            .map(str::to_owned),
    };

    // Handoff SIGN_OUT_RESTORE (commit or post-revocation retry via prepared proof).
    if let Some(proof) = cookie_handoff.or(explicit_proof) {
        let result = commit_handoff(
            repository.pool(),
            &state.handoff_cipher,
            "SIGN_OUT_RESTORE",
            &proof,
            auth.session.as_ref(),
            parked_secret_opt.as_deref(),
            state.guest.ttl_days,
        )
        .await?;

        let mut response_headers = HeaderMap::new();
        response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        if auth.transport == AuthTransport::Cookie {
            response_headers.append(
                header::SET_COOKIE,
                state.guest.build_cookie(
                    state.guest.cookie_name(),
                    &result.replacement_secret,
                    result.max_age_seconds,
                )?,
            );
            response_headers.append(
                header::SET_COOKIE,
                state.guest.clear_cookie(state.guest.session_cookie_name()),
            );
            response_headers.append(
                header::SET_COOKIE,
                state.guest.clear_cookie(state.guest.parked_cookie_name()),
            );
            response_headers.append(
                header::SET_COOKIE,
                state.guest.clear_cookie(state.guest.handoff_cookie_name()),
            );
            return Ok((
                StatusCode::OK,
                response_headers,
                Json(json!({
                    "signedOut": true,
                    "restoredPrincipalId": result.principal_id,
                    "expiresAt": result.expires_at,
                    "replayed": result.replayed,
                })),
            ));
        }
        return Ok((
            StatusCode::OK,
            response_headers,
            Json(serde_json::to_value(result).map_err(|_| serialize_err())?),
        ));
    }

    // Standard sign-out (including in pending guest decision state): revoke session, keep guest cookie intact.
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    revoke_session(repository.pool(), &sess.session_sha256).await?;
    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        response_headers.append(
            header::SET_COOKIE,
            state.guest.clear_cookie(state.guest.session_cookie_name()),
        );
    }
    Ok((
        StatusCode::OK,
        response_headers,
        Json(json!({ "signedOut": true })),
    ))
}

pub(super) async fn ack_sign_out_restore(
    State(state): State<AppState>,
    observe_slot: Option<Extension<Arc<RequestObserveSlot>>>,
    headers: HeaderMap,
    method: Method,
    body: Bytes,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let input = parse_optional_json_value(&headers, &body)?;
    let auth = AuthContext::resolve(&headers, &method, &state, true).await?;
    if let (Some(Extension(slot)), Some(principal)) =
        (&observe_slot, auth.observation_principal_id())
    {
        slot.set_principal_id(principal);
    }
    let repository = super::required_repository(&state)?;
    let proof = match auth.transport {
        AuthTransport::Cookie => auth.handoff_cookie.clone(),
        _ => input
            .as_ref()
            .and_then(|v| v.get("proof"))
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
    .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    let cleared = ack_handoff(
        repository.pool(),
        &proof,
        "SIGN_OUT_RESTORE",
        auth.session.as_ref(),
    )
    .await?;
    let mut headers_out = HeaderMap::new();
    headers_out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        headers_out.append(
            header::SET_COOKIE,
            state.guest.clear_cookie(state.guest.handoff_cookie_name()),
        );
    }
    Ok((
        StatusCode::OK,
        headers_out,
        Json(json!({ "acknowledged": cleared })),
    ))
}

pub(super) async fn revoke_all(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    let count = revoke_all_sessions(repository.pool(), &sess.account_id).await?;
    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        response_headers.append(
            header::SET_COOKIE,
            state.guest.clear_cookie(state.guest.session_cookie_name()),
        );
    }
    Ok((
        StatusCode::OK,
        response_headers,
        Json(json!({ "revokedSessions": count })),
    ))
}

pub(super) async fn start_export(
    auth: AuthContext,
    repository: Repository,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    if auth.guest_decision_pending() {
        return Err(ApiError::from(StorageError::GuestDecisionPending));
    }
    let (owner_kind, owner_id, acting_principal) = if let Some(ref sess) = auth.session {
        let p = match sess.primary_principal_id {
            Some(ref p) => p.clone(),
            None => ensure_primary_principal(repository.pool(), &sess.account_id).await?,
        };
        ("ACCOUNT", sess.account_id.clone(), p)
    } else if let Some((_, ref gp)) = auth.guest {
        ("GUEST", gp.clone(), gp.clone())
    } else {
        return Err(unauthorized());
    };

    let spec = settings::current_spec(repository.pool())
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
    let quota = limits::enforce_rate_limit(
        repository.pool(),
        "account_export",
        &format!("{owner_kind}:{owner_id}"),
        86_400,
        spec.limits.export_per_day,
    )
    .await?;

    let job =
        create_export_job(repository.pool(), owner_kind, &owner_id, &acting_principal).await?;
    let mut headers_out = HeaderMap::new();
    headers_out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    quota.apply_headers(&mut headers_out);
    Ok((
        StatusCode::CREATED,
        headers_out,
        Json(serde_json::to_value(job).map_err(|_| serialize_err())?),
    ))
}

pub(super) async fn get_export(
    auth: AuthContext,
    repository: Repository,
    export_id: Result<Path<String>, PathRejection>,
) -> Result<(HeaderMap, Json<Value>), ApiError> {
    let Path(export_id) =
        export_id.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if auth.guest_decision_pending() {
        return Err(ApiError::from(StorageError::GuestDecisionPending));
    }
    if !valid_identifier(&export_id) {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", false));
    }
    let (owner_kind, owner_id) = if let Some(ref sess) = auth.session {
        ("ACCOUNT", sess.account_id.as_str())
    } else if let Some((_, ref gp)) = auth.guest {
        ("GUEST", gp.as_str())
    } else {
        return Err(unauthorized());
    };
    let view = get_export_one_time(repository.pool(), owner_kind, owner_id, &export_id).await?;
    let mut headers_out = HeaderMap::new();
    headers_out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok((
        headers_out,
        Json(serde_json::to_value(view).map_err(|_| serialize_err())?),
    ))
}

pub(super) async fn erase_account(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let sess = auth.session.as_ref().ok_or_else(unauthorized)?;
    if auth.guest_decision_pending() {
        return Err(ApiError::from(StorageError::GuestDecisionPending));
    }
    validate_erasure_confirmation(input)?;
    let res = initiate_account_erasure(repository.pool(), &sess.account_id).await?;
    let mut headers_out = HeaderMap::new();
    headers_out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        headers_out.append(
            header::SET_COOKIE,
            state.guest.clear_cookie(state.guest.session_cookie_name()),
        );
    }
    Ok((
        StatusCode::ACCEPTED,
        headers_out,
        Json(serde_json::to_value(res).map_err(|_| serialize_err())?),
    ))
}

pub(super) async fn erase_guest(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
    headers: HeaderMap,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    let Json(body) =
        input.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    let phrase = body
        .get("confirmation")
        .and_then(Value::as_str)
        .unwrap_or("");
    if phrase != ERASURE_CONFIRMATION_PHRASE {
        return Err(ApiError::from(StorageError::InvalidConfirmation));
    }

    let (guest_principal, clear_guest, clear_parked) = if let Some((_, ref gp)) = auth.guest {
        (gp.clone(), true, false)
    } else if let Some(ref parked) = auth.parked
        && !parked.expired
    {
        (parked.principal_id.clone(), false, true)
    } else if auth.transport == AuthTransport::Bearer {
        let secret = body
            .get("guestSecret")
            .or_else(|| body.get("parkedSecret"))
            .and_then(Value::as_str)
            .ok_or_else(unauthorized)?;
        let scope = if secret.starts_with("c2gm.parked.v1.") {
            "PARKED"
        } else {
            "GUEST"
        };
        let (_, pid) = crate::storage::accounts::authenticate_credential_principal(
            repository.pool(),
            secret,
            scope,
        )
        .await?
        .ok_or_else(unauthorized)?;
        (pid, false, false)
    } else {
        return Err(unauthorized());
    };

    let res = initiate_guest_erasure(repository.pool(), &guest_principal).await?;
    let mut headers_out = HeaderMap::new();
    headers_out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if auth.transport == AuthTransport::Cookie {
        if clear_guest && extract_cookie(&headers, state.guest.cookie_name())?.is_some() {
            headers_out.append(
                header::SET_COOKIE,
                state.guest.clear_cookie(state.guest.cookie_name()),
            );
        }
        if clear_parked && extract_cookie(&headers, state.guest.parked_cookie_name())?.is_some() {
            headers_out.append(
                header::SET_COOKIE,
                state.guest.clear_cookie(state.guest.parked_cookie_name()),
            );
        }
    }
    Ok((
        StatusCode::ACCEPTED,
        headers_out,
        Json(serde_json::to_value(res).map_err(|_| serialize_err())?),
    ))
}

fn validate_erasure_confirmation(
    input: Result<Json<Value>, JsonRejection>,
) -> Result<(), ApiError> {
    let Json(body) =
        input.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    let phrase = body
        .get("confirmation")
        .and_then(Value::as_str)
        .unwrap_or("");
    if phrase != ERASURE_CONFIRMATION_PHRASE {
        return Err(ApiError::from(StorageError::InvalidConfirmation));
    }
    Ok(())
}
