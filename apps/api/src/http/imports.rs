use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use chess2gm_contracts::game::GamePlatform;
use serde::Deserialize;
use serde_json::json;

use super::{auth::Principal, error::ApiError, valid_identifier};
use crate::storage::Repository;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct StartImport {
    command_key: String,
    platform: GamePlatform,
    username: String,
    #[serde(default)]
    max_games: Option<u32>,
}

pub(super) async fn start(
    Principal(principal): Principal,
    repository: Repository,
    input: Result<Json<StartImport>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(input) = input.map_err(|_| invalid_request())?;
    if !valid_identifier(&input.command_key) || matches!(input.max_games, Some(0)) {
        return Err(invalid_request());
    }
    let id = repository
        .start_import_for_principal(
            &principal,
            &input.command_key,
            input.platform,
            &input.username,
            input.max_games,
        )
        .await?;
    Ok((
        StatusCode::ACCEPTED,
        [
            (header::CACHE_CONTROL, "no-store".into()),
            (header::LOCATION, format!("/api/imports/{id}")),
        ],
        Json(json!({"importId":id,"state":"QUEUED"})),
    ))
}

pub(super) async fn active(
    Principal(principal): Principal,
    repository: Repository,
) -> Result<impl IntoResponse, ApiError> {
    let job = repository.active_import(&principal).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "activeImport": job })),
    ))
}

pub(super) async fn progress(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let job = import_id(path)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(repository.import_progress(&principal, &job).await?),
    ))
}

pub(super) async fn cancel(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let job = import_id(path)?;
    let state = repository.cancel_import(&principal, &job).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"state":state})),
    ))
}

fn import_id(path: Result<Path<String>, PathRejection>) -> Result<String, ApiError> {
    let Path(import_id) = path.map_err(|_| invalid_request())?;
    valid_identifier(&import_id)
        .then_some(import_id)
        .ok_or_else(invalid_request)
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
