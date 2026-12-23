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
use crate::storage::{
    Repository,
    benchmarks::{
        StartBenchmarkInput, benchmark_results, benchmark_status, close_benchmark,
        next_benchmark_item, start_benchmark,
    },
};

pub(super) async fn start(
    Principal(principal): Principal,
    repository: Repository,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(input) = input.map_err(|_| invalid_request())?;
    let fields = input.as_object().ok_or_else(invalid_request)?;
    for key in fields.keys() {
        if !matches!(
            key.as_str(),
            "commandKey" | "mode" | "deviceClass" | "timeLimits"
        ) {
            return Err(invalid_request());
        }
    }
    let command_key = fields
        .get("commandKey")
        .and_then(identifier)
        .ok_or_else(invalid_request)?;
    let mode = match fields.get("mode").and_then(Value::as_str) {
        Some(m @ ("STANDARD" | "GUIDED" | "STRICT_OTB")) => m,
        _ => return Err(invalid_request()),
    };
    let device_class = match fields.get("deviceClass") {
        None => "UNKNOWN",
        Some(val) => {
            let s = val.as_str().map(str::trim).ok_or_else(invalid_request)?;
            if s.is_empty() || s.len() > 32 || s.chars().any(char::is_control) {
                return Err(invalid_request());
            }
            s
        }
    };
    let time_limits = match fields.get("timeLimits") {
        None | Some(Value::Null) => None,
        Some(val) => {
            let s = val.as_str().map(str::trim).ok_or_else(invalid_request)?;
            if s.is_empty() || s.len() > 32 || s.chars().any(char::is_control) {
                return Err(invalid_request());
            }
            Some(s)
        }
    };

    let body = start_benchmark(
        repository.pool(),
        &principal,
        StartBenchmarkInput {
            command_key,
            mode,
            device_class,
            time_limits,
        },
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn next_item(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(block_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&block_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let command_key = input
        .as_object()
        .filter(|fields| fields.len() == 1)
        .and_then(|fields| fields.get("commandKey"))
        .and_then(identifier)
        .ok_or_else(invalid_request)?;

    let body = next_benchmark_item(repository.pool(), &principal, &block_id, command_key).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn close(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(block_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&block_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let (command_key, abandoned) = parse_close_body(&input).ok_or_else(invalid_request)?;

    let (status_u16, body) = close_benchmark(
        repository.pool(),
        &principal,
        &block_id,
        command_key,
        abandoned,
    )
    .await?;
    let status = StatusCode::from_u16(status_u16).unwrap_or(StatusCode::OK);
    Ok((status, [(header::CACHE_CONTROL, "no-store")], Json(body)))
}

pub(super) async fn status(
    Principal(principal): Principal,
    repository: Repository,
) -> Result<impl IntoResponse, ApiError> {
    let body = benchmark_status(repository.pool(), &principal).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

pub(super) async fn results(
    Principal(principal): Principal,
    repository: Repository,
) -> Result<impl IntoResponse, ApiError> {
    let body = benchmark_results(repository.pool(), &principal).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    ))
}

fn parse_close_body(input: &Value) -> Option<(&str, bool)> {
    let fields: &Map<String, Value> = input.as_object()?;
    for key in fields.keys() {
        if key != "commandKey" && key != "abandoned" {
            return None;
        }
    }
    let command_key = identifier(fields.get("commandKey")?)?;
    let abandoned = match fields.get("abandoned") {
        None => false,
        Some(v) => v.as_bool()?,
    };
    Some((command_key, abandoned))
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
