use std::collections::{BTreeMap, BTreeSet, VecDeque};

use chess2gm_contracts::views::RunStartView;
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgPool, Postgres, Row, Transaction};

use crate::{
    billing::entitlements::require_pro_in_tx,
    settings,
    storage::{
        StorageError,
        commands::{command_digest, run_start_view, with_entitled_receipt, with_receipt},
        exposures::{is_unseen, record_run_start},
        lock_active_principal, reserve_coverage,
        resolutions::{
            ResolutionInput, ResolutionOutcome, ResolutionVerification, insert_resolution,
        },
        sessions::{BlockKind, close_session, open_session},
    },
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedBenchmarkForm {
    pub form_id: String,
    pub form_family: String,
    pub difficulty_band: Option<i32>,
    pub skill_mix: BTreeMap<String, usize>,
    pub item_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnfilledBandReport {
    pub difficulty_band: i32,
    pub available_by_skill: BTreeMap<String, usize>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildFormsReport {
    pub family: String,
    pub forms_created: Vec<CreatedBenchmarkForm>,
    pub unfilled: Vec<UnfilledBandReport>,
}

#[derive(Debug, Clone)]
pub struct StartBenchmarkInput<'a> {
    pub command_key: &'a str,
    pub mode: &'a str,
    pub device_class: &'a str,
    pub time_limits: Option<&'a str>,
}

#[derive(Debug, sqlx::FromRow)]
struct FormCandidate {
    item_id: String,
    exercise_version_id: String,
    skill: String,
    theme: String,
    difficulty_band: i32,
    root_fen: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    White,
    Black,
}

fn side_to_move(root_fen: &str) -> Option<Side> {
    match root_fen.split_whitespace().nth(1) {
        Some("w") => Some(Side::White),
        Some("b") => Some(Side::Black),
        _ => None,
    }
}

fn side_balance_penalty((white, black): (usize, usize), side: Option<Side>) -> i64 {
    let w = i64::try_from(white).unwrap_or(i64::MAX);
    let b = i64::try_from(black).unwrap_or(i64::MAX);
    match side {
        Some(Side::White) => w.saturating_sub(b),
        Some(Side::Black) => b.saturating_sub(w),
        None => 0,
    }
}

fn deal_skill_across_forms(
    candidates: Vec<FormCandidate>,
    count: usize,
    form_assignments: &mut [Vec<FormCandidate>],
    form_sides: &mut [(usize, usize)],
) -> Vec<FormCandidate> {
    let form_count = form_assignments.len();
    if count == 0 || form_count == 0 {
        return candidates;
    }

    let mut by_theme: BTreeMap<String, VecDeque<FormCandidate>> = BTreeMap::new();
    for cand in candidates {
        by_theme
            .entry(cand.theme.clone())
            .or_default()
            .push_back(cand);
    }

    let mut skill_counts = vec![0usize; form_count];
    let mut theme_counts: Vec<BTreeMap<String, usize>> = vec![BTreeMap::new(); form_count];
    let mut total_sides = form_sides
        .iter()
        .fold((0usize, 0usize), |(tw, tb), &(w, b)| (tw + w, tb + b));

    loop {
        if skill_counts.iter().all(|&n| n >= count) {
            break;
        }
        let mut assigned_any = false;
        for (theme, queue) in &mut by_theme {
            let mut used_this_round = vec![false; form_count];
            while !queue.is_empty() {
                let best = (0..form_count)
                    .filter(|&idx| !used_this_round[idx] && skill_counts[idx] < count)
                    .flat_map(|idx| {
                        let theme_count = theme_counts[idx].get(theme).copied().unwrap_or(0);
                        let form_side = form_sides[idx];
                        let skill_count = skill_counts[idx];
                        queue.iter().enumerate().map(move |(cand_idx, cand)| {
                            let item_side = side_to_move(&cand.root_fen);
                            (
                                (
                                    theme_count,
                                    side_balance_penalty(form_side, item_side),
                                    side_balance_penalty(total_sides, item_side),
                                    skill_count,
                                    idx,
                                    cand_idx,
                                ),
                                idx,
                                cand_idx,
                                item_side,
                            )
                        })
                    })
                    .min_by_key(|(key, _, _, _)| *key);
                let Some((_, form_idx, cand_idx, item_side)) = best else {
                    break;
                };
                let chosen = queue.remove(cand_idx).expect("checked candidate index");
                used_this_round[form_idx] = true;
                skill_counts[form_idx] += 1;
                *theme_counts[form_idx].entry(theme.clone()).or_default() += 1;
                match item_side {
                    Some(Side::White) => {
                        form_sides[form_idx].0 += 1;
                        total_sides.0 += 1;
                    }
                    Some(Side::Black) => {
                        form_sides[form_idx].1 += 1;
                        total_sides.1 += 1;
                    }
                    None => {}
                }
                form_assignments[form_idx].push(chosen);
                assigned_any = true;
            }
        }
        if !assigned_any {
            break;
        }
    }

    by_theme.into_values().flatten().collect()
}

#[derive(Debug, sqlx::FromRow)]
struct FormRow {
    form_id: String,
    form_family: String,
}

#[derive(Debug, sqlx::FromRow)]
struct FormMemberRow {
    ordinal: i32,
    position_id: String,
    exercise_version_id: String,
    position_key: String,
    drill: String,
}

#[derive(Debug, sqlx::FromRow)]
struct BenchmarkResultRow {
    result_id: String,
    block_id: String,
    form_id: String,
    form_family: String,
    kind: String,
    conditions: Value,
    figures: Option<Value>,
    served_members: i32,
    created_at: String,
    has_public_item: bool,
}

async fn schema_ready(conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT pg_catalog.to_regclass('c2gm.benchmark_sessions') IS NOT NULL")
        .fetch_one(conn)
        .await
}

async fn lock_principal_scope(
    tx: &mut Transaction<'_, Postgres>,
    principal_id: &str,
) -> Result<(), StorageError> {
    // Lock all linked principals in deterministic sorted order to prevent ABBA deadlocks.
    let rows = sqlx::query(
        "SELECT principal_id::text,
                (erased_at IS NULL
                 AND (expires_at IS NULL OR expires_at > clock_timestamp())
                 AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = c2gm.principals.principal_id)) AS active
         FROM c2gm.principals
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY principal_id
         FOR UPDATE",
    )
    .bind(principal_id)
    .fetch_all(&mut **tx)
    .await?;
    let caller_active = rows
        .iter()
        .find(|r| r.get::<String, _>("principal_id") == principal_id)
        .is_some_and(|r| r.get::<bool, _>("active"));
    if !caller_active {
        return Err(StorageError::NotFound);
    }
    Ok(())
}

async fn scope_hash_key(
    conn: &mut PgConnection,
    principal_id: &str,
) -> Result<String, StorageError> {
    let acc: Option<String> = sqlx::query_scalar(
        "SELECT account_id::text
         FROM c2gm.account_principals
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         LIMIT 1",
    )
    .bind(principal_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(acc.unwrap_or_else(|| principal_id.to_owned()))
}

fn random_entity_id(prefix: &str) -> Result<String, StorageError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
    let mut out = String::with_capacity(prefix.len() + 33);
    out.push_str(prefix);
    out.push('-');
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    Ok(out)
}

/// Builds matched benchmark forms from unassigned current `VALIDATED` benchmark items (`T-032-02`).
pub async fn build_forms(
    pool: &PgPool,
    family: &str,
    difficulty_band: Option<i32>,
    requested_skill_mix: Option<BTreeMap<String, usize>>,
    allow_single: bool,
) -> Result<BuildFormsReport, StorageError> {
    if family.trim().is_empty() || family.len() > 64 {
        return Err(StorageError::Invalid("INVALID_FORM_FAMILY"));
    }
    let mut tx = pool.begin().await?;
    let spec = settings::current_spec_conn(&mut tx)
        .await
        .map_err(|_| StorageError::Invalid("INVALID_SETTINGS"))?;

    let existing_template: Option<(Value, Option<i32>)> = sqlx::query_as(
        "SELECT skill_mix, difficulty_band
         FROM c2gm.benchmark_forms
         WHERE form_family = $1
         ORDER BY created_at ASC, form_id ASC
         LIMIT 1",
    )
    .bind(family)
    .fetch_optional(&mut *tx)
    .await?;

    let fixed_mix: Option<BTreeMap<String, usize>> =
        match (requested_skill_mix, existing_template.as_ref()) {
            (Some(mix), _) => Some(mix),
            (None, Some((val, _))) => {
                let parsed: BTreeMap<String, usize> = serde_json::from_value(val.clone())
                    .map_err(|_| StorageError::Invalid("INVALID_SKILL_MIX"))?;
                Some(parsed)
            }
            (None, None) => None,
        };
    let effective_band = difficulty_band.or_else(|| existing_template.and_then(|(_, b)| b));

    let candidates: Vec<FormCandidate> = sqlx::query_as(
        "SELECT i.item_id::text AS item_id,
                cv.exercise_version_id::text AS exercise_version_id,
                ev.skill,
                ev.theme::text AS theme,
                ev.difficulty_band::integer AS difficulty_band,
                p.root_fen
         FROM c2gm.current_exercise_versions cv
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
         JOIN c2gm.items i ON i.item_id = cv.item_id
         JOIN c2gm.positions p ON p.position_id = ev.position_id
         WHERE i.pool = 'BENCHMARK'
           AND i.owner_principal_id IS NULL
           AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
           AND cv.status = 'VALIDATED'
           AND ($1::integer IS NULL OR ev.difficulty_band::integer = $1)
           AND NOT EXISTS (
             SELECT FROM c2gm.benchmark_form_items bfi WHERE bfi.item_id = i.item_id
           )
         ORDER BY ev.difficulty_band ASC, ev.skill ASC, ev.theme ASC, i.item_id ASC
         FOR UPDATE OF i",
    )
    .bind(effective_band)
    .fetch_all(&mut *tx)
    .await?;

    let mut by_band: BTreeMap<i32, BTreeMap<String, Vec<FormCandidate>>> = BTreeMap::new();
    for c in candidates {
        by_band
            .entry(c.difficulty_band)
            .or_default()
            .entry(c.skill.clone())
            .or_default()
            .push(c);
    }

    let mut forms_created = Vec::new();
    let mut unfilled = Vec::new();
    let existing_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.benchmark_forms WHERE form_family = $1")
            .bind(family)
            .fetch_one(&mut *tx)
            .await?;
    let mut seq = existing_count as usize;

    for (band, mut skills) in by_band {
        let mix: BTreeMap<String, usize> = if let Some(ref fm) = fixed_mix {
            fm.clone()
        } else {
            let min_needed = if allow_single { 1 } else { 2 };
            let mut derived = BTreeMap::new();
            for (skill, list) in &skills {
                if list.len() >= min_needed {
                    derived.insert(skill.clone(), 1usize);
                }
            }
            if let Some(max_len) = spec.benchmark_length
                && derived.len() > max_len as usize
            {
                let keys: Vec<String> = derived.keys().take(max_len as usize).cloned().collect();
                derived.retain(|k, _| keys.contains(k));
            }
            derived
        };

        let forms_in_band = if mix.is_empty() {
            0
        } else {
            mix.iter()
                .map(|(skill, &need)| {
                    if need == 0 {
                        usize::MAX
                    } else {
                        skills.get(skill).map_or(0, |v| v.len() / need)
                    }
                })
                .min()
                .unwrap_or(0)
        };

        let min_forms_required = if fixed_mix.is_some() || allow_single {
            1
        } else {
            2
        };

        if forms_in_band >= min_forms_required {
            let mut form_assignments: Vec<Vec<FormCandidate>> =
                (0..forms_in_band).map(|_| Vec::new()).collect();
            let mut form_sides: Vec<(usize, usize)> = vec![(0, 0); forms_in_band];
            for (skill, &count) in &mix {
                if count == 0 {
                    continue;
                }
                let pool_items = skills.remove(skill).unwrap_or_default();
                let leftover = deal_skill_across_forms(
                    pool_items,
                    count,
                    &mut form_assignments,
                    &mut form_sides,
                );
                if !leftover.is_empty() {
                    skills.insert(skill.clone(), leftover);
                }
            }

            let mix_json = serde_json::to_value(&mix)
                .map_err(|_| StorageError::Invalid("INVALID_SKILL_MIX"))?;
            for assigned in form_assignments {
                seq += 1;
                let form_id = format!("form-{family}-{seq}-b{band}");
                sqlx::query(
                    "INSERT INTO c2gm.benchmark_forms(form_id, form_family, skill_mix, difficulty_band)
                     VALUES($1, $2, $3, $4)",
                )
                .bind(&form_id)
                .bind(family)
                .bind(&mix_json)
                .bind(band)
                .execute(&mut *tx)
                .await?;

                let mut item_ids = Vec::with_capacity(assigned.len());
                for (idx, chosen) in assigned.into_iter().enumerate() {
                    let ordinal = i32::try_from(idx + 1)
                        .map_err(|_| StorageError::Invalid("INVALID_ORDINAL"))?;
                    sqlx::query(
                        "INSERT INTO c2gm.benchmark_form_items(
                           form_id, item_id, exercise_version_id, ordinal
                         ) VALUES($1, $2, $3, $4)",
                    )
                    .bind(&form_id)
                    .bind(&chosen.item_id)
                    .bind(&chosen.exercise_version_id)
                    .bind(ordinal)
                    .execute(&mut *tx)
                    .await?;
                    item_ids.push(chosen.item_id);
                }
                forms_created.push(CreatedBenchmarkForm {
                    form_id,
                    form_family: family.to_owned(),
                    difficulty_band: Some(band),
                    skill_mix: mix.clone(),
                    item_ids,
                });
            }
        }

        let remaining: BTreeMap<String, usize> = skills
            .into_iter()
            .filter_map(|(k, v)| (!v.is_empty()).then_some((k, v.len())))
            .collect();
        if !remaining.is_empty() {
            unfilled.push(UnfilledBandReport {
                difficulty_band: band,
                available_by_skill: remaining,
                reason: if mix.is_empty() || forms_in_band < min_forms_required {
                    "INSUFFICIENT_MATCHED_MEMBERS".into()
                } else {
                    "LEFTOVER_UNMATCHED_ITEMS".into()
                },
            });
        }
    }

    tx.commit().await?;
    Ok(BuildFormsReport {
        family: family.to_owned(),
        forms_created,
        unfilled,
    })
}

async fn choose_unseen_servable_form(
    conn: &mut PgConnection,
    principal_id: &str,
) -> Result<Option<FormRow>, StorageError> {
    let latest_family: Option<String> = sqlx::query_scalar(
        "SELECT f.form_family
         FROM c2gm.benchmark_sessions bs
         JOIN c2gm.benchmark_forms f USING(form_id)
         WHERE bs.principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY bs.created_at DESC, bs.block_id DESC
         LIMIT 1",
    )
    .bind(principal_id)
    .fetch_optional(&mut *conn)
    .await?;
    let hash_key = scope_hash_key(conn, principal_id).await?;

    Ok(sqlx::query_as(
        "SELECT f.form_id::text, f.form_family
         FROM c2gm.benchmark_forms f
         WHERE EXISTS (SELECT FROM c2gm.benchmark_form_items bfi WHERE bfi.form_id = f.form_id)
           AND NOT EXISTS (
             SELECT FROM c2gm.benchmark_form_items bfi
             LEFT JOIN c2gm.current_exercise_versions cv ON cv.item_id = bfi.item_id
             WHERE bfi.form_id = f.form_id
               AND (cv.exercise_version_id IS DISTINCT FROM bfi.exercise_version_id
                    OR cv.status IS DISTINCT FROM 'VALIDATED')
           )
           AND NOT EXISTS (
             SELECT FROM c2gm.benchmark_sessions bs
             WHERE bs.form_id = f.form_id
               AND bs.principal_id IN (SELECT c2gm.principal_scope($1))
           )
           AND NOT EXISTS (
             SELECT FROM c2gm.benchmark_form_items bfi
             JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = bfi.exercise_version_id
             JOIN c2gm.positions p ON p.position_id = ev.position_id
             JOIN c2gm.exposures ex ON ex.position_key = p.position_key
             WHERE bfi.form_id = f.form_id
               AND ex.principal_id IN (SELECT c2gm.principal_scope($1))
           )
         ORDER BY
           CASE WHEN $2::text IS NOT NULL AND f.form_family = $2 THEN 0 ELSE 1 END ASC,
           pg_catalog.hashtext($3 || ':' || f.form_id) ASC,
           f.form_id ASC
         LIMIT 1",
    )
    .bind(principal_id)
    .bind(latest_family)
    .bind(&hash_key)
    .fetch_optional(&mut *conn)
    .await?)
}

async fn count_unseen_servable_forms(
    conn: &mut PgConnection,
    principal_id: &str,
) -> Result<i64, StorageError> {
    Ok(sqlx::query_scalar(
        "SELECT count(*)::bigint
         FROM c2gm.benchmark_forms f
         WHERE EXISTS (SELECT FROM c2gm.benchmark_form_items bfi WHERE bfi.form_id = f.form_id)
           AND NOT EXISTS (
             SELECT FROM c2gm.benchmark_form_items bfi
             LEFT JOIN c2gm.current_exercise_versions cv ON cv.item_id = bfi.item_id
             WHERE bfi.form_id = f.form_id
               AND (cv.exercise_version_id IS DISTINCT FROM bfi.exercise_version_id
                    OR cv.status IS DISTINCT FROM 'VALIDATED')
           )
           AND NOT EXISTS (
             SELECT FROM c2gm.benchmark_sessions bs
             WHERE bs.form_id = f.form_id
               AND bs.principal_id IN (SELECT c2gm.principal_scope($1))
           )
           AND NOT EXISTS (
             SELECT FROM c2gm.benchmark_form_items bfi
             JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = bfi.exercise_version_id
             JOIN c2gm.positions p ON p.position_id = ev.position_id
             JOIN c2gm.exposures ex ON ex.position_key = p.position_key
             WHERE bfi.form_id = f.form_id
               AND ex.principal_id IN (SELECT c2gm.principal_scope($1))
           )",
    )
    .bind(principal_id)
    .fetch_one(&mut *conn)
    .await?)
}

async fn create_member_run(
    tx: &mut Transaction<'_, Postgres>,
    block_id: &str,
    run_owner: &str,
    viewer_principal: &str,
    mode: &str,
    member: &FormMemberRow,
) -> Result<RunStartView, StorageError> {
    let first_exposure = is_unseen(tx, viewer_principal, Some(&member.position_key)).await?;
    let origin = if first_exposure {
        "FIRST_EXPOSURE"
    } else {
        "REPEAT_EXPOSURE"
    };
    let run_id = random_entity_id("brun")?;
    sqlx::query(
        "INSERT INTO c2gm.runs(
           run_id, principal_id, position_id, exercise_version_id, mode, drill,
           analysis_origin, block_id, purpose, review_policy, counts_toward_mastery
         ) VALUES($1, $2, $3, $4, $5::c2gm.mode, $6, $7, $8, 'BENCHMARK', 'DEFERRED', true)",
    )
    .bind(&run_id)
    .bind(run_owner)
    .bind(&member.position_id)
    .bind(&member.exercise_version_id)
    .bind(mode)
    .bind(&member.drill)
    .bind(origin)
    .bind(block_id)
    .execute(&mut **tx)
    .await?;

    record_run_start(tx, &run_id).await?;
    run_start_view(tx, &run_id).await
}

/// Starts a deferred benchmark session and serves only its first item (`T-032-03`).
pub async fn start_benchmark(
    pool: &PgPool,
    principal_id: &str,
    input: StartBenchmarkInput<'_>,
) -> Result<Value, StorageError> {
    let digest = command_digest(json!({
        "mode": input.mode,
        "deviceClass": input.device_class,
        "timeLimits": input.time_limits,
    }))?;
    with_entitled_receipt(
        pool,
        principal_id,
        "START_BENCHMARK",
        input.command_key,
        &digest,
        async |tx| {
            lock_principal_scope(tx, principal_id).await?;
            require_pro_in_tx(tx, principal_id).await?;

            let has_open: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                   SELECT FROM c2gm.benchmark_sessions bs
                   JOIN c2gm.training_blocks b USING(block_id)
                   WHERE bs.principal_id IN (SELECT c2gm.principal_scope($1))
                     AND b.closed_at IS NULL
                 )",
            )
            .bind(principal_id)
            .fetch_one(&mut **tx)
            .await?;
            if has_open {
                return Err(StorageError::ConflictWith("BENCHMARK_ALREADY_OPEN"));
            }

            let spec = settings::current_spec_conn(tx)
                .await
                .map_err(|_| StorageError::Invalid("INVALID_SETTINGS"))?;
            if spec.benchmark_min_interval_days > 0 {
                let cooldown_active: bool = sqlx::query_scalar(
                    "SELECT COALESCE(
                       max(bs.created_at) > clock_timestamp() - make_interval(days => $2),
                       false
                     )
                     FROM c2gm.benchmark_sessions bs
                     WHERE bs.principal_id IN (SELECT c2gm.principal_scope($1))",
                )
                .bind(principal_id)
                .bind(spec.benchmark_min_interval_days as i32)
                .fetch_one(&mut **tx)
                .await?;
                if cooldown_active {
                    return Err(StorageError::ConflictWith("BENCHMARK_COOLDOWN"));
                }
            }

            let Some(form) = choose_unseen_servable_form(tx, principal_id).await? else {
                return Err(StorageError::ConflictWith("NO_FORM_AVAILABLE"));
            };

            let first_member: FormMemberRow = sqlx::query_as(
                "SELECT bfi.ordinal, p.position_id::text, bfi.exercise_version_id::text,
                        p.position_key, ev.drill
                 FROM c2gm.benchmark_form_items bfi
                 JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = bfi.exercise_version_id
                 JOIN c2gm.positions p ON p.position_id = ev.position_id
                 WHERE bfi.form_id = $1
                 ORDER BY bfi.ordinal ASC
                 LIMIT 1",
            )
            .bind(&form.form_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::ConflictWith("NO_FORM_AVAILABLE"))?;

            let total_items: i64 = sqlx::query_scalar(
                "SELECT count(*)::bigint FROM c2gm.benchmark_form_items WHERE form_id = $1",
            )
            .bind(&form.form_id)
            .fetch_one(&mut **tx)
            .await?;

            let block_id = random_entity_id("blk")?;
            open_session(tx, &block_id, principal_id, BlockKind::Benchmark, None).await?;

            let conditions = json!({
                "mode": input.mode,
                "timeLimits": input.time_limits,
                "deviceClass": input.device_class,
            });
            sqlx::query(
                "INSERT INTO c2gm.benchmark_sessions(block_id, principal_id, form_id, conditions)
                 VALUES($1, $2, $3, $4)",
            )
            .bind(&block_id)
            .bind(principal_id)
            .bind(&form.form_id)
            .bind(&conditions)
            .execute(&mut **tx)
            .await?;

            let first_run = create_member_run(
                tx,
                &block_id,
                principal_id,
                principal_id,
                input.mode,
                &first_member,
            )
            .await?;

            Ok(json!({
                "session": {
                    "blockId": block_id,
                    "formId": form.form_id,
                    "formFamily": form.form_family,
                    "conditions": conditions,
                    "totalItems": total_items,
                    "currentOrdinal": first_member.ordinal,
                    "closed": false,
                    "abandoned": false,
                },
                "done": false,
                "run": first_run,
            }))
        },
    )
    .await
}

/// Serves the next unanswered item in an open benchmark session without skipping or leaking future items (`T-032-04`).
pub async fn next_benchmark_item(
    pool: &PgPool,
    principal_id: &str,
    block_id: &str,
    command_key: &str,
) -> Result<Value, StorageError> {
    let digest = command_digest(json!({"blockId": block_id}))?;
    with_receipt(
        pool,
        principal_id,
        "BENCHMARK_NEXT",
        command_key,
        &digest,
        async |tx| {
            lock_principal_scope(tx, principal_id).await?;

            let session = sqlx::query(
                "SELECT bs.block_id::text, bs.principal_id::text AS owner_principal_id,
                        bs.form_id::text, bs.conditions->>'mode' AS mode,
                        b.closed_at IS NOT NULL AS closed
                 FROM c2gm.benchmark_sessions bs
                 JOIN c2gm.training_blocks b USING(block_id)
                 WHERE bs.block_id = $1
                   AND bs.principal_id IN (SELECT c2gm.principal_scope($2))
                 FOR UPDATE OF b",
            )
            .bind(block_id)
            .bind(principal_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            if session.try_get::<bool, _>("closed")? {
                return Err(StorageError::ConflictWith("BENCHMARK_ALREADY_CLOSED"));
            }

            let form_id: String = session.try_get("form_id")?;
            let mode: String = session.try_get("mode")?;

            let total_items: i64 = sqlx::query_scalar(
                "SELECT count(*)::bigint FROM c2gm.benchmark_form_items WHERE form_id = $1",
            )
            .bind(&form_id)
            .fetch_one(&mut **tx)
            .await?;

            let existing_runs: Vec<(String, bool)> = sqlx::query_as(
                "SELECT r.run_id::text,
                        EXISTS(SELECT FROM c2gm.submissions s WHERE s.run_id = r.run_id) AS has_sub
                 FROM c2gm.runs r
                 WHERE r.block_id = $1
                 ORDER BY r.created_at ASC, r.run_id ASC",
            )
            .bind(block_id)
            .fetch_all(&mut **tx)
            .await?;

            let served_count = existing_runs.len() as i32;
            if let Some((latest_run_id, has_sub)) = existing_runs.last()
                && !*has_sub
            {
                let view = run_start_view(tx, latest_run_id).await?;
                return Ok(json!({
                    "done": false,
                    "currentOrdinal": served_count,
                    "totalItems": total_items,
                    "run": view,
                }));
            }

            let next_ordinal = served_count + 1;
            if i64::from(next_ordinal) > total_items {
                return Ok(json!({
                    "done": true,
                    "currentOrdinal": total_items,
                    "totalItems": total_items,
                    "run": Value::Null,
                }));
            }

            let member_row = sqlx::query(
                "SELECT bfi.ordinal, p.position_id::text, bfi.exercise_version_id::text,
                        p.position_key, ev.drill,
                        cv.exercise_version_id IS NOT DISTINCT FROM bfi.exercise_version_id
                          AND cv.status = 'VALIDATED' AS still_servable
                 FROM c2gm.benchmark_form_items bfi
                 JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = bfi.exercise_version_id
                 JOIN c2gm.positions p ON p.position_id = ev.position_id
                 LEFT JOIN c2gm.current_exercise_versions cv ON cv.item_id = bfi.item_id
                 WHERE bfi.form_id = $1 AND bfi.ordinal = $2",
            )
            .bind(&form_id)
            .bind(next_ordinal)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            if !member_row.try_get::<bool, _>("still_servable")? {
                return Err(StorageError::ConflictWith("FORM_RETIRED"));
            }

            let member = FormMemberRow {
                ordinal: member_row.try_get("ordinal")?,
                position_id: member_row.try_get("position_id")?,
                exercise_version_id: member_row.try_get("exercise_version_id")?,
                position_key: member_row.try_get("position_key")?,
                drill: member_row.try_get("drill")?,
            };
            let run =
                create_member_run(tx, block_id, principal_id, principal_id, &mode, &member).await?;

            Ok(json!({
                "done": false,
                "currentOrdinal": next_ordinal,
                "totalItems": total_items,
                "run": run,
            }))
        },
    )
    .await
}

/// Closes or queues closing of a benchmark session (`T-032-05`).
pub async fn close_benchmark(
    pool: &PgPool,
    principal_id: &str,
    block_id: &str,
    command_key: &str,
    abandoned: bool,
) -> Result<(u16, Value), StorageError> {
    let digest = command_digest(json!({"blockId": block_id, "abandoned": abandoned}))?;
    let body = with_receipt(
        pool,
        principal_id,
        "BENCHMARK_CLOSE",
        command_key,
        &digest,
        async |tx| {
            lock_principal_scope(tx, principal_id).await?;

            let session = sqlx::query(
                "SELECT bs.block_id::text, bs.principal_id::text AS owner_principal_id,
                        bs.form_id::text, b.closed_at IS NOT NULL AS closed
                 FROM c2gm.benchmark_sessions bs
                 JOIN c2gm.training_blocks b USING(block_id)
                 WHERE bs.block_id = $1
                   AND bs.principal_id IN (SELECT c2gm.principal_scope($2))
                 FOR UPDATE OF b",
            )
            .bind(block_id)
            .bind(principal_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            if session.try_get::<bool, _>("closed")? {
                return Err(StorageError::ConflictWith("BENCHMARK_ALREADY_CLOSED"));
            }

            if abandoned {
                let result = finalize_benchmark_abandoned_in_tx(tx, block_id).await?;
                return Ok(json!({
                    "blockId": block_id,
                    "state": "CLOSED",
                    "result": result,
                }));
            }

            let form_id: String = session.try_get("form_id")?;
            let owner_principal_id: String = session.try_get("owner_principal_id")?;
            let total_items: i64 = sqlx::query_scalar(
                "SELECT count(*)::bigint FROM c2gm.benchmark_form_items WHERE form_id = $1",
            )
            .bind(&form_id)
            .fetch_one(&mut **tx)
            .await?;
            let submitted_runs: i64 = sqlx::query_scalar(
                "SELECT count(*)::bigint
                 FROM c2gm.runs r
                 WHERE r.block_id = $1
                   AND EXISTS (SELECT FROM c2gm.submissions s WHERE s.run_id = r.run_id)",
            )
            .bind(block_id)
            .fetch_one(&mut **tx)
            .await?;

            if submitted_runs < total_items {
                return Err(StorageError::ConflictWith(
                    "BENCHMARK_INCOMPLETE_SUBMISSIONS",
                ));
            }

            sqlx::query(
                "INSERT INTO c2gm.benchmark_close_requests(block_id, principal_id, abandoned)
                 VALUES($1, $2, false)
                 ON CONFLICT (block_id) DO NOTHING",
            )
            .bind(block_id)
            .bind(&owner_principal_id)
            .execute(&mut **tx)
            .await?;

            if let Some(result) = try_finalize_benchmark_close(tx, block_id).await? {
                Ok(json!({
                    "blockId": block_id,
                    "state": "CLOSED",
                    "result": result,
                }))
            } else {
                Ok(json!({
                    "blockId": block_id,
                    "state": "CLOSING_PENDING_AUDITS",
                    "result": Value::Null,
                }))
            }
        },
    )
    .await?;

    let status = if body.get("state").and_then(Value::as_str) == Some("CLOSING_PENDING_AUDITS") {
        202
    } else {
        200
    };
    Ok((status, body))
}

async fn finalize_benchmark_abandoned_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    block_id: &str,
) -> Result<Value, StorageError> {
    let row = sqlx::query(
        "SELECT bs.principal_id::text, bs.form_id::text, bs.conditions,
                (SELECT count(*)::integer FROM c2gm.runs r WHERE r.block_id = bs.block_id) AS served_members
         FROM c2gm.benchmark_sessions bs
         WHERE bs.block_id = $1",
    )
    .bind(block_id)
    .fetch_one(&mut **tx)
    .await?;

    let principal_id: String = row.try_get("principal_id")?;
    let form_id: String = row.try_get("form_id")?;
    let conditions: Value = row.try_get("conditions")?;
    let served_members: i32 = row.try_get("served_members")?;

    close_session(tx, block_id, true).await?;

    let result_id = random_entity_id("bres")?;
    sqlx::query(
        "INSERT INTO c2gm.benchmark_results(
           result_id, principal_id, block_id, form_id, kind, conditions, figures, served_members
         ) VALUES($1, $2, $3, $4, 'INCOMPLETE', $5, NULL, $6)",
    )
    .bind(&result_id)
    .bind(&principal_id)
    .bind(block_id)
    .bind(&form_id)
    .bind(&conditions)
    .bind(served_members)
    .execute(&mut **tx)
    .await?;

    Ok(json!({
        "resultId": result_id,
        "blockId": block_id,
        "formId": form_id,
        "kind": "INCOMPLETE",
        "conditions": conditions,
        "figures": Value::Null,
        "servedMembers": served_members,
    }))
}

#[derive(sqlx::FromRow)]
struct MemberOutcomeRow {
    skill: String,
    analysis_origin: String,
    decision: String,
}

/// Checks if a deferred benchmark close request is ready and commits `benchmark_results` + closes the session in `tx` (`T-032-05`).
pub async fn try_finalize_benchmark_close(
    tx: &mut Transaction<'_, Postgres>,
    block_id: &str,
) -> Result<Option<Value>, StorageError> {
    if !schema_ready(tx).await? {
        return Ok(None);
    }

    let req = sqlx::query(
        "SELECT bs.block_id::text, bs.principal_id::text, bs.form_id::text, bs.conditions,
                f.skill_mix, b.closed_at IS NOT NULL AS closed, cr.abandoned
         FROM c2gm.benchmark_close_requests cr
         JOIN c2gm.benchmark_sessions bs USING(block_id)
         JOIN c2gm.benchmark_forms f USING(form_id)
         JOIN c2gm.training_blocks b USING(block_id)
         WHERE cr.block_id = $1
         FOR UPDATE OF b",
    )
    .bind(block_id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(req) = req else {
        return Ok(None);
    };
    if req.try_get::<bool, _>("closed")? {
        return Ok(None);
    }
    if req.try_get::<bool, _>("abandoned")? {
        return finalize_benchmark_abandoned_in_tx(tx, block_id)
            .await
            .map(Some);
    }

    let principal_id: String = req.try_get("principal_id")?;
    let form_id: String = req.try_get("form_id")?;
    let conditions: Value = req.try_get("conditions")?;
    let skill_mix: BTreeMap<String, i64> = serde_json::from_value(req.try_get("skill_mix")?)
        .map_err(|_| StorageError::Invalid("INVALID_SKILL_MIX"))?;

    let total_items: i64 = sqlx::query_scalar(
        "SELECT count(*)::bigint FROM c2gm.benchmark_form_items WHERE form_id = $1",
    )
    .bind(&form_id)
    .fetch_one(&mut **tx)
    .await?;

    let served_runs: i64 =
        sqlx::query_scalar("SELECT count(*)::bigint FROM c2gm.runs WHERE block_id = $1")
            .bind(block_id)
            .fetch_one(&mut **tx)
            .await?;
    if served_runs < total_items {
        return Ok(None);
    }

    let pending_or_incomplete: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.runs r
           LEFT JOIN c2gm.submissions s1 ON s1.run_id = r.run_id AND s1.attempt_index = 1
           LEFT JOIN c2gm.outcome_records o ON o.submission_id = s1.submission_id
           LEFT JOIN c2gm.resolutions res ON res.run_id = r.run_id
           WHERE r.block_id = $1
             AND (
               s1.submission_id IS NULL
               OR o.submission_id IS NULL
               OR res.run_id IS NULL
               OR EXISTS(
                 SELECT FROM c2gm.audit_jobs j
                 WHERE j.submission_id = s1.submission_id
                   AND j.state IN ('QUEUED', 'RUNNING')
               )
             )
         )",
    )
    .bind(block_id)
    .fetch_one(&mut **tx)
    .await?;
    if pending_or_incomplete {
        return Ok(None);
    }

    let member_rows: Vec<MemberOutcomeRow> = sqlx::query_as(
        "SELECT ev.skill, r.analysis_origin, o.decision
         FROM c2gm.runs r
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = r.exercise_version_id
         JOIN c2gm.submissions s1 ON s1.run_id = r.run_id AND s1.attempt_index = 1
         JOIN c2gm.outcome_records o ON o.submission_id = s1.submission_id
         WHERE r.block_id = $1
         ORDER BY r.created_at ASC, r.run_id ASC",
    )
    .bind(block_id)
    .fetch_all(&mut **tx)
    .await?;

    let spec = settings::current_spec_conn(tx)
        .await
        .map_err(|_| StorageError::Invalid("INVALID_SETTINGS"))?;

    let mut per_skill = Map::new();
    let mut repeats_total = 0u64;
    let mut all_skills_meet_share = true;
    let mut assessed_total = 0i64;
    let mut unassessed_total = 0i64;
    let mut total_score = 0.0f64;

    let mut skills_order: BTreeSet<String> = skill_mix.keys().cloned().collect();
    for m in &member_rows {
        skills_order.insert(m.skill.clone());
    }

    for skill in skills_order {
        let required_count = *skill_mix.get(&skill).unwrap_or(&0);
        let mut assessed = 0i64;
        let mut unassessed = 0i64;
        let mut repeat_exposure = 0i64;
        let mut full = 0i64;
        let mut partial = 0i64;
        let mut not_yet = 0i64;
        let mut score = 0.0f64;

        for m in member_rows.iter().filter(|row| row.skill == skill) {
            if m.analysis_origin != "FIRST_EXPOSURE" {
                repeat_exposure += 1;
                repeats_total += 1;
                continue;
            }
            match m.decision.as_str() {
                "FULL" => {
                    assessed += 1;
                    full += 1;
                    score += 1.0;
                }
                "PARTIAL" => {
                    assessed += 1;
                    partial += 1;
                    score += 0.5;
                }
                "NOT_YET" => {
                    assessed += 1;
                    not_yet += 1;
                }
                _ => {
                    unassessed += 1;
                }
            }
        }

        if required_count > 0 {
            let share = (assessed as f64) / (required_count as f64);
            if share + 1e-9 < spec.benchmark_min_assessed_share {
                all_skills_meet_share = false;
            }
        }
        assessed_total += assessed;
        unassessed_total += unassessed;
        total_score += score;

        per_skill.insert(
            skill,
            json!({
                "total": required_count,
                "assessed": assessed,
                "unassessed": unassessed,
                "repeatExposure": repeat_exposure,
                "full": full,
                "partial": partial,
                "notYet": not_yet,
                "score": score,
                "maxScore": assessed as f64,
                "accuracy": if assessed > 0 { Some(score / (assessed as f64)) } else { None::<f64> },
            }),
        );
    }

    let complete =
        all_skills_meet_share && repeats_total <= u64::from(spec.benchmark_max_repeat_members);
    let kind = if !complete {
        "INCOMPLETE"
    } else {
        let has_baseline: bool = sqlx::query_scalar(
            "SELECT EXISTS(
               SELECT FROM c2gm.benchmark_results br
               WHERE br.principal_id IN (SELECT c2gm.principal_scope($1))
                 AND br.kind = 'BASELINE'
             )",
        )
        .bind(&principal_id)
        .fetch_one(&mut **tx)
        .await?;
        if has_baseline { "RETEST" } else { "BASELINE" }
    };

    let figures = json!({
        "totalItems": total_items,
        "assessed": assessed_total,
        "unassessed": unassessed_total,
        "repeatExposure": repeats_total,
        "score": total_score,
        "maxScore": assessed_total as f64,
        "accuracy": if assessed_total > 0 { Some(total_score / (assessed_total as f64)) } else { None::<f64> },
        "perSkill": per_skill,
    });

    close_session(tx, block_id, false).await?;

    let result_id = random_entity_id("bres")?;
    sqlx::query(
        "INSERT INTO c2gm.benchmark_results(
           result_id, principal_id, block_id, form_id, kind, conditions, figures, served_members
         ) VALUES($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(&result_id)
    .bind(&principal_id)
    .bind(block_id)
    .bind(&form_id)
    .bind(kind)
    .bind(&conditions)
    .bind(&figures)
    .bind(served_runs as i32)
    .execute(&mut **tx)
    .await?;

    Ok(Some(json!({
        "resultId": result_id,
        "blockId": block_id,
        "formId": form_id,
        "kind": kind,
        "conditions": conditions,
        "figures": figures,
        "servedMembers": served_runs,
    })))
}

/// Extends `apply_job_ending` for deep-analysis benchmark items (`T-032-04`) and pending closes (`T-032-05`).
pub(crate) async fn advance_benchmark_run(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    recovery_limit: u32,
) -> Result<bool, sqlx::Error> {
    if !schema_ready(tx).await? {
        return Ok(false);
    }

    let run_row = sqlx::query(
        "SELECT r.run_id::text, r.state, r.purpose, r.review_policy, r.block_id::text,
                COALESCE(ev.truth_source_type, 'RUBRIC') AS truth_source_type,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS resolved
         FROM c2gm.runs r
         LEFT JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = r.exercise_version_id
         WHERE r.run_id = $1",
    )
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(run_row) = run_row else {
        return Ok(false);
    };
    if run_row.try_get::<Option<String>, _>("purpose")?.as_deref() != Some("BENCHMARK") {
        return Ok(false);
    }

    let block_id: Option<String> = run_row.try_get("block_id")?;
    let mut changed = false;

    if run_row
        .try_get::<Option<String>, _>("review_policy")?
        .as_deref()
        == Some("DEFERRED")
        && run_row.try_get::<String, _>("truth_source_type")? == "RUBRIC"
        && !run_row.try_get::<bool, _>("resolved")?
    {
        let sub_row = sqlx::query(
            "SELECT s.submission_id::text, s.manifest_sha256::text, s.snapshot_sha256::text,
                    EXISTS(
                      SELECT FROM c2gm.audit_jobs j
                      WHERE j.submission_id = s.submission_id AND j.state IN ('QUEUED', 'RUNNING')
                    ) AS has_live_job,
                    (SELECT count(*)::bigint FROM c2gm.audit_jobs j
                     WHERE j.submission_id = s.submission_id AND j.kind = 'RECOVERY') AS recovery_count,
                    ab.audit_id::text AS baseline_audit_id,
                    (a.faults IS NOT NULL AND jsonb_array_length(a.faults) > 0) AS has_faults,
                    o.decision AS outcome_decision
             FROM c2gm.submissions s
             LEFT JOIN c2gm.audit_baselines ab ON ab.submission_id = s.submission_id
             LEFT JOIN c2gm.audits a ON a.audit_id = ab.audit_id
             LEFT JOIN c2gm.outcome_records o ON o.submission_id = s.submission_id
             WHERE s.run_id = $1 AND s.attempt_index = 1",
        )
        .bind(run_id)
        .fetch_optional(&mut **tx)
        .await?;

        if let Some(sub) = sub_row {
            let sub_id: String = sub.try_get("submission_id")?;
            let baseline_audit_id: Option<String> = sub.try_get("baseline_audit_id")?;
            let has_live_job: bool = sub.try_get("has_live_job")?;
            let recovery_count: i64 = sub.try_get("recovery_count")?;
            let outcome_decision: Option<String> = sub.try_get("outcome_decision")?;

            if let Some(ref audit_id) = baseline_audit_id {
                let has_faults: bool = sub.try_get("has_faults")?;
                let (outcome, verification) = if has_faults {
                    (
                        ResolutionOutcome::ClosedWithoutCorrection,
                        ResolutionVerification::ReviewPolicy {
                            audit_id: Some(audit_id.as_str()),
                        },
                    )
                } else {
                    (
                        ResolutionOutcome::InitialSuccess,
                        ResolutionVerification::Submission {
                            audit_id: audit_id.as_str(),
                        },
                    )
                };
                insert_resolution(
                    tx,
                    &ResolutionInput {
                        run_id,
                        initial_submission_id: Some(&sub_id),
                        initial_audit_id: Some(audit_id),
                        final_submission_id: Some(&sub_id),
                        outcome,
                        verification,
                    },
                )
                .await
                .map_err(|e| match e {
                    StorageError::Database(db) => db,
                    other => sqlx::Error::Protocol(other.to_string()),
                })?;
                changed = true;
            } else if !has_live_job {
                if outcome_decision.as_deref() == Some("NOT_ASSESSED")
                    || recovery_count >= i64::from(recovery_limit)
                {
                    insert_resolution(
                        tx,
                        &ResolutionInput {
                            run_id,
                            initial_submission_id: Some(&sub_id),
                            initial_audit_id: None,
                            final_submission_id: Some(&sub_id),
                            outcome: ResolutionOutcome::ClosedNotAssessed,
                            verification: ResolutionVerification::ReviewPolicy { audit_id: None },
                        },
                    )
                    .await
                    .map_err(|e| match e {
                        StorageError::Database(db) => db,
                        other => sqlx::Error::Protocol(other.to_string()),
                    })?;
                    changed = true;
                } else {
                    let manifest_sha256: String = sub.try_get("manifest_sha256")?;
                    let snapshot_sha256: String = sub.try_get("snapshot_sha256")?;
                    let job_id: Option<String> = sqlx::query_scalar(
                        "INSERT INTO c2gm.audit_jobs(job_id, submission_id, manifest_sha256, input_sha256, kind)
                         VALUES(gen_random_uuid()::text, $1, $2, $3, 'RECOVERY')
                         ON CONFLICT (submission_id) WHERE kind IN ('INITIAL','RECOVERY') AND state IN ('QUEUED','RUNNING')
                         DO NOTHING RETURNING job_id::text",
                    )
                    .bind(&sub_id)
                    .bind(&manifest_sha256)
                    .bind(&snapshot_sha256)
                    .fetch_optional(&mut **tx)
                    .await?;
                    if let Some(job_id) = job_id {
                        reserve_coverage(tx, &job_id, &snapshot_sha256, &manifest_sha256)
                            .await
                            .map_err(|e| match e {
                                StorageError::Database(db) => db,
                                other => sqlx::Error::Protocol(other.to_string()),
                            })?;
                        changed = true;
                    }
                }
            }
        }
    }

    if let Some(ref bid) = block_id
        && try_finalize_benchmark_close(tx, bid)
            .await
            .map_err(|e| match e {
                StorageError::Database(db) => db,
                other => sqlx::Error::Protocol(other.to_string()),
            })?
            .is_some()
    {
        changed = true;
    }

    Ok(changed)
}

/// Periodic abandonment sweep for open benchmarks idle beyond `settings.benchmarkAbandonAfterHours` (`T-032-05`).
pub async fn abandon_expired_benchmarks(
    pool: &PgPool,
    now_ms: Option<i64>,
    limit: i64,
) -> Result<u64, StorageError> {
    if limit <= 0 {
        return Ok(0);
    }
    let mut conn = pool.acquire().await?;
    if !schema_ready(&mut conn).await? {
        return Ok(0);
    }
    let spec = settings::current_spec_conn(&mut conn)
        .await
        .map_err(|_| StorageError::Invalid("INVALID_SETTINGS"))?;
    let abandon_hours = i32::try_from(spec.benchmark_abandon_after_hours)
        .map_err(|_| StorageError::Invalid("INVALID_SETTINGS"))?;
    drop(conn);

    let predicate = "
      b.kind = 'BENCHMARK'
      AND b.closed_at IS NULL
      AND p.erased_at IS NULL
      AND GREATEST(
        b.started_at,
        COALESCE((SELECT max(r.created_at) FROM c2gm.runs r WHERE r.block_id = b.block_id), '-infinity'::timestamptz),
        COALESCE((SELECT max(s.created_at) FROM c2gm.submissions s JOIN c2gm.runs r USING(run_id) WHERE r.block_id = b.block_id), '-infinity'::timestamptz)
      ) < (COALESCE(to_timestamp($1::double precision / 1000.0), clock_timestamp()) - make_interval(hours => $2))
    ";

    let select_sql = format!(
        "SELECT b.block_id::text
         FROM c2gm.training_blocks b
         JOIN c2gm.benchmark_sessions bs USING(block_id)
         JOIN c2gm.principals p ON p.principal_id = b.principal_id
         WHERE {predicate}
         ORDER BY b.started_at ASC, b.block_id ASC
         LIMIT $3"
    );
    let candidate_ids: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(select_sql))
        .bind(now_ms.map(|ms| ms as f64))
        .bind(abandon_hours)
        .bind(limit)
        .fetch_all(pool)
        .await?;

    let recheck_sql = format!(
        "SELECT b.block_id::text
         FROM c2gm.training_blocks b
         JOIN c2gm.benchmark_sessions bs USING(block_id)
         JOIN c2gm.principals p ON p.principal_id = b.principal_id
         WHERE b.block_id = $3 AND {predicate}
         FOR UPDATE OF b SKIP LOCKED"
    );

    let mut abandoned = 0u64;
    for block_id in candidate_ids {
        let mut tx = pool.begin().await?;
        let ok: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(recheck_sql.clone()))
            .bind(now_ms.map(|ms| ms as f64))
            .bind(abandon_hours)
            .bind(&block_id)
            .fetch_optional(&mut *tx)
            .await?;
        if ok.is_none() {
            continue;
        }
        finalize_benchmark_abandoned_in_tx(&mut tx, &block_id).await?;
        tx.commit().await?;
        abandoned += 1;
    }

    Ok(abandoned)
}

/// Returns benchmark baseline / cooldown / bank availability status for the caller's scope (`T-032-06`).
pub async fn benchmark_status(pool: &PgPool, principal_id: &str) -> Result<Value, StorageError> {
    let mut tx = pool.begin().await?;
    lock_active_principal(&mut tx, principal_id).await?;
    let spec = settings::current_spec_conn(&mut tx)
        .await
        .map_err(|_| StorageError::Invalid("INVALID_SETTINGS"))?;

    let baseline_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.benchmark_results br
           WHERE br.principal_id IN (SELECT c2gm.principal_scope($1))
             AND br.kind = 'BASELINE'
         )",
    )
    .bind(principal_id)
    .fetch_one(&mut *tx)
    .await?;

    let open_block: Option<String> = sqlx::query_scalar(
        "SELECT bs.block_id::text
         FROM c2gm.benchmark_sessions bs
         JOIN c2gm.training_blocks b USING(block_id)
         WHERE bs.principal_id IN (SELECT c2gm.principal_scope($1))
           AND b.closed_at IS NULL
         ORDER BY bs.created_at DESC
         LIMIT 1",
    )
    .bind(principal_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (cooldown_active, next_eligible_at): (bool, Option<String>) = if spec
        .benchmark_min_interval_days
        == 0
    {
        (false, None)
    } else {
        sqlx::query_as(
                "SELECT
                   COALESCE(max(bs.created_at) + make_interval(days => $2) > clock_timestamp(), false),
                   CASE WHEN max(bs.created_at) IS NOT NULL
                          AND max(bs.created_at) + make_interval(days => $2) > clock_timestamp()
                        THEN to_char((max(bs.created_at) + make_interval(days => $2)) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
                        ELSE NULL END
                 FROM c2gm.benchmark_sessions bs
                 WHERE bs.principal_id IN (SELECT c2gm.principal_scope($1))",
            )
            .bind(principal_id)
            .bind(spec.benchmark_min_interval_days as i32)
            .fetch_one(&mut *tx)
            .await?
    };

    let unseen_count = count_unseen_servable_forms(&mut tx, principal_id).await?;
    tx.commit().await?;

    let unseen_form_available = unseen_count > 0;
    let retest_allowed_now = open_block.is_none() && !cooldown_active && unseen_form_available;

    Ok(json!({
        "baselineExists": baseline_exists,
        "openSessionBlockId": open_block,
        "nextEligibleAt": if unseen_form_available { next_eligible_at } else { None },
        "retestAllowedNow": retest_allowed_now,
        "unseenFormAvailable": unseen_form_available,
        "unseenFormCount": unseen_count,
        "minIntervalDays": spec.benchmark_min_interval_days,
        "labelKey": "positions not shown before on chess2gm",
    }))
}

fn conditions_comparable(a: &Value, b: &Value) -> bool {
    a.get("mode") == b.get("mode")
        && a.get("timeLimits") == b.get("timeLimits")
        && a.get("deviceClass") == b.get("deviceClass")
}

/// Lists all benchmark results in the caller's scope with `comparableWith` and honesty labels (`T-032-06`).
pub async fn benchmark_results(pool: &PgPool, principal_id: &str) -> Result<Value, StorageError> {
    let mut tx = pool.begin().await?;
    lock_active_principal(&mut tx, principal_id).await?;

    let rows: Vec<BenchmarkResultRow> = sqlx::query_as(
        "SELECT br.result_id::text,
                br.block_id::text,
                br.form_id::text,
                f.form_family,
                br.kind,
                br.conditions,
                br.figures,
                br.served_members,
                to_char(br.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at,
                EXISTS(
                  SELECT FROM c2gm.benchmark_form_items bfi
                  JOIN c2gm.items i ON i.item_id = bfi.item_id
                  WHERE bfi.form_id = br.form_id
                    AND (i.rights_tag <> 'SYNTHETIC' OR i.source->>'kind' = 'PUBLIC')
                ) AS has_public_item
         FROM c2gm.benchmark_results br
         JOIN c2gm.benchmark_forms f USING(form_id)
         WHERE br.principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY br.created_at ASC, br.result_id ASC",
    )
    .bind(principal_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let results: Vec<Value> = rows
        .iter()
        .map(|row| {
            let comparable_with: Vec<&str> = if row.kind == "INCOMPLETE" {
                Vec::new()
            } else {
                rows.iter()
                    .filter(|other| {
                        other.result_id != row.result_id
                            && other.kind != "INCOMPLETE"
                            && conditions_comparable(&row.conditions, &other.conditions)
                    })
                    .map(|other| other.result_id.as_str())
                    .collect()
            };
            let mut labels = vec!["positions not shown before on chess2gm"];
            if row.has_public_item {
                labels.push("public-set positions may have been met elsewhere");
            }
            json!({
                "resultId": row.result_id,
                "blockId": row.block_id,
                "formId": row.form_id,
                "formFamily": row.form_family,
                "kind": row.kind,
                "conditions": row.conditions,
                "figures": row.figures,
                "servedMembers": row.served_members,
                "comparableWith": comparable_with,
                "labels": labels,
                "labelNote": "Results describe performance on unseen benchmark positions under the recorded conditions, not validated playing strength.",
                "createdAt": row.created_at,
            })
        })
        .collect();

    Ok(json!({ "results": results }))
}
