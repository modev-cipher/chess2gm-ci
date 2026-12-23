use crate::storage::StorageError;
use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ErrorCodeExtension(pub &'static str);

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    retryable: bool,
    retry_after_seconds: Option<u64>,
}

impl ApiError {
    pub(crate) const fn new(status: StatusCode, code: &'static str, retryable: bool) -> Self {
        Self {
            status,
            code,
            retryable,
            retry_after_seconds: None,
        }
    }

    pub(crate) const fn with_retry_after(mut self, seconds: u64) -> Self {
        self.retry_after_seconds = Some(seconds);
        self
    }

    pub(crate) const fn status(&self) -> StatusCode {
        self.status
    }
}

impl From<StorageError> for ApiError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::Invalid(code @ ("INPUT_LIMIT" | "PGN_INPUT_LIMIT")) => {
                Self::new(StatusCode::PAYLOAD_TOO_LARGE, code, false)
            }
            StorageError::Invalid(code) => Self::new(StatusCode::UNPROCESSABLE_ENTITY, code, false),
            StorageError::NotFound => Self::new(StatusCode::NOT_FOUND, "NOT_FOUND", false),
            StorageError::Conflict => {
                Self::new(StatusCode::CONFLICT, "IDEMPOTENCY_CONFLICT", false)
            }
            StorageError::ConflictWith(code) => Self::new(StatusCode::CONFLICT, code, false),
            StorageError::RecoveryUnavailable => {
                Self::new(StatusCode::CONFLICT, "RECOVERY_UNAVAILABLE", false)
            }
            StorageError::BlindCheckPending => {
                Self::new(StatusCode::CONFLICT, "BLIND_CHECK_PENDING", false)
            }
            StorageError::BlindCheckUnavailable => {
                Self::new(StatusCode::CONFLICT, "BLIND_CHECK_UNAVAILABLE", false)
            }
            StorageError::AuditRequired => Self::new(StatusCode::CONFLICT, "AUDIT_REQUIRED", false),
            StorageError::ImportActive => {
                Self::new(StatusCode::CONFLICT, "IMPORT_ALREADY_ACTIVE", false)
            }
            StorageError::ItemVersionNotCurrent => {
                Self::new(StatusCode::CONFLICT, "ITEM_VERSION_NOT_CURRENT", false)
            }
            StorageError::RunAlreadyResolved => {
                Self::new(StatusCode::CONFLICT, "RUN_ALREADY_RESOLVED", false)
            }
            StorageError::HelpUnavailable => {
                Self::new(StatusCode::CONFLICT, "HELP_UNAVAILABLE", false)
            }
            StorageError::ChallengeRepaired => {
                Self::new(StatusCode::CONFLICT, "CHALLENGE_REPAIRED", false)
            }
            StorageError::StaleSubmission => {
                Self::new(StatusCode::CONFLICT, "STALE_SUBMISSION", false)
            }
            StorageError::PlayOutRouteRequired => {
                Self::new(StatusCode::CONFLICT, "PLAY_OUT_ROUTE_REQUIRED", false)
            }
            StorageError::EngineBudgetExhausted {
                retry_after_seconds,
            } => Self::new(
                StatusCode::TOO_MANY_REQUESTS,
                "ENGINE_BUDGET_EXHAUSTED",
                true,
            )
            .with_retry_after(if retry_after_seconds == 0 {
                1
            } else {
                retry_after_seconds
            }),
            StorageError::RateLimited => {
                Self::new(StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED", true)
            }
            StorageError::Forbidden => Self::new(StatusCode::FORBIDDEN, "FORBIDDEN", false),
            StorageError::GuestDecisionPending => {
                Self::new(StatusCode::CONFLICT, "GUEST_DECISION_PENDING", false)
            }
            StorageError::AlreadyClaimed => {
                Self::new(StatusCode::CONFLICT, "GUEST_ALREADY_CLAIMED", false)
            }
            StorageError::InvalidConfirmation => Self::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "INVALID_CONFIRMATION",
                false,
            ),
            StorageError::PaymentRequired => {
                Self::new(StatusCode::PAYMENT_REQUIRED, "PAYMENT_REQUIRED", false)
            }
            StorageError::Gone(code) => Self::new(StatusCode::GONE, code, false),
            StorageError::Retryable(code) => Self::new(StatusCode::SERVICE_UNAVAILABLE, code, true),
            StorageError::Capacity => Self::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "ADMISSION_UNAVAILABLE",
                true,
            ),
            StorageError::Database(_) => {
                Self::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true)
            }
            StorageError::EvaluatorUnavailable => Self::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "EVALUATOR_UNAVAILABLE",
                true,
            ),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut response = (
            self.status,
            Json(json!({"error":{"code":self.code,"retryable":self.retryable}})),
        )
            .into_response();
        response
            .extensions_mut()
            .insert(ErrorCodeExtension(self.code));
        if self.status == StatusCode::UNAUTHORIZED {
            response
                .headers_mut()
                .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        if let Some(seconds) = self.retry_after_seconds
            && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, value);
        }
        response
    }
}
