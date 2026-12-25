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
    http::{auth::Principal, error::ApiError, identifier},
    playout::opponent::TargetBand,
    storage::{Repository, StorageError, playout as store},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct StartPlayoutBody {
    command_key: String,
    #[serde(default)]
    target_band: Option<TargetBand>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PlayoutMoveBody {
    command_key: String,
    r#move: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CommandOnlyBody {
    command_key: String,
}

fn bad_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}

fn valid_id_str(s: &str) -> bool {
    identifier(&serde_json::Value::String(s.to_owned())).is_some()
}

fn valid_uci(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 4 || b.len() == 5)
        && [b[0], b[2]].iter().all(|c| (b'a'..=b'h').contains(c))
        && [b[1], b[3]].iter().all(|c| (b'1'..=b'8').contains(c))
        && (b.len() == 4 || b"qrbn".contains(&b[4]))
}

pub(super) async fn start(
    Principal(principal_id): Principal,
    repo: Repository,
    path: Result<Path<String>, PathRejection>,
    body: Result<Json<StartPlayoutBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) = path.map_err(|_| bad_request())?;
    if !valid_id_str(&run_id) {
        return Err(StorageError::NotFound.into());
    }
    let Json(input) = body.map_err(|_| bad_request())?;
    if !valid_id_str(&input.command_key) {
        return Err(bad_request());
    }
    let result = store::start_playout(
        &repo,
        &principal_id,
        &run_id,
        &input.command_key,
        input.target_band,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}

pub(super) async fn submit_move(
    Principal(principal_id): Principal,
    repo: Repository,
    path: Result<Path<String>, PathRejection>,
    body: Result<Json<PlayoutMoveBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(attempt_id) = path.map_err(|_| bad_request())?;
    if !valid_id_str(&attempt_id) {
        return Err(StorageError::NotFound.into());
    }
    let Json(input) = body.map_err(|_| bad_request())?;
    if !valid_id_str(&input.command_key) || !valid_uci(&input.r#move) {
        return Err(bad_request());
    }
    let result = store::submit_playout_move(
        &repo,
        &principal_id,
        &attempt_id,
        &input.command_key,
        &input.r#move,
    )
    .await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}

pub(super) async fn leave(
    Principal(principal_id): Principal,
    repo: Repository,
    path: Result<Path<String>, PathRejection>,
    body: Result<Json<CommandOnlyBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(attempt_id) = path.map_err(|_| bad_request())?;
    if !valid_id_str(&attempt_id) {
        return Err(StorageError::NotFound.into());
    }
    let Json(input) = body.map_err(|_| bad_request())?;
    if !valid_id_str(&input.command_key) {
        return Err(bad_request());
    }
    let result =
        store::leave_playout(&repo, &principal_id, &attempt_id, &input.command_key).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}

pub(super) async fn retry(
    Principal(principal_id): Principal,
    repo: Repository,
    path: Result<Path<String>, PathRejection>,
    body: Result<Json<CommandOnlyBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) = path.map_err(|_| bad_request())?;
    if !valid_id_str(&run_id) {
        return Err(StorageError::NotFound.into());
    }
    let Json(input) = body.map_err(|_| bad_request())?;
    if !valid_id_str(&input.command_key) {
        return Err(bad_request());
    }
    let result = store::retry_playout(&repo, &principal_id, &run_id, &input.command_key).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}
