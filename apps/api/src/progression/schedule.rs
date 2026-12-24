use chess2gm_contracts::progression::DueReviewView;
use sqlx::{PgConnection, PgPool, Row};

use super::PublishedFirstOutcome;
use crate::{
    billing::entitlements::{PlanTier, read_effective_tier_for_principal},
    settings,
    storage::{StorageError, exposures::is_unseen},
};

pub async fn apply(
    conn: &mut PgConnection,
    outcome: &PublishedFirstOutcome,
) -> Result<(), StorageError> {
    if matches!(outcome.purpose.as_str(), "BENCHMARK" | "CALIBRATION")
        || !outcome.counts_toward_mastery
        || outcome.decision == "NOT_ASSESSED"
    {
        return Ok(());
    }
    let Some(ref item_id) = outcome.item_id else {
        return Ok(());
    };

    let sv_row =
        sqlx::query("SELECT settings FROM c2gm.settings_versions WHERE settings_version_id = $1")
            .bind(&outcome.settings_version_id)
            .fetch_optional(&mut *conn)
            .await?;
    let spec: settings::SettingsSpec = sv_row
        .and_then(|r| serde_json::from_value(r.get("settings")).ok())
        .unwrap_or_default();
    let gaps = if spec.review_gaps.is_empty() {
        vec![1, 3, 7, 14, 30]
    } else {
        spec.review_gaps
    };

    let exact_same_item =
        outcome.kept_active || outcome.review_form == "EXACT_POSITION" || outcome.must_know;
    let passed = outcome.decision == "FULL";

    let max_idx = i32::try_from(gaps.len().saturating_sub(1)).unwrap_or(0);
    if exact_same_item {
        let existing_idx: Option<(String, i32)> = sqlx::query_as(
            "SELECT kind, interval_index
             FROM c2gm.review_schedule
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND item_id = $2
               AND theme = $3
               AND kind IN ('RETENTION', 'MAINTENANCE')
             ORDER BY interval_index DESC
             LIMIT 1",
        )
        .bind(&outcome.principal_id)
        .bind(item_id)
        .bind(&outcome.theme)
        .fetch_optional(&mut *conn)
        .await?;

        let (next_idx, next_kind) = match existing_idx {
            Some((_k, idx)) if passed => {
                let ni = idx.saturating_add(1).clamp(0, max_idx);
                let kind = if ni >= 2 { "MAINTENANCE" } else { "RETENTION" };
                (ni, kind)
            }
            _ => (0, "RETENTION"),
        };
        let gap_days = gaps
            .get(next_idx as usize)
            .copied()
            .and_then(|g| i32::try_from(g).ok())
            .unwrap_or(1)
            .max(1);

        sqlx::query(
            "DELETE FROM c2gm.review_schedule
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND item_id = $2
               AND theme = $3
               AND kind IN ('RETENTION', 'MAINTENANCE')",
        )
        .bind(&outcome.principal_id)
        .bind(item_id)
        .bind(&outcome.theme)
        .execute(&mut *conn)
        .await?;

        sqlx::query(
            "INSERT INTO c2gm.review_schedule(
               principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
             ) VALUES (
               $1, $2, $3, $4, $5::timestamptz + make_interval(days => $6), $7, $8, $5::timestamptz
             )",
        )
        .bind(&outcome.principal_id)
        .bind(item_id)
        .bind(&outcome.theme)
        .bind(next_kind)
        .bind(&outcome.created_at_iso)
        .bind(gap_days)
        .bind(next_idx)
        .bind(&outcome.settings_version_id)
        .execute(&mut *conn)
        .await?;
    } else {
        // Same theme transfer review (unseen item selected when served, never repeating missed item).
        let existing_idx: Option<i32> = sqlx::query_scalar(
            "SELECT interval_index
             FROM c2gm.review_schedule
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND item_id = $2
               AND theme = $3
               AND kind = 'TRANSFER'
             ORDER BY interval_index DESC
             LIMIT 1",
        )
        .bind(&outcome.principal_id)
        .bind(item_id)
        .bind(&outcome.theme)
        .fetch_optional(&mut *conn)
        .await?;

        let next_idx = match existing_idx {
            Some(idx) if passed => idx.saturating_add(1).clamp(0, max_idx),
            _ => 0,
        };
        let gap_days = gaps
            .get(next_idx as usize)
            .copied()
            .and_then(|g| i32::try_from(g).ok())
            .unwrap_or(1)
            .max(1);

        sqlx::query(
            "DELETE FROM c2gm.review_schedule
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND item_id = $2
               AND theme = $3
               AND kind = 'TRANSFER'",
        )
        .bind(&outcome.principal_id)
        .bind(item_id)
        .bind(&outcome.theme)
        .execute(&mut *conn)
        .await?;

        sqlx::query(
            "INSERT INTO c2gm.review_schedule(
               principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
             ) VALUES (
               $1, $2, $3, 'TRANSFER', $4::timestamptz + make_interval(days => $5), $6, $7, $4::timestamptz
             )
             ON CONFLICT (principal_id, item_id, theme, kind) DO UPDATE SET
               due_at = EXCLUDED.due_at,
               interval_index = EXCLUDED.interval_index,
               settings_version_id = EXCLUDED.settings_version_id,
               last_outcome_at = EXCLUDED.last_outcome_at",
        )
        .bind(&outcome.principal_id)
        .bind(item_id)
        .bind(&outcome.theme)
        .bind(&outcome.created_at_iso)
        .bind(gap_days)
        .bind(next_idx)
        .bind(&outcome.settings_version_id)
        .execute(&mut *conn)
        .await?;
    }

    Ok(())
}

/// Immediately creates/promotes a RETENTION schedule entry when a player keeps a resolved position (`T-016-08`).
pub async fn schedule_kept_item(
    conn: &mut PgConnection,
    principal_id: &str,
    item_id: &str,
    theme: &str,
) -> Result<(), StorageError> {
    let sv = settings::current(conn).await?;
    let spec: settings::SettingsSpec = serde_json::from_value(sv.settings).unwrap_or_default();
    let gap_days = i32::try_from(*spec.review_gaps.first().unwrap_or(&1))
        .unwrap_or(1)
        .max(1);

    sqlx::query(
        "DELETE FROM c2gm.review_schedule
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND item_id = $2
           AND theme = $3
           AND kind = 'TRANSFER'",
    )
    .bind(principal_id)
    .bind(item_id)
    .bind(theme)
    .execute(&mut *conn)
    .await?;

    let existing_retention: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.review_schedule
           WHERE principal_id IN (SELECT c2gm.principal_scope($1))
             AND item_id = $2
             AND theme = $3
             AND kind IN ('RETENTION', 'MAINTENANCE')
         )",
    )
    .bind(principal_id)
    .bind(item_id)
    .bind(theme)
    .fetch_one(&mut *conn)
    .await?;
    if existing_retention {
        return Ok(());
    }

    sqlx::query(
        "INSERT INTO c2gm.review_schedule(
           principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
         ) VALUES (
           $1, $2, $3, 'RETENTION', clock_timestamp() + make_interval(days => $4), 0, $5, clock_timestamp()
         )
         ON CONFLICT (principal_id, item_id, theme, kind) DO NOTHING",
    )
    .bind(principal_id)
    .bind(item_id)
    .bind(theme)
    .bind(gap_days)
    .bind(&sv.settings_version_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Lists due reviews grouped into `RETENTION`, `TRANSFER`, `MAINTENANCE` across `principal_scope`.
/// Never reveals a theme label on a TRANSFER review (`T-016-04` Do not), and checks availability & `is_unseen`.
pub async fn due_reviews_for_scope(
    pool: &PgPool,
    principal_id: &str,
) -> Result<DueReviewsGrouped, StorageError> {
    let mut conn = pool.acquire().await?;
    let (tier, _, _, _) = read_effective_tier_for_principal(&mut conn, principal_id).await?;
    let include_pro = tier == PlanTier::Pro;
    let rows = sqlx::query(
        "SELECT rs.item_id::text, rs.theme::text, rs.kind,
                to_char(rs.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at,
                rs.interval_index, rs.settings_version_id::text
         FROM c2gm.review_schedule rs
         WHERE rs.principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY rs.due_at ASC, rs.item_id ASC",
    )
    .bind(principal_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut out = DueReviewsGrouped::default();
    for r in rows {
        let item_id: String = r.get("item_id");
        let theme: String = r.get("theme");
        let kind: String = r.get("kind");
        let due_at: String = r.get("due_at");
        let interval_index: i32 = r.get("interval_index");
        let settings_version_id: String = r.get("settings_version_id");

        match kind.as_str() {
            "RETENTION" | "MAINTENANCE" => {
                // Current version of the same item must be VALIDATED, visible to this scope,
                // and entitled for the player's current tier.
                let access_tier: Option<String> = sqlx::query_scalar(
                    "SELECT i.access_tier
                     FROM c2gm.current_exercise_versions cv
                     JOIN c2gm.items i USING(item_id)
                     WHERE cv.item_id = $1
                       AND cv.status = 'VALIDATED'
                       AND i.pool = 'TRAINING'
                       AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
                       AND (i.owner_principal_id IS NULL
                            OR i.owner_principal_id IN (SELECT c2gm.principal_scope($2)))",
                )
                .bind(&item_id)
                .bind(principal_id)
                .fetch_optional(&mut *conn)
                .await?;
                let (is_valid, unavailable_reason) = match access_tier.as_deref() {
                    None => (false, Some("ITEM_WITHDRAWN".to_owned())),
                    Some("PRO") if !include_pro => (false, Some("PRO_REQUIRED".to_owned())),
                    Some(_) => (true, None),
                };
                let view = DueReviewView {
                    item_id: if is_valid { Some(item_id) } else { None },
                    kind: kind.clone(),
                    due_at,
                    interval_index,
                    available: is_valid,
                    unavailable_reason,
                    settings_version_id,
                };
                if kind == "RETENTION" {
                    out.retention.push(view);
                } else {
                    out.maintenance.push(view);
                }
            }
            "TRANSFER" => {
                let candidates: Vec<(String, String)> = sqlx::query_as(
                    "SELECT cv.item_id::text, p.position_key
                     FROM c2gm.current_exercise_versions cv
                     JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
                     JOIN c2gm.items i ON i.item_id = cv.item_id
                     JOIN c2gm.positions p ON p.position_id = cv.position_id
                     WHERE ev.theme = $1
                       AND cv.status = 'VALIDATED'
                       AND i.pool = 'TRAINING'
                       AND i.owner_principal_id IS NULL
                       AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
                       AND ($3::boolean OR i.access_tier = 'FREE')
                       AND p.owner_principal_id IS NULL
                       AND p.rights_status IN ('SYNTHETIC', 'USABLE')
                       AND cv.item_id <> $2
                       AND p.position_key IS NOT NULL
                     ORDER BY cv.item_id ASC",
                )
                .bind(&theme)
                .bind(&item_id)
                .bind(include_pro)
                .fetch_all(&mut *conn)
                .await?;

                let mut chosen: Option<String> = None;
                for (cand_item, key) in candidates {
                    if is_unseen(&mut conn, principal_id, Some(&key)).await? {
                        chosen = Some(cand_item);
                        break;
                    }
                }
                let available = chosen.is_some();
                out.transfer.push(DueReviewView {
                    item_id: chosen,
                    kind: "TRANSFER".to_owned(),
                    due_at,
                    interval_index,
                    available,
                    unavailable_reason: if available {
                        None
                    } else {
                        Some("NO_UNSEEN_TRANSFER_ITEM".to_owned())
                    },
                    settings_version_id,
                });
            }
            _ => {}
        }
    }

    Ok(out)
}

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DueReviewsGrouped {
    pub retention: Vec<DueReviewView>,
    pub transfer: Vec<DueReviewView>,
    pub maintenance: Vec<DueReviewView>,
}
