use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SKILLS: &[&str] = &[
    "TACTICS",
    "CALCULATION",
    "POSITIONAL",
    "STRATEGY",
    "ENDGAME",
    "OPENING",
];
pub const DEPTHS: &[&str] = &["FLUENCY", "DECISION", "DEEP_ANALYSIS"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AllocationReasonCode {
    DefaultShare,
    DemonstratedNeed,
    DueReview,
    Goal,
    Coverage,
    PlayerOverride,
    NoContent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllocationEvidenceRow {
    pub skill: String,
    pub depth: String,
    pub purpose: String,
    pub decision_full: u64,
    pub decision_partial: u64,
    pub decision_not_yet: u64,
    pub justification_full: u64,
    pub justification_partial: u64,
    pub justification_not_yet: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationDueReview {
    pub skill: String,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationGoal {
    pub weighting_enabled: bool,
    pub target_skills: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct AllocationSettings {
    pub skill_defaults: BTreeMap<String, f64>,
    pub depth_defaults: BTreeMap<String, f64>,
    pub min_skill_share: f64,
    pub max_skill_share: f64,
    pub min_depth_share: f64,
    pub max_depth_share: f64,
    pub decision_min_sample: u64,
    pub justification_min_sample: u64,
    pub goal_boost: f64,
    pub due_review_boost: f64,
    pub need_weight: f64,
    pub minutes_per_item: u32,
    pub max_items_per_session: usize,
}

impl Default for AllocationSettings {
    fn default() -> Self {
        let skill_defaults = SKILLS
            .iter()
            .map(|&s| (s.to_owned(), 1.0 / SKILLS.len() as f64))
            .collect();
        let depth_defaults = BTreeMap::from([
            ("FLUENCY".into(), 0.35),
            ("DECISION".into(), 0.45),
            ("DEEP_ANALYSIS".into(), 0.20),
        ]);
        Self {
            skill_defaults,
            depth_defaults,
            min_skill_share: 0.05,
            max_skill_share: 0.50,
            min_depth_share: 0.10,
            max_depth_share: 0.70,
            decision_min_sample: 5,
            justification_min_sample: 5,
            goal_boost: 0.12,
            due_review_boost: 0.15,
            need_weight: 0.35,
            minutes_per_item: 3,
            max_items_per_session: 24,
        }
    }
}

impl AllocationSettings {
    pub fn from_settings_value(val: Option<&Value>) -> Result<Self, &'static str> {
        let Some(v) = val else {
            return Ok(Self::default());
        };
        if v.is_null() {
            return Ok(Self::default());
        }
        let cfg: Self =
            serde_json::from_value(v.clone()).map_err(|_| "INVALID_ALLOCATION_SETTINGS")?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.min_skill_share.is_finite()
            || !self.max_skill_share.is_finite()
            || !(0.01..=0.25).contains(&self.min_skill_share)
            || !(self.min_skill_share..=1.0).contains(&self.max_skill_share)
            || (SKILLS.len() as f64 * self.min_skill_share) > 1.0 + 1e-9
            || (SKILLS.len() as f64 * self.max_skill_share) < 1.0 - 1e-9
            || !self.min_depth_share.is_finite()
            || !self.max_depth_share.is_finite()
            || !(0.0..=0.4).contains(&self.min_depth_share)
            || !(self.min_depth_share..=1.0).contains(&self.max_depth_share)
            || (DEPTHS.len() as f64 * self.min_depth_share) > 1.0 + 1e-9
            || (DEPTHS.len() as f64 * self.max_depth_share) < 1.0 - 1e-9
            || self.decision_min_sample == 0
            || self.justification_min_sample == 0
            || !self.goal_boost.is_finite()
            || !(0.0..=1.0).contains(&self.goal_boost)
            || !self.due_review_boost.is_finite()
            || !(0.0..=1.0).contains(&self.due_review_boost)
            || !self.need_weight.is_finite()
            || !(0.0..=2.0).contains(&self.need_weight)
            || !(1..=60).contains(&self.minutes_per_item)
            || !(1..=100).contains(&self.max_items_per_session)
        {
            return Err("INVALID_ALLOCATION_SETTINGS");
        }
        for (k, vals) in [(0, &self.skill_defaults), (1, &self.depth_defaults)] {
            let expected = if k == 0 { SKILLS } else { DEPTHS };
            if vals.values().any(|&x| !x.is_finite() || x <= 0.0) {
                return Err("INVALID_ALLOCATION_SETTINGS");
            }
            for &req in expected {
                if !vals.contains_key(req) {
                    return Err("INVALID_ALLOCATION_SETTINGS");
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightedShare {
    pub share: f64,
    pub reasons: Vec<AllocationReasonCode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Allocation {
    pub skill_shares: BTreeMap<String, WeightedShare>,
    pub depth_shares: BTreeMap<String, WeightedShare>,
}

/// Computes bounded, deterministic allocation shares across skills and depths (`T-035-01`).
/// Deep-analysis need comes ONLY from justification levels above `justification_min_sample`;
/// other depths come ONLY from decision levels above `decision_min_sample`.
/// Outcomes from `LESSON_ATTEMPT` and `CALIBRATION` are never treated as need.
pub fn allocate(
    evidence: &[AllocationEvidenceRow],
    due_reviews: &[AllocationDueReview],
    goal: Option<&AllocationGoal>,
    weights: &AllocationSettings,
) -> Allocation {
    let mut skill_dec_weak = BTreeMap::<String, (u64, u64)>::new();
    let mut non_deep_dec = (0u64, 0u64);
    let mut deep_just = (0u64, 0u64);

    for row in evidence {
        if matches!(
            row.purpose.as_str(),
            "LESSON_ATTEMPT" | "CALIBRATION" | "BENCHMARK"
        ) {
            continue;
        }
        let dec_tot = row.decision_full + row.decision_partial + row.decision_not_yet;
        let dec_weak = row.decision_not_yet * 2 + row.decision_partial; // scaled by 2
        if SKILLS.contains(&row.skill.as_str()) {
            let entry = skill_dec_weak.entry(row.skill.clone()).or_default();
            entry.0 += dec_weak;
            entry.1 += dec_tot * 2;
        }
        if row.depth == "DEEP_ANALYSIS" {
            let just_tot =
                row.justification_full + row.justification_partial + row.justification_not_yet;
            let just_weak = row.justification_not_yet * 2 + row.justification_partial;
            deep_just.0 += just_weak;
            deep_just.1 += just_tot * 2;
        } else {
            non_deep_dec.0 += dec_weak;
            non_deep_dec.1 += dec_tot * 2;
        }
    }

    let due_by_skill: BTreeMap<&str, u64> = due_reviews.iter().fold(BTreeMap::new(), |mut m, r| {
        *m.entry(r.skill.as_str()).or_insert(0) += r.count;
        m
    });

    let goal_skills: BTreeSet<&str> = match goal {
        Some(g) if g.weighting_enabled => g.target_skills.iter().map(String::as_str).collect(),
        _ => BTreeSet::new(),
    };

    let skill_sum: f64 = SKILLS
        .iter()
        .map(|&s| weights.skill_defaults.get(s).copied().unwrap_or(1.0 / 6.0))
        .sum::<f64>()
        .max(1e-9);

    let mut raw_skills = BTreeMap::new();
    let mut skill_reasons: BTreeMap<String, Vec<AllocationReasonCode>> = BTreeMap::new();
    for &skill in SKILLS {
        let base = weights
            .skill_defaults
            .get(skill)
            .copied()
            .unwrap_or(1.0 / 6.0)
            / skill_sum;
        let mut w = base;
        let mut reasons = vec![AllocationReasonCode::DefaultShare];

        let (w_num, w_den) = skill_dec_weak.get(skill).copied().unwrap_or((0, 0));
        let obs_sample = w_den / 2;
        if obs_sample >= weights.decision_min_sample && w_den > 0 {
            let need_rate = (w_num as f64) / (w_den as f64);
            if need_rate > 0.0 {
                w += weights.need_weight * need_rate;
                reasons.push(AllocationReasonCode::DemonstratedNeed);
            }
        } else if obs_sample == 0 {
            reasons.push(AllocationReasonCode::Coverage);
        }

        if due_by_skill.get(skill).copied().unwrap_or(0) > 0 {
            w += weights.due_review_boost;
            reasons.push(AllocationReasonCode::DueReview);
        }

        if goal_skills.contains(skill)
            || (goal.is_some_and(|g| g.weighting_enabled && goal_skills.is_empty())
                && obs_sample >= weights.decision_min_sample)
        {
            w += weights.goal_boost;
            reasons.push(AllocationReasonCode::Goal);
        }

        raw_skills.insert(skill.to_owned(), w);
        skill_reasons.insert(skill.to_owned(), reasons);
    }

    let bounded_skills = project_bounded_simplex(
        &raw_skills,
        weights.min_skill_share,
        weights.max_skill_share,
    );
    let skill_shares = SKILLS
        .iter()
        .map(|&s| {
            (
                s.to_owned(),
                WeightedShare {
                    share: *bounded_skills.get(s).unwrap_or(&weights.min_skill_share),
                    reasons: skill_reasons.remove(s).unwrap_or_default(),
                },
            )
        })
        .collect();

    let depth_sum: f64 = DEPTHS
        .iter()
        .map(|&d| weights.depth_defaults.get(d).copied().unwrap_or(0.33))
        .sum::<f64>()
        .max(1e-9);
    let mut raw_depths = BTreeMap::new();
    let mut depth_reasons: BTreeMap<String, Vec<AllocationReasonCode>> = BTreeMap::new();

    for &depth in DEPTHS {
        let base = weights.depth_defaults.get(depth).copied().unwrap_or(0.33) / depth_sum;
        let mut w = base;
        let mut reasons = vec![AllocationReasonCode::DefaultShare];
        if depth == "DEEP_ANALYSIS" {
            let sample = deep_just.1 / 2;
            if sample >= weights.justification_min_sample && deep_just.1 > 0 {
                let need_rate = (deep_just.0 as f64) / (deep_just.1 as f64);
                if need_rate > 0.0 {
                    w += weights.need_weight * need_rate;
                    reasons.push(AllocationReasonCode::DemonstratedNeed);
                }
            }
        } else {
            let sample = non_deep_dec.1 / 2;
            if sample >= weights.decision_min_sample && non_deep_dec.1 > 0 {
                let need_rate = (non_deep_dec.0 as f64) / (non_deep_dec.1 as f64);
                if need_rate > 0.0 {
                    w += weights.need_weight * need_rate;
                    reasons.push(AllocationReasonCode::DemonstratedNeed);
                }
            }
        }
        raw_depths.insert(depth.to_owned(), w);
        depth_reasons.insert(depth.to_owned(), reasons);
    }

    let bounded_depths = project_bounded_simplex(
        &raw_depths,
        weights.min_depth_share,
        weights.max_depth_share,
    );
    let depth_shares = DEPTHS
        .iter()
        .map(|&d| {
            (
                d.to_owned(),
                WeightedShare {
                    share: *bounded_depths.get(d).unwrap_or(&weights.min_depth_share),
                    reasons: depth_reasons.remove(d).unwrap_or_default(),
                },
            )
        })
        .collect();

    Allocation {
        skill_shares,
        depth_shares,
    }
}

/// Projects positive raw weights onto `{ x >= lo, x <= hi, sum(x) = 1.0 }` deterministically.
pub fn project_bounded_simplex(
    raw: &BTreeMap<String, f64>,
    lo: f64,
    hi: f64,
) -> BTreeMap<String, f64> {
    let n = raw.len();
    if n == 0 {
        return BTreeMap::new();
    }
    let eff_lo = lo.min(1.0 / n as f64);
    let eff_hi = hi.max(1.0 / n as f64);
    let total: f64 = raw.values().map(|v| v.max(0.0)).sum();
    let mut cur: BTreeMap<String, f64> = if total <= 0.0 {
        raw.keys().map(|k| (k.clone(), 1.0 / n as f64)).collect()
    } else {
        raw.iter()
            .map(|(k, v)| (k.clone(), v.max(0.0) / total))
            .collect()
    };

    for _ in 0..32 {
        let mut excess = 0.0f64;
        let mut free_sum = 0.0f64;
        for val in cur.values_mut() {
            if *val < eff_lo {
                excess -= eff_lo - *val;
                *val = eff_lo;
            } else if *val > eff_hi {
                excess += *val - eff_hi;
                *val = eff_hi;
            } else {
                free_sum += *val;
            }
        }
        if excess.abs() <= 1e-12 {
            break;
        }
        if free_sum <= 1e-12 {
            break;
        }
        let mut slack_sum = 0.0f64;
        for &val in cur.values() {
            if (excess > 0.0 && val < eff_hi - 1e-12) || (excess < 0.0 && val > eff_lo + 1e-12) {
                slack_sum += val;
            }
        }
        if slack_sum <= 1e-12 {
            break;
        }
        for val in cur.values_mut() {
            if (excess > 0.0 && *val < eff_hi - 1e-12) || (excess < 0.0 && *val > eff_lo + 1e-12) {
                *val += excess * (*val / slack_sum);
            }
        }
    }

    let sum: f64 = cur.values().sum();
    if sum > 0.0 {
        for v in cur.values_mut() {
            *v /= sum;
        }
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(
        skill: &str,
        depth: &str,
        purpose: &str,
        d_full: u64,
        d_not: u64,
        j_full: u64,
        j_not: u64,
    ) -> AllocationEvidenceRow {
        AllocationEvidenceRow {
            skill: skill.into(),
            depth: depth.into(),
            purpose: purpose.into(),
            decision_full: d_full,
            decision_partial: 0,
            decision_not_yet: d_not,
            justification_full: j_full,
            justification_partial: 0,
            justification_not_yet: j_not,
        }
    }

    #[test]
    fn missing_evidence_never_drops_below_floor_and_preserves_determinism() {
        let cfg = AllocationSettings::default();
        let a = allocate(&[], &[], None, &cfg);
        let b = allocate(&[], &[], None, &cfg);
        assert_eq!(a, b);
        for s in SKILLS {
            let sh = &a.skill_shares[*s];
            assert!(sh.share >= cfg.min_skill_share - 1e-9);
            assert!(sh.share <= cfg.max_skill_share + 1e-9);
            assert!(sh.reasons.contains(&AllocationReasonCode::Coverage));
        }
        let sum: f64 = a.skill_shares.values().map(|v| v.share).sum();
        assert!((sum - 1.0).abs() < 1e-6);
    }

    #[test]
    fn weak_skill_and_goal_and_due_reviews_shift_shares_within_bounds() {
        let cfg = AllocationSettings::default();
        let ev = vec![row("ENDGAME", "DECISION", "PRACTICE", 1, 9, 1, 9)];
        let due = vec![AllocationDueReview {
            skill: "STRATEGY".into(),
            count: 3,
        }];
        let goal_on = AllocationGoal {
            weighting_enabled: true,
            target_skills: vec!["OPENING".into()],
        };
        let goal_off = AllocationGoal {
            weighting_enabled: false,
            target_skills: vec!["OPENING".into()],
        };

        let with_goal = allocate(&ev, &due, Some(&goal_on), &cfg);
        let without_goal = allocate(&ev, &due, Some(&goal_off), &cfg);

        assert!(with_goal.skill_shares["ENDGAME"].share > with_goal.skill_shares["TACTICS"].share);
        assert!(
            with_goal.skill_shares["ENDGAME"]
                .reasons
                .contains(&AllocationReasonCode::DemonstratedNeed)
        );
        assert!(
            with_goal.skill_shares["STRATEGY"]
                .reasons
                .contains(&AllocationReasonCode::DueReview)
        );
        assert!(
            with_goal.skill_shares["OPENING"].share > without_goal.skill_shares["OPENING"].share
        );
        for &s in SKILLS {
            assert!(with_goal.skill_shares[s].share >= cfg.min_skill_share - 1e-9);
            assert!(with_goal.skill_shares[s].share <= cfg.max_skill_share + 1e-9);
        }
    }

    #[test]
    fn justification_controls_deep_analysis_independently_of_decision_and_respects_min_sample() {
        let cfg = AllocationSettings::default();
        // Below justification_min_sample (4 < 5): DEEP_ANALYSIS stays at default, even with 0/4 justification!
        let below_min = vec![
            row("TACTICS", "DECISION", "PRACTICE", 10, 0, 10, 0),
            row("TACTICS", "DEEP_ANALYSIS", "PRACTICE", 4, 0, 0, 4),
        ];
        let baseline = allocate(
            &[row("TACTICS", "DECISION", "PRACTICE", 10, 0, 10, 0)],
            &[],
            None,
            &cfg,
        );
        let alloc_below = allocate(&below_min, &[], None, &cfg);
        assert!(
            (alloc_below.depth_shares["DEEP_ANALYSIS"].share
                - baseline.depth_shares["DEEP_ANALYSIS"].share)
                .abs()
                < 1e-9
        );

        // Equal decision levels (10/10 FULL), different justification levels (10/10 vs 0/10) -> higher DEEP_ANALYSIS share!
        let strong_just = vec![
            row("TACTICS", "DECISION", "PRACTICE", 10, 0, 10, 0),
            row("TACTICS", "DEEP_ANALYSIS", "PRACTICE", 10, 0, 10, 0),
        ];
        let weak_just = vec![
            row("TACTICS", "DECISION", "PRACTICE", 10, 0, 10, 0),
            row("TACTICS", "DEEP_ANALYSIS", "PRACTICE", 10, 0, 0, 10),
        ];
        let a_strong = allocate(&strong_just, &[], None, &cfg);
        let a_weak = allocate(&weak_just, &[], None, &cfg);
        assert!(
            a_weak.depth_shares["DEEP_ANALYSIS"].share
                > a_strong.depth_shares["DEEP_ANALYSIS"].share
        );
    }

    #[test]
    fn lesson_and_calibration_outcomes_never_drive_need() {
        let cfg = AllocationSettings::default();
        let ev = vec![
            row("ENDGAME", "DECISION", "LESSON_ATTEMPT", 0, 20, 0, 20),
            row("STRATEGY", "DECISION", "CALIBRATION", 0, 20, 0, 20),
        ];
        let clean = allocate(&[], &[], None, &cfg);
        let from_lessons = allocate(&ev, &[], None, &cfg);
        assert_eq!(clean, from_lessons);
    }

    #[test]
    fn validate_rejects_infeasible_max_shares() {
        let bad_skill = AllocationSettings {
            max_skill_share: 0.10,
            ..Default::default()
        };
        assert_eq!(bad_skill.validate(), Err("INVALID_ALLOCATION_SETTINGS"));

        let bad_depth = AllocationSettings {
            max_depth_share: 0.30,
            ..Default::default()
        };
        assert_eq!(bad_depth.validate(), Err("INVALID_ALLOCATION_SETTINGS"));
    }
}
