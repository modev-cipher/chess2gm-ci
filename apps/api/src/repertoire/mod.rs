pub mod proposals;
pub mod soundness;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct RepertoireConfig {
    pub max_pgn_bytes: usize,
    pub max_pgn_games: usize,
    pub max_pgn_plies: usize,
    pub max_pgn_nodes: usize,
    pub max_proposals_per_request: usize,
    pub soundness_depth: u32,
    pub soundness_timeout_ms: u64,
    pub soundness_max_loss_cp: i32,
}

impl Default for RepertoireConfig {
    fn default() -> Self {
        Self {
            max_pgn_bytes: 131_072,
            max_pgn_games: 16,
            max_pgn_plies: 120,
            max_pgn_nodes: 2_000,
            max_proposals_per_request: 50,
            soundness_depth: 10,
            soundness_timeout_ms: 1_500,
            soundness_max_loss_cp: 100,
        }
    }
}

impl RepertoireConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1_024..=1_048_576).contains(&self.max_pgn_bytes)
            || !(1..=50).contains(&self.max_pgn_games)
            || !(2..=400).contains(&self.max_pgn_plies)
            || !(10..=20_000).contains(&self.max_pgn_nodes)
            || !(1..=200).contains(&self.max_proposals_per_request)
            || !(1..=24).contains(&self.soundness_depth)
            || !(50..=10_000).contains(&self.soundness_timeout_ms)
            || !(10..=1_000).contains(&self.soundness_max_loss_cp)
        {
            return Err("INVALID_REPERTOIRE_SETTINGS");
        }
        Ok(())
    }

    pub fn from_settings_value(value: Option<&Value>) -> Result<Self, &'static str> {
        let Some(v) = value else {
            return Ok(Self::default());
        };
        let cfg: Self =
            serde_json::from_value(v.clone()).map_err(|_| "INVALID_REPERTOIRE_SETTINGS")?;
        cfg.validate()?;
        Ok(cfg)
    }
}
