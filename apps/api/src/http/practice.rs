use axum::{
    Json,
    extract::{
        Query,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use chess2gm_contracts::views::RunPurpose;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Row, Transaction};

use super::{auth::Principal, error::ApiError, limits, valid_identifier};
use crate::{
    billing::entitlements::{
        PlanTier, read_effective_tier_for_principal, resolve_effective_tier_for_principal,
    },
    identity::random_hex,
    practice_mix::{
        BAG_LEN, CANDIDATE_LIMIT, MixRole, MixSettings, OsRng, PositionKind, PracticeLevel,
        classify_served_role, combine_fallback, fallback_queries, new_bag, pick_theme_candidate,
        shuffle,
    },
    settings,
    storage::{
        Repository, StorageError,
        commands::{StartRun, command_digest, create_run, with_entitled_receipt, with_receipt},
    },
};

const MAX_REPORTED: i64 = 50;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct QueueQuery {
    #[serde(default)]
    mode: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct NextBody {
    command_key: String,
    mode: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LevelBody {
    command_key: String,
    level: String,
}

/// Curated mixed practice open to every tier. Reports only a count so nothing about the next
/// position is visible before its run starts.
pub(super) async fn queue(
    Principal(principal): Principal,
    repository: Repository,
    query: Result<Query<QueueQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) =
        query.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !matches!(
        query.mode.as_deref(),
        None | Some("GUIDED" | "STANDARD" | "STRICT_OTB")
    ) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    }
    let mut conn = repository
        .pool()
        .acquire()
        .await
        .map_err(StorageError::Database)?;
    let (tier, _, _, _) = read_effective_tier_for_principal(&mut conn, &principal).await?;
    let include_pro = tier == PlanTier::Pro;
    let available: i64 = sqlx::query_scalar(
        "SELECT count(*)::bigint FROM (
            SELECT 1
            FROM c2gm.mix_items m
            WHERE ($3::boolean OR m.access_tier = 'FREE')
              AND NOT EXISTS (
                SELECT FROM c2gm.exposures ex
                WHERE ex.position_key = m.position_key
                  AND ex.principal_id IN (SELECT c2gm.principal_scope($1))
              )
            LIMIT $2
         ) unseen",
    )
    .bind(&principal)
    .bind(MAX_REPORTED)
    .bind(include_pro)
    .fetch_one(&mut *conn)
    .await
    .map_err(StorageError::Database)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "available": available, "reportedLimit": MAX_REPORTED })),
    ))
}

pub(super) async fn get_level(
    Principal(principal): Principal,
    repository: Repository,
) -> Result<impl IntoResponse, ApiError> {
    let mut conn = repository
        .pool()
        .acquire()
        .await
        .map_err(StorageError::Database)?;
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT level, source
         FROM c2gm.practice_levels
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY level_number DESC
         LIMIT 1",
    )
    .bind(&principal)
    .fetch_optional(&mut *conn)
    .await
    .map_err(StorageError::Database)?;
    let body = match row {
        Some((level, source)) => json!({ "level": level, "source": source }),
        None => json!({ "level": PracticeLevel::default().as_str(), "source": null }),
    };
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)))
}

pub(super) async fn put_level(
    Principal(principal): Principal,
    repository: Repository,
    body: Result<Json<LevelBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) =
        body.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&body.command_key) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    }
    let Some(level) = PracticeLevel::parse(&body.level) else {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    };
    let spec = settings::current_spec(repository.pool())
        .await
        .unwrap_or_default();
    limits::enforce_rate_limit(
        repository.pool(),
        "auth_write",
        &principal,
        60,
        spec.limits.authenticated_writes_per_minute,
    )
    .await?;
    let digest = command_digest(json!({ "practiceLevel": level.as_str() }))?;
    let command_key = body.command_key.as_str();
    let view = with_receipt(
        repository.pool(),
        &principal,
        "SET_PRACTICE_LEVEL",
        command_key,
        &digest,
        async |tx| {
            sqlx::query(
                "INSERT INTO c2gm.practice_levels(principal_id, level, source)
                 VALUES ($1, $2, 'PLAYER')",
            )
            .bind(&principal)
            .bind(level.as_str())
            .execute(&mut **tx)
            .await?;
            Ok(json!({ "level": level.as_str(), "source": "PLAYER" }))
        },
    )
    .await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(view),
    ))
}

pub(super) async fn next(
    Principal(principal): Principal,
    repository: Repository,
    body: Result<Json<NextBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) =
        body.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&body.command_key)
        || !matches!(body.mode.as_str(), "GUIDED" | "STANDARD" | "STRICT_OTB")
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    }
    let digest = command_digest(json!({ "practice": "CURATED", "mode": body.mode }))?;
    let mode = body.mode.as_str();
    let command_key = body.command_key.as_str();
    let view = with_entitled_receipt(
        repository.pool(),
        &principal,
        "START_CURATED_RUN",
        command_key,
        &digest,
        async |tx| start_next(tx, &principal, command_key, mode).await,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(view),
    ))
}

struct BagState {
    owner: String,
    bag_number: i32,
    slot: i16,
    roles: Vec<MixRole>,
}

struct CandidateItem {
    exercise_version_id: String,
    position_id: String,
    position_kind: PositionKind,
    theme: String,
    difficulty_band: i16,
}

async fn read_current_level(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
) -> Result<PracticeLevel, StorageError> {
    let raw: Option<String> = sqlx::query_scalar(
        "SELECT level
         FROM c2gm.practice_levels
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY level_number DESC
         LIMIT 1",
    )
    .bind(principal)
    .fetch_optional(&mut **tx)
    .await?;
    match raw.as_deref() {
        None => Ok(PracticeLevel::default()),
        Some(s) => PracticeLevel::parse(s).ok_or(StorageError::Invalid("INVALID_PRACTICE_LEVEL")),
    }
}

fn parse_roles(raw_roles: Vec<String>) -> Result<Vec<MixRole>, StorageError> {
    raw_roles
        .iter()
        .map(|s| MixRole::parse(s).ok_or(StorageError::Invalid("INVALID_PRACTICE_BAG")))
        .collect()
}

async fn next_bag_state(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    previous_roles: &[MixRole],
) -> Result<BagState, StorageError> {
    // Every principal of an account can hold one unfinished bag, so a claimed guest's is finished too.
    let latest: Vec<(String, i32, Vec<String>, i32)> = sqlx::query_as(
        "SELECT DISTINCT ON (b.principal_id) b.principal_id::text, b.bag_number, b.roles,
                (SELECT COALESCE(MAX(ps.slot), -1)::int4 + 1 FROM c2gm.practice_servings ps
                 WHERE ps.bag_principal_id = b.principal_id AND ps.bag_number = b.bag_number)
         FROM c2gm.practice_bags b
         WHERE b.principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY b.principal_id, b.bag_number DESC",
    )
    .bind(principal)
    .fetch_all(&mut **tx)
    .await?;
    let last_number = latest.iter().map(|bag| bag.1).max().unwrap_or(0);
    if let Some((owner, bag_number, raw_roles, next_slot)) = latest
        .into_iter()
        .filter(|bag| (bag.3 as usize) < BAG_LEN)
        .max_by_key(|bag| bag.1)
    {
        return Ok(BagState {
            owner,
            bag_number,
            slot: next_slot as i16,
            roles: parse_roles(raw_roles)?,
        });
    }

    let current_settings = settings::current(tx).await?;
    let mix_settings =
        MixSettings::from_settings_value(current_settings.settings.get("practiceMix"))
            .map_err(StorageError::Invalid)?;
    let roles = new_bag(&mix_settings, previous_roles, &mut OsRng)
        .map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
    let bag_number = last_number
        .checked_add(1)
        .ok_or(StorageError::Invalid("BAG_NUMBER_OVERFLOW"))?;
    let role_names: Vec<&'static str> = roles.iter().map(|r| r.as_str()).collect();
    sqlx::query(
        "INSERT INTO c2gm.practice_bags(principal_id, bag_number, roles, settings_version_id)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(principal)
    .bind(bag_number)
    .bind(&role_names)
    .bind(&current_settings.settings_version_id)
    .execute(&mut **tx)
    .await?;

    Ok(BagState {
        owner: principal.to_owned(),
        bag_number,
        slot: 0,
        roles,
    })
}

async fn start_next(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    command_key: &str,
    mode: &str,
) -> Result<Value, StorageError> {
    let (tier, _, _, _) = resolve_effective_tier_for_principal(tx, principal).await?;
    let include_pro = tier == PlanTier::Pro;
    let level = read_current_level(tx, principal).await?;
    let recent: Vec<(String, String)> = sqlx::query_as(
        "SELECT theme::text, requested_role
         FROM c2gm.practice_servings
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY serving_number DESC
         LIMIT 3",
    )
    .bind(principal)
    .fetch_all(&mut **tx)
    .await?;
    let recent_refs: Vec<&str> = recent.iter().take(2).map(|r| r.0.as_str()).collect();
    let previous_roles = parse_roles(recent.iter().rev().map(|r| r.1.clone()).collect())?;
    let bag = next_bag_state(tx, principal, &previous_roles).await?;
    let requested_role = bag.roles[bag.slot as usize];

    let scope: Vec<String> = sqlx::query_scalar("SELECT c2gm.principal_scope($1)::text")
        .bind(principal)
        .fetch_all(&mut **tx)
        .await?;

    let mut chosen: Option<(CandidateItem, MixRole, Option<String>)> = None;
    for q in fallback_queries(requested_role, level) {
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
                            m.theme::text, m.difficulty_band
                     FROM c2gm.mix_items m
                     WHERE ($2::text IS NULL OR m.selection_key >= $2)
                       AND ($8::text IS NULL OR m.selection_key < $8)
                       AND ($3::boolean OR m.access_tier = 'FREE')
                       AND m.position_kind = $4
                       AND ($5::smallint[] IS NULL OR m.difficulty_band = ANY($5))
                       AND ($6::text IS NULL OR m.depth = $6)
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
                theme: row.try_get("theme")?,
                difficulty_band: row.try_get("difficulty_band")?,
            });
        }
        // Without this the first position after a wide gap between keys would be served far more often.
        shuffle(&mut candidates, &mut OsRng)
            .map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
        let theme_refs: Vec<&str> = candidates.iter().map(|c| c.theme.as_str()).collect();
        let (picked_idx, variety_relaxed) = pick_theme_candidate(&theme_refs, &recent_refs);
        let picked = candidates.swap_remove(picked_idx);
        let served_role = classify_served_role(level, picked.position_kind, picked.difficulty_band);
        let fallback = combine_fallback(
            requested_role,
            served_role,
            q.fallback_reason,
            variety_relaxed,
        );
        chosen = Some((picked, served_role, fallback));
        break;
    }

    let (picked, served_role, fallback) =
        chosen.ok_or(StorageError::Invalid("NO_CURATED_CONTENT"))?;

    // All mixed runs present as NEXT_MOVE / IMMEDIATE so nothing reveals the role before answering.
    let view = create_run(
        tx,
        principal,
        &StartRun {
            command_key,
            position_id: &picked.position_id,
            exercise_version_id: Some(&picked.exercise_version_id),
            mode,
            drill: "NEXT_MOVE",
            linked_run_id: None,
            purpose: RunPurpose::Practice,
            force_next_move_immediate: true,
        },
    )
    .await?;

    let run_id = view["runId"]
        .as_str()
        .ok_or(StorageError::Invalid("INVALID_RUN_VIEW"))?;
    sqlx::query(
        "INSERT INTO c2gm.practice_servings(
           run_id, principal_id, bag_principal_id, bag_number, slot,
           level, requested_role, served_role, difficulty_band, theme, fallback
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(run_id)
    .bind(principal)
    .bind(&bag.owner)
    .bind(bag.bag_number)
    .bind(bag.slot)
    .bind(level.as_str())
    .bind(requested_role.as_str())
    .bind(served_role.as_str())
    .bind(picked.difficulty_band)
    .bind(&picked.theme)
    .bind(fallback.as_deref())
    .execute(&mut **tx)
    .await?;

    Ok(view)
}
