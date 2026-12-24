use chess2gm_contracts::{
    evidence::GradeV2,
    exercise::TruthSourceType,
    outcome::{FaultFamilyOutcome, FaultFamilyStatus, OutcomeLevel, OutcomeRecord},
    views::RunContext,
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, types::Json};

use super::StorageError;
use crate::settings;

macro_rules! eligible_query {
    ($prefix:literal, $suffix:literal) => {
        concat!(
            $prefix,
            "((c.baseline_id IS NOT NULL AND c.grade IS NOT NULL AND c.decision IN ('FULL','PARTIAL','NOT_YET'))
             OR (c.baseline_id IS NULL AND NOT c.has_live_job AND (c.resolved OR c.recovery_count >= $1::bigint)))",
            $suffix
        )
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ResponseTiming {
    pub client_response_ms: i64,
    pub server_interval_ms: Option<i64>,
    pub response_time_usable: bool,
}

pub async fn record_outcome(
    connection: &mut PgConnection,
    audit_id: Option<&str>,
    outcome: &OutcomeRecord,
) -> Result<(), StorageError> {
    record_outcome_with_timing(connection, audit_id, outcome, None).await
}

pub(crate) async fn record_outcome_with_timing(
    connection: &mut PgConnection,
    audit_id: Option<&str>,
    outcome: &OutcomeRecord,
    timing: Option<ResponseTiming>,
) -> Result<(), StorageError> {
    outcome
        .validate_fault_families()
        .map_err(StorageError::Invalid)?;
    let (client_ms, server_ms, usable) = match timing {
        Some(t) => (
            Some(t.client_response_ms),
            t.server_interval_ms,
            Some(t.response_time_usable),
        ),
        None => (None, None, None),
    };
    let written = sqlx::query(
        "INSERT INTO c2gm.outcome_records(
             submission_id,run_id,principal_id,audit_id,decision,justification,truth_source_type,
             purpose,review_policy,counts_toward_mastery,exercise_version_id,settings_version_id,
             manifest_sha256,fault_families,client_response_ms,server_interval_ms,response_time_usable
         )
         SELECT s.submission_id,s.run_id,s.principal_id,$2,data->>'decision',data->>'justification',
                data->>'truthSourceType',data->'runContext'->>'purpose',
                data->'runContext'->>'effectiveReviewPolicy',(data->'runContext'->>'countsTowardMastery')::boolean,
                data->>'exerciseVersionId',data->>'settingsVersionId',data->>'evaluatorManifestSha256',
                data->'faultFamilies',$4,$5,$6
         FROM c2gm.submissions s CROSS JOIN (SELECT $3::jsonb AS data) record
         WHERE s.submission_id=$1",
    )
    .bind(&outcome.submission_id)
    .bind(audit_id)
    .bind(Json(outcome))
    .bind(client_ms)
    .bind(server_ms)
    .bind(usable)
    .execute(&mut *connection)
    .await?;
    if written.rows_affected() == 0 {
        return Err(StorageError::NotFound);
    }
    let meta: Option<(String, i32)> = sqlx::query_as(
        "SELECT run_id::text, attempt_index FROM c2gm.submissions WHERE submission_id = $1",
    )
    .bind(&outcome.submission_id)
    .fetch_optional(&mut *connection)
    .await?;
    if let Some((run_id, attempt_index)) = meta
        && attempt_index == 1
    {
        crate::progression::on_late_outcome(connection, &run_id).await?;
    }
    Ok(())
}

pub(crate) async fn runs_requiring_reconciliation(
    pool: &PgPool,
    recovery_limit: u32,
    limit: i64,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(eligible_query!(
        "SELECT legacy.run_id::text FROM c2gm.recoverable_audit_runs legacy
         JOIN c2gm.runs r USING(run_id) WHERE r.review_policy IS NULL
         UNION SELECT run_id::text FROM c2gm.staged_review_evidence
         WHERE state='AUDITING' AND NOT blind_pending AND pending_audit_state IS DISTINCT FROM 'AUDITING'
         UNION SELECT r.run_id::text FROM c2gm.runs r
         JOIN c2gm.submissions s ON s.run_id = r.run_id AND s.attempt_index = 1
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = r.exercise_version_id
         WHERE pg_catalog.to_jsonb(r)->>'purpose' = 'BENCHMARK'
           AND COALESCE(ev.truth_source_type, 'RUBRIC') = 'RUBRIC'
           AND NOT EXISTS(SELECT FROM c2gm.resolutions x WHERE x.run_id = r.run_id)
           AND NOT EXISTS(
             SELECT FROM c2gm.audit_jobs j
             WHERE j.submission_id = s.submission_id AND j.state IN ('QUEUED', 'RUNNING')
           )
         UNION SELECT c.run_id FROM c2gm.rubric_outcome_candidates c WHERE ",
        " ORDER BY 1 LIMIT $2"
    ))
    .bind(i64::from(recovery_limit))
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub(crate) async fn record_rubric_outcomes(
    connection: &mut PgConnection,
    run_id: &str,
    submission: Option<&str>,
    recovery_limit: Option<u32>,
) -> Result<bool, sqlx::Error> {
    let candidates: Vec<PendingOutcome> = sqlx::query_as(eligible_query!(
        "SELECT submission_id,manifest_sha256,exercise_version_id,run_context,
                baseline_id,grade,decision,baseline_evidence,limited_evidence
         FROM c2gm.rubric_outcome_candidates c
         WHERE ",
        " AND c.run_id=$2 AND ($3::text IS NULL OR c.submission_id=$3)
         ORDER BY c.submission_id"
    ))
    .bind(recovery_limit.map(i64::from))
    .bind(run_id)
    .bind(submission)
    .fetch_all(&mut *connection)
    .await?;
    if candidates.is_empty() {
        return Ok(false);
    }
    let settings = settings::current(connection).await?;
    for candidate in candidates {
        let record = candidate.record(&settings)?;
        record_outcome(connection, candidate.baseline_id.as_deref(), &record)
            .await
            .map_err(|error| match error {
                StorageError::Database(error) => error,
                _ => sqlx::Error::Protocol(error.to_string()),
            })?;
    }
    Ok(true)
}

#[derive(sqlx::FromRow)]
struct PendingOutcome {
    submission_id: String,
    manifest_sha256: String,
    exercise_version_id: String,
    run_context: Json<RunContext>,
    baseline_id: Option<String>,
    grade: Option<Json<GradeV2>>,
    decision: Option<String>,
    baseline_evidence: Option<Value>,
    limited_evidence: Option<Value>,
}

impl PendingOutcome {
    fn record(&self, settings: &settings::SettingsVersion) -> Result<OutcomeRecord, sqlx::Error> {
        let (decision, justification, evidence) = if let Some(grade) = &self.grade {
            let decision = match self.decision.as_deref() {
                Some("FULL") => OutcomeLevel::Full,
                Some("PARTIAL") => OutcomeLevel::Partial,
                Some("NOT_YET") => OutcomeLevel::NotYet,
                _ => {
                    return Err(sqlx::Error::Protocol(
                        "Invalid baseline decision evidence".into(),
                    ));
                }
            };
            (
                decision,
                justification(&grade.0, &settings.settings)?,
                self.baseline_evidence.as_ref(),
            )
        } else {
            (
                OutcomeLevel::NotAssessed,
                OutcomeLevel::NotAssessed,
                self.limited_evidence.as_ref(),
            )
        };
        let mut fault_families = Vec::new();
        if let Some(families) = evidence.and_then(|evidence| evidence["familyResults"].as_object())
        {
            for (family, status) in families {
                let status = if decision == OutcomeLevel::NotAssessed {
                    FaultFamilyStatus::NotAssessed
                } else {
                    serde_json::from_value(status.clone()).map_err(|_| {
                        sqlx::Error::Protocol("Invalid baseline fault family".into())
                    })?
                };
                fault_families.push(FaultFamilyOutcome {
                    family: family.clone(),
                    status,
                });
            }
        }
        Ok(OutcomeRecord {
            submission_id: self.submission_id.clone(),
            decision,
            justification: Some(justification),
            truth_source_type: TruthSourceType::Rubric,
            run_context: self.run_context.0.clone(),
            exercise_version_id: Some(self.exercise_version_id.clone()),
            settings_version_id: settings.settings_version_id.clone(),
            evaluator_manifest_sha256: self.manifest_sha256.clone(),
            fault_families,
        })
    }
}

fn justification(grade: &GradeV2, settings: &Value) -> Result<OutcomeLevel, sqlx::Error> {
    let invalid = || sqlx::Error::Protocol("Invalid rubric justification settings or grade".into());
    let full = settings["justificationFullAt"]
        .as_f64()
        .ok_or_else(invalid)?;
    let partial = settings["justificationPartialAt"]
        .as_f64()
        .ok_or_else(invalid)?;
    if !(0.0 < partial && partial <= full && full <= 1.0) || grade.validate().is_err() {
        return Err(invalid());
    }
    let share = grade.base_points / grade.max_base_points;
    Ok(if share >= full {
        OutcomeLevel::Full
    } else if share >= partial {
        OutcomeLevel::Partial
    } else {
        OutcomeLevel::NotYet
    })
}
