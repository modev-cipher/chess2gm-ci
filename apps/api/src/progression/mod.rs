pub mod consistency;
pub mod estimate;
pub mod evidence;
pub mod families;
pub mod items;
pub mod resolution;
pub mod schedule;

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Postgres, Row, Transaction};

use crate::storage::StorageError;

pub const PROJECTION_VERSION: &str = "proj-v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedFaultFamily {
    pub family: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct PublishedFirstOutcome {
    pub run_id: String,
    pub principal_id: String,
    pub mode: String,
    pub drill: String,
    pub analysis_origin: String,
    pub purpose: String,
    pub counts_toward_mastery: bool,
    pub exercise_version_id: Option<String>,
    pub item_id: Option<String>,
    pub skill: String,
    pub theme: String,
    pub depth: String,
    pub review_form: String,
    pub must_know: bool,
    pub difficulty_band: i16,
    pub truth_source_type: String,
    pub decision: String,
    pub justification: Option<String>,
    pub settings_version_id: String,
    pub fault_families: Vec<PublishedFaultFamily>,
    pub created_at_iso: String,
    pub kept_active: bool,
}

async fn schema_ready(conn: &mut PgConnection) -> Result<bool, StorageError> {
    Ok(sqlx::query_scalar(
        "SELECT pg_catalog.to_regclass('c2gm.progression_run_state') IS NOT NULL",
    )
    .fetch_one(conn)
    .await?)
}

/// Entry point #1 (`T-016-01`): records an unresolved first attempt before any outcome exists.
/// Does nothing while the run sits inside an open deferred-review block.
pub async fn on_first_attempt(conn: &mut PgConnection, run_id: &str) -> Result<(), StorageError> {
    if !schema_ready(conn).await? {
        return Ok(());
    }

    let row = sqlx::query(
        "SELECT r.principal_id::text, r.mode::text, r.drill,
                (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open,
                EXISTS(SELECT FROM c2gm.submissions s WHERE s.run_id = r.run_id AND s.attempt_index = 1) AS has_first
         FROM c2gm.runs r
         LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
         WHERE r.run_id = $1",
    )
    .bind(run_id)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(r) = row else {
        return Ok(());
    };
    let block_open: bool = r.get("block_open");
    let has_first: bool = r.get("has_first");
    if block_open || !has_first {
        return Ok(());
    }

    let principal_id: String = r.get("principal_id");
    let mode: String = r.get("mode");
    let drill: String = r.get("drill");

    let inserted = sqlx::query(
        "INSERT INTO c2gm.progression_run_state(
           run_id, principal_id, phase_state, counted_resolution, first_outcome_applied, projection_version
         ) VALUES ($1, $2, 'UNRESOLVED', false, false, $3)
         ON CONFLICT (run_id) DO NOTHING",
    )
    .bind(run_id)
    .bind(&principal_id)
    .bind(PROJECTION_VERSION)
    .execute(&mut *conn)
    .await?;

    if inserted.rows_affected() == 1 {
        resolution::bump_unresolved(conn, &principal_id, &mode, &drill, 1).await?;
    }
    Ok(())
}

/// Entry point #2 (`T-016-01`): applies run resolution and first-submission outcome if already available,
/// or moves the run to `assessment_pending` until a late outcome arrives.
pub async fn on_resolution(conn: &mut PgConnection, run_id: &str) -> Result<(), StorageError> {
    if !schema_ready(conn).await? {
        return Ok(());
    }

    let run_row = sqlx::query(
        "SELECT r.principal_id::text, r.mode::text, r.drill,
                (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open,
                res.outcome, res.initial_submission_id::text,
                EXISTS(
                  SELECT FROM c2gm.review_events re
                  WHERE re.run_id = r.run_id AND re.kind = 'BLIND_CHECK_CONFIRMED'
                ) AS blind_confirmed
         FROM c2gm.runs r
         JOIN c2gm.resolutions res USING(run_id)
         LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
         WHERE r.run_id = $1",
    )
    .bind(run_id)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(rr) = run_row else {
        return Ok(());
    };
    if rr.get::<bool, _>("block_open") {
        return Ok(());
    }

    let principal_id: String = rr.get("principal_id");
    let mode: String = rr.get("mode");
    let drill: String = rr.get("drill");
    let res_outcome: String = rr.get("outcome");
    let initial_sub: Option<String> = rr.get("initial_submission_id");
    let blind_confirmed: bool = rr.get("blind_confirmed");

    let prior: Option<(String, bool, bool)> = sqlx::query_as(
        "SELECT phase_state, counted_resolution, first_outcome_applied
         FROM c2gm.progression_run_state
         WHERE run_id = $1
         FOR UPDATE",
    )
    .bind(run_id)
    .fetch_optional(&mut *conn)
    .await?;

    if let Some((_, true, _)) = prior {
        return Ok(());
    }

    let was_unresolved = matches!(prior, Some((ref st, _, _)) if st == "UNRESOLVED");
    if was_unresolved {
        resolution::bump_unresolved(conn, &principal_id, &mode, &drill, -1).await?;
    }

    let Some(sub1_id) = initial_sub else {
        // No first commit: neither unresolved nor assessment_pending.
        resolution::bump_resolution_outcome(
            conn,
            &principal_id,
            &mode,
            &drill,
            &res_outcome,
            blind_confirmed,
            res_outcome == "GIVEN_UP",
        )
        .await?;
        sqlx::query(
            "INSERT INTO c2gm.progression_run_state(
               run_id, principal_id, phase_state, counted_resolution, first_outcome_applied, projection_version
             ) VALUES ($1, $2, 'APPLIED', true, false, $3)
             ON CONFLICT (run_id) DO UPDATE SET
               phase_state = 'APPLIED',
               counted_resolution = true,
               updated_at = clock_timestamp()",
        )
        .bind(run_id)
        .bind(&principal_id)
        .bind(PROJECTION_VERSION)
        .execute(&mut *conn)
        .await?;
        return Ok(());
    };

    resolution::bump_resolution_outcome(
        conn,
        &principal_id,
        &mode,
        &drill,
        &res_outcome,
        blind_confirmed,
        false,
    )
    .await?;

    if let Some(published) = load_published_first_outcome(conn, run_id, &sub1_id).await? {
        apply_published_first_outcome(conn, &published).await?;
        sqlx::query(
            "INSERT INTO c2gm.progression_run_state(
               run_id, principal_id, phase_state, counted_resolution, first_outcome_applied, projection_version
             ) VALUES ($1, $2, 'APPLIED', true, true, $3)
             ON CONFLICT (run_id) DO UPDATE SET
               phase_state = 'APPLIED',
               counted_resolution = true,
               first_outcome_applied = true,
               updated_at = clock_timestamp()",
        )
        .bind(run_id)
        .bind(&principal_id)
        .bind(PROJECTION_VERSION)
        .execute(&mut *conn)
        .await?;
    } else {
        resolution::bump_assessment_pending(conn, &principal_id, &mode, &drill, 1).await?;
        sqlx::query(
            "INSERT INTO c2gm.progression_run_state(
               run_id, principal_id, phase_state, counted_resolution, first_outcome_applied, projection_version
             ) VALUES ($1, $2, 'ASSESSMENT_PENDING', true, false, $3)
             ON CONFLICT (run_id) DO UPDATE SET
               phase_state = 'ASSESSMENT_PENDING',
               counted_resolution = true,
               first_outcome_applied = false,
               updated_at = clock_timestamp()",
        )
        .bind(run_id)
        .bind(&principal_id)
        .bind(PROJECTION_VERSION)
        .execute(&mut *conn)
        .await?;
    }

    Ok(())
}

/// Entry point #3 (`T-016-01`): publishes an entire closed block in `created_at` order.
/// Refuses with `BLOCK_NOT_CLOSED` if `closed_at` is null.
pub async fn publish_block(
    tx: &mut Transaction<'_, Postgres>,
    block_id: &str,
) -> Result<(), StorageError> {
    if !schema_ready(tx).await? {
        return Ok(());
    }

    let closed: Option<bool> = sqlx::query_scalar(
        "SELECT closed_at IS NOT NULL FROM c2gm.training_blocks WHERE block_id = $1 FOR UPDATE",
    )
    .bind(block_id)
    .fetch_optional(&mut **tx)
    .await?;

    match closed {
        None => return Err(StorageError::NotFound),
        Some(false) => return Err(StorageError::Invalid("BLOCK_NOT_CLOSED")),
        Some(true) => {}
    }

    let runs: Vec<(String, bool, bool)> = sqlx::query_as(
        "SELECT r.run_id::text,
                EXISTS(SELECT FROM c2gm.submissions s WHERE s.run_id = r.run_id AND s.attempt_index = 1) AS has_first,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS has_res
         FROM c2gm.runs r
         WHERE r.block_id = $1
         ORDER BY r.created_at ASC, r.run_id ASC",
    )
    .bind(block_id)
    .fetch_all(&mut **tx)
    .await?;

    for (run_id, has_first, has_res) in runs {
        if has_first {
            on_first_attempt(tx, &run_id).await?;
        }
        if has_res {
            on_resolution(tx, &run_id).await?;
        }
    }
    Ok(())
}

/// Entry point #4 (`T-016-01`): applies the first submission's outcome for a resolved run
/// that had previously moved to `assessment_pending`, idempotently once.
pub async fn on_late_outcome(conn: &mut PgConnection, run_id: &str) -> Result<(), StorageError> {
    if !schema_ready(conn).await? {
        return Ok(());
    }

    let state = sqlx::query(
        "SELECT st.principal_id::text, st.phase_state, st.first_outcome_applied,
                r.mode::text, r.drill,
                (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open,
                (SELECT s.submission_id::text FROM c2gm.submissions s WHERE s.run_id = r.run_id AND s.attempt_index = 1) AS sub1_id
         FROM c2gm.progression_run_state st
         JOIN c2gm.runs r ON r.run_id = st.run_id
         LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
         WHERE st.run_id = $1
         FOR UPDATE OF st",
    )
    .bind(run_id)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(row) = state else {
        return Ok(());
    };
    if row.get::<bool, _>("block_open")
        || row.get::<String, _>("phase_state") != "ASSESSMENT_PENDING"
        || row.get::<bool, _>("first_outcome_applied")
    {
        return Ok(());
    }
    let Some(sub1_id) = row.get::<Option<String>, _>("sub1_id") else {
        return Ok(());
    };
    let Some(published) = load_published_first_outcome(conn, run_id, &sub1_id).await? else {
        return Ok(());
    };

    let principal_id: String = row.get("principal_id");
    let mode: String = row.get("mode");
    let drill: String = row.get("drill");

    resolution::bump_assessment_pending(conn, &principal_id, &mode, &drill, -1).await?;
    apply_published_first_outcome(conn, &published).await?;
    sqlx::query(
        "UPDATE c2gm.progression_run_state
         SET phase_state = 'APPLIED',
             first_outcome_applied = true,
             updated_at = clock_timestamp()
         WHERE run_id = $1",
    )
    .bind(run_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Full rebuild from `c2gm.published_outcomes`, `c2gm.resolutions`, and accepted first submissions outside open blocks.
pub async fn rebuild(tx: &mut Transaction<'_, Postgres>) -> Result<(), StorageError> {
    if !schema_ready(tx).await? {
        return Ok(());
    }

    sqlx::query(
        "TRUNCATE c2gm.progression_run_state,
                  c2gm.evidence_projection,
                  c2gm.resolution_metrics,
                  c2gm.fault_family_metrics,
                  c2gm.review_schedule,
                  c2gm.item_statistics",
    )
    .execute(&mut **tx)
    .await?;

    let runs: Vec<(String, bool, bool)> = sqlx::query_as(
        "SELECT r.run_id::text,
                EXISTS(SELECT FROM c2gm.submissions s WHERE s.run_id = r.run_id AND s.attempt_index = 1) AS has_first,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS has_res
         FROM c2gm.runs r
         LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
         WHERE r.block_id IS NULL OR b.closed_at IS NOT NULL
         ORDER BY r.created_at ASC, r.run_id ASC",
    )
    .fetch_all(&mut **tx)
    .await?;

    for (run_id, has_first, has_res) in runs {
        if has_first {
            on_first_attempt(tx, &run_id).await?;
        }
        if has_res {
            on_resolution(tx, &run_id).await?;
        }
    }
    Ok(())
}

async fn load_published_first_outcome(
    conn: &mut PgConnection,
    run_id: &str,
    sub1_id: &str,
) -> Result<Option<PublishedFirstOutcome>, StorageError> {
    let row = sqlx::query(
        "SELECT po.run_id::text,
                po.principal_id::text,
                r.mode::text,
                r.drill,
                r.analysis_origin,
                po.purpose,
                po.counts_toward_mastery,
                po.exercise_version_id::text,
                ev.item_id::text,
                COALESCE(ev.skill, 'CALCULATION') AS skill,
                COALESCE(ev.theme::text, 'unassigned') AS theme,
                COALESCE(ev.depth, 'DECISION') AS depth,
                COALESCE(ev.review_form, 'SAME_THEME') AS review_form,
                COALESCE(ev.must_know, false) AS must_know,
                COALESCE(ev.difficulty_band, 3)::smallint AS difficulty_band,
                po.truth_source_type,
                po.decision,
                po.justification,
                po.settings_version_id::text,
                po.fault_families,
                to_char(po.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at_iso,
                (ev.item_id IS NOT NULL AND EXISTS(
                  SELECT FROM c2gm.kept_positions kp
                  WHERE kp.principal_id IN (SELECT c2gm.principal_scope(po.principal_id))
                    AND kp.item_id = ev.item_id
                    AND kp.removed_at IS NULL
                )) AS kept_active
         FROM c2gm.published_outcomes po
         JOIN c2gm.runs r ON r.run_id = po.run_id
         LEFT JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = po.exercise_version_id
         WHERE po.run_id = $1 AND po.submission_id = $2",
    )
    .bind(run_id)
    .bind(sub1_id)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };

    let families: Vec<PublishedFaultFamily> =
        serde_json::from_value(r.get::<serde_json::Value, _>("fault_families")).unwrap_or_default();

    Ok(Some(PublishedFirstOutcome {
        run_id: r.get("run_id"),
        principal_id: r.get("principal_id"),
        mode: r.get("mode"),
        drill: r.get("drill"),
        analysis_origin: r.get("analysis_origin"),
        purpose: r.get("purpose"),
        counts_toward_mastery: r.get("counts_toward_mastery"),
        exercise_version_id: r.get("exercise_version_id"),
        item_id: r.get("item_id"),
        skill: r.get("skill"),
        theme: r.get("theme"),
        depth: r.get("depth"),
        review_form: r.get("review_form"),
        must_know: r.get("must_know"),
        difficulty_band: r.get("difficulty_band"),
        truth_source_type: r.get("truth_source_type"),
        decision: r.get("decision"),
        justification: r.get("justification"),
        settings_version_id: r.get("settings_version_id"),
        fault_families: families,
        created_at_iso: r.get("created_at_iso"),
        kept_active: r.get("kept_active"),
    }))
}

async fn apply_published_first_outcome(
    conn: &mut PgConnection,
    published: &PublishedFirstOutcome,
) -> Result<(), StorageError> {
    evidence::apply(conn, published).await?;
    resolution::apply_outcome(conn, published).await?;
    families::apply(conn, published).await?;
    schedule::apply(conn, published).await?;
    items::apply(conn, published).await?;
    Ok(())
}
