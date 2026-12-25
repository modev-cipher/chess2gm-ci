use chess2gm_contracts::views::RunPurpose;
use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};

use super::{
    BAG_LEN, CANDIDATE_LIMIT, GradedDecision, MixRole, MixSettings, OsRng, PositionKind,
    PracticeLevel, classify_served_role, combine_fallback, compute_easier_added,
    new_bag_with_easier, ordered_search_steps, pick_theme_candidate, shuffle,
};
use crate::{
    billing::entitlements::{PlanTier, resolve_effective_tier_for_principal},
    identity::random_hex,
    settings,
    storage::{
        StorageError,
        commands::{StartRun, create_run_in_session},
    },
};

pub struct ServeMixInput<'a> {
    pub principal: &'a str,
    pub command_key: &'a str,
    pub mode: &'a str,
    pub target_skill: Option<&'a str>,
    pub excluded_position_keys: &'a [String],
    pub plan_slot: Option<(&'a str, i32)>,
    pub session: Option<(&'a str, i32)>,
    pub purpose: RunPurpose,
}

enum BagState {
    Existing {
        owner: String,
        bag_number: i32,
        slot: i16,
        roles: Vec<MixRole>,
    },
    New {
        owner: String,
        bag_number: i32,
        roles: Vec<MixRole>,
        easier_added: u8,
        level_number: i64,
        settings_version_id: String,
    },
}

impl BagState {
    fn owner(&self) -> &str {
        match self {
            Self::Existing { owner, .. } | Self::New { owner, .. } => owner,
        }
    }

    fn bag_number(&self) -> i32 {
        match self {
            Self::Existing { bag_number, .. } | Self::New { bag_number, .. } => *bag_number,
        }
    }

    fn slot(&self) -> i16 {
        match self {
            Self::Existing { slot, .. } => *slot,
            Self::New { .. } => 0,
        }
    }

    fn roles(&self) -> &[MixRole] {
        match self {
            Self::Existing { roles, .. } | Self::New { roles, .. } => roles,
        }
    }
}

struct CandidateItem {
    exercise_version_id: String,
    position_id: String,
    position_kind: PositionKind,
    skill: String,
    theme: String,
    difficulty_band: i16,
    drill: String,
}

async fn read_current_level(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
) -> Result<(i64, PracticeLevel), StorageError> {
    let row: Option<(i64, String)> = sqlx::query_as(
        "SELECT level_number, level
         FROM c2gm.practice_levels
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY level_number DESC
         LIMIT 1",
    )
    .bind(principal)
    .fetch_optional(&mut **tx)
    .await?;
    match row {
        None => Ok((0, PracticeLevel::default())),
        Some((num, raw)) => {
            let level = PracticeLevel::parse(&raw)
                .ok_or(StorageError::Invalid("INVALID_PRACTICE_LEVEL"))?;
            Ok((num, level))
        }
    }
}

fn parse_roles(raw_roles: Vec<String>) -> Result<Vec<MixRole>, StorageError> {
    raw_roles
        .iter()
        .map(|s| MixRole::parse(s).ok_or(StorageError::Invalid("INVALID_PRACTICE_BAG")))
        .collect()
}

#[derive(sqlx::FromRow)]
struct LatestBagRow {
    principal_id: String,
    bag_number: i32,
    roles: Vec<String>,
    next_slot: i32,
    easier_added: i16,
    level_number: i64,
    max_serving_number: i64,
}

async fn prepare_bag_state(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    current_level_number: i64,
    previous_roles: &[MixRole],
) -> Result<BagState, StorageError> {
    let latest: Vec<LatestBagRow> = sqlx::query_as(
        "SELECT DISTINCT ON (b.principal_id)
                b.principal_id::text AS principal_id,
                b.bag_number,
                b.roles,
                (SELECT COALESCE(MAX(ps.slot), -1)::int4 + 1
                 FROM c2gm.practice_servings ps
                 WHERE ps.bag_principal_id = b.principal_id
                   AND ps.bag_number = b.bag_number) AS next_slot,
                b.easier_added,
                b.level_number,
                (SELECT COALESCE(MAX(ps.serving_number), 0)::bigint
                 FROM c2gm.practice_servings ps
                 WHERE ps.bag_principal_id = b.principal_id
                   AND ps.bag_number = b.bag_number) AS max_serving_number
         FROM c2gm.practice_bags b
         WHERE b.principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY b.principal_id, b.bag_number DESC",
    )
    .bind(principal)
    .fetch_all(&mut **tx)
    .await?;
    let last_number = latest.iter().map(|bag| bag.bag_number).max().unwrap_or(0);
    let previous_bag = latest
        .iter()
        .max_by_key(|bag| (bag.bag_number, bag.level_number, bag.max_serving_number))
        .map(|bag| (bag.easier_added, bag.level_number));
    if let Some(bag) = latest
        .into_iter()
        .filter(|bag| (bag.next_slot as usize) < BAG_LEN)
        .max_by_key(|bag| (bag.bag_number, bag.level_number, bag.max_serving_number))
    {
        return Ok(BagState::Existing {
            owner: bag.principal_id,
            bag_number: bag.bag_number,
            slot: bag.next_slot as i16,
            roles: parse_roles(bag.roles)?,
        });
    }

    let current_settings = settings::current(tx).await?;
    let mix_settings =
        MixSettings::from_settings_value(current_settings.settings.get("practiceMix"))
            .map_err(StorageError::Invalid)?;

    let (prev_easier_added, level_changed) = match previous_bag {
        Some((added, bag_level_num)) => (
            u8::try_from(added.max(0)).unwrap_or(0),
            bag_level_num != current_level_number,
        ),
        None => (0, false),
    };
    let decision_rows: Vec<String> = sqlx::query_scalar(
        "SELECT o.decision
         FROM c2gm.practice_servings ps
         JOIN c2gm.submissions s
           ON s.run_id = ps.run_id AND s.attempt_index = 1
         JOIN c2gm.outcome_records o
           ON o.submission_id = s.submission_id
         WHERE ps.principal_id IN (SELECT c2gm.principal_scope($1))
           AND ps.served_role = 'EASIER'
           AND ps.level_number = $2
           AND o.decision IN ('FULL', 'PARTIAL', 'NOT_YET')
         ORDER BY ps.serving_number DESC
         LIMIT $3",
    )
    .bind(principal)
    .bind(current_level_number)
    .bind(i64::try_from(mix_settings.easier_window).unwrap_or(20))
    .fetch_all(&mut **tx)
    .await?;
    let decisions: Vec<GradedDecision> = decision_rows
        .iter()
        .filter_map(|raw| GradedDecision::parse(raw))
        .collect();
    let requested_easier_added =
        compute_easier_added(prev_easier_added, level_changed, &decisions, &mix_settings);
    let (roles, moved_easier_added) = new_bag_with_easier(
        &mix_settings,
        requested_easier_added,
        previous_roles,
        &mut OsRng,
    )
    .map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
    let bag_number = last_number
        .checked_add(1)
        .ok_or(StorageError::Invalid("BAG_NUMBER_OVERFLOW"))?;

    Ok(BagState::New {
        owner: principal.to_owned(),
        bag_number,
        roles,
        easier_added: moved_easier_added,
        level_number: current_level_number,
        settings_version_id: current_settings.settings_version_id,
    })
}

async fn persist_bag_if_new(
    tx: &mut Transaction<'_, Postgres>,
    bag: &BagState,
) -> Result<(), StorageError> {
    let BagState::New {
        owner,
        bag_number,
        roles,
        easier_added,
        level_number,
        settings_version_id,
    } = bag
    else {
        return Ok(());
    };
    let role_names: Vec<&'static str> = roles.iter().map(|r| r.as_str()).collect();
    sqlx::query(
        "INSERT INTO c2gm.practice_bags(
           principal_id, bag_number, roles, settings_version_id, easier_added, level_number
         ) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(owner)
    .bind(*bag_number)
    .bind(&role_names)
    .bind(settings_version_id)
    .bind(i16::from(*easier_added))
    .bind(*level_number)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn serve_mix(
    tx: &mut Transaction<'_, Postgres>,
    input: &ServeMixInput<'_>,
) -> Result<Value, StorageError> {
    let (tier, _, _, _) = resolve_effective_tier_for_principal(tx, input.principal).await?;
    let include_pro = tier == PlanTier::Pro;
    let (level_number, level) = read_current_level(tx, input.principal).await?;
    let recent: Vec<(String, String)> = sqlx::query_as(
        "SELECT theme::text, requested_role
         FROM c2gm.practice_servings
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY serving_number DESC
         LIMIT 3",
    )
    .bind(input.principal)
    .fetch_all(&mut **tx)
    .await?;
    let recent_refs: Vec<&str> = recent.iter().take(2).map(|r| r.0.as_str()).collect();
    let previous_roles = parse_roles(recent.iter().rev().map(|r| r.1.clone()).collect())?;
    let bag = prepare_bag_state(tx, input.principal, level_number, &previous_roles).await?;
    let requested_role = bag.roles()[bag.slot() as usize];

    let scope: Vec<String> = sqlx::query_scalar("SELECT c2gm.principal_scope($1)::text")
        .bind(input.principal)
        .fetch_all(&mut **tx)
        .await?;

    let mut chosen: Option<(CandidateItem, MixRole, Option<String>)> = None;
    for step in ordered_search_steps(requested_role, level, input.target_skill) {
        let q = step.query;
        let cursor = random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
        let bands: Option<Vec<i16>> = if q.bands.is_empty() {
            None
        } else {
            Some(q.bands.to_vec())
        };
        let mut rows = Vec::new();
        for (from, until) in [(Some(&cursor), None), (None, Some(&cursor))] {
            let missing = CANDIDATE_LIMIT - rows.len() as i64;
            if missing <= 0 {
                break;
            }
            rows.extend(
                sqlx::query(
                    "SELECT m.exercise_version_id::text, m.position_id::text, m.position_kind,
                            m.skill, m.theme::text, m.difficulty_band, ev.drill
                     FROM c2gm.mix_items m
                     JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = m.exercise_version_id
                     WHERE m.fits_mix
                       AND ($2::text IS NULL OR m.selection_key >= $2)
                       AND ($8::text IS NULL OR m.selection_key < $8)
                       AND ($3::boolean OR m.access_tier = 'FREE')
                       AND ($9::text IS NULL OR m.skill = $9)
                       AND m.position_kind = $4
                       AND ($5::smallint[] IS NULL OR m.difficulty_band = ANY($5))
                       AND ($6::text IS NULL OR m.depth = $6)
                       AND NOT (m.position_key = ANY($10))
                       AND NOT EXISTS (
                         SELECT FROM c2gm.exposures ex
                         WHERE ex.position_key = m.position_key AND ex.principal_id = ANY($1)
                       )
                     ORDER BY m.selection_key ASC
                     LIMIT $7",
                )
                .bind(&scope)
                .bind(from)
                .bind(include_pro)
                .bind(q.position_kind.as_str())
                .bind(&bands)
                .bind(q.depth)
                .bind(missing)
                .bind(until)
                .bind(step.skill)
                .bind(input.excluded_position_keys)
                .fetch_all(&mut **tx)
                .await?,
            );
        }

        if rows.is_empty() {
            continue;
        }
        let mut candidates = Vec::with_capacity(rows.len());
        for row in rows {
            let kind_str: String = row.try_get("position_kind")?;
            let position_kind = PositionKind::parse(&kind_str)
                .ok_or(StorageError::Invalid("INVALID_POSITION_KIND"))?;
            candidates.push(CandidateItem {
                exercise_version_id: row.try_get("exercise_version_id")?,
                position_id: row.try_get("position_id")?,
                position_kind,
                skill: row.try_get("skill")?,
                theme: row.try_get("theme")?,
                difficulty_band: row.try_get("difficulty_band")?,
                drill: row.try_get("drill")?,
            });
        }
        // Without this the first position after a wide gap between keys would be served far more often.
        shuffle(&mut candidates, &mut OsRng)
            .map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
        let theme_refs: Vec<&str> = candidates.iter().map(|c| c.theme.as_str()).collect();
        let (picked_idx, variety_relaxed) = pick_theme_candidate(&theme_refs, &recent_refs);
        let picked = candidates.swap_remove(picked_idx);
        let served_role = classify_served_role(level, picked.position_kind, picked.difficulty_band);
        let skill_relaxed = input
            .target_skill
            .is_some_and(|target| target != picked.skill.as_str());
        let fallback = combine_fallback(
            requested_role,
            served_role,
            q.fallback_reason,
            variety_relaxed,
            skill_relaxed,
        );
        chosen = Some((picked, served_role, fallback));
        break;
    }

    let (picked, served_role, fallback) =
        chosen.ok_or(StorageError::Invalid("NO_CURATED_CONTENT"))?;

    persist_bag_if_new(tx, &bag).await?;

    let neutral_form = matches!(input.purpose, RunPurpose::Practice | RunPurpose::Review);
    let drill = if neutral_form {
        "NEXT_MOVE"
    } else {
        picked.drill.as_str()
    };
    let view = create_run_in_session(
        tx,
        input.principal,
        &StartRun {
            command_key: input.command_key,
            position_id: &picked.position_id,
            exercise_version_id: Some(&picked.exercise_version_id),
            mode: input.mode,
            drill,
            linked_run_id: None,
            purpose: input.purpose,
            force_next_move_immediate: neutral_form,
        },
        input.session,
    )
    .await?;

    let run_id = view["runId"]
        .as_str()
        .ok_or(StorageError::Invalid("INVALID_RUN_VIEW"))?;
    let (plan_id, plan_ordinal) = match input.plan_slot {
        Some((pid, ord)) => (Some(pid), Some(ord)),
        None => (None, None),
    };
    sqlx::query(
        "INSERT INTO c2gm.practice_servings(
           run_id, principal_id, bag_principal_id, bag_number, slot,
           level, level_number, requested_role, served_role, difficulty_band,
           theme, fallback, plan_id, plan_ordinal
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
    )
    .bind(run_id)
    .bind(input.principal)
    .bind(bag.owner())
    .bind(bag.bag_number())
    .bind(bag.slot())
    .bind(level.as_str())
    .bind(level_number)
    .bind(requested_role.as_str())
    .bind(served_role.as_str())
    .bind(picked.difficulty_band)
    .bind(&picked.theme)
    .bind(fallback.as_deref())
    .bind(plan_id)
    .bind(plan_ordinal)
    .execute(&mut **tx)
    .await?;

    Ok(view)
}
