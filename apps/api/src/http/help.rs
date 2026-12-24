use axum::{
    Json,
    body::Bytes,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde_json::Value;

use super::{auth::Principal, error::ApiError, identifier, valid_identifier};
use crate::storage::{Repository, review::HelpRequestTier};

pub(super) async fn request_help(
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
    let parsed = parse_help_request(&input).ok_or_else(invalid_request)?;
    let view = repository
        .request_help(
            &principal,
            &run_id,
            parsed.command_key,
            parsed.expected_submission_id,
            parsed.tier,
        )
        .await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(view)))
}

pub(super) async fn acknowledge_help(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    body: Bytes,
) -> Result<impl IntoResponse, ApiError> {
    let Path(event_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&event_id) {
        return Err(invalid_request());
    }
    if !body.iter().all(|b| b.is_ascii_whitespace()) {
        let parsed: Value = serde_json::from_slice(&body).map_err(|_| invalid_request())?;
        if !matches!(parsed, Value::Null) && !parsed.as_object().is_some_and(|obj| obj.is_empty()) {
            return Err(invalid_request());
        }
    }
    let result = repository.acknowledge_help(&principal, &event_id).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(result)))
}

struct ParsedHelpRequest<'a> {
    command_key: &'a str,
    expected_submission_id: &'a str,
    tier: HelpRequestTier,
}

fn parse_help_request(input: &Value) -> Option<ParsedHelpRequest<'_>> {
    let fields = input.as_object().filter(|fields| fields.len() == 3)?;
    let command_key = identifier(fields.get("commandKey")?)?;
    let expected_submission_id = identifier(fields.get("expectedSubmissionId")?)?;
    let tier = match fields.get("tier")?.as_str()? {
        "PINPOINT" => HelpRequestTier::Pinpoint,
        "GEOMETRIC_HINT" => HelpRequestTier::GeometricHint,
        _ => return None,
    };
    Some(ParsedHelpRequest {
        command_key,
        expected_submission_id,
        tier,
    })
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
