use std::collections::{BTreeMap, BTreeSet};

use chess2gm_contracts::views::RunPurpose;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};

use crate::{
    allocation::engine::{
        Allocation, AllocationDueReview, AllocationEvidenceRow, AllocationGoal,
        AllocationReasonCode, AllocationSettings, DEPTHS, SKILLS, allocate,
    },
    billing::entitlements::require_pro_in_tx,
    identity::random_hex,
    lessons::{LessonRoutingConfig, routing::recommend_lessons},
    practice_mix::{
        OsRng,
        serve::{ServeMixInput, serve_mix},
        shuffle,
    },
    progression::PROJECTION_VERSION,
    settings,
    storage::{
        StorageError,
        commands::{StartRun, command_digest, create_run_in_session, with_entitled_receipt},
    },
};

const DRAW_LIMIT: i64 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlanSlotKind {
    Review,
    Fixed,
    Mix,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredPlanSlot {
    pub ordinal: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<PlanSlotKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_skill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exercise_version_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default)]
    pub reasons: Vec<AllocationReasonCode>,
}

impl StoredPlanSlot {
    pub fn resolved_kind(&self) -> PlanSlotKind {
        self.kind.unwrap_or_else(|| {
            if self.purpose.as_deref() == Some("REVIEW") {
                PlanSlotKind::Review
            } else {
                PlanSlotKind::Fixed
            }
        })
    }
}

pub fn parse_stored_plan_slots(items: &Value) -> Result<Vec<StoredPlanSlot>, StorageError> {
    let arr = items
        .as_array()
        .ok_or(StorageError::Invalid("INVALID_PLAN_SLOTS"))?;
    let mut slots = Vec::with_capacity(arr.len());
    for entry in arr {
        let slot: StoredPlanSlot = serde_json::from_value(entry.clone())
            .map_err(|_| StorageError::Invalid("INVALID_PLAN_SLOTS"))?;
        if i32::try_from(slot.ordinal).is_err() {
            return Err(StorageError::Invalid("INVALID_PLAN_SLOTS"));
        }
        match slot.resolved_kind() {
            PlanSlotKind::Mix => {
                if slot.item_id.is_some() || slot.exercise_version_id.is_some() {
                    return Err(StorageError::Invalid("INVALID_PLAN_SLOTS"));
                }
            }
            PlanSlotKind::Review | PlanSlotKind::Fixed => {
                let valid = slot
                    .exercise_version_id
                    .as_deref()
                    .is_some_and(crate::http::valid_identifier);
                if !valid {
                    return Err(StorageError::Invalid("INVALID_PLAN_SLOTS"));
                }
            }
        }
        slots.push(slot);
    }
    slots.sort_by_key(|s| s.ordinal);
    Ok(slots)
}

fn public_slots(slots: &[StoredPlanSlot]) -> Vec<Value> {
    slots
        .iter()
        .map(|slot| json!({ "ordinal": slot.ordinal }))
        .collect()
}

#[derive(Debug, Clone)]
pub struct OverridePlanInput {
    pub command_key: String,
    pub skills: Option<Vec<String>>,
    pub depths: Option<Vec<String>>,
    pub difficulty_band: Option<i16>,
}

async fn load_allocation_inputs(
    conn: &mut PgConnection,
    principal_id: &str,
) -> Result<
    (
        Vec<AllocationEvidenceRow>,
        Vec<AllocationDueReview>,
        Option<AllocationGoal>,
    ),
    StorageError,
> {
    let ev_rows = sqlx::query(
        "SELECT skill, depth, purpose,
                sum((decision_counts->>'FULL')::bigint)::bigint AS d_full,
                sum((decision_counts->>'PARTIAL')::bigint)::bigint AS d_part,
                sum((decision_counts->>'NOT_YET')::bigint)::bigint AS d_not,
                sum((justification_counts->>'FULL')::bigint)::bigint AS j_full,
                sum((justification_counts->>'PARTIAL')::bigint)::bigint AS j_part,
                sum((justification_counts->>'NOT_YET')::bigint)::bigint AS j_not
         FROM c2gm.evidence_projection
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND exposure = 'FIRST_EXPOSURE'
           AND projection_version = $2
         GROUP BY skill, depth, purpose",
    )
    .bind(principal_id)
    .bind(PROJECTION_VERSION)
    .fetch_all(&mut *conn)
    .await?;

    let evidence = ev_rows
        .into_iter()
        .map(|r| AllocationEvidenceRow {
            skill: r.get("skill"),
            depth: r.get("depth"),
            purpose: r.get("purpose"),
            decision_full: u64::try_from(r.get::<i64, _>("d_full").max(0)).unwrap_or(0),
            decision_partial: u64::try_from(r.get::<i64, _>("d_part").max(0)).unwrap_or(0),
            decision_not_yet: u64::try_from(r.get::<i64, _>("d_not").max(0)).unwrap_or(0),
            justification_full: u64::try_from(r.get::<i64, _>("j_full").max(0)).unwrap_or(0),
            justification_partial: u64::try_from(r.get::<i64, _>("j_part").max(0)).unwrap_or(0),
            justification_not_yet: u64::try_from(r.get::<i64, _>("j_not").max(0)).unwrap_or(0),
        })
        .collect();

    let due_rows = sqlx::query(
        "SELECT ev.skill, count(*)::bigint AS cnt
         FROM c2gm.review_schedule rs
         JOIN c2gm.current_exercise_versions cv ON cv.item_id = rs.item_id
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
         JOIN c2gm.items i ON i.item_id = cv.item_id
         WHERE rs.principal_id IN (SELECT c2gm.principal_scope($1))
           AND rs.due_at <= clock_timestamp()
           AND cv.status = 'VALIDATED'
           AND i.pool = 'TRAINING'
           AND i.owner_principal_id IS NULL
         GROUP BY ev.skill",
    )
    .bind(principal_id)
    .fetch_all(&mut *conn)
    .await?;

    let due_reviews = due_rows
        .into_iter()
        .map(|r| AllocationDueReview {
            skill: r.get("skill"),
            count: u64::try_from(r.get::<i64, _>("cnt").max(0)).unwrap_or(0),
        })
        .collect();

    let goal_row = sqlx::query(
        "SELECT weighting_enabled, detail
         FROM c2gm.goals
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND ended_at IS NULL
         ORDER BY created_at DESC, goal_id DESC
         LIMIT 1",
    )
    .bind(principal_id)
    .fetch_optional(&mut *conn)
    .await?;

    let goal = goal_row.map(|r| {
        let weighting_enabled: bool = r.get("weighting_enabled");
        let detail: Value = r.get("detail");
        let target_skills = detail
            .get("skills")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        AllocationGoal {
            weighting_enabled,
            target_skills,
        }
    });

    Ok((evidence, due_reviews, goal))
}

fn suggest_difficulty(evidence: &[AllocationEvidenceRow]) -> Option<Value> {
    let mut recent_total = 0u64;
    let mut recent_full = 0u64;
    for r in evidence {
        if matches!(
            r.purpose.as_str(),
            "LESSON_ATTEMPT" | "CALIBRATION" | "BENCHMARK"
        ) {
            continue;
        }
        recent_total += r.decision_full + r.decision_partial + r.decision_not_yet;
        recent_full += r.decision_full;
    }
    if recent_total < 8 {
        return None;
    }
    let acc = recent_full as f64 / recent_total as f64;
    if acc >= 0.85 {
        Some(json!({
            "suggestedDifficultyDelta": 1,
            "reason": "HIGH_RECENT_FIRST_EXPOSURE_ACCURACY",
            "sampleSize": recent_total,
            "accuracy": acc,
            "requiresOverrideConfirmation": true,
        }))
    } else if acc <= 0.35 {
        Some(json!({
            "suggestedDifficultyDelta": -1,
            "reason": "LOW_RECENT_FIRST_EXPOSURE_ACCURACY",
            "sampleSize": recent_total,
            "accuracy": acc,
            "requiresOverrideConfirmation": true,
        }))
    } else {
        None
    }
}

#[derive(Debug, sqlx::FromRow)]
struct DueCandidate {
    item_id: String,
    exercise_version_id: String,
    position_key: Option<String>,
    skill: String,
}

#[derive(Debug, sqlx::FromRow)]
struct DrawnItem {
    item_id: String,
    exercise_version_id: String,
    position_key: String,
    skill: String,
    fits_mix: bool,
}

struct ItemDraw<'a> {
    skills: &'a [String],
    depths: &'a [String],
    difficulty_band: Option<i16>,
}

struct SlotFilter<'a> {
    skills: &'a BTreeSet<String>,
    depths: &'a BTreeSet<String>,
    difficulty_band: Option<i16>,
    is_override: bool,
}

async fn draw_unseen_item(
    conn: &mut PgConnection,
    scope: &[String],
    draw: ItemDraw<'_>,
    used_items: &BTreeSet<String>,
    used_positions: &BTreeSet<String>,
) -> Result<Option<DrawnItem>, StorageError> {
    let used_items: Vec<&str> = used_items.iter().map(String::as_str).collect();
    let used_positions: Vec<&str> = used_positions.iter().map(String::as_str).collect();
    let cursor = random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
    let mut rows = Vec::new();
    for (from, until) in [(Some(&cursor), None), (None, Some(&cursor))] {
        let missing = DRAW_LIMIT - rows.len() as i64;
        if missing <= 0 {
            break;
        }
        rows.extend(
            sqlx::query_as::<_, DrawnItem>(
                "SELECT m.item_id::text, m.exercise_version_id::text, m.position_key,
                        m.skill, m.fits_mix
                 FROM c2gm.mix_items m
                 WHERE ($2::text IS NULL OR m.selection_key >= $2)
                   AND ($8::text IS NULL OR m.selection_key < $8)
                   AND m.skill = ANY($3)
                   AND m.depth = ANY($4)
                   AND ($5::smallint IS NULL OR m.difficulty_band = $5)
                   AND NOT (m.item_id = ANY($6))
                   AND NOT (m.position_key = ANY($7))
                   AND NOT EXISTS (
                     SELECT FROM c2gm.exposures ex
                     WHERE ex.position_key = m.position_key AND ex.principal_id = ANY($1)
                   )
                 ORDER BY m.selection_key ASC
                 LIMIT $9",
            )
            .bind(scope)
            .bind(from)
            .bind(draw.skills)
            .bind(draw.depths)
            .bind(draw.difficulty_band)
            .bind(&used_items)
            .bind(&used_positions)
            .bind(until)
            .bind(missing)
            .fetch_all(&mut *conn)
            .await?,
        );
    }
    if rows.is_empty() {
        return Ok(None);
    }
    shuffle(&mut rows, &mut OsRng).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
    Ok(rows.pop())
}

fn build_desired_targets(
    allocation: &Allocation,
    allowed_skills: &BTreeSet<String>,
    allowed_depths: &BTreeSet<String>,
    total_slots: usize,
) -> Vec<(String, String)> {
    let active_skills: Vec<&String> = allocation
        .skill_shares
        .keys()
        .filter(|s| allowed_skills.contains(*s))
        .collect();
    let skill_weight_sum: f64 = active_skills
        .iter()
        .map(|s| allocation.skill_shares[*s].share)
        .sum::<f64>()
        .max(1e-9);

    let active_depths: Vec<&String> = allocation
        .depth_shares
        .keys()
        .filter(|d| allowed_depths.contains(*d))
        .collect();
    let depth_weight_sum: f64 = active_depths
        .iter()
        .map(|d| allocation.depth_shares[*d].share)
        .sum::<f64>()
        .max(1e-9);

    let mut target_counts: Vec<(usize, String, String)> = Vec::new();
    for s in &active_skills {
        let s_share = allocation.skill_shares[*s].share / skill_weight_sum;
        for d in &active_depths {
            let d_share = allocation.depth_shares[*d].share / depth_weight_sum;
            let raw = s_share * d_share * (total_slots as f64);
            target_counts.push((raw.round() as usize, (*s).clone(), (*d).clone()));
        }
    }
    target_counts.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));

    let mut desired_targets = Vec::new();
    for (cnt, s, d) in &target_counts {
        for _ in 0..*cnt {
            if desired_targets.len() < total_slots {
                desired_targets.push((s.clone(), d.clone()));
            }
        }
    }
    if !active_skills.is_empty() && !active_depths.is_empty() {
        let mut idx = 0usize;
        while desired_targets.len() < total_slots {
            let s = active_skills[idx % active_skills.len()].clone();
            let d = active_depths[(idx / active_skills.len()) % active_depths.len()].clone();
            desired_targets.push((s, d));
            idx += 1;
        }
    }
    desired_targets
}

/// A review stands in for one new position of its own skill, so the other needs keep their share.
fn targets_after_reviews(
    mut targets: Vec<(String, String)>,
    reviews: &[StoredPlanSlot],
) -> Vec<(String, String)> {
    for review in reviews {
        let same_skill = targets
            .iter()
            .rposition(|(skill, _)| review.target_skill.as_ref() == Some(skill));
        match same_skill {
            Some(idx) => {
                targets.remove(idx);
            }
            None => {
                targets.pop();
            }
        }
    }
    targets
}

fn push_review_slot(
    cand: &DueCandidate,
    is_override: bool,
    used_items: &mut BTreeSet<String>,
    used_positions: &mut BTreeSet<String>,
    slots: &mut Vec<StoredPlanSlot>,
) -> bool {
    if used_items.contains(&cand.item_id) {
        return false;
    }
    if let Some(ref pk) = cand.position_key
        && used_positions.contains(pk)
    {
        return false;
    }
    used_items.insert(cand.item_id.clone());
    if let Some(ref pk) = cand.position_key {
        used_positions.insert(pk.clone());
    }
    let mut reasons = vec![AllocationReasonCode::DueReview];
    if is_override {
        reasons.push(AllocationReasonCode::PlayerOverride);
    }
    slots.push(StoredPlanSlot {
        ordinal: slots.len() + 1,
        kind: Some(PlanSlotKind::Review),
        purpose: Some("REVIEW".into()),
        target_skill: Some(cand.skill.clone()),
        item_id: Some(cand.item_id.clone()),
        exercise_version_id: Some(cand.exercise_version_id.clone()),
        source: Some("DUE_REVIEW".into()),
        reasons,
    });
    true
}

async fn select_plan_slots(
    conn: &mut PgConnection,
    principal_id: &str,
    total_slots: usize,
    allocation: &Allocation,
    filter: SlotFilter<'_>,
) -> Result<
    (
        Vec<StoredPlanSlot>,
        BTreeMap<String, Vec<AllocationReasonCode>>,
    ),
    StorageError,
> {
    let SlotFilter {
        skills: allowed_skills,
        depths: allowed_depths,
        difficulty_band,
        is_override,
    } = filter;

    let scope: Vec<String> = sqlx::query_scalar("SELECT c2gm.principal_scope($1)::text")
        .bind(principal_id)
        .fetch_all(&mut *conn)
        .await?;

    let allowed_skills_list: Vec<String> = allowed_skills.iter().cloned().collect();
    let allowed_depths_list: Vec<String> = allowed_depths.iter().cloned().collect();
    let due_fetch_limit = (total_slots as i64).saturating_mul(8).max(64);
    let due_candidates: Vec<DueCandidate> = sqlx::query_as(
        "SELECT cv.item_id::text, cv.exercise_version_id::text, p.position_key,
                ev.skill
         FROM c2gm.review_schedule rs
         JOIN c2gm.current_exercise_versions cv ON cv.item_id = rs.item_id
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
         JOIN c2gm.items i ON i.item_id = cv.item_id
         JOIN c2gm.positions p ON p.position_id = ev.position_id
         WHERE rs.principal_id = ANY($1)
           AND rs.due_at <= clock_timestamp()
           AND cv.status = 'VALIDATED'
           AND i.pool = 'TRAINING'
           AND i.owner_principal_id IS NULL
           AND ($2::smallint IS NULL OR ev.difficulty_band = $2)
           AND ev.skill = ANY($4)
           AND ev.depth = ANY($5)
           AND (
             rs.kind IN ('RETENTION', 'MAINTENANCE')
             OR NOT EXISTS (
               SELECT FROM c2gm.exposures ex
               WHERE ex.position_key = p.position_key
                 AND ex.principal_id = ANY($1)
             )
           )
         ORDER BY rs.due_at ASC, rs.item_id ASC
         LIMIT $3",
    )
    .bind(&scope)
    .bind(difficulty_band)
    .bind(due_fetch_limit)
    .bind(&allowed_skills_list)
    .bind(&allowed_depths_list)
    .fetch_all(&mut *conn)
    .await?;

    let desired_targets =
        build_desired_targets(allocation, allowed_skills, allowed_depths, total_slots);

    let review_cap = total_slots.div_ceil(2);
    let mut used_items = BTreeSet::new();
    let mut used_positions = BTreeSet::new();
    let mut overflow_reviews = Vec::new();
    let mut slots = Vec::new();
    let mut extra_skill_reasons: BTreeMap<String, Vec<AllocationReasonCode>> = BTreeMap::new();

    for cand in due_candidates {
        if slots.len() < review_cap {
            push_review_slot(
                &cand,
                is_override,
                &mut used_items,
                &mut used_positions,
                &mut slots,
            );
        } else {
            overflow_reviews.push(cand);
        }
    }

    let one_move_depths = ["FLUENCY".to_owned(), "DECISION".to_owned()];
    // Content only shrinks while a plan is built, so an empty search stays empty.
    let mut empty_searches: BTreeSet<(String, bool)> = BTreeSet::new();

    for (skill, depth) in targets_after_reviews(desired_targets, &slots) {
        let deep = depth == "DEEP_ANALYSIS";
        let depths = if is_override || deep {
            std::slice::from_ref(&depth)
        } else {
            &one_move_depths[..]
        };
        let search = (skill.clone(), deep);
        let wanted = if !is_override && empty_searches.contains(&search) {
            None
        } else {
            draw_unseen_item(
                conn,
                &scope,
                ItemDraw {
                    skills: std::slice::from_ref(&skill),
                    depths,
                    difficulty_band,
                },
                &used_items,
                &used_positions,
            )
            .await?
        };
        let (drawn, source, mut reasons) = if let Some(item) = wanted {
            let reasons = allocation
                .skill_shares
                .get(&skill)
                .map(|w| w.reasons.clone())
                .unwrap_or_default();
            (item, "UNSEEN_TRAINING", reasons)
        } else {
            empty_searches.insert(search);
            extra_skill_reasons
                .entry(skill)
                .or_default()
                .push(AllocationReasonCode::NoContent);
            let Some(item) = draw_unseen_item(
                conn,
                &scope,
                ItemDraw {
                    skills: &allowed_skills_list,
                    depths: &allowed_depths_list,
                    difficulty_band,
                },
                &used_items,
                &used_positions,
            )
            .await?
            else {
                break;
            };
            (item, "REDISTRIBUTED", vec![AllocationReasonCode::NoContent])
        };
        if is_override && !reasons.contains(&AllocationReasonCode::PlayerOverride) {
            reasons.push(AllocationReasonCode::PlayerOverride);
        }
        // A mix slot also sets its drawn position aside while building, so every one of them has its own.
        used_items.insert(drawn.item_id.clone());
        used_positions.insert(drawn.position_key);
        let chosen_for_depth = deep && source == "UNSEEN_TRAINING";
        let mixed = drawn.fits_mix && !is_override && !chosen_for_depth;
        let (kind, item_id, exercise_version_id) = if mixed {
            (PlanSlotKind::Mix, None, None)
        } else {
            (
                PlanSlotKind::Fixed,
                Some(drawn.item_id),
                Some(drawn.exercise_version_id),
            )
        };
        slots.push(StoredPlanSlot {
            ordinal: slots.len() + 1,
            kind: Some(kind),
            purpose: Some("PRACTICE".into()),
            target_skill: Some(drawn.skill),
            item_id,
            exercise_version_id,
            source: Some(source.into()),
            reasons,
        });
    }

    for cand in overflow_reviews {
        if slots.len() >= total_slots {
            break;
        }
        push_review_slot(
            &cand,
            is_override,
            &mut used_items,
            &mut used_positions,
            &mut slots,
        );
    }

    shuffle(&mut slots, &mut OsRng).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
    for (idx, slot) in slots.iter_mut().enumerate() {
        slot.ordinal = idx + 1;
    }

    Ok((slots, extra_skill_reasons))
}

/// Computes and persists an immutable adaptive session plan (`T-035-02`).
pub async fn create_plan(
    pool: &PgPool,
    principal_id: &str,
    command_key: &str,
    minutes: i32,
) -> Result<Value, StorageError> {
    if !(1..=240).contains(&minutes) {
        return Err(StorageError::Invalid("INVALID_SESSION_MINUTES"));
    }
    let digest = command_digest(json!({ "minutes": minutes }))?;
    with_entitled_receipt(
        pool,
        principal_id,
        "CREATE_SESSION_PLAN",
        command_key,
        &digest,
        async |tx| {
            require_pro_in_tx(tx, principal_id).await?;

            let sv = settings::current(tx).await?;
            let spec: settings::SettingsSpec = serde_json::from_value(sv.settings.clone())
                .map_err(|_| StorageError::Invalid("INVALID_SETTINGS"))?;
            let weights = AllocationSettings::from_settings_value(spec.allocation.as_ref())
                .map_err(StorageError::Invalid)?;

            let (evidence, due_reviews, goal) = load_allocation_inputs(tx, principal_id).await?;
            let alloc = allocate(&evidence, &due_reviews, goal.as_ref(), &weights);
            let slot_count = ((minutes as usize)
                / usize::try_from(weights.minutes_per_item)
                    .unwrap_or(3)
                    .max(1))
            .clamp(1, weights.max_items_per_session);

            let all_skills: BTreeSet<String> = SKILLS.iter().map(|&s| s.to_owned()).collect();
            let all_depths: BTreeSet<String> = DEPTHS.iter().map(|&d| d.to_owned()).collect();

            let (slots, extra_reasons) = select_plan_slots(
                tx,
                principal_id,
                slot_count,
                &alloc,
                SlotFilter {
                    skills: &all_skills,
                    depths: &all_depths,
                    difficulty_band: None,
                    is_override: false,
                },
            )
            .await?;

            let diff_suggestion = suggest_difficulty(&evidence);
            let lesson_cfg = LessonRoutingConfig::from_settings_value(spec.lesson_routing.as_ref())
                .map_err(StorageError::Invalid)?;
            let recommended = recommend_lessons(tx, principal_id, &lesson_cfg).await?;
            let plan_id = format!(
                "plan-{}",
                random_hex(12).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let reasons_doc = merge_reasons(&alloc, &extra_reasons);
            let alloc_val = serde_json::to_value(&alloc)
                .map_err(|_| StorageError::Invalid("INVALID_ALLOCATION"))?;
            let items_val = serde_json::to_value(&slots)
                .map_err(|_| StorageError::Invalid("INVALID_PLAN_SLOTS"))?;

            sqlx::query(
                "INSERT INTO c2gm.session_plans(
                   plan_id, principal_id, settings_version_id, idempotency_key,
                   parent_plan_id, minutes, allocation, reasons, items, difficulty_suggestion
                 ) VALUES($1, $2, $3, $4, NULL, $5, $6, $7, $8, $9)",
            )
            .bind(&plan_id)
            .bind(principal_id)
            .bind(&sv.settings_version_id)
            .bind(command_key)
            .bind(minutes)
            .bind(&alloc_val)
            .bind(&reasons_doc)
            .bind(&items_val)
            .bind(&diff_suggestion)
            .execute(&mut **tx)
            .await?;

            Ok(json!({
                "planId": plan_id,
                "parentPlanId": Value::Null,
                "settingsVersionId": sv.settings_version_id,
                "minutes": minutes,
                "slots": public_slots(&slots),
                "difficultySuggestion": diff_suggestion,
                "recommendedLessons": recommended,
            }))
        },
    )
    .await
}

/// Applies a player's skill/depth/difficulty override creating an immutable child plan (`T-035-03`).
pub async fn override_plan(
    pool: &PgPool,
    principal_id: &str,
    parent_plan_id: &str,
    input: OverridePlanInput,
) -> Result<Value, StorageError> {
    if input.skills.is_none() && input.depths.is_none() && input.difficulty_band.is_none() {
        return Err(StorageError::Invalid("EMPTY_PLAN_OVERRIDE"));
    }
    if let Some(ref sk) = input.skills
        && (sk.is_empty() || sk.len() > 16 || sk.iter().any(|s| !SKILLS.contains(&s.as_str())))
    {
        return Err(StorageError::Invalid("INVALID_OVERRIDE_SKILL"));
    }
    if let Some(ref dp) = input.depths
        && (dp.is_empty() || dp.len() > 16 || dp.iter().any(|d| !DEPTHS.contains(&d.as_str())))
    {
        return Err(StorageError::Invalid("INVALID_OVERRIDE_DEPTH"));
    }
    if let Some(band) = input.difficulty_band
        && !(1..=5).contains(&band)
    {
        return Err(StorageError::Invalid("INVALID_DIFFICULTY_BAND"));
    }

    let digest = command_digest(json!({
        "parentPlanId": parent_plan_id,
        "skills": input.skills,
        "depths": input.depths,
        "difficultyBand": input.difficulty_band,
    }))?;

    with_entitled_receipt(
        pool,
        principal_id,
        "OVERRIDE_SESSION_PLAN",
        &input.command_key,
        &digest,
        async |tx| {
            require_pro_in_tx(tx, principal_id).await?;

            let parent_row = sqlx::query(
                "SELECT minutes
                 FROM c2gm.session_plans
                 WHERE plan_id = $1
                   AND principal_id IN (SELECT c2gm.principal_scope($2))",
            )
            .bind(parent_plan_id)
            .bind(principal_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;
            let minutes: i32 = parent_row.get("minutes");

            let sv = settings::current(tx).await?;
            let spec: settings::SettingsSpec = serde_json::from_value(sv.settings.clone())
                .map_err(|_| StorageError::Invalid("INVALID_SETTINGS"))?;
            let weights = AllocationSettings::from_settings_value(spec.allocation.as_ref())
                .map_err(StorageError::Invalid)?;

            let (evidence, due_reviews, goal) = load_allocation_inputs(tx, principal_id).await?;
            let alloc = allocate(&evidence, &due_reviews, goal.as_ref(), &weights);
            let slot_count = ((minutes as usize)
                / usize::try_from(weights.minutes_per_item)
                    .unwrap_or(3)
                    .max(1))
            .clamp(1, weights.max_items_per_session);

            let allowed_skills: BTreeSet<String> = match &input.skills {
                Some(sk) => sk.iter().cloned().collect(),
                None => SKILLS.iter().map(|&s| s.to_owned()).collect(),
            };
            let allowed_depths: BTreeSet<String> = match &input.depths {
                Some(dp) => dp.iter().cloned().collect(),
                None => DEPTHS.iter().map(|&d| d.to_owned()).collect(),
            };

            let (slots, extra_reasons) = select_plan_slots(
                tx,
                principal_id,
                slot_count,
                &alloc,
                SlotFilter {
                    skills: &allowed_skills,
                    depths: &allowed_depths,
                    difficulty_band: input.difficulty_band,
                    is_override: true,
                },
            )
            .await?;

            if slots.is_empty() {
                return Err(StorageError::Invalid("NO_CONTENT_FOR_OVERRIDE"));
            }

            let lesson_cfg = LessonRoutingConfig::from_settings_value(spec.lesson_routing.as_ref())
                .map_err(StorageError::Invalid)?;
            let recommended = recommend_lessons(tx, principal_id, &lesson_cfg).await?;
            let plan_id = format!(
                "plan-{}",
                random_hex(12).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let mut reasons_doc = merge_reasons(&alloc, &extra_reasons);
            reasons_doc["override"] = json!({
                "skills": input.skills,
                "depths": input.depths,
                "difficultyBand": input.difficulty_band,
                "reasonCode": AllocationReasonCode::PlayerOverride,
            });
            let alloc_val = serde_json::to_value(&alloc)
                .map_err(|_| StorageError::Invalid("INVALID_ALLOCATION"))?;
            let items_val = serde_json::to_value(&slots)
                .map_err(|_| StorageError::Invalid("INVALID_PLAN_SLOTS"))?;

            sqlx::query(
                "INSERT INTO c2gm.session_plans(
                   plan_id, principal_id, settings_version_id, idempotency_key,
                   parent_plan_id, minutes, allocation, reasons, items, difficulty_suggestion
                 ) VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, NULL)",
            )
            .bind(&plan_id)
            .bind(principal_id)
            .bind(&sv.settings_version_id)
            .bind(&input.command_key)
            .bind(parent_plan_id)
            .bind(minutes)
            .bind(&alloc_val)
            .bind(&reasons_doc)
            .bind(&items_val)
            .execute(&mut **tx)
            .await?;

            Ok(json!({
                "planId": plan_id,
                "parentPlanId": parent_plan_id,
                "settingsVersionId": sv.settings_version_id,
                "minutes": minutes,
                "override": {
                    "skills": input.skills,
                    "depths": input.depths,
                    "difficultyBand": input.difficulty_band,
                },
                "slots": public_slots(&slots),
                "difficultySuggestion": Value::Null,
                "recommendedLessons": recommended,
            }))
        },
    )
    .await
}

fn merge_reasons(alloc: &Allocation, extra: &BTreeMap<String, Vec<AllocationReasonCode>>) -> Value {
    let mut skills_map = serde_json::Map::new();
    for (s, w) in &alloc.skill_shares {
        let mut codes: Vec<AllocationReasonCode> = w.reasons.clone();
        if let Some(ex) = extra.get(s) {
            for c in ex {
                if !codes.contains(c) {
                    codes.push(*c);
                }
            }
        }
        skills_map.insert(s.clone(), json!(codes));
    }
    let mut depths_map = serde_json::Map::new();
    for (d, w) in &alloc.depth_shares {
        depths_map.insert(d.clone(), json!(w.reasons));
    }
    json!({
        "skills": skills_map,
        "depths": depths_map,
    })
}

enum NeutralPresentation {
    Always,
    WhenFitsMix,
}

struct VersionedSlotStart<'a> {
    principal_id: &'a str,
    exercise_version_id: &'a str,
    command_key: &'a str,
    mode: &'a str,
    purpose: RunPurpose,
    session: Option<(&'a str, i32)>,
    neutral: NeutralPresentation,
}

async fn start_versioned_slot_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    start: VersionedSlotStart<'_>,
) -> Result<Value, StorageError> {
    let ev_row = sqlx::query(
        "SELECT ev.exercise_version_id::text AS exercise_version_id,
                ev.position_id::text AS position_id,
                ev.drill,
                (cv.exercise_version_id IS NOT DISTINCT FROM ev.exercise_version_id
                 AND cv.status = 'VALIDATED') AS is_current_validated,
                COALESCE(m.fits_mix, false) AS fits_mix
         FROM c2gm.exercise_versions ev
         LEFT JOIN c2gm.current_exercise_versions cv ON cv.item_id = ev.item_id
         LEFT JOIN c2gm.mix_items m ON m.exercise_version_id = ev.exercise_version_id
         WHERE ev.exercise_version_id = $1",
    )
    .bind(start.exercise_version_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StorageError::ItemVersionNotCurrent)?;

    if !ev_row.get::<bool, _>("is_current_validated") {
        return Err(StorageError::ItemVersionNotCurrent);
    }

    let resolved_ev_id: String = ev_row.get("exercise_version_id");
    let position_id: String = ev_row.get("position_id");
    let ev_drill: Option<String> = ev_row.get("drill");
    let fits_mix: bool = ev_row.get("fits_mix");
    let neutral_form = (matches!(start.neutral, NeutralPresentation::Always) || fits_mix)
        && matches!(start.purpose, RunPurpose::Practice | RunPurpose::Review);
    let drill = if neutral_form {
        "NEXT_MOVE"
    } else {
        ev_drill.as_deref().unwrap_or("MIXED")
    };
    create_run_in_session(
        tx,
        start.principal_id,
        &StartRun {
            command_key: start.command_key,
            position_id: &position_id,
            exercise_version_id: Some(&resolved_ev_id),
            mode: start.mode,
            drill,
            linked_run_id: None,
            purpose: start.purpose,
            force_next_move_immediate: neutral_form,
        },
        start.session,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn start_plan_slot_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    principal_id: &str,
    plan_id: &str,
    slot: &StoredPlanSlot,
    all_slots: &[StoredPlanSlot],
    command_key: &str,
    mode: &str,
    session: Option<(&str, i32)>,
    purpose_override: Option<RunPurpose>,
) -> Result<Value, StorageError> {
    match slot.resolved_kind() {
        PlanSlotKind::Mix => {
            let plan_ordinal = i32::try_from(slot.ordinal).map_err(|_| StorageError::NotFound)?;
            let existing_ev_id: Option<String> = sqlx::query_scalar(
                "SELECT r.exercise_version_id::text
                 FROM c2gm.practice_servings ps
                 JOIN c2gm.runs r ON r.run_id = ps.run_id
                 WHERE ps.plan_id = $1 AND ps.plan_ordinal = $2",
            )
            .bind(plan_id)
            .bind(plan_ordinal)
            .fetch_optional(&mut **tx)
            .await?;

            let purpose = purpose_override.unwrap_or(RunPurpose::Practice);
            if let Some(ev_id) = existing_ev_id {
                return start_versioned_slot_in_tx(
                    tx,
                    VersionedSlotStart {
                        principal_id,
                        exercise_version_id: &ev_id,
                        command_key,
                        mode,
                        purpose,
                        session,
                        neutral: NeutralPresentation::Always,
                    },
                )
                .await;
            }

            require_pro_in_tx(tx, principal_id).await?;
            let reserved_evs: Vec<String> = all_slots
                .iter()
                .filter_map(|s| s.exercise_version_id.clone())
                .collect();
            let excluded_keys: Vec<String> = if reserved_evs.is_empty() {
                Vec::new()
            } else {
                sqlx::query_scalar(
                    "SELECT DISTINCT p.position_key
                     FROM c2gm.exercise_versions ev
                     JOIN c2gm.positions p ON p.position_id = ev.position_id
                     WHERE ev.exercise_version_id = ANY($1)
                       AND p.position_key IS NOT NULL",
                )
                .bind(&reserved_evs)
                .fetch_all(&mut **tx)
                .await?
            };

            serve_mix(
                tx,
                &ServeMixInput {
                    principal: principal_id,
                    command_key,
                    mode,
                    target_skill: slot.target_skill.as_deref(),
                    excluded_position_keys: &excluded_keys,
                    plan_slot: Some((plan_id, plan_ordinal)),
                    session,
                    purpose,
                },
            )
            .await
        }
        PlanSlotKind::Review | PlanSlotKind::Fixed => {
            let slot_ev_id = slot
                .exercise_version_id
                .as_deref()
                .ok_or(StorageError::ItemVersionNotCurrent)?;
            let purpose = purpose_override.unwrap_or_else(|| {
                if slot.purpose.as_deref() == Some("REVIEW") {
                    RunPurpose::Review
                } else {
                    RunPurpose::Practice
                }
            });
            start_versioned_slot_in_tx(
                tx,
                VersionedSlotStart {
                    principal_id,
                    exercise_version_id: slot_ev_id,
                    command_key,
                    mode,
                    purpose,
                    session,
                    neutral: NeutralPresentation::WhenFitsMix,
                },
            )
            .await
        }
    }
}

/// Serves one plan slot as a run; the plan response itself carries no position (`T-035-02`).
pub async fn start_plan_slot_run(
    pool: &PgPool,
    principal_id: &str,
    plan_id: &str,
    ordinal: i64,
    command_key: &str,
    mode: &str,
) -> Result<Value, StorageError> {
    if !matches!(mode, "GUIDED" | "STANDARD" | "STRICT_OTB") {
        return Err(StorageError::Invalid("INVALID_MODE"));
    }
    if !(1..=256).contains(&ordinal) {
        return Err(StorageError::NotFound);
    }
    let digest = command_digest(json!({ "planId": plan_id, "ordinal": ordinal, "mode": mode }))?;
    with_entitled_receipt(
        pool,
        principal_id,
        "START_PLAN_SLOT_RUN",
        command_key,
        &digest,
        async |tx| {
            let items: Value = sqlx::query_scalar(
                "SELECT sp.items
                 FROM c2gm.session_plans sp
                 WHERE sp.plan_id = $1
                   AND sp.principal_id IN (SELECT c2gm.principal_scope($2))",
            )
            .bind(plan_id)
            .bind(principal_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            let all_slots = parse_stored_plan_slots(&items)?;
            let target_ord = usize::try_from(ordinal).map_err(|_| StorageError::NotFound)?;
            let slot = all_slots
                .iter()
                .find(|s| s.ordinal == target_ord)
                .ok_or(StorageError::NotFound)?;

            start_plan_slot_in_tx(
                tx,
                principal_id,
                plan_id,
                slot,
                &all_slots,
                command_key,
                mode,
                None,
                None,
            )
            .await
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_and_new_stored_plan_slots() {
        let legacy = json!([
            {
                "ordinal": 1,
                "itemId": "it-1",
                "exerciseVersionId": "it-1-v1",
                "skill": "TACTICS",
                "depth": "DECISION",
                "difficultyBand": 2,
                "purpose": "REVIEW",
                "source": "DUE_REVIEW",
                "reasons": ["DUE_REVIEW"]
            },
            {
                "ordinal": 2,
                "itemId": "it-2",
                "exerciseVersionId": "it-2-v1",
                "purpose": "PRACTICE",
                "source": "UNSEEN_TRAINING",
                "reasons": ["DEFAULT_SHARE"]
            }
        ]);
        let parsed_legacy = parse_stored_plan_slots(&legacy).unwrap();
        assert_eq!(parsed_legacy.len(), 2);
        assert_eq!(parsed_legacy[0].resolved_kind(), PlanSlotKind::Review);
        assert_eq!(parsed_legacy[1].resolved_kind(), PlanSlotKind::Fixed);
        assert_eq!(
            parsed_legacy[0].exercise_version_id.as_deref(),
            Some("it-1-v1")
        );

        let modern = json!([
            {
                "ordinal": 2,
                "kind": "MIX",
                "purpose": "PRACTICE",
                "targetSkill": "TACTICS",
                "source": "UNSEEN_TRAINING",
                "reasons": ["DEFAULT_SHARE"]
            },
            {
                "ordinal": 1,
                "kind": "FIXED",
                "purpose": "PRACTICE",
                "targetSkill": "ENDGAME",
                "itemId": "it-3",
                "exerciseVersionId": "it-3-v1",
                "source": "UNSEEN_TRAINING",
                "reasons": ["COVERAGE"]
            }
        ]);
        let parsed_modern = parse_stored_plan_slots(&modern).unwrap();
        assert_eq!(parsed_modern[0].ordinal, 1);
        assert_eq!(parsed_modern[0].resolved_kind(), PlanSlotKind::Fixed);
        assert_eq!(parsed_modern[1].ordinal, 2);
        assert_eq!(parsed_modern[1].resolved_kind(), PlanSlotKind::Mix);
        assert!(parsed_modern[1].item_id.is_none());
        assert!(parsed_modern[1].exercise_version_id.is_none());

        let bad_mix = json!([
            {
                "ordinal": 1,
                "kind": "MIX",
                "purpose": "PRACTICE",
                "targetSkill": "TACTICS",
                "itemId": "leaked",
                "source": "UNSEEN_TRAINING",
                "reasons": []
            }
        ]);
        assert!(parse_stored_plan_slots(&bad_mix).is_err());

        let bad_fixed = json!([
            {
                "ordinal": 1,
                "kind": "FIXED",
                "purpose": "PRACTICE",
                "targetSkill": "TACTICS",
                "source": "UNSEEN_TRAINING",
                "reasons": []
            }
        ]);
        assert!(parse_stored_plan_slots(&bad_fixed).is_err());
    }
}
