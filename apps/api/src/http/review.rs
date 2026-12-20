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
use crate::storage::Repository;

pub(super) async fn get_review(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&run_id) {
        return Err(invalid_request());
    }
    let view = repository.review(&principal, &run_id).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(view)))
}

pub(super) async fn confirm_blind_check(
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
    let command_key = input
        .as_object()
        .filter(|fields| {
            fields.len() == 2 && fields.get("action").and_then(Value::as_str) == Some("CONFIRM")
        })
        .and_then(|fields| fields.get("commandKey"))
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let receipt = repository
        .confirm_blind_check(&principal, &run_id, command_key)
        .await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(receipt)))
}

pub(super) async fn give_up(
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
    let command_key = input
        .as_object()
        .filter(|fields| fields.len() == 1)
        .and_then(|fields| fields.get("commandKey"))
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let receipt = repository.give_up(&principal, &run_id, command_key).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(receipt)))
}

pub(super) async fn get_receipt(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&run_id) {
        return Err(invalid_request());
    }
    let receipt = repository.receipt_response(&principal, &run_id).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(receipt)))
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
