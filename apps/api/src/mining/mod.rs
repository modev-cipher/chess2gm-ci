pub mod candidates;
pub mod positions;
pub mod suitability;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct MiningConfig {
    pub mining_version: String,
    pub revision_id: String,
    pub swing_threshold_cp: i32,
    pub lost_threshold_cp: i32,
    pub min_gap_plies: usize,
    pub max_per_game: usize,
    pub verify_depth: u32,
    pub clear_margin_cp: i64,
    pub max_candidate_moves: usize,
}

impl Default for MiningConfig {
    fn default() -> Self {
        Self {
            mining_version: "mine-v1".to_owned(),
            revision_id: "rev-1".to_owned(),
            swing_threshold_cp: 150,
            lost_threshold_cp: -500,
            min_gap_plies: 4,
            max_per_game: 5,
            verify_depth: 12,
            clear_margin_cp: 100,
            max_candidate_moves: 3,
        }
    }
}

impl MiningConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.mining_version.trim().is_empty()
            || self.mining_version.len() > 64
            || self.revision_id.trim().is_empty()
            || self.revision_id.len() > 64
            || !(50..=1_000).contains(&self.swing_threshold_cp)
            || !(-2_000..=-200).contains(&self.lost_threshold_cp)
            || !(2..=30).contains(&self.min_gap_plies)
            || !(1..=20).contains(&self.max_per_game)
            || !(4..=30).contains(&self.verify_depth)
            || !(20..=500).contains(&self.clear_margin_cp)
            || !(2..=6).contains(&self.max_candidate_moves)
        {
            return Err("INVALID_MINING_SETTINGS");
        }
        Ok(())
    }

    pub fn from_settings_value(value: Option<&Value>) -> Result<Self, &'static str> {
        let Some(v) = value else {
            return Ok(Self::default());
        };
        let cfg: Self = serde_json::from_value(v.clone()).map_err(|_| "INVALID_MINING_SETTINGS")?;
        cfg.validate()?;
        Ok(cfg)
    }
}
