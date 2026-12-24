use chess2gm_contracts::progress::{ProgressAreaDelta, ReliableChangeVerdict};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureKind {
    Rate,
    Rating,
}

#[derive(Debug, Clone, Copy)]
pub struct RateObservation {
    pub numerator: u64,
    pub denominator: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct RatingObservation {
    pub rating: f64,
    pub uncertainty: Option<f64>,
    pub game_count: u64,
}

#[derive(Debug, Clone, Copy)]
pub enum MeasureSample {
    Rate(RateObservation),
    Rating(RatingObservation),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReliableChangeCriteria {
    pub version: String,
    pub rate_min_sample: u64,
    pub rate_confidence_z: f64,
    pub rate_min_effect: f64,
    pub relative_base_floor: f64,
    pub relative_min_sample: u64,
    pub rating_min_games: u64,
    pub rating_uncertainty_multiple: f64,
    pub rating_default_uncertainty: f64,
    pub rating_max_uncertainty: f64,
}

impl Default for ReliableChangeCriteria {
    fn default() -> Self {
        Self {
            version: "rc-v1-provisional".into(),
            rate_min_sample: 20,
            rate_confidence_z: 1.96,
            rate_min_effect: 0.0,
            relative_base_floor: 0.10,
            relative_min_sample: 30,
            rating_min_games: 15,
            rating_uncertainty_multiple: 1.96,
            rating_default_uncertainty: 45.0,
            rating_max_uncertainty: 150.0,
        }
    }
}

impl ReliableChangeCriteria {
    pub fn from_settings_value(value: Option<&Value>) -> Result<Self, &'static str> {
        let Some(val) = value else {
            return Ok(Self::default());
        };
        let cfg: Self =
            serde_json::from_value(val.clone()).map_err(|_| "INVALID_RELIABLE_CHANGE_SETTINGS")?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self.version.trim().is_empty()
            || self.version.len() > 64
            || !(1..=100_000).contains(&self.rate_min_sample)
            || !self.rate_confidence_z.is_finite()
            || !(1.0..=5.0).contains(&self.rate_confidence_z)
            || !self.rate_min_effect.is_finite()
            || !(0.0..=0.5).contains(&self.rate_min_effect)
            || !self.relative_base_floor.is_finite()
            || !(0.01..=1.0).contains(&self.relative_base_floor)
            || !(1..=100_000).contains(&self.relative_min_sample)
            || !(1..=100_000).contains(&self.rating_min_games)
            || !self.rating_uncertainty_multiple.is_finite()
            || !(1.0..=5.0).contains(&self.rating_uncertainty_multiple)
            || !self.rating_default_uncertainty.is_finite()
            || !(1.0..=350.0).contains(&self.rating_default_uncertainty)
            || !self.rating_max_uncertainty.is_finite()
            || !(self.rating_default_uncertainty..=500.0).contains(&self.rating_max_uncertainty)
        {
            return Err("INVALID_RELIABLE_CHANGE_SETTINGS");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerdictOutcome {
    pub verdict: ReliableChangeVerdict,
    pub criteria_name: String,
    pub reason: Option<String>,
    pub change: Option<ProgressAreaDelta>,
}

/// Wilson score interval [low, high] for proportion `k / n` at two-sided z critical value `z`.
pub fn wilson_interval(k: u64, n: u64, z: f64) -> Option<(f64, f64)> {
    if n == 0 || k > n || !z.is_finite() || z <= 0.0 {
        return None;
    }
    let nf = n as f64;
    let p = (k as f64) / nf;
    let z2 = z * z;
    let denom = 1.0 + z2 / nf;
    let center = (p + z2 / (2.0 * nf)) / denom;
    let rad = (z * (p * (1.0 - p) / nf + z2 / (4.0 * nf * nf)).sqrt()) / denom;
    Some(((center - rad).max(0.0), (center + rad).min(1.0)))
}

/// Decides whether an observed difference exceeds measurement uncertainty (`T-034-01`).
/// Small samples, zero denominators, and equal values never produce a numeric difference.
pub fn verdict(
    measure_kind: MeasureKind,
    before: MeasureSample,
    after: MeasureSample,
    criteria: &ReliableChangeCriteria,
) -> VerdictOutcome {
    if criteria.validate().is_err() {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NotEnoughData,
            criteria_name: criteria.version.clone(),
            reason: Some("INVALID_CRITERIA".into()),
            change: None,
        };
    }

    match (measure_kind, before, after) {
        (MeasureKind::Rate, MeasureSample::Rate(b), MeasureSample::Rate(a)) => {
            evaluate_rate(b, a, criteria)
        }
        (MeasureKind::Rating, MeasureSample::Rating(b), MeasureSample::Rating(a)) => {
            evaluate_rating(b, a, criteria)
        }
        _ => VerdictOutcome {
            verdict: ReliableChangeVerdict::NotEnoughData,
            criteria_name: criteria.version.clone(),
            reason: Some("MEASURE_KIND_MISMATCH".into()),
            change: None,
        },
    }
}

fn evaluate_rate(
    b: RateObservation,
    a: RateObservation,
    criteria: &ReliableChangeCriteria,
) -> VerdictOutcome {
    if b.denominator == 0
        || a.denominator == 0
        || b.numerator > b.denominator
        || a.numerator > a.denominator
    {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NotEnoughData,
            criteria_name: criteria.version.clone(),
            reason: Some("ZERO_OR_INVALID_SAMPLE".into()),
            change: None,
        };
    }
    if b.denominator < criteria.rate_min_sample || a.denominator < criteria.rate_min_sample {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NotEnoughData,
            criteria_name: criteria.version.clone(),
            reason: Some("BELOW_MIN_SAMPLE".into()),
            change: None,
        };
    }

    let p1 = (b.numerator as f64) / (b.denominator as f64);
    let p2 = (a.numerator as f64) / (a.denominator as f64);
    let diff = p2 - p1;
    if diff.abs() <= 1e-12 {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NoReliableChange,
            criteria_name: criteria.version.clone(),
            reason: Some("EQUAL_VALUES".into()),
            change: None,
        };
    }

    let Some((l1, u1)) = wilson_interval(b.numerator, b.denominator, criteria.rate_confidence_z)
    else {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NotEnoughData,
            criteria_name: criteria.version.clone(),
            reason: Some("INTERVAL_UNAVAILABLE".into()),
            change: None,
        };
    };
    let Some((l2, u2)) = wilson_interval(a.numerator, a.denominator, criteria.rate_confidence_z)
    else {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NotEnoughData,
            criteria_name: criteria.version.clone(),
            reason: Some("INTERVAL_UNAVAILABLE".into()),
            change: None,
        };
    };

    // Newcombe-Wilson hybrid score difference interval excludes zero conservatively at extreme proportions.
    let diff_low = diff - ((p2 - l2).powi(2) + (u1 - p1).powi(2)).sqrt();
    let diff_high = diff + ((u2 - p2).powi(2) + (p1 - l1).powi(2)).sqrt();

    let v = if diff > criteria.rate_min_effect && diff_low > 0.0 {
        ReliableChangeVerdict::Improved
    } else if diff < -criteria.rate_min_effect && diff_high < 0.0 {
        ReliableChangeVerdict::Declined
    } else {
        ReliableChangeVerdict::NoReliableChange
    };

    let change = match v {
        ReliableChangeVerdict::Improved | ReliableChangeVerdict::Declined => {
            let relative_percent = if p1 >= criteria.relative_base_floor
                && b.denominator >= criteria.relative_min_sample
            {
                Some((diff / p1) * 100.0)
            } else {
                None
            };
            Some(ProgressAreaDelta {
                percentage_points: Some(diff * 100.0),
                rating_points: None,
                relative_percent,
            })
        }
        ReliableChangeVerdict::NoReliableChange | ReliableChangeVerdict::NotEnoughData => None,
    };

    VerdictOutcome {
        verdict: v,
        criteria_name: criteria.version.clone(),
        reason: if v == ReliableChangeVerdict::NoReliableChange {
            Some("WITHIN_MEASUREMENT_ERROR".into())
        } else {
            None
        },
        change,
    }
}

fn evaluate_rating(
    b: RatingObservation,
    a: RatingObservation,
    criteria: &ReliableChangeCriteria,
) -> VerdictOutcome {
    if !b.rating.is_finite()
        || !a.rating.is_finite()
        || b.game_count < criteria.rating_min_games
        || a.game_count < criteria.rating_min_games
    {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NotEnoughData,
            criteria_name: criteria.version.clone(),
            reason: Some("BELOW_MIN_GAMES".into()),
            change: None,
        };
    }

    let u1 = b.uncertainty.unwrap_or(criteria.rating_default_uncertainty);
    let u2 = a.uncertainty.unwrap_or(criteria.rating_default_uncertainty);
    if !u1.is_finite()
        || !u2.is_finite()
        || u1 <= 0.0
        || u2 <= 0.0
        || u1 > criteria.rating_max_uncertainty
        || u2 > criteria.rating_max_uncertainty
    {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NotEnoughData,
            criteria_name: criteria.version.clone(),
            reason: Some("UNCERTAINTY_TOO_HIGH".into()),
            change: None,
        };
    }

    let diff = a.rating - b.rating;
    if diff.abs() <= 1e-9 {
        return VerdictOutcome {
            verdict: ReliableChangeVerdict::NoReliableChange,
            criteria_name: criteria.version.clone(),
            reason: Some("EQUAL_VALUES".into()),
            change: None,
        };
    }

    let threshold = criteria.rating_uncertainty_multiple * (u1 * u1 + u2 * u2).sqrt();
    let v = if diff > threshold {
        ReliableChangeVerdict::Improved
    } else if diff < -threshold {
        ReliableChangeVerdict::Declined
    } else {
        ReliableChangeVerdict::NoReliableChange
    };

    let change = match v {
        ReliableChangeVerdict::Improved | ReliableChangeVerdict::Declined => {
            Some(ProgressAreaDelta {
                percentage_points: None,
                rating_points: Some(diff),
                relative_percent: None, // Ratings lack a true zero (`MEASUREMENT_AND_PROGRESS.md`).
            })
        }
        ReliableChangeVerdict::NoReliableChange | ReliableChangeVerdict::NotEnoughData => None,
    };

    VerdictOutcome {
        verdict: v,
        criteria_name: criteria.version.clone(),
        reason: if v == ReliableChangeVerdict::NoReliableChange {
            Some("WITHIN_MEASUREMENT_ERROR".into())
        } else {
            None
        },
        change,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirty_rate_cases_cover_boundaries_relative_floor_and_null_diffs() {
        let c = ReliableChangeCriteria::default();
        let cases: &[(u64, u64, u64, u64, ReliableChangeVerdict, bool)] = &[
            (0, 0, 10, 20, ReliableChangeVerdict::NotEnoughData, false),
            (10, 20, 0, 0, ReliableChangeVerdict::NotEnoughData, false),
            (0, 0, 0, 0, ReliableChangeVerdict::NotEnoughData, false),
            (10, 5, 10, 20, ReliableChangeVerdict::NotEnoughData, false),
            (10, 20, 25, 20, ReliableChangeVerdict::NotEnoughData, false),
            (0, 19, 19, 19, ReliableChangeVerdict::NotEnoughData, false),
            (19, 19, 0, 19, ReliableChangeVerdict::NotEnoughData, false),
            (0, 1, 20, 20, ReliableChangeVerdict::NotEnoughData, false),
            (20, 20, 0, 1, ReliableChangeVerdict::NotEnoughData, false),
            (
                10,
                20,
                10,
                20,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (
                20,
                20,
                20,
                20,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (0, 20, 0, 20, ReliableChangeVerdict::NoReliableChange, false),
            (
                15,
                30,
                15,
                30,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (
                25,
                50,
                50,
                100,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (
                10,
                20,
                12,
                20,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (
                10,
                20,
                14,
                20,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (
                10,
                20,
                15,
                20,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (2, 20, 18, 20, ReliableChangeVerdict::Improved, true),
            (18, 20, 2, 20, ReliableChangeVerdict::Declined, true),
            (0, 20, 20, 20, ReliableChangeVerdict::Improved, true),
            (20, 20, 0, 20, ReliableChangeVerdict::Declined, true),
            (50, 100, 80, 100, ReliableChangeVerdict::Improved, true),
            (80, 100, 50, 100, ReliableChangeVerdict::Declined, true),
            (
                50,
                100,
                55,
                100,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (100, 200, 130, 200, ReliableChangeVerdict::Improved, true),
            (130, 200, 100, 200, ReliableChangeVerdict::Declined, true),
            (1, 50, 12, 50, ReliableChangeVerdict::Improved, true), // below relative_base_floor (2% < 10%)
            (2, 25, 16, 25, ReliableChangeVerdict::Improved, true), // below both relative floor & relative_min_sample
            (15, 30, 28, 30, ReliableChangeVerdict::Improved, true), // above both relative floor & relative_min_sample
            (
                5,
                100,
                3,
                100,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
            (0, 30, 1, 30, ReliableChangeVerdict::NoReliableChange, false),
            (
                29,
                30,
                30,
                30,
                ReliableChangeVerdict::NoReliableChange,
                false,
            ),
        ];
        assert!(cases.len() >= 30);
        for &(b_num, b_den, a_num, a_den, expected, expect_diff) in cases {
            let out = verdict(
                MeasureKind::Rate,
                MeasureSample::Rate(RateObservation {
                    numerator: b_num,
                    denominator: b_den,
                }),
                MeasureSample::Rate(RateObservation {
                    numerator: a_num,
                    denominator: a_den,
                }),
                &c,
            );
            assert_eq!(
                out.verdict, expected,
                "case ({b_num}/{b_den}) -> ({a_num}/{a_den})"
            );
            assert_eq!(out.change.is_some(), expect_diff);
            if expect_diff {
                let p1 = b_num as f64 / b_den as f64;
                let expect_rel = p1 >= c.relative_base_floor && b_den >= c.relative_min_sample;
                assert_eq!(
                    out.change.as_ref().unwrap().relative_percent.is_some(),
                    expect_rel
                );
            }
        }
    }

    #[test]
    fn thirty_rating_cases_cover_uncertainty_games_equal_and_no_relative_pct() {
        type RatingCase = (
            f64,
            Option<f64>,
            u64,
            f64,
            Option<f64>,
            u64,
            ReliableChangeVerdict,
        );
        let c = ReliableChangeCriteria::default();
        let cases: &[RatingCase] = &[
            (
                1500.0,
                Some(30.0),
                14,
                1700.0,
                Some(30.0),
                20,
                ReliableChangeVerdict::NotEnoughData,
            ),
            (
                1500.0,
                Some(30.0),
                20,
                1700.0,
                Some(30.0),
                14,
                ReliableChangeVerdict::NotEnoughData,
            ),
            (
                1500.0,
                Some(151.0),
                20,
                1900.0,
                Some(30.0),
                20,
                ReliableChangeVerdict::NotEnoughData,
            ),
            (
                1500.0,
                Some(30.0),
                20,
                1900.0,
                Some(151.0),
                20,
                ReliableChangeVerdict::NotEnoughData,
            ),
            (
                1500.0,
                Some(0.0),
                20,
                1700.0,
                Some(30.0),
                20,
                ReliableChangeVerdict::NotEnoughData,
            ),
            (
                1500.0,
                Some(-5.0),
                20,
                1700.0,
                Some(30.0),
                20,
                ReliableChangeVerdict::NotEnoughData,
            ),
            (
                f64::NAN,
                Some(30.0),
                20,
                1700.0,
                Some(30.0),
                20,
                ReliableChangeVerdict::NotEnoughData,
            ),
            (
                1500.0,
                Some(30.0),
                20,
                f64::INFINITY,
                Some(30.0),
                20,
                ReliableChangeVerdict::NotEnoughData,
            ),
            (
                1500.0,
                Some(30.0),
                15,
                1500.0,
                Some(30.0),
                15,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                1500.0,
                Some(30.0),
                15,
                1500.0 + 1e-10,
                Some(30.0),
                15,
                ReliableChangeVerdict::NoReliableChange,
            ),
            // Threshold = 1.96 * sqrt(30^2 + 30^2) = 83.1557...
            (
                1500.0,
                Some(30.0),
                15,
                1580.0,
                Some(30.0),
                15,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                1500.0,
                Some(30.0),
                15,
                1583.0,
                Some(30.0),
                15,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                1500.0,
                Some(30.0),
                15,
                1584.0,
                Some(30.0),
                15,
                ReliableChangeVerdict::Improved,
            ),
            (
                1500.0,
                Some(30.0),
                15,
                1417.0,
                Some(30.0),
                15,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                1500.0,
                Some(30.0),
                15,
                1416.0,
                Some(30.0),
                15,
                ReliableChangeVerdict::Declined,
            ),
            // Default uncertainty = 45 -> threshold = 1.96 * sqrt(2*45^2) = 124.73
            (
                1500.0,
                None,
                15,
                1620.0,
                None,
                15,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                1500.0,
                None,
                15,
                1625.0,
                None,
                15,
                ReliableChangeVerdict::Improved,
            ),
            (
                1500.0,
                None,
                15,
                1375.0,
                None,
                15,
                ReliableChangeVerdict::Declined,
            ),
            (
                1500.0,
                Some(150.0),
                15,
                1900.0,
                Some(150.0),
                15,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                1500.0,
                Some(150.0),
                15,
                1916.0,
                Some(150.0),
                15,
                ReliableChangeVerdict::Improved,
            ),
            (
                1500.0,
                Some(25.0),
                30,
                1560.0,
                Some(25.0),
                30,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                1500.0,
                Some(25.0),
                30,
                1570.0,
                Some(25.0),
                30,
                ReliableChangeVerdict::Improved,
            ),
            (
                1500.0,
                Some(25.0),
                30,
                1430.0,
                Some(25.0),
                30,
                ReliableChangeVerdict::Declined,
            ),
            (
                800.0,
                Some(40.0),
                20,
                910.0,
                Some(40.0),
                20,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                800.0,
                Some(40.0),
                20,
                912.0,
                Some(40.0),
                20,
                ReliableChangeVerdict::Improved,
            ),
            (
                2200.0,
                Some(20.0),
                20,
                2145.0,
                Some(20.0),
                20,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                2200.0,
                Some(20.0),
                20,
                2144.0,
                Some(20.0),
                20,
                ReliableChangeVerdict::Declined,
            ),
            (
                1200.0,
                Some(50.0),
                100,
                1338.0,
                Some(50.0),
                100,
                ReliableChangeVerdict::NoReliableChange,
            ),
            (
                1200.0,
                Some(50.0),
                100,
                1340.0,
                Some(50.0),
                100,
                ReliableChangeVerdict::Improved,
            ),
            (
                1200.0,
                Some(50.0),
                100,
                1060.0,
                Some(50.0),
                100,
                ReliableChangeVerdict::Declined,
            ),
            (
                1000.0,
                Some(10.0),
                15,
                1028.0,
                Some(10.0),
                15,
                ReliableChangeVerdict::Improved,
            ),
        ];
        assert!(cases.len() >= 30);
        for &(br, bu, bg, ar, au, ag, expected) in cases {
            let out = verdict(
                MeasureKind::Rating,
                MeasureSample::Rating(RatingObservation {
                    rating: br,
                    uncertainty: bu,
                    game_count: bg,
                }),
                MeasureSample::Rating(RatingObservation {
                    rating: ar,
                    uncertainty: au,
                    game_count: ag,
                }),
                &c,
            );
            assert_eq!(out.verdict, expected, "rating ({br},{bg}) -> ({ar},{ag})");
            match expected {
                ReliableChangeVerdict::Improved | ReliableChangeVerdict::Declined => {
                    let delta = out.change.as_ref().unwrap();
                    assert!(delta.rating_points.is_some());
                    assert!(delta.relative_percent.is_none());
                    assert!(delta.percentage_points.is_none());
                }
                _ => assert!(out.change.is_none()),
            }
        }
    }
}
