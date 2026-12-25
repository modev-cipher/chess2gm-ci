use axum::{
    Json,
    extract::{
        Path, Query,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde::Deserialize;

use crate::{
    http::{auth::Principal, error::ApiError, identifier},
    storage::{Repository, lessons as store},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GetLessonQuery {
    #[serde(default)]
    duration_ms: Option<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct StartLessonRunBody {
    command_key: String,
    mode: String,
    #[serde(default)]
    linked_run_id: Option<String>,
}

fn bad_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}

fn valid_id_str(s: &str) -> bool {
    identifier(&serde_json::Value::String(s.to_owned())).is_some()
}

pub(super) async fn list(
    Principal(_principal_id): Principal,
    repo: Repository,
) -> Result<impl IntoResponse, ApiError> {
    let view = store::list_lessons(repo.pool()).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(view),
    ))
}

pub(super) async fn get_by_theme(
    Principal(principal_id): Principal,
    repo: Repository,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<GetLessonQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(theme) = path.map_err(|_| bad_request())?;
    if !valid_id_str(&theme) {
        return Err(bad_request());
    }
    let Query(query) = query.map_err(|_| bad_request())?;
    let view =
        store::get_lesson_by_theme(repo.pool(), &principal_id, &theme, query.duration_ms).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(view),
    ))
}

pub(super) async fn start_practice_run(
    Principal(principal_id): Principal,
    repo: Repository,
    path: Result<Path<(String, i32)>, PathRejection>,
    body: Result<Json<StartLessonRunBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path((lesson_version_id, ordinal)) = path.map_err(|_| bad_request())?;
    if !valid_id_str(&lesson_version_id) {
        return Err(bad_request());
    }
    let Json(input) = body.map_err(|_| bad_request())?;
    if !valid_id_str(&input.command_key)
        || input
            .linked_run_id
            .as_deref()
            .is_some_and(|id| !valid_id_str(id))
    {
        return Err(bad_request());
    }
    let result = store::start_lesson_item_run(
        repo.pool(),
        &principal_id,
        &lesson_version_id,
        ordinal,
        &input.command_key,
        &input.mode,
        input.linked_run_id.as_deref(),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}
