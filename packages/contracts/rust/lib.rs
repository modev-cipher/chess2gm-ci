//! Foundation transport DTOs and the implemented V2 capture boundary.
//! Legacy V1 and unmigrated audit/review contracts remain explicitly owned by
//! docs/specification; capture parity does not establish complete T-002 migration.
pub mod archive;
pub mod canonical;
pub mod evidence;
pub mod exercise;
pub mod game;
pub mod outcome;
pub mod policy;
pub mod progress;
pub mod progression;
pub mod rubric;
pub mod training;
pub mod views;
pub mod worker;
#[cfg(feature = "codegen")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
#[cfg(feature = "codegen")]
use ts_rs::TS;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Ok,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
pub enum HealthService {
    #[serde(rename = "chess2gm-api")]
    Api,
}
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
pub enum ApiVersion {
    #[serde(rename = "1")]
    V1,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HealthResponse {
    pub status: HealthStatus,
    pub service: HealthService,
    pub api_version: ApiVersion,
}
impl HealthResponse {
    pub fn new(status: HealthStatus) -> Self {
        Self {
            status,
            service: HealthService::Api,
            api_version: ApiVersion::V1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn health_wire_is_closed_and_stable() {
        let value = serde_json::to_value(HealthResponse::new(HealthStatus::Ok)).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"status":"ok","service":"chess2gm-api","apiVersion":"1"})
        );
        for field in ["service", "apiVersion"] {
            let mut invalid = value.clone();
            invalid[field] = serde_json::json!("unexpected");
            assert!(serde_json::from_value::<HealthResponse>(invalid).is_err());
        }
        let mut extra = value;
        extra["databaseUrl"] = serde_json::json!("secret");
        assert!(serde_json::from_value::<HealthResponse>(extra).is_err());
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayRequest {
    pub root_fen: String,
    pub moves: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PositionHistory {
    pub start_fen: String,
    pub moves: Vec<String>,
    pub completeness: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryReplayRequest {
    pub root_fen: String,
    pub moves: Vec<String>,
    pub history: PositionHistory,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Terminal {
    Checkmate,
    Stalemate,
    Draw,
    None,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawState {
    pub reason: Option<String>,
    pub repetition_count: u32,
    pub threefold_claim_available: bool,
    pub fifty_move_claim_available: bool,
    /// False means counts are a lower bound; absence of repetition is not proved.
    pub history_complete: bool,
    /// Only supported sufficient-material predicates prove a dead position.
    pub dead_position_assessment: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayResult {
    pub first_illegal_ply: Option<usize>,
    pub legal_fens: Vec<String>,
    pub last_legal_fen: String,
    pub terminal: Terminal,
    pub draw_state: DrawState,
    pub pieces: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LegalMovesRequest {
    pub fen: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LegalMovesResult {
    pub moves: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyMoveRequest {
    pub fen: String,
    pub uci: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppliedMove {
    pub fen: String,
    pub pieces: std::collections::BTreeMap<String, String>,
    pub terminal: Terminal,
    pub draw_state: DrawState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "codegen", ts(optional, type = "string | undefined"))]
    pub san: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClassifyIllegalRequest {
    pub fen: String,
    pub uci: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClassifyIllegalResult {
    pub corruption: Option<training::MoveCorruption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeriveLegalityRequest {
    pub root_fen: String,
    pub history: PositionHistory,
    pub nodes: std::collections::BTreeMap<String, training::TrainingNode>,
}
