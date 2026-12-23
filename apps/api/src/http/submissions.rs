use super::{auth::Principal, error::ApiError, identifier, nullable_identifier, valid_identifier};
use crate::storage::{
    Repository,
    immediate::{RouteSubmission, RouteSubmissionOutcome},
};
use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use chess2gm_contracts::views::LearnerReviewView;
use serde_json::{Value, json};

pub(super) async fn submit(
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
    let command = parse(&input).ok_or_else(invalid_request)?;
    match repository
        .submit_route(RouteSubmission {
            principal: &principal,
            submission_id: command.submission_id,
            idempotency_key: command.idempotency_key,
            expected_previous: command.expected_previous,
            run_id: &run_id,
            input: command.snapshot,
            blind_revision: command.blind_revision,
        })
        .await?
    {
        RouteSubmissionOutcome::Immediate { view, .. } => Ok((
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(
                serde_json::to_value(LearnerReviewView::ImmediateReview(*view)).map_err(|_| {
                    ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "SERIALIZE_ERROR", false)
                })?,
            ),
        )),
        RouteSubmissionOutcome::DeferredOrAsync(accepted) => Ok((
            StatusCode::ACCEPTED,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({
                "submissionId":accepted.submission_id,
                "jobId":accepted.job_id,
                "attemptIndex":accepted.attempt_index,
                "duplicate":accepted.duplicate,
            })),
        )),
    }
}

struct SubmissionCommand<'a> {
    submission_id: &'a str,
    idempotency_key: &'a str,
    expected_previous: Option<&'a str>,
    snapshot: &'a str,
    blind_revision: bool,
}

fn parse(input: &Value) -> Option<SubmissionCommand<'_>> {
    let fields = input
        .as_object()
        .filter(|fields| fields.len() == 4 + usize::from(fields.contains_key("blindRevision")))?;
    Some(SubmissionCommand {
        submission_id: identifier(fields.get("submissionId")?)?,
        idempotency_key: identifier(fields.get("idempotencyKey")?)?,
        expected_previous: nullable_identifier(fields, "expectedPreviousSubmissionId")?,
        snapshot: fields.get("snapshot")?.as_str()?,
        blind_revision: fields
            .get("blindRevision")
            .map_or(Some(false), Value::as_bool)?,
    })
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
