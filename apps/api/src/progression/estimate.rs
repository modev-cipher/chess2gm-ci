use std::collections::BTreeMap;

use chess2gm_contracts::progression::{
    EstimateSeries, ModeEstimateView, SkillBandRelative, SkillEvidenceBand,
};
use serde_json::Value;
use sqlx::{PgPool, Row};

use super::PROJECTION_VERSION;
use crate::{settings::SettingsSpec, storage::StorageError};

pub const ESTIMATE_ALGORITHM_VERSION: &str = "difficulty-weighted-v1";

#[derive(Default)]
struct Counts {
    full: u64,
    partial: u64,
    not_yet: u64,
}

impl Counts {
    fn total(&self) -> u64 {
        self.full + self.partial + self.not_yet
    }

    fn weighted_points(&self, difficulty_band: i16) -> f64 {
        let diff_weight = 0.70 + 0.15 * f64::from(difficulty_band.clamp(1, 5));
        (self.full as f64 + 0.5 * self.partial as f64) * diff_weight
    }

    fn weighted_max(&self, difficulty_band: i16) -> f64 {
        let diff_weight = 0.70 + 0.15 * f64::from(difficulty_band.clamp(1, 5));
        self.total() as f64 * diff_weight
    }
}

fn parse_counts(v: &Value) -> Counts {
    Counts {
        full: v.get("FULL").and_then(Value::as_u64).unwrap_or(0),
        partial: v.get("PARTIAL").and_then(Value::as_u64).unwrap_or(0),
        not_yet: v.get("NOT_YET").and_then(Value::as_u64).unwrap_or(0),
    }
}

fn build_series(
    total_sample: u64,
    weighted_sum: f64,
    weighted_den: f64,
    min_sample: u32,
) -> EstimateSeries {
    if total_sample < u64::from(min_sample) || weighted_den <= 0.0 {
        return EstimateSeries {
            status: "NOT_ENOUGH_DATA".to_owned(),
            algorithm_version: ESTIMATE_ALGORITHM_VERSION.to_owned(),
            estimate: None,
            interval_low: None,
            interval_high: None,
            assessed_sample: total_sample,
            min_sample,
        };
    }
    let est = (weighted_sum / weighted_den).clamp(0.0, 1.5);
    let se = (1.96 * 0.25) / (total_sample as f64).sqrt();
    EstimateSeries {
        status: "PROVISIONAL".to_owned(),
        algorithm_version: ESTIMATE_ALGORITHM_VERSION.to_owned(),
        estimate: Some(est),
        interval_low: Some((est - se).max(0.0)),
        interval_high: Some((est + se).min(1.5)),
        assessed_sample: total_sample,
        min_sample,
    }
}

/// Computes mode-separated provisional estimates strictly from `evidence_projection` (`FIRST_EXPOSURE`)
/// and `resolution_metrics`, keeping decision and justification estimators completely separate (`T-016-03`).
pub async fn estimate_for_mode(
    pool: &PgPool,
    principal_id: &str,
    mode: &str,
    spec: &SettingsSpec,
) -> Result<ModeEstimateView, StorageError> {
    let rows = sqlx::query(
        "SELECT skill, difficulty_band, decision_counts, justification_counts
         FROM c2gm.evidence_projection
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND mode = $2
           AND exposure = 'FIRST_EXPOSURE'
           AND projection_version = $3
           AND purpose NOT IN ('LESSON_ATTEMPT', 'CALIBRATION')",
    )
    .bind(principal_id)
    .bind(mode)
    .bind(PROJECTION_VERSION)
    .fetch_all(pool)
    .await?;

    let counts_row = sqlx::query(
        "SELECT COALESCE(sum(unresolved + assessment_pending), 0)::bigint AS pending_runs,
                COALESCE(sum(abandoned), 0)::bigint AS abandoned_runs
         FROM c2gm.resolution_metrics
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND mode = $2
           AND projection_version = $3",
    )
    .bind(principal_id)
    .bind(mode)
    .bind(PROJECTION_VERSION)
    .fetch_one(pool)
    .await?;

    let pending_runs = u64::try_from(counts_row.get::<i64, _>("pending_runs").max(0)).unwrap_or(0);
    let abandoned_runs =
        u64::try_from(counts_row.get::<i64, _>("abandoned_runs").max(0)).unwrap_or(0);

    let mut dec_sample = 0u64;
    let mut dec_num = 0.0f64;
    let mut dec_den = 0.0f64;
    let mut just_sample = 0u64;
    let mut just_num = 0.0f64;
    let mut just_den = 0.0f64;

    let mut by_skill: BTreeMap<String, (u64, u64, f64, f64)> = BTreeMap::new();

    for r in rows {
        let skill: String = r.get("skill");
        let band: i16 = r.get("difficulty_band");
        let dc = parse_counts(&r.get::<Value, _>("decision_counts"));
        let jc = parse_counts(&r.get::<Value, _>("justification_counts"));

        let dt = dc.total();
        if dt > 0 {
            let num = dc.weighted_points(band);
            let den = dc.weighted_max(band);
            dec_sample += dt;
            dec_num += num;
            dec_den += den;
            let entry = by_skill.entry(skill).or_default();
            entry.0 += dt;
            entry.1 += dc.full;
            entry.2 += num;
            entry.3 += den;
        }

        let jt = jc.total();
        if jt > 0 {
            just_sample += jt;
            just_num += jc.weighted_points(band);
            just_den += jc.weighted_max(band);
        }
    }

    let decision = build_series(dec_sample, dec_num, dec_den, spec.estimate_min_sample);
    let justification = build_series(
        just_sample,
        just_num,
        just_den,
        spec.justification_estimate_min_sample,
    );

    let overall_ratio = if dec_den > 0.0 {
        Some(dec_num / dec_den)
    } else {
        None
    };

    let per_skill = by_skill
        .into_iter()
        .map(|(skill, (sample, full_count, num, den))| {
            let band = match overall_ratio {
                Some(ov) if sample >= u64::from(spec.rate_min_sample) && den > 0.0 => {
                    let sr = num / den;
                    if sr > ov + 0.12 {
                        SkillBandRelative::Stronger
                    } else if sr + 0.12 < ov {
                        SkillBandRelative::Weaker
                    } else {
                        SkillBandRelative::Similar
                    }
                }
                _ => SkillBandRelative::NotEnoughEvidence,
            };
            SkillEvidenceBand {
                skill,
                assessed_sample: sample,
                full_count,
                band,
            }
        })
        .collect();

    Ok(ModeEstimateView {
        pending_runs,
        abandoned_runs,
        decision,
        justification,
        per_skill,
    })
}
