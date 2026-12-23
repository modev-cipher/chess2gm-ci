use sqlx::PgConnection;

use super::{PROJECTION_VERSION, PublishedFirstOutcome};
use crate::storage::StorageError;

async fn ensure_row(
    conn: &mut PgConnection,
    principal_id: &str,
    mode: &str,
    drill: &str,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO c2gm.resolution_metrics(principal_id, mode, drill, projection_version)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (principal_id, mode, drill, projection_version) DO NOTHING",
    )
    .bind(principal_id)
    .bind(mode)
    .bind(drill)
    .bind(PROJECTION_VERSION)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn bump_unresolved(
    conn: &mut PgConnection,
    principal_id: &str,
    mode: &str,
    drill: &str,
    delta: i64,
) -> Result<(), StorageError> {
    ensure_row(conn, principal_id, mode, drill).await?;
    sqlx::query(
        "UPDATE c2gm.resolution_metrics
         SET unresolved = GREATEST(0, unresolved + $5)
         WHERE principal_id = $1 AND mode = $2 AND drill = $3 AND projection_version = $4",
    )
    .bind(principal_id)
    .bind(mode)
    .bind(drill)
    .bind(PROJECTION_VERSION)
    .bind(delta)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn bump_assessment_pending(
    conn: &mut PgConnection,
    principal_id: &str,
    mode: &str,
    drill: &str,
    delta: i64,
) -> Result<(), StorageError> {
    ensure_row(conn, principal_id, mode, drill).await?;
    sqlx::query(
        "UPDATE c2gm.resolution_metrics
         SET assessment_pending = GREATEST(0, assessment_pending + $5)
         WHERE principal_id = $1 AND mode = $2 AND drill = $3 AND projection_version = $4",
    )
    .bind(principal_id)
    .bind(mode)
    .bind(drill)
    .bind(PROJECTION_VERSION)
    .bind(delta)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn bump_resolution_outcome(
    conn: &mut PgConnection,
    principal_id: &str,
    mode: &str,
    drill: &str,
    outcome: &str,
    blind_confirmed: bool,
    no_first_submission: bool,
) -> Result<(), StorageError> {
    ensure_row(conn, principal_id, mode, drill).await?;
    let mut unassisted = 0i64;
    let mut blind_check = 0i64;
    let mut assisted = 0i64;
    let mut closed_uncorrected = 0i64;
    let mut given_up = 0i64;
    let mut abandoned = 0i64;
    let skipped = i64::from(no_first_submission);

    match outcome {
        "UNASSISTED_CORRECTION" => {
            if blind_confirmed {
                blind_check = 1;
            } else {
                unassisted = 1;
            }
        }
        "ASSISTED_CORRECTION" => assisted = 1,
        "CLOSED_WITHOUT_CORRECTION" => closed_uncorrected = 1,
        "GIVEN_UP" => given_up = 1,
        "ABANDONED" => abandoned = 1,
        _ => {}
    }

    sqlx::query(
        "UPDATE c2gm.resolution_metrics
         SET unassisted_corrections = unassisted_corrections + $5,
             corrected_at_blind_check = corrected_at_blind_check + $6,
             assisted_corrections = assisted_corrections + $7,
             closed_without_correction = closed_without_correction + $8,
             given_up = given_up + $9,
             abandoned = abandoned + $10,
             skipped = skipped + $11
         WHERE principal_id = $1 AND mode = $2 AND drill = $3 AND projection_version = $4",
    )
    .bind(principal_id)
    .bind(mode)
    .bind(drill)
    .bind(PROJECTION_VERSION)
    .bind(unassisted)
    .bind(blind_check)
    .bind(assisted)
    .bind(closed_uncorrected)
    .bind(given_up)
    .bind(abandoned)
    .bind(skipped)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn apply_outcome(
    conn: &mut PgConnection,
    outcome: &PublishedFirstOutcome,
) -> Result<(), StorageError> {
    if outcome.decision == "NOT_ASSESSED" {
        return Ok(());
    }
    ensure_row(conn, &outcome.principal_id, &outcome.mode, &outcome.drill).await?;
    let flawed =
        outcome.decision != "FULL" || outcome.fault_families.iter().any(|f| f.status == "PRESENT");
    sqlx::query(
        "UPDATE c2gm.resolution_metrics
         SET assessed_first_attempts = assessed_first_attempts + 1,
             initially_flawed = initially_flawed + $5
         WHERE principal_id = $1 AND mode = $2 AND drill = $3 AND projection_version = $4",
    )
    .bind(&outcome.principal_id)
    .bind(&outcome.mode)
    .bind(&outcome.drill)
    .bind(PROJECTION_VERSION)
    .bind(i64::from(flawed))
    .execute(&mut *conn)
    .await?;
    Ok(())
}
