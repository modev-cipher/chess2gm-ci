use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde_json::Value;

use super::{auth::Principal, error::ApiError, identifier, valid_identifier};
use crate::storage::{Repository, StorageError};

pub(super) async fn create_challenge(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&run_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let parsed = parse_create(&input)?;
    let view = repository
        .create_challenge(
            &principal,
            &run_id,
            parsed.command_key,
            parsed.help_event_id,
            &parsed.fault_ids,
        )
        .await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(view)))
}

pub(super) async fn submit_attempt(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(challenge_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&challenge_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let parsed = parse_attempt(&input)?;
    let response = repository
        .submit_challenge_attempt(&principal, &challenge_id, parsed.command_key, &parsed.moves)
        .await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(response)))
}

struct CreateChallengeInput<'a> {
    command_key: &'a str,
    help_event_id: &'a str,
    fault_ids: Vec<String>,
}

fn parse_create(input: &Value) -> Result<CreateChallengeInput<'_>, ApiError> {
    let fields = input
        .as_object()
        .filter(|fields| fields.len() == 3)
        .ok_or_else(invalid_request)?;
    let command_key = fields
        .get("commandKey")
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let help_event_id = fields
        .get("helpEventId")
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let raw_faults = fields
        .get("faultIds")
        .and_then(Value::as_array)
        .ok_or_else(invalid_request)?;
    if raw_faults.is_empty() || raw_faults.len() > 64 {
        return Err(StorageError::Invalid("INVALID_FAULT_IDS").into());
    }
    let mut fault_ids = Vec::with_capacity(raw_faults.len());
    for entry in raw_faults {
        let fault_id = identifier(entry).ok_or_else(invalid_request)?;
        fault_ids.push(fault_id.to_owned());
    }
    Ok(CreateChallengeInput {
        command_key,
        help_event_id,
        fault_ids,
    })
}

struct AttemptInput<'a> {
    command_key: &'a str,
    moves: Vec<String>,
}

fn parse_attempt(input: &Value) -> Result<AttemptInput<'_>, ApiError> {
    let fields = input
        .as_object()
        .filter(|fields| fields.len() == 2)
        .ok_or_else(invalid_request)?;
    let command_key = fields
        .get("commandKey")
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let raw_moves = fields
        .get("moves")
        .and_then(Value::as_array)
        .ok_or_else(invalid_request)?;
    if raw_moves.is_empty() || raw_moves.len() > 256 {
        return Err(StorageError::Invalid("CHALLENGE_MOVE_LIMIT").into());
    }
    let mut moves = Vec::with_capacity(raw_moves.len());
    for entry in raw_moves {
        let mv = entry.as_str().ok_or_else(invalid_request)?;
        if mv.len() > 16 || !mv.is_ascii() || mv.bytes().any(|b| b.is_ascii_control()) {
            return Err(invalid_request());
        }
        moves.push(mv.to_owned());
    }
    Ok(AttemptInput { command_key, moves })
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
