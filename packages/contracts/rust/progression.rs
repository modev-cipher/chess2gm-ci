use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SkillBandRelative {
    Stronger,
    Similar,
    Weaker,
    NotEnoughEvidence,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundedRate {
    pub numerator: u64,
    pub denominator: u64,
    pub rate: Option<f64>,
    pub projection_version: String,
    pub below_min_sample: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceRowView {
    pub skill: String,
    pub theme: String,
    pub depth: String,
    pub purpose: String,
    pub truth_source_type: String,
    pub exposure: String,
    pub difficulty_band: i16,
    pub projection_version: String,
    pub n: u64,
    pub not_assessed_n: u64,
    pub decision_counts: Value,
    pub justification_counts: Value,
    pub last_outcome_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionMetricsView {
    pub drill: String,
    pub projection_version: String,
    pub assessed_first_attempts: u64,
    pub initially_flawed: u64,
    pub initial_sound_rate: Option<BoundedRate>,
    pub unassisted_corrections: u64,
    pub corrected_at_blind_check: u64,
    pub assisted_corrections: u64,
    pub closed_without_correction: u64,
    pub given_up: u64,
    pub abandoned: u64,
    pub unresolved: u64,
    pub assessment_pending: u64,
    pub skipped: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaultFamilyMetricView {
    pub drill: String,
    pub family: String,
    pub exposure: String,
    pub difficulty_band: i16,
    pub projection_version: String,
    pub assessed_n: u64,
    pub present_n: u64,
    pub fault_rate: Option<BoundedRate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimateSeries {
    pub status: String,
    pub algorithm_version: String,
    pub estimate: Option<f64>,
    pub interval_low: Option<f64>,
    pub interval_high: Option<f64>,
    pub assessed_sample: u64,
    pub min_sample: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillEvidenceBand {
    pub skill: String,
    pub assessed_sample: u64,
    pub full_count: u64,
    pub band: SkillBandRelative,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeEstimateView {
    pub pending_runs: u64,
    pub abandoned_runs: u64,
    pub decision: EstimateSeries,
    pub justification: EstimateSeries,
    pub per_skill: Vec<SkillEvidenceBand>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DueReviewView {
    pub item_id: Option<String>,
    pub kind: String,
    pub due_at: String,
    pub interval_index: i32,
    pub available: bool,
    pub unavailable_reason: Option<String>,
    pub settings_version_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeProgressionView {
    pub mode: String,
    pub projection_version: String,
    pub pending_runs: u64,
    pub abandoned_runs: u64,
    pub evidence: Vec<EvidenceRowView>,
    pub resolutions: Vec<ResolutionMetricsView>,
    pub fault_families: Vec<FaultFamilyMetricView>,
    pub estimate: ModeEstimateView,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsistencyWeekView {
    pub week_start: String,
    pub target_days: i32,
    pub active_days: u32,
    pub met: bool,
    pub in_progress: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsistencySummaryView {
    pub enabled: bool,
    pub timezone: String,
    pub current_streak_weeks: u32,
    pub current_week_active_days: u32,
    pub current_target_days: Option<i32>,
    pub recent_weeks: Vec<ConsistencyWeekView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineRatingSnapshot {
    pub platform: String,
    pub time_control: String,
    pub rating: i32,
    pub played_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalView {
    pub goal_id: String,
    pub kind: String,
    pub detail: Value,
    pub weighting_enabled: bool,
    pub label: Option<String>,
    pub latest_online_rating: Option<OnlineRatingSnapshot>,
    pub created_at: String,
    pub ended_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressionResponse {
    pub projection_version: String,
    pub modes: Vec<ModeProgressionView>,
    pub due_reviews: Value,
    pub goals: Vec<GoalView>,
    pub consistency: ConsistencySummaryView,
}
