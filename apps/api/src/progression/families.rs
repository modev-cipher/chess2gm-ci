use sqlx::PgConnection;

use super::{PROJECTION_VERSION, PublishedFirstOutcome};
use crate::storage::StorageError;

pub async fn apply(
    conn: &mut PgConnection,
    outcome: &PublishedFirstOutcome,
) -> Result<(), StorageError> {
    if outcome.decision == "NOT_ASSESSED" || outcome.analysis_origin == "RETROSPECTIVE" {
        return Ok(());
    }
    let exposure = match outcome.analysis_origin.as_str() {
        "FIRST_EXPOSURE" | "REPEAT_EXPOSURE" => outcome.analysis_origin.as_str(),
        _ => return Ok(()),
    };

    for f in &outcome.fault_families {
        let present = match f.status.as_str() {
            "PRESENT" => 1i64,
            "ABSENT" => 0i64,
            _ => continue, // NOT_ASSESSED adds to neither assessed_n nor present_n.
        };

        sqlx::query(
            "INSERT INTO c2gm.fault_family_metrics(
               principal_id, mode, drill, family, exposure, difficulty_band,
               projection_version, assessed_n, present_n
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, 1, $8)
             ON CONFLICT (
               principal_id, mode, drill, family, exposure, difficulty_band, projection_version
             ) DO UPDATE SET
               assessed_n = fault_family_metrics.assessed_n + 1,
               present_n = fault_family_metrics.present_n + EXCLUDED.present_n",
        )
        .bind(&outcome.principal_id)
        .bind(&outcome.mode)
        .bind(&outcome.drill)
        .bind(&f.family)
        .bind(exposure)
        .bind(outcome.difficulty_band)
        .bind(PROJECTION_VERSION)
        .bind(present)
        .execute(&mut *conn)
        .await?;
    }

    Ok(())
}
