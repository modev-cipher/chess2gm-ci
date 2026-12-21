use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde_json::{Map, Value};

use super::{auth::Principal, error::ApiError, identifier, valid_identifier};
use crate::{
    allocation::plan::{OverridePlanInput, create_plan, override_plan, start_plan_slot_run},
    storage::{Repository, StorageError},
};

pub(super) async fn create(
    Principal(principal): Principal,
    repository: Repository,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(input) = input.map_err(|_| invalid_request())?;
    let fields = input
        .as_object()
        .filter(|f| f.len() == 2)
        .ok_or_else(invalid_request)?;
    let command_key = fields
        .get("commandKey")
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let minutes = fields
        .get("minutes")
        .and_then(Value::as_i64)
        .and_then(|m| i32::try_from(m).ok())
        .ok_or_else(invalid_request)?;

    let body = create_plan(repository.pool(), &principal, command_key, minutes).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn override_existing(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(plan_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&plan_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let parsed = parse_override_body(&input)?;
    let body = override_plan(repository.pool(), &principal, &plan_id, parsed).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn start_slot(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<(String, i64)>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path((plan_id, ordinal)) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&plan_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let fields = input
        .as_object()
        .filter(|f| f.len() == 2)
        .ok_or_else(invalid_request)?;
    let command_key = fields
        .get("commandKey")
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let mode = fields
        .get("mode")
        .and_then(Value::as_str)
        .ok_or_else(invalid_request)?;
    let body = start_plan_slot_run(
        repository.pool(),
        &principal,
        &plan_id,
        ordinal,
        command_key,
        mode,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

fn parse_override_body(input: &Value) -> Result<OverridePlanInput, ApiError> {
    let fields: &Map<String, Value> = input.as_object().ok_or_else(invalid_request)?;
    for k in fields.keys() {
        if !matches!(
            k.as_str(),
            "commandKey" | "skills" | "depths" | "difficultyBand"
        ) {
            return Err(invalid_request());
        }
    }
    let command_key = fields
        .get("commandKey")
        .and_then(identifier)
        .ok_or_else(invalid_request)?
        .to_owned();
    let skills = match fields.get("skills") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let arr = v.as_array().ok_or_else(invalid_request)?;
            if arr.len() > 16 {
                return Err(StorageError::Invalid("INVALID_OVERRIDE_SKILL").into());
            }
            Some(
                arr.iter()
                    .map(|x| x.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(invalid_request)?,
            )
        }
    };
    let depths = match fields.get("depths") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let arr = v.as_array().ok_or_else(invalid_request)?;
            if arr.len() > 16 {
                return Err(StorageError::Invalid("INVALID_OVERRIDE_DEPTH").into());
            }
            Some(
                arr.iter()
                    .map(|x| x.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(invalid_request)?,
            )
        }
    };
    let difficulty_band = match fields.get("difficultyBand") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_i64()
                .and_then(|n| i16::try_from(n).ok())
                .ok_or_else(invalid_request)?,
        ),
    };
    Ok(OverridePlanInput {
        command_key,
        skills,
        depths,
        difficulty_band,
    })
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
