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
mod runs;
mod sessions;
mod submissions;
mod webhooks;

use crate::{
    AppState,
    observe::{ObserveHandle, capture_matched_route, observe_requests},
    storage::Repository,
};
use axum::{
    Router,
    body::{Bytes, HttpBody},
    extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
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
        .route("/api/runs/{runId}/submissions", post(submissions::submit))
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
        ));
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
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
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
}
