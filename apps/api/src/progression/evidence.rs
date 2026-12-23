use serde_json::json;
use sqlx::PgConnection;

use super::{PROJECTION_VERSION, PublishedFirstOutcome};
use crate::storage::StorageError;

pub async fn apply(
    conn: &mut PgConnection,
    outcome: &PublishedFirstOutcome,
) -> Result<(), StorageError> {
    // T-016-01: RETROSPECTIVE outcomes are excluded from evidence_projection.
    if outcome.analysis_origin == "RETROSPECTIVE" {
        return Ok(());
    }
    let exposure = match outcome.analysis_origin.as_str() {
        "FIRST_EXPOSURE" | "REPEAT_EXPOSURE" => outcome.analysis_origin.as_str(),
        _ => return Ok(()),
    };

    let not_assessed = outcome.decision == "NOT_ASSESSED";
    let dec_key =
        if !not_assessed && matches!(outcome.decision.as_str(), "FULL" | "PARTIAL" | "NOT_YET") {
            Some(outcome.decision.as_str())
        } else {
            None
        };
    let just_key = if !not_assessed {
        outcome
            .justification
            .as_deref()
            .filter(|j| matches!(*j, "FULL" | "PARTIAL" | "NOT_YET"))
    } else {
        None
    };

    let init_dec = json!({
        "FULL": i64::from(dec_key == Some("FULL")),
        "PARTIAL": i64::from(dec_key == Some("PARTIAL")),
        "NOT_YET": i64::from(dec_key == Some("NOT_YET")),
    });
    let init_just = json!({
        "FULL": i64::from(just_key == Some("FULL")),
        "PARTIAL": i64::from(just_key == Some("PARTIAL")),
        "NOT_YET": i64::from(just_key == Some("NOT_YET")),
    });

    sqlx::query(
        "INSERT INTO c2gm.evidence_projection(
           principal_id, mode, skill, theme, depth, purpose, truth_source_type,
           exposure, difficulty_band, projection_version,
           n, decision_counts, justification_counts, not_assessed_n, last_outcome_at
         ) VALUES (
           $1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
           1, $11, $12, $13, $14::timestamptz
         )
         ON CONFLICT (
           principal_id, mode, skill, theme, depth, purpose,
           truth_source_type, exposure, difficulty_band, projection_version
         ) DO UPDATE SET
           n = evidence_projection.n + 1,
           not_assessed_n = evidence_projection.not_assessed_n + EXCLUDED.not_assessed_n,
           decision_counts = jsonb_build_object(
             'FULL', (evidence_projection.decision_counts->>'FULL')::bigint + (EXCLUDED.decision_counts->>'FULL')::bigint,
             'PARTIAL', (evidence_projection.decision_counts->>'PARTIAL')::bigint + (EXCLUDED.decision_counts->>'PARTIAL')::bigint,
             'NOT_YET', (evidence_projection.decision_counts->>'NOT_YET')::bigint + (EXCLUDED.decision_counts->>'NOT_YET')::bigint
           ),
           justification_counts = jsonb_build_object(
             'FULL', (evidence_projection.justification_counts->>'FULL')::bigint + (EXCLUDED.justification_counts->>'FULL')::bigint,
             'PARTIAL', (evidence_projection.justification_counts->>'PARTIAL')::bigint + (EXCLUDED.justification_counts->>'PARTIAL')::bigint,
             'NOT_YET', (evidence_projection.justification_counts->>'NOT_YET')::bigint + (EXCLUDED.justification_counts->>'NOT_YET')::bigint
           ),
           last_outcome_at = GREATEST(COALESCE(evidence_projection.last_outcome_at, '-infinity'::timestamptz), EXCLUDED.last_outcome_at)",
    )
    .bind(&outcome.principal_id)
    .bind(&outcome.mode)
    .bind(&outcome.skill)
    .bind(&outcome.theme)
    .bind(&outcome.depth)
    .bind(&outcome.purpose)
    .bind(&outcome.truth_source_type)
    .bind(exposure)
    .bind(outcome.difficulty_band)
    .bind(PROJECTION_VERSION)
    .bind(init_dec)
    .bind(init_just)
    .bind(i64::from(not_assessed))
    .bind(&outcome.created_at_iso)
    .execute(&mut *conn)
    .await?;

    Ok(())
}
