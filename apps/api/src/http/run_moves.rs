use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde::Deserialize;

use crate::{
    http::{auth::Principal, error::ApiError, valid_identifier},
    storage::{Repository, StorageError, run_moves as store},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PlayMoveBody {
    command_key: String,
    sequence: u8,
    uci: String,
    elapsed_ms: u64,
}

fn bad_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}

pub(super) async fn play(
    Principal(principal): Principal,
    repo: Repository,
    path: Result<Path<String>, PathRejection>,
    body: Result<Json<PlayMoveBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) = path.map_err(|_| bad_request())?;
    if !valid_identifier(&run_id) {
        return Err(StorageError::NotFound.into());
    }
    let Json(input) = body.map_err(|_| bad_request())?;
    if store::validate_play_move_input(
        &input.command_key,
        input.sequence,
        &input.uci,
        input.elapsed_ms,
    )
    .is_err()
    {
        return Err(bad_request());
    }
    let result = store::play_move(
        &repo,
        &principal,
        &run_id,
        &input.command_key,
        input.sequence,
        &input.uci,
        input.elapsed_ms,
    )
    .await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}

pub(super) async fn read(
    Principal(principal): Principal,
    repo: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) = path.map_err(|_| bad_request())?;
    if !valid_identifier(&run_id) {
        return Err(StorageError::NotFound.into());
    }
    let result = store::read_moves(&repo, &principal, &run_id).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}
