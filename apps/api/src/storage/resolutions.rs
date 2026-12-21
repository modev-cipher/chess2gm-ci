use sqlx::{Postgres, Transaction, types::Json};

use super::{StorageError, outcomes::record_rubric_outcomes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionOutcome {
    InitialSuccess,
    InitialAssistedSuccess,
    UnassistedCorrection,
    AssistedCorrection,
    GivenUp,
    ClosedWithoutCorrection,
    ClosedNotAssessed,
    Abandoned,
}

impl ResolutionOutcome {
    fn code(self) -> &'static str {
        match self {
            Self::InitialSuccess => "INITIAL_SUCCESS",
            Self::InitialAssistedSuccess => "INITIAL_ASSISTED_SUCCESS",
            Self::UnassistedCorrection => "UNASSISTED_CORRECTION",
            Self::AssistedCorrection => "ASSISTED_CORRECTION",
            Self::GivenUp => "GIVEN_UP",
            Self::ClosedWithoutCorrection => "CLOSED_WITHOUT_CORRECTION",
            Self::ClosedNotAssessed => "CLOSED_NOT_ASSESSED",
            Self::Abandoned => "ABANDONED",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ResolutionVerification<'a> {
    Submission { audit_id: &'a str },
    Challenges { challenge_ids: &'a [String] },
    GiveUp,
    ReviewPolicy { audit_id: Option<&'a str> },
    Expiry,
}

#[derive(Debug)]
pub struct ResolutionInput<'a> {
    pub run_id: &'a str,
    pub initial_submission_id: Option<&'a str>,
    pub initial_audit_id: Option<&'a str>,
    pub final_submission_id: Option<&'a str>,
    pub outcome: ResolutionOutcome,
    pub verification: ResolutionVerification<'a>,
}

pub async fn insert_resolution(
    transaction: &mut Transaction<'_, Postgres>,
    resolution: &ResolutionInput<'_>,
) -> Result<(), StorageError> {
    let (kind, final_audit, challenges): (&str, Option<&str>, &[String]) = match resolution
        .verification
    {
        ResolutionVerification::Submission { audit_id } => ("SUBMISSION", Some(audit_id), &[]),
        ResolutionVerification::Challenges { challenge_ids } => ("CHALLENGES", None, challenge_ids),
        ResolutionVerification::GiveUp => ("GIVE_UP", None, &[]),
        ResolutionVerification::ReviewPolicy { audit_id } => ("REVIEW_POLICY", audit_id, &[]),
        ResolutionVerification::Expiry => ("EXPIRY", None, &[]),
    };
    sqlx::query(
        "INSERT INTO c2gm.resolutions(
             run_id,initial_submission_id,initial_audit_id,final_submission_id,outcome,
             verification_kind,final_audit_id,challenge_ids
         ) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(resolution.run_id)
    .bind(resolution.initial_submission_id)
    .bind(resolution.initial_audit_id)
    .bind(resolution.final_submission_id)
    .bind(resolution.outcome.code())
    .bind(kind)
    .bind(final_audit)
    .bind(Json(challenges))
    .execute(&mut **transaction)
    .await
    .map_err(classify_resolution_error)?;
    sqlx::query("UPDATE c2gm.runs SET state='RESOLVED',revision=revision+1 WHERE run_id=$1")
        .bind(resolution.run_id)
        .execute(&mut **transaction)
        .await?;
    record_rubric_outcomes(transaction, resolution.run_id, None, None).await?;
    crate::activity::record_run_resolution(transaction, resolution.run_id).await?;
    crate::progression::on_resolution(transaction, resolution.run_id).await?;
    Ok(())
}

fn classify_resolution_error(error: sqlx::Error) -> StorageError {
    match error
        .as_database_error()
        .and_then(|error| error.code())
        .as_deref()
    {
        Some("23505") => StorageError::Conflict,
        Some("23503" | "23514") => StorageError::Invalid("INVALID_RESOLUTION"),
        _ => StorageError::Database(error),
    }
}
