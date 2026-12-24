mod account;
mod archive;
pub(crate) mod auth;
mod benchmarks;
mod billing;
mod challenges;
mod checkpoints;
pub(crate) mod client_ip;
mod drafts;
pub(crate) mod error;
mod games;
mod goals;
mod guests;
mod health;
mod help;
mod home;
mod imports;
mod jobs;
mod kept;
mod lessons;
pub(crate) mod limits;
mod personal;
mod plans;
mod playout;
mod practice;
mod progress;
mod progression;
mod repertoire;
mod review;
mod run_moves;
mod runs;
mod sessions;
mod submissions;
mod webhooks;

use crate::{
    AppState,
    observe::{ObserveHandle, capture_matched_route, observe_requests},
    storage::Repository,
};
use auth::GuestConfig;
use axum::{
    Router,
    body::{Bytes, HttpBody},
    extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use error::ApiError;
use serde_json::{Map, Value};
use std::{sync::Arc, time::Duration};

const BODY_LIMIT: DefaultBodyLimit = DefaultBodyLimit::max(2_300_000);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

pub fn router(state: AppState) -> Router {
    build_router(state, false)
}

pub fn router_with_observe(state: AppState, observe: Arc<ObserveHandle>) -> Router {
    build_router(state, true).layer(middleware::from_fn_with_state(observe, observe_requests))
}

fn build_router(state: AppState, with_route_capture: bool) -> Router {
    let guest = state.guest.clone();
    let app = Router::new()
        .route("/api/health/live", get(health::live))
        .route("/api/health/ready", get(health::ready))
        .route("/api/guests", post(guests::create))
        .route("/api/session", get(account::session))
        .route("/api/session/sign-out", post(account::sign_out))
        .route(
            "/api/session/sign-out/prepare",
            post(account::prepare_sign_out_restore),
        )
        .route(
            "/api/session/sign-out/ack",
            post(account::ack_sign_out_restore),
        )
        .route("/api/auth/{provider}/start", post(account::start_sign_in))
        .route(
            "/api/auth/{provider}/complete",
            post(account::complete_sign_in),
        )
        .route("/api/account/revoke-all", post(account::revoke_all))
        .route("/api/account/claim", post(account::claim))
        .route(
            "/api/account/guest/set-aside",
            get(account::set_aside_status).post(account::set_aside),
        )
        .route(
            "/api/account/guest/set-aside/prepare",
            post(account::prepare_set_aside),
        )
        .route(
            "/api/account/guest/set-aside/ack",
            post(account::ack_set_aside),
        )
        .route("/api/account/export", post(account::start_export))
        .route("/api/account/export/{exportId}", get(account::get_export))
        .route("/api/account/erase", post(account::erase_account))
        .route("/api/account/guest/erase", post(account::erase_guest))
        .route("/api/billing/plans", get(billing::plans))
        .route("/api/billing/entitlement", get(billing::entitlement))
        .route("/api/billing/checkout", post(billing::checkout))
        .route("/api/billing/portal", post(billing::portal))
        .route("/webhooks/polar", post(webhooks::polar_webhook))
        .route("/api/games", get(games::list_games))
        .route("/api/games/analyze", post(games::analyze))
        .route("/api/games/baselines", get(games::baselines))
        .route("/api/games/{gameId}/measures", get(games::game_measures))
        .route("/api/progression", get(progression::get_progression))
        .route("/api/progress/summary", get(progress::get_summary))
        .route("/api/home", get(home::get_home))
        .route("/api/plans", post(plans::create))
        .route(
            "/api/plans/{planId}/slots/{ordinal}/runs",
            post(plans::start_slot),
        )
        .route(
            "/api/plans/{planId}/override",
            post(plans::override_existing),
        )
        .route("/api/archive", get(archive::list_archive))
        .route("/api/sessions", post(sessions::create))
        .route("/api/sessions/{sessionId}", get(sessions::get_session))
        .route("/api/sessions/{sessionId}/next", post(sessions::next_run))
        .route("/api/sessions/{sessionId}/end", post(sessions::end_session))
        .route("/api/sessions/{sessionId}/summary", get(sessions::summary))
        .route("/api/lessons", get(lessons::list))
        .route("/api/lessons/{theme}", get(lessons::get_by_theme))
        .route(
            "/api/lessons/{lessonVersionId}/items/{ordinal}/run",
            post(lessons::start_practice_run),
        )
        .route("/api/repertoire", get(repertoire::list))
        .route("/api/repertoire/moves", put(repertoire::put_move))
        .route(
            "/api/repertoire/moves/{moveId}",
            delete(repertoire::delete_move),
        )
        .route("/api/repertoire/import", post(repertoire::import_pgn))
        .route("/api/repertoire/proposals", get(repertoire::proposals))
        .route("/api/repertoire/recall", post(repertoire::recall))
        .route("/api/personal", get(personal::list_personal))
        .route("/api/runs/{runId}/playout", post(playout::start))
        .route("/api/runs/{runId}/playout/retry", post(playout::retry))
        .route(
            "/api/playouts/{attemptId}/moves",
            post(playout::submit_move),
        )
        .route("/api/playouts/{attemptId}/leave", post(playout::leave))
        .route("/api/benchmarks", post(benchmarks::start))
        .route("/api/benchmarks/status", get(benchmarks::status))
        .route("/api/benchmarks/results", get(benchmarks::results))
        .route(
            "/api/benchmarks/{blockId}/next",
            post(benchmarks::next_item),
        )
        .route("/api/benchmarks/{blockId}/close", post(benchmarks::close))
        .route(
            "/api/goals",
            get(goals::list_goals).post(goals::create_goal),
        )
        .route("/api/goals/weekly-target", put(goals::put_weekly_target))
        .route("/api/goals/{goalId}", delete(goals::delete_goal))
        .route("/api/kept", get(kept::list_kept_items))
        .route("/api/kept/{itemId}", delete(kept::remove_kept_item))
        .route("/api/runs/{runId}/keep", post(kept::keep_run_position))
        .route("/api/imports", post(imports::start))
        .route("/api/imports/active", get(imports::active))
        .route("/api/imports/{importId}", get(imports::progress))
        .route("/api/imports/{importId}/cancel", post(imports::cancel))
        .route("/api/jobs/{jobId}", get(jobs::progress))
        .route("/api/jobs/{jobId}/cancel", post(jobs::cancel))
        .route(
            "/api/submissions/{submissionId}/recover",
            post(jobs::recover),
        )
        .route("/api/runs", post(runs::start).get(runs::list_open))
        .route("/api/runs/{runId}", get(runs::read))
        .route("/api/practice/queue", get(practice::queue))
        .route("/api/practice/next", post(practice::next))
        .route(
            "/api/practice/level",
            get(practice::get_level).put(practice::put_level),
        )
        .route("/api/runs/{runId}/submissions", post(submissions::submit))
        .route(
            "/api/runs/{runId}/moves",
            get(run_moves::read).post(run_moves::play),
        )
        .route("/api/runs/{runId}/review", get(review::get_review))
        .route("/api/runs/{runId}/receipt", get(review::get_receipt))
        .route("/api/runs/{runId}/give-up", post(review::give_up))
        .route("/api/runs/{runId}/help", post(help::request_help))
        .route("/api/help/{eventId}/ack", post(help::acknowledge_help))
        .route(
            "/api/runs/{runId}/challenges",
            post(challenges::create_challenge),
        )
        .route(
            "/api/challenges/{challengeId}/attempts",
            post(challenges::submit_attempt),
        )
        .route(
            "/api/runs/{runId}/blind-check",
            post(review::confirm_blind_check),
        )
        .route(
            "/api/runs/{runId}/draft",
            get(drafts::load).put(drafts::save),
        )
        .route("/api/runs/{runId}/checkpoints", post(checkpoints::declare))
        .fallback(|| async { ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", false) })
        .method_not_allowed_fallback(|| async {
            ApiError::new(StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED", false)
        })
        .layer(middleware::from_fn_with_state(
            REQUEST_TIMEOUT,
            request_limits,
        ))
        .layer(middleware::from_fn_with_state(guest, cors));
    let app = if with_route_capture {
        app.route_layer(middleware::from_fn(capture_matched_route))
    } else {
        app
    };
    app.with_state(state)
}

pub(crate) fn valid_identifier(id: &str) -> bool {
    !id.is_empty() && id.encode_utf16().count() <= 128 && !id.chars().any(char::is_control)
}

fn identifier(value: &Value) -> Option<&str> {
    value.as_str().filter(|id| valid_identifier(id))
}

fn nullable_identifier<'a>(fields: &'a Map<String, Value>, key: &str) -> Option<Option<&'a str>> {
    match fields.get(key)? {
        Value::Null => Some(None),
        value => Some(Some(identifier(value)?)),
    }
}

impl FromRequestParts<AppState> for Repository {
    type Rejection = ApiError;

    async fn from_request_parts(_: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        required_repository(state).cloned()
    }
}

pub(crate) fn parse_optional_json_value(
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Option<Value>, ApiError> {
    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(None);
    }
    let is_json_ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| {
            let media = ct.split(';').next().unwrap_or("").trim();
            media.eq_ignore_ascii_case("application/json")
                || media.to_ascii_lowercase().ends_with("+json")
        });
    if !is_json_ct {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Null) => Ok(None),
        Ok(val @ Value::Object(_)) => Ok(Some(val)),
        _ => Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        )),
    }
}

pub(crate) fn required_repository(state: &AppState) -> Result<&Repository, ApiError> {
    state.repository.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DATABASE_UNAVAILABLE",
            true,
        )
    })
}

async fn request_limits(
    State(deadline): State<Duration>,
    mut request: Request,
    next: Next,
) -> Response {
    let inner = tokio::time::timeout(deadline, async {
        if !request.body().is_end_stream() {
            let mut body_request = Request::new(std::mem::take(request.body_mut()));
            BODY_LIMIT.apply(&mut body_request);
            let bytes = Bytes::from_request(body_request, &())
                .await
                .map_err(|error| {
                    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
                        ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "INPUT_LIMIT", false)
                    } else {
                        ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
                    }
                })?;
            *request.body_mut() = bytes.into();
        }
        BODY_LIMIT.apply(&mut request);
        Ok::<Response, ApiError>(next.run(request).await)
    })
    .await;

    let mut response = match inner {
        Ok(Ok(res)) => res,
        Ok(Err(api_err)) => api_err.into_response(),
        Err(_) => {
            ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "REQUEST_TIMEOUT", true).into_response()
        }
    };
    apply_security_headers(response.headers_mut());
    response
}

fn apply_security_headers(headers: &mut HeaderMap) {
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert_with(|| HeaderValue::from_static("no-store"));
}

fn append_vary_origin(headers: &mut HeaderMap) {
    let mut parts: Vec<String> = Vec::new();
    let mut has_origin = false;
    for value in headers.get_all(header::VARY) {
        if let Ok(s) = value.to_str() {
            for token in s.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                if token.eq_ignore_ascii_case("origin") {
                    has_origin = true;
                }
                parts.push(token.to_owned());
            }
        }
    }
    if has_origin {
        return;
    }
    parts.push("Origin".to_owned());
    if let Ok(combined) = HeaderValue::from_str(&parts.join(", ")) {
        headers.insert(header::VARY, combined);
    } else {
        headers.append(header::VARY, HeaderValue::from_static("Origin"));
    }
}

async fn cors(State(guest): State<GuestConfig>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let has_origin = headers.contains_key(header::ORIGIN);
    let is_preflight = request.method() == Method::OPTIONS
        && has_origin
        && headers.contains_key(header::ACCESS_CONTROL_REQUEST_METHOD);
    let allowed_origin = guest.matched_allowed_origin(headers);

    if is_preflight {
        let mut response = if let Some(origin) = allowed_origin {
            let mut res = StatusCode::NO_CONTENT.into_response();
            let res_headers = res.headers_mut();
            res_headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
            res_headers.insert(
                header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
                HeaderValue::from_static("true"),
            );
            res_headers.insert(
                header::ACCESS_CONTROL_ALLOW_METHODS,
                HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS"),
            );
            res_headers.insert(
                header::ACCESS_CONTROL_ALLOW_HEADERS,
                HeaderValue::from_static("Authorization, Content-Type, X-Idempotency-Key"),
            );
            res_headers.insert(
                header::ACCESS_CONTROL_MAX_AGE,
                HeaderValue::from_static("600"),
            );
            res
        } else {
            ApiError::new(StatusCode::FORBIDDEN, "ORIGIN_FORBIDDEN", false).into_response()
        };
        append_vary_origin(response.headers_mut());
        apply_security_headers(response.headers_mut());
        return response;
    }

    let mut response = next.run(request).await;
    if let Some(origin) = allowed_origin {
        let res_headers = response.headers_mut();
        res_headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        res_headers.insert(
            header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
            HeaderValue::from_static("true"),
        );
        append_vary_origin(res_headers);
    } else if has_origin || guest.has_allowed_origins() {
        append_vary_origin(response.headers_mut());
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::StorageError;
    use axum::{body::Body, response::IntoResponse};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    async fn assert_error(response: Response, status: StatusCode, code: &str, retryable: bool) {
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()["content-type"], "application/json");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({"error":{"code":code,"retryable":retryable}})
        );
    }

    #[tokio::test]
    async fn storage_errors_have_stable_statuses_and_codes() {
        for (error, status, code, retryable) in [
            (
                StorageError::Invalid("INPUT_LIMIT"),
                StatusCode::PAYLOAD_TOO_LARGE,
                "INPUT_LIMIT",
                false,
            ),
            (
                StorageError::Invalid("RUN_CONTEXT_MISMATCH"),
                StatusCode::UNPROCESSABLE_ENTITY,
                "RUN_CONTEXT_MISMATCH",
                false,
            ),
            (
                StorageError::NotFound,
                StatusCode::NOT_FOUND,
                "NOT_FOUND",
                false,
            ),
            (
                StorageError::Conflict,
                StatusCode::CONFLICT,
                "IDEMPOTENCY_CONFLICT",
                false,
            ),
            (
                StorageError::StaleSubmission,
                StatusCode::CONFLICT,
                "STALE_SUBMISSION",
                false,
            ),
            (
                StorageError::EvaluatorUnavailable,
                StatusCode::SERVICE_UNAVAILABLE,
                "EVALUATOR_UNAVAILABLE",
                true,
            ),
            (
                StorageError::Capacity,
                StatusCode::SERVICE_UNAVAILABLE,
                "ADMISSION_UNAVAILABLE",
                true,
            ),
            (
                StorageError::Database(sqlx::Error::Protocol("internal detail".into())),
                StatusCode::SERVICE_UNAVAILABLE,
                "DATABASE_ERROR",
                true,
            ),
        ] {
            assert_error(
                ApiError::from(error).into_response(),
                status,
                code,
                retryable,
            )
            .await;
        }
    }

    #[tokio::test]
    async fn a_route_requiring_storage_reports_an_unconfigured_database() {
        let app: Router = Router::new()
            .route("/", get(|_: Repository| async { StatusCode::OK }))
            .with_state(AppState::default());
        let response = app.oneshot(Request::new(Body::empty())).await.unwrap();
        assert_error(
            response,
            StatusCode::SERVICE_UNAVAILABLE,
            "DATABASE_UNAVAILABLE",
            true,
        )
        .await;
    }

    #[tokio::test]
    async fn a_timed_out_handler_returns_the_retryable_error_envelope() {
        let app: Router = Router::new()
            .route("/", get(std::future::pending::<StatusCode>))
            .layer(middleware::from_fn_with_state(
                Duration::from_millis(10),
                request_limits,
            ));
        let response = app.oneshot(Request::new(Body::empty())).await.unwrap();
        assert_error(
            response,
            StatusCode::SERVICE_UNAVAILABLE,
            "REQUEST_TIMEOUT",
            true,
        )
        .await;
    }

    #[tokio::test]
    async fn cors_allows_exact_origin_for_normal_and_preflight_requests() {
        let origin = "https://chess2gm.torkiv.com";
        let guest = GuestConfig::new(30, origin, false).unwrap();
        let app = router(AppState {
            guest,
            ..AppState::default()
        });

        let get_res = app
            .clone()
            .oneshot(
                Request::get("/api/health/live")
                    .header(header::ORIGIN, origin)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_res.status(), StatusCode::OK);
        assert_eq!(
            get_res.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            origin
        );
        assert_eq!(
            get_res.headers()[header::ACCESS_CONTROL_ALLOW_CREDENTIALS],
            "true"
        );
        assert_eq!(get_res.headers()[header::VARY], "Origin");

        let post_res = app
            .clone()
            .oneshot(
                Request::post("/api/guests")
                    .header(header::ORIGIN, origin)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"transport":"bearer"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(post_res.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            post_res.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            origin
        );
        assert_eq!(
            post_res.headers()[header::ACCESS_CONTROL_ALLOW_CREDENTIALS],
            "true"
        );
        assert_eq!(post_res.headers()[header::VARY], "Origin");

        let preflight = app
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/guests")
                    .header(header::ORIGIN, origin)
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
        assert_eq!(
            preflight.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            origin
        );
        assert_eq!(
            preflight.headers()[header::ACCESS_CONTROL_ALLOW_CREDENTIALS],
            "true"
        );
        assert_eq!(
            preflight.headers()[header::ACCESS_CONTROL_ALLOW_METHODS],
            "GET, POST, PUT, DELETE, OPTIONS"
        );
        assert_eq!(
            preflight.headers()[header::ACCESS_CONTROL_ALLOW_HEADERS],
            "Authorization, Content-Type, X-Idempotency-Key"
        );
        assert_eq!(preflight.headers()[header::ACCESS_CONTROL_MAX_AGE], "600");
        assert_eq!(preflight.headers()[header::VARY], "Origin");
        assert_eq!(
            preflight.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(preflight.headers()[header::X_FRAME_OPTIONS], "DENY");
        assert_eq!(preflight.headers()[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(preflight.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(get_res.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(post_res.headers()[header::CACHE_CONTROL], "no-store");
    }

    #[tokio::test]
    async fn default_cache_control_no_store_applies_to_live_errors_and_preserves_explicit_header() {
        let origin = "https://chess2gm.torkiv.com";
        let app = router(AppState {
            guest: GuestConfig::new(30, origin, false).unwrap(),
            ..AppState::default()
        });

        let live = app
            .clone()
            .oneshot(
                Request::get("/api/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(live.status(), StatusCode::OK);
        assert_eq!(live.headers()[header::CACHE_CONTROL], "no-store");

        let not_found = app
            .clone()
            .oneshot(
                Request::get("/api/does-not-exist")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(not_found.status(), StatusCode::NOT_FOUND);
        assert_eq!(not_found.headers()[header::CACHE_CONTROL], "no-store");

        let bad_preflight = app
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/guests")
                    .header(header::ORIGIN, "https://evil.example")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_preflight.status(), StatusCode::FORBIDDEN);
        assert_eq!(bad_preflight.headers()[header::CACHE_CONTROL], "no-store");

        let custom_app: Router = Router::new()
            .route(
                "/cached",
                get(|| async {
                    let mut res = StatusCode::OK.into_response();
                    res.headers_mut().insert(
                        header::CACHE_CONTROL,
                        HeaderValue::from_static("private, max-age=60"),
                    );
                    res
                }),
            )
            .layer(middleware::from_fn_with_state(
                Duration::from_secs(5),
                request_limits,
            ));
        let custom_res = custom_app
            .oneshot(Request::get("/cached").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            custom_res.headers()[header::CACHE_CONTROL],
            "private, max-age=60"
        );
    }

    #[tokio::test]
    async fn cors_rejects_disallowed_and_multiple_origins_and_leaves_same_origin_alone() {
        let origin = "https://chess2gm.torkiv.com";
        let evil = "https://evil.example";
        assert!(GuestConfig::new(30, "https://chess2gm.torkiv.com/", false).is_err());
        let app = router(AppState {
            guest: GuestConfig::new(30, origin, false).unwrap(),
            ..AppState::default()
        });

        for method in [Method::GET, Method::POST] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri("/api/health/live")
                        .header(header::ORIGIN, evil)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert!(
                !res.headers()
                    .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            );
            assert!(
                !res.headers()
                    .contains_key(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
            );
            assert_eq!(res.headers()[header::VARY], "Origin");
        }

        let bad_preflight = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/guests")
                    .header(header::ORIGIN, evil)
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_error(
            bad_preflight,
            StatusCode::FORBIDDEN,
            "ORIGIN_FORBIDDEN",
            false,
        )
        .await;

        let bad_preflight_headers = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/guests")
                    .header(header::ORIGIN, evil)
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(
            !bad_preflight_headers
                .headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        );
        assert_eq!(bad_preflight_headers.headers()[header::VARY], "Origin");
        assert_eq!(
            bad_preflight_headers.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );

        let multi_get = app
            .clone()
            .oneshot(
                Request::get("/api/health/live")
                    .header(header::ORIGIN, origin)
                    .header(header::ORIGIN, origin)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(multi_get.status(), StatusCode::OK);
        assert!(
            !multi_get
                .headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        );
        assert_eq!(multi_get.headers()[header::VARY], "Origin");

        let multi_preflight = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/guests")
                    .header(header::ORIGIN, origin)
                    .header(header::ORIGIN, evil)
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(multi_preflight.status(), StatusCode::FORBIDDEN);
        assert!(
            !multi_preflight
                .headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        );
        assert_eq!(multi_preflight.headers()[header::VARY], "Origin");

        let no_origin = app
            .oneshot(
                Request::get("/api/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_origin.status(), StatusCode::OK);
        assert!(
            !no_origin
                .headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        );
        assert!(
            !no_origin
                .headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
        );
        assert_eq!(no_origin.headers()[header::VARY], "Origin");
    }

    #[tokio::test]
    async fn cors_emits_vary_origin_without_origin_header_when_allowlist_configured() {
        let configured = router(AppState {
            guest: GuestConfig::new(30, "https://chess2gm.torkiv.com", false).unwrap(),
            ..AppState::default()
        });
        let res = configured
            .oneshot(
                Request::get("/api/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(
            !res.headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        );
        assert_eq!(res.headers()[header::VARY], "Origin");

        let unconfigured = router(AppState::default());
        let plain = unconfigured
            .oneshot(
                Request::get("/api/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(plain.status(), StatusCode::OK);
        assert!(!plain.headers().contains_key(header::VARY));
    }

    #[tokio::test]
    async fn cors_preserves_existing_vary_and_applies_to_timeout_errors() {
        let origin = "https://chess2gm.torkiv.com";
        let guest = GuestConfig::new(30, origin, false).unwrap();

        let vary_app: Router = Router::new()
            .route(
                "/",
                get(|| async {
                    let mut res = StatusCode::OK.into_response();
                    res.headers_mut()
                        .insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
                    res
                }),
            )
            .layer(middleware::from_fn_with_state(guest.clone(), cors));
        let vary_res = vary_app
            .oneshot(
                Request::get("/")
                    .header(header::ORIGIN, origin)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(vary_res.headers()[header::VARY], "Accept-Encoding, Origin");

        let timeout_app: Router = Router::new()
            .route("/", get(std::future::pending::<StatusCode>))
            .layer(middleware::from_fn_with_state(
                Duration::from_millis(10),
                request_limits,
            ))
            .layer(middleware::from_fn_with_state(guest, cors));
        let timeout_res = timeout_app
            .oneshot(
                Request::get("/")
                    .header(header::ORIGIN, origin)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(timeout_res.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            timeout_res.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            origin
        );
        assert_eq!(
            timeout_res.headers()[header::ACCESS_CONTROL_ALLOW_CREDENTIALS],
            "true"
        );
        assert_eq!(timeout_res.headers()[header::VARY], "Origin");
    }
}
