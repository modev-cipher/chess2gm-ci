use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use chess2gm_contracts::views::RunPurpose;
use serde_json::Value;

use super::{auth::Principal, error::ApiError, identifier, valid_identifier};
use crate::storage::{
    Repository,
    practice::{
        CreatePracticeSessionInput, NextPracticeSessionRunInput, create_practice_session,
        end_practice_session, get_practice_session, get_practice_session_summary,
        next_practice_session_run,
    },
};

pub(super) async fn create(
    Principal(principal): Principal,
    repository: Repository,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(input) = input.map_err(|_| invalid_request())?;
    let parsed = parse_create_body(&input).ok_or_else(invalid_request)?;
    let body = create_practice_session(repository.pool(), &principal, parsed).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn get_session(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(session_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&session_id) {
        return Err(invalid_request());
    }
    let body = get_practice_session(repository.pool(), &principal, &session_id).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn next_run(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(session_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&session_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let parsed = parse_next_body(&input).ok_or_else(invalid_request)?;
    let body =
        next_practice_session_run(repository.pool(), &principal, &session_id, parsed).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn end_session(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(session_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&session_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let command_key = input
        .as_object()
        .filter(|fields| fields.len() == 1)
        .and_then(|fields| fields.get("commandKey"))
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let body =
        end_practice_session(repository.pool(), &principal, &session_id, command_key).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn summary(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(session_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&session_id) {
        return Err(invalid_request());
    }
    let body = get_practice_session_summary(repository.pool(), &principal, &session_id).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

fn parse_create_body(input: &Value) -> Option<CreatePracticeSessionInput<'_>> {
    let fields = input.as_object()?;
    for key in fields.keys() {
        if !matches!(key.as_str(), "commandKey" | "kind" | "mode" | "planId") {
            return None;
        }
    }
    let command_key = identifier(fields.get("commandKey")?)?;
    let kind = fields.get("kind")?.as_str()?;
    if !matches!(kind, "DAILY" | "CALIBRATION" | "AD_HOC_GROUP") {
        return None;
    }
    let mode = fields.get("mode")?.as_str()?;
    if !matches!(mode, "GUIDED" | "STANDARD" | "STRICT_OTB") {
        return None;
    }
    let plan_id = match fields.get("planId") {
        None | Some(Value::Null) => None,
        Some(v) => Some(identifier(v)?),
    };
    Some(CreatePracticeSessionInput {
        command_key,
        kind,
        mode,
        plan_id,
    })
}

fn parse_next_body(input: &Value) -> Option<NextPracticeSessionRunInput<'_>> {
    let fields = input.as_object()?;
    for key in fields.keys() {
        if !matches!(
            key.as_str(),
            "commandKey" | "positionId" | "exerciseVersionId" | "drill" | "purpose"
        ) {
            return None;
        }
    }
    let command_key = identifier(fields.get("commandKey")?)?;
    let position_id = match fields.get("positionId") {
        None | Some(Value::Null) => None,
        Some(v) => Some(identifier(v)?),
    };
    let exercise_version_id = match fields.get("exerciseVersionId") {
        None | Some(Value::Null) => None,
        Some(v) => Some(identifier(v)?),
    };
    let drill = match fields.get("drill") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let d = v.as_str()?;
            if !matches!(
                d,
                "MIXED"
                    | "NEXT_MOVE"
                    | "FIND_THE_WIN"
                    | "QUESTION"
                    | "RESOURCE_HUNT"
                    | "CLEAN_CONVERSION"
                    | "CHECKPOINT_369"
                    | "TIMED_MIXED_BLOCK"
                    | "ASSISTED_EVAL_BAR"
                    | "PLAY_OUT"
            ) {
                return None;
            }
            Some(d)
        }
    };
    let purpose = match fields.get("purpose") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_str()? {
            "PRACTICE" => Some(RunPurpose::Practice),
            "REVIEW" => Some(RunPurpose::Review),
            "CALIBRATION" => Some(RunPurpose::Calibration),
            "MASTERY_CHECK" => Some(RunPurpose::MasteryCheck),
            _ => return None,
        },
    };
    Some(NextPracticeSessionRunInput {
        command_key,
        position_id,
        exercise_version_id,
        drill,
        purpose,
    })
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
