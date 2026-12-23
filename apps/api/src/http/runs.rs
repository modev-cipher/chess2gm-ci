use super::{auth::Principal, error::ApiError, identifier, nullable_identifier, valid_identifier};
use crate::storage::{Repository, StorageError, commands::StartRun};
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

pub(super) async fn start(
    Principal(principal): Principal,
    repository: Repository,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let invalid = || ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false);
    let Json(input) = input.map_err(|_| invalid())?;
    let command = parse(&input).ok_or_else(invalid)?;
    let result = repository.start_run(&principal, command).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(result),
    ))
}

pub(super) async fn read(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) =
        path.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&run_id) {
        return Err(StorageError::NotFound.into());
    }
    let view = repository.read_run(&principal, &run_id).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(view)))
}

pub(super) async fn list_open(
    Principal(principal): Principal,
    repository: Repository,
) -> Result<impl IntoResponse, ApiError> {
    let body = repository.list_open_runs(&principal).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)))
}

fn parse(input: &Value) -> Option<StartRun<'_>> {
    let input = input.as_object().filter(|fields| {
        fields.len() == 6 || (fields.len() == 7 && fields.contains_key("purpose"))
    })?;
    let purpose = match input.get("purpose") {
        None => RunPurpose::Practice,
        Some(value) if value == "PRACTICE" => RunPurpose::Practice,
        Some(value) if value == "REVIEW" => RunPurpose::Review,
        _ => return None,
    };
    let mode = input.get("mode")?.as_str()?;
    let drill = input.get("drill")?.as_str()?;
    if !matches!(mode, "GUIDED" | "STANDARD" | "STRICT_OTB")
        || !matches!(
            drill,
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
        )
    {
        return None;
    }
    Some(StartRun {
        command_key: identifier(input.get("commandKey")?)?,
        position_id: identifier(input.get("positionId")?)?,
        exercise_version_id: nullable_identifier(input, "exerciseVersionId")?,
        mode,
        drill,
        linked_run_id: nullable_identifier(input, "linkedRunId")?,
        purpose,
        force_next_move_immediate: false,
    })
}
