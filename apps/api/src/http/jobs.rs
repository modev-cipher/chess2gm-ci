use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde_json::{Value, json};

use crate::storage::{Repository, StorageError};

use super::{auth::Principal, error::ApiError, identifier, valid_identifier};

const RETRY_AFTER_SECONDS: u64 = 1;
const GAME_RETRY_AFTER_SECONDS: u64 = 2;

pub(super) async fn progress(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let job = target_id(path)?;
    let (body, retry_secs) = if let Some(state) = repository.progress(&principal, &job).await? {
        let terminal = is_terminal_job_state(&state);
        let mut obj = serde_json::Map::from_iter([
            ("kind".into(), json!("AUDIT")),
            ("state".into(), json!(state)),
        ]);
        if !terminal {
            obj.insert("retryAfterMs".into(), json!(RETRY_AFTER_SECONDS * 1000));
        }
        (
            Value::Object(obj),
            (!terminal).then_some(RETRY_AFTER_SECONDS),
        )
    } else {
        let (state, plies_done, total_plies) = repository
            .game_job_progress(&principal, &job)
            .await?
            .ok_or(StorageError::NotFound)?;
        let terminal = is_terminal_job_state(&state);
        let mut obj = serde_json::Map::from_iter([
            ("kind".into(), json!("GAME_ANALYSIS")),
            ("state".into(), json!(state)),
            ("pliesDone".into(), json!(plies_done)),
            ("totalPlies".into(), json!(total_plies)),
        ]);
        if !terminal {
            obj.insert(
                "retryAfterMs".into(),
                json!(GAME_RETRY_AFTER_SECONDS * 1000),
            );
        }
        (
            Value::Object(obj),
            (!terminal).then_some(GAME_RETRY_AFTER_SECONDS),
        )
    };
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(secs) = retry_secs {
        headers.insert(
            header::RETRY_AFTER,
            HeaderValue::from_str(&secs.to_string()).expect("decimal seconds"),
        );
    }
    Ok((headers, Json(body)))
}

fn is_terminal_job_state(state: &str) -> bool {
    matches!(state, "COMPLETE" | "PARTIAL" | "FAILED" | "CANCELLED")
}

pub(super) async fn cancel(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let job = target_id(path)?;
    let state = repository.cancel_audit_job(&principal, &job).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"state":state})),
    ))
}

pub(super) async fn recover(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let submission = target_id(path)?;
    let Json(input) = input.map_err(|_| invalid_request())?;
    let command_key = input
        .as_object()
        .filter(|fields| fields.len() == 1)
        .and_then(|fields| fields.get("commandKey"))
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let receipt = repository
        .recover_audit_job(&principal, &submission, command_key)
        .await?;
    Ok((
        StatusCode::ACCEPTED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(receipt),
    ))
}

fn target_id(path: Result<Path<String>, PathRejection>) -> Result<String, ApiError> {
    let Path(job) = path.map_err(|_| invalid_request())?;
    if valid_identifier(&job) {
        Ok(job)
    } else {
        Err(invalid_request())
    }
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
