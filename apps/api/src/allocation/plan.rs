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
    progression::PROJECTION_VERSION,
    settings,
    storage::{
        StorageError,
        commands::{StartRun, command_digest, create_run, with_entitled_receipt},
    },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanSlotView {
    pub ordinal: usize,
    pub item_id: String,
    pub exercise_version_id: String,
    pub skill: String,
    pub depth: String,
    pub difficulty_band: i16,
    pub purpose: String,
    pub source: String,
    pub reasons: Vec<AllocationReasonCode>,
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
struct CandidateItem {
    item_id: String,
    exercise_version_id: String,
    skill: String,
    depth: String,
    difficulty_band: i16,
    purpose: String,
}

struct SlotFilter<'a> {
    skills: &'a BTreeSet<String>,
    depths: &'a BTreeSet<String>,
    difficulty_band: Option<i16>,
    is_override: bool,
}

async fn select_plan_slots(
    conn: &mut PgConnection,
    principal_id: &str,
    total_slots: usize,
    allocation: &Allocation,
    filter: SlotFilter<'_>,
) -> Result<
    (
        Vec<PlanSlotView>,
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
    let due_candidates: Vec<CandidateItem> = sqlx::query_as(
        "SELECT cv.item_id::text, cv.exercise_version_id::text, ev.skill, ev.depth,
                ev.difficulty_band, 'REVIEW'::text AS purpose
         FROM c2gm.review_schedule rs
         JOIN c2gm.current_exercise_versions cv ON cv.item_id = rs.item_id
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
         JOIN c2gm.items i ON i.item_id = cv.item_id
         WHERE rs.principal_id IN (SELECT c2gm.principal_scope($1))
           AND rs.due_at <= clock_timestamp()
           AND cv.status = 'VALIDATED'
           AND i.pool = 'TRAINING'
           AND i.owner_principal_id IS NULL
           AND ($2::smallint IS NULL OR ev.difficulty_band = $2)
           AND (
             rs.kind IN ('RETENTION', 'MAINTENANCE')
             OR NOT EXISTS (
               SELECT FROM c2gm.positions p
               JOIN c2gm.exposures ex ON ex.position_key = p.position_key
               WHERE p.position_id = ev.position_id
                 AND ex.principal_id IN (SELECT c2gm.principal_scope($1))
             )
           )
         ORDER BY rs.due_at ASC, rs.item_id ASC",
    )
    .bind(principal_id)
    .bind(difficulty_band)
    .fetch_all(&mut *conn)
    .await?;

    let unseen_candidates: Vec<CandidateItem> = sqlx::query_as(
        "SELECT cv.item_id::text, cv.exercise_version_id::text, ev.skill, ev.depth,
                ev.difficulty_band, 'PRACTICE'::text AS purpose
         FROM c2gm.current_exercise_versions cv
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
         JOIN c2gm.items i ON i.item_id = cv.item_id
         JOIN c2gm.positions p ON p.position_id = ev.position_id
         WHERE i.pool = 'TRAINING'
           AND i.owner_principal_id IS NULL
           AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
           AND cv.status = 'VALIDATED'
           AND ($2::smallint IS NULL OR ev.difficulty_band = $2)
           AND NOT EXISTS (
             SELECT FROM c2gm.exposures ex
             WHERE ex.position_key = p.position_key
               AND ex.principal_id IN (SELECT c2gm.principal_scope($1))
           )
         ORDER BY ev.difficulty_band ASC, ev.skill ASC, cv.item_id ASC",
    )
    .bind(principal_id)
    .bind(difficulty_band)
    .fetch_all(&mut *conn)
    .await?;

    let mut used_items = BTreeSet::new();
    let mut slots = Vec::new();
    let mut extra_skill_reasons: BTreeMap<String, Vec<AllocationReasonCode>> = BTreeMap::new();

    // Determine desired count per (skill, depth) cleanly using largest-remainder allocation.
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

    let mut desired_targets: Vec<(String, String)> = Vec::new();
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

    // Build slot targets deterministically proportional to share * depth weights.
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

    // 1. Place due reviews first up to total_slots matching allowed_skills/depths.
    for cand in &due_candidates {
        if slots.len() >= total_slots {
            break;
        }
        if !allowed_skills.contains(&cand.skill) || !allowed_depths.contains(&cand.depth) {
            continue;
        }
        if used_items.insert(cand.item_id.clone()) {
            let mut reasons = vec![AllocationReasonCode::DueReview];
            if is_override {
                reasons.push(AllocationReasonCode::PlayerOverride);
            }
            slots.push(PlanSlotView {
                ordinal: slots.len() + 1,
                item_id: cand.item_id.clone(),
                exercise_version_id: cand.exercise_version_id.clone(),
                skill: cand.skill.clone(),
                depth: cand.depth.clone(),
                difficulty_band: cand.difficulty_band,
                purpose: cand.purpose.clone(),
                source: "DUE_REVIEW".into(),
                reasons,
            });
        }
    }

    // 2. Fill remaining slots per (skill, depth) target, falling back cleanly and recording NO_CONTENT when missing.
    for (skill, depth) in desired_targets.iter().skip(slots.len()) {
        let exact_match = unseen_candidates
            .iter()
            .find(|c| c.skill == *skill && c.depth == *depth && !used_items.contains(&c.item_id));
        if let Some(cand) = exact_match {
            used_items.insert(cand.item_id.clone());
            let mut reasons = allocation
                .skill_shares
                .get(skill)
                .map(|w| w.reasons.clone())
                .unwrap_or_default();
            if is_override && !reasons.contains(&AllocationReasonCode::PlayerOverride) {
                reasons.push(AllocationReasonCode::PlayerOverride);
            }
            slots.push(PlanSlotView {
                ordinal: slots.len() + 1,
                item_id: cand.item_id.clone(),
                exercise_version_id: cand.exercise_version_id.clone(),
                skill: cand.skill.clone(),
                depth: cand.depth.clone(),
                difficulty_band: cand.difficulty_band,
                purpose: cand.purpose.clone(),
                source: "UNSEEN_TRAINING".into(),
                reasons,
            });
        } else {
            extra_skill_reasons
                .entry(skill.clone())
                .or_default()
                .push(AllocationReasonCode::NoContent);
            // Redistribute to any allowed skill/depth that still has unseen validated training content.
            if let Some(fallback) = unseen_candidates.iter().find(|c| {
                allowed_skills.contains(&c.skill)
                    && allowed_depths.contains(&c.depth)
                    && !used_items.contains(&c.item_id)
            }) {
                used_items.insert(fallback.item_id.clone());
                let mut reasons = vec![AllocationReasonCode::NoContent];
                if is_override {
                    reasons.push(AllocationReasonCode::PlayerOverride);
                }
                slots.push(PlanSlotView {
                    ordinal: slots.len() + 1,
                    item_id: fallback.item_id.clone(),
                    exercise_version_id: fallback.exercise_version_id.clone(),
                    skill: fallback.skill.clone(),
                    depth: fallback.depth.clone(),
                    difficulty_band: fallback.difficulty_band,
                    purpose: fallback.purpose.clone(),
                    source: "REDISTRIBUTED".into(),
                    reasons,
                });
            }
        }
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
                "allocation": alloc_val,
                "reasons": reasons_doc,
                "slots": items_val,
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
                "allocation": alloc_val,
                "reasons": reasons_doc,
                "slots": items_val,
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
            let slot = sqlx::query(
                "SELECT slot->>'exerciseVersionId' AS exercise_version_id,
                        slot->>'purpose' AS purpose
                 FROM c2gm.session_plans sp
                 CROSS JOIN LATERAL jsonb_array_elements(sp.items) slot
                 WHERE sp.plan_id = $1
                   AND sp.principal_id IN (SELECT c2gm.principal_scope($2))
                   AND (slot->>'ordinal')::bigint = $3",
            )
            .bind(plan_id)
            .bind(principal_id)
            .bind(ordinal)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            let slot_exercise_version_id: Option<String> = slot.get("exercise_version_id");
            let slot_exercise_version_id =
                slot_exercise_version_id.ok_or(StorageError::ItemVersionNotCurrent)?;

            let ev_row = sqlx::query(
                "SELECT ev.exercise_version_id::text AS exercise_version_id,
                        ev.position_id::text AS position_id,
                        ev.drill,
                        (cv.exercise_version_id IS NOT DISTINCT FROM ev.exercise_version_id
                         AND cv.status = 'VALIDATED') AS is_current_validated
                 FROM c2gm.exercise_versions ev
                 LEFT JOIN c2gm.current_exercise_versions cv ON cv.item_id = ev.item_id
                 WHERE ev.exercise_version_id = $1",
            )
            .bind(&slot_exercise_version_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::ItemVersionNotCurrent)?;

            if !ev_row.get::<bool, _>("is_current_validated") {
                return Err(StorageError::ItemVersionNotCurrent);
            }

            let exercise_version_id: String = ev_row.get("exercise_version_id");
            let position_id: String = ev_row.get("position_id");
            let drill: Option<String> = ev_row.get("drill");
            let purpose = match slot.get::<Option<String>, _>("purpose").as_deref() {
                Some("REVIEW") => RunPurpose::Review,
                _ => RunPurpose::Practice,
            };
            create_run(
                tx,
                principal_id,
                &StartRun {
                    command_key,
                    position_id: &position_id,
                    exercise_version_id: Some(&exercise_version_id),
                    mode,
                    drill: drill.as_deref().unwrap_or("MIXED"),
                    linked_run_id: None,
                    purpose,
                    force_next_move_immediate: false,
                },
            )
            .await
        },
    )
    .await
}
