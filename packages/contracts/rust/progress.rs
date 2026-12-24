use serde::{Deserialize, Serialize};
#[cfg(feature = "codegen")]
use {schemars::JsonSchema, ts_rs::TS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReliableChangeVerdict {
    Improved,
    Declined,
    NoReliableChange,
    NotEnoughData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProgressResultKind {
    RealGames,
    BenchmarkTests,
    TrainingPractice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProgressValueKind {
    Rate,
    Rating,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgressMeasureValue {
    pub value: Option<f64>,
    pub interval_low: Option<f64>,
    pub interval_high: Option<f64>,
    pub sample_size: u64,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgressAreaDelta {
    pub percentage_points: Option<f64>,
    pub rating_points: Option<f64>,
    pub relative_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RealGameProgressArea {
    pub platform: String,
    pub time_control_class: String,
    pub area: String,
    pub value_kind: ProgressValueKind,
    pub kind_of_result: ProgressResultKind,
    pub config_version: String,
    pub recomputing_config_version: bool,
    pub verdict: ReliableChangeVerdict,
    pub reason: Option<String>,
    pub criteria_name: String,
    pub baseline_period_start: Option<String>,
    pub baseline_period_end: Option<String>,
    pub before: Option<ProgressMeasureValue>,
    pub after: Option<ProgressMeasureValue>,
    pub change: Option<ProgressAreaDelta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BenchmarkProgressArea {
    #[cfg_attr(feature = "codegen", ts(type = "Record<string, unknown>"))]
    pub conditions: serde_json::Value,
    pub area: String,
    pub kind_of_result: ProgressResultKind,
    pub verdict: ReliableChangeVerdict,
    pub reason: Option<String>,
    pub criteria_name: String,
    pub labels: Vec<String>,
    pub before: Option<ProgressMeasureValue>,
    pub after: Option<ProgressMeasureValue>,
    pub change: Option<ProgressAreaDelta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingPracticeArea {
    pub skill: String,
    pub purpose: String,
    pub verdict: ReliableChangeVerdict,
    pub reason: String,
    pub kind_of_result: ProgressResultKind,
    pub practice_label: String,
    pub sample_size: u64,
    pub first_exposure_sample: u64,
    pub full_rate: Option<f64>,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingModeSummary {
    pub mode: String,
    pub kind_of_result: ProgressResultKind,
    pub practice_label: String,
    pub pending_runs: u64,
    pub abandoned_runs: u64,
    pub areas: Vec<TrainingPracticeArea>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimeSpentEntry {
    pub skill: String,
    pub depth: String,
    pub total_ms: u64,
    pub event_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgressSummaryResponse {
    pub projection_version: String,
    pub reliable_change_version: String,
    pub real_games: Vec<RealGameProgressArea>,
    pub benchmarks: Vec<BenchmarkProgressArea>,
    pub training: Vec<TrainingModeSummary>,
    pub time_spent: Vec<TimeSpentEntry>,
}
