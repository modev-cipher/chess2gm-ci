use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
#[cfg(feature = "codegen")]
use {schemars::JsonSchema, ts_rs::TS};

use crate::{
    exercise::TruthSourceType,
    training::{id, nullable},
    views::RunContext,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OutcomeLevel {
    Full,
    Partial,
    NotYet,
    NotAssessed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FaultFamilyStatus {
    Present,
    Absent,
    NotAssessed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FaultFamilyOutcome {
    pub family: String,
    pub status: FaultFamilyStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutcomeRecord {
    pub submission_id: String,
    pub decision: OutcomeLevel,
    #[serde(deserialize_with = "nullable")]
    pub justification: Option<OutcomeLevel>,
    pub truth_source_type: TruthSourceType,
    pub run_context: RunContext,
    #[serde(deserialize_with = "nullable")]
    pub exercise_version_id: Option<String>,
    pub settings_version_id: String,
    pub evaluator_manifest_sha256: String,
    pub fault_families: Vec<FaultFamilyOutcome>,
}

impl OutcomeRecord {
    pub fn validate_fault_families(&self) -> Result<(), &'static str> {
        let mut families = BTreeSet::new();
        if self.fault_families.iter().any(|outcome| {
            !id(&outcome.family)
                || !families.insert(&outcome.family)
                || (self.decision == OutcomeLevel::NotAssessed
                    && outcome.status != FaultFamilyStatus::NotAssessed)
        }) {
            return Err("INVALID_FAULT_FAMILIES");
        }
        Ok(())
    }
}
