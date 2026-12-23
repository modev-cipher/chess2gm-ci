use serde_json::json;
use sqlx::PgConnection;

use super::{PROJECTION_VERSION, PublishedFirstOutcome};
use crate::storage::StorageError;

pub async fn apply(
    conn: &mut PgConnection,
    outcome: &PublishedFirstOutcome,
) -> Result<(), StorageError> {
    if outcome.analysis_origin != "FIRST_EXPOSURE"
        || outcome.decision == "NOT_ASSESSED"
        || !outcome.counts_toward_mastery
    {
        return Ok(());
    }
    let Some(ref item_id) = outcome.item_id else {
        return Ok(());
    };
    let dec = match outcome.decision.as_str() {
        "FULL" | "PARTIAL" | "NOT_YET" => outcome.decision.as_str(),
        _ => return Ok(()),
    };
    let level_band = i32::from(outcome.difficulty_band).clamp(1, 10);
    let init = json!({
        "FULL": i64::from(dec == "FULL"),
        "PARTIAL": i64::from(dec == "PARTIAL"),
        "NOT_YET": i64::from(dec == "NOT_YET"),
    });

    sqlx::query(
        "INSERT INTO c2gm.item_statistics(item_id, level_band, projection_version, attempts, decision_counts)
         VALUES ($1, $2, $3, 1, $4)
         ON CONFLICT (item_id, level_band, projection_version) DO UPDATE SET
           attempts = item_statistics.attempts + 1,
           decision_counts = jsonb_build_object(
             'FULL', (item_statistics.decision_counts->>'FULL')::bigint + (EXCLUDED.decision_counts->>'FULL')::bigint,
             'PARTIAL', (item_statistics.decision_counts->>'PARTIAL')::bigint + (EXCLUDED.decision_counts->>'PARTIAL')::bigint,
             'NOT_YET', (item_statistics.decision_counts->>'NOT_YET')::bigint + (EXCLUDED.decision_counts->>'NOT_YET')::bigint
           )",
    )
    .bind(item_id)
    .bind(level_band)
    .bind(PROJECTION_VERSION)
    .bind(init)
    .execute(&mut *conn)
    .await?;

    Ok(())
}
