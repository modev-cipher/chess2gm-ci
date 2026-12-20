use super::{auth::Principal, error::ApiError, identifier, nullable_identifier, valid_identifier};
use crate::storage::{Repository, commands::SaveDraft};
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

pub(super) async fn save(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let run_id = run_id(path)?;
    let Json(input) = input.map_err(|_| invalid_request())?;
    let command = parse(&input).ok_or_else(invalid_request)?;
    let saved = repository
        .save_draft_command(&principal, &run_id, command)
        .await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(saved)))
}

pub(super) async fn load(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let run_id = run_id(path)?;
    let draft = repository.load_draft(&principal, &run_id).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(draft)))
}

fn parse(input: &Value) -> Option<SaveDraft<'_>> {
    let fields = input.as_object().filter(|fields| fields.len() == 4)?;
    Some(SaveDraft {
        command_key: identifier(fields.get("commandKey")?)?,
        draft_id: nullable_identifier(fields, "draftId")?,
        expected_revision: fields.get("expectedRevision")?.as_i64()?,
        snapshot: fields.get("snapshot")?.as_str()?,
    })
}

fn run_id(path: Result<Path<String>, PathRejection>) -> Result<String, ApiError> {
    let Path(run_id) = path.map_err(|_| invalid_request())?;
    if valid_identifier(&run_id) {
        Ok(run_id)
    } else {
        Err(invalid_request())
    }
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
