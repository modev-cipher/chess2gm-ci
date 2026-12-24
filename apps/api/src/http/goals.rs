use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    AppState,
    http::{auth::Principal, error::ApiError, limits, valid_identifier},
    progression::consistency,
    settings,
    storage::StorageError,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CreateGoalRequest {
    kind: String,
    detail: Value,
    #[serde(default = "default_true")]
    weighting_enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct WeeklyTargetRequest {
    target_days: i32,
    #[serde(default = "default_utc")]
    timezone: String,
    #[serde(default = "default_true")]
    enabled: bool,
}

fn default_utc() -> String {
    "UTC".to_owned()
}

pub(crate) async fn list_goals(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
) -> Result<impl IntoResponse, ApiError> {
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let goals = consistency::list_goals(pool, &principal_id).await?;
    let cons = consistency::consistency_summary(pool, &principal_id).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "goals": goals, "consistency": cons })),
    ))
}

pub(crate) async fn create_goal(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    input: Result<Json<CreateGoalRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) =
        input.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;
    let spec = settings::current_spec(pool).await.unwrap_or_default();
    limits::enforce_rate_limit(
        pool,
        "auth_write",
        &principal_id,
        60,
        spec.limits.authenticated_writes_per_minute,
    )
    .await?;

    let goal_id = consistency::upsert_goal(
        pool,
        &principal_id,
        &body.kind,
        &body.detail,
        body.weighting_enabled,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "goalId": goal_id })),
    ))
}

pub(crate) async fn delete_goal(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(goal_id) =
        path.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&goal_id) {
        return Err(StorageError::NotFound.into());
    }
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;
    consistency::end_goal(pool, &principal_id, &goal_id).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "ended": true })),
    ))
}

pub(crate) async fn put_weekly_target(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    input: Result<Json<WeeklyTargetRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) =
        input.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;
    let spec = settings::current_spec(pool).await.unwrap_or_default();
    limits::enforce_rate_limit(
        pool,
        "auth_write",
        &principal_id,
        60,
        spec.limits.authenticated_writes_per_minute,
    )
    .await?;

    consistency::set_weekly_target(
        pool,
        &principal_id,
        body.target_days,
        &body.timezone,
        body.enabled,
    )
    .await?;
    let cons = consistency::consistency_summary(pool, &principal_id).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "consistency": cons })),
    ))
}
