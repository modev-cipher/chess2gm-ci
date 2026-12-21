pub mod ending;
pub mod engine_opponent;
pub mod opponent;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct PlayOutBudgetConfig {
    pub per_player_per_day: u32,
    pub global_per_day: u32,
}

impl Default for PlayOutBudgetConfig {
    fn default() -> Self {
        Self {
            per_player_per_day: 200,
            global_per_day: 20_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct PlayOutEngineConfig {
    pub depth: u32,
    pub win_cp: i32,
    pub better_cp: i32,
    pub equal_band_cp: i32,
}

impl Default for PlayOutEngineConfig {
    fn default() -> Self {
        Self {
            depth: 8,
            win_cp: 200,
            better_cp: 75,
            equal_band_cp: 60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct PlayOutConfig {
    pub move_limit: u32,
    pub retry_limit: u32,
    pub reply_rule: String,
    pub timeout_ms: u64,
    pub budget: PlayOutBudgetConfig,
    pub engine: PlayOutEngineConfig,
}

impl Default for PlayOutConfig {
    fn default() -> Self {
        Self {
            move_limit: 40,
            retry_limit: 3,
            reply_rule: "KEEP_IN_BAND".to_owned(),
            timeout_ms: 3_000,
            budget: PlayOutBudgetConfig::default(),
            engine: PlayOutEngineConfig::default(),
        }
    }
}

impl PlayOutConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(2..=128).contains(&self.move_limit)
            || !(1..=16).contains(&self.retry_limit)
            || !matches!(
                self.reply_rule.as_str(),
                "KEEP_IN_BAND" | "STRONGEST_RESISTANCE"
            )
            || !(50..=30_000).contains(&self.timeout_ms)
            || !(1..=10_000).contains(&self.budget.per_player_per_day)
            || self.budget.global_per_day < self.budget.per_player_per_day
            || self.budget.global_per_day > 1_000_000
            || !(1..=28).contains(&self.engine.depth)
            || !(50..=1_000).contains(&self.engine.win_cp)
            || !(10..=500).contains(&self.engine.better_cp)
            || self.engine.better_cp >= self.engine.win_cp
            || !(10..=300).contains(&self.engine.equal_band_cp)
        {
            return Err("INVALID_PLAYOUT_SETTINGS");
        }
        Ok(())
    }

    pub fn from_settings_value(value: Option<&Value>) -> Result<Self, &'static str> {
        let Some(v) = value else {
            return Ok(Self::default());
        };
        let cfg: Self =
            serde_json::from_value(v.clone()).map_err(|_| "INVALID_PLAYOUT_SETTINGS")?;
        cfg.validate()?;
        Ok(cfg)
    }
}
