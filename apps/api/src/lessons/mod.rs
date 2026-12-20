pub mod routing;

use chess2gm_contracts::{
    ReplayRequest,
    exercise::{ExerciseRights, ExerciseSkill},
};
use chess2gm_domain::{position_key, replay};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{http::valid_identifier as id, identity::sha256_hex};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LessonBoardSpec {
    pub ordinal: i32,
    pub root_fen: String,
    #[serde(default)]
    pub lines: Vec<Vec<String>>,
    pub caption: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LessonPracticeItemSpec {
    pub ordinal: i32,
    pub exercise_version_id: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LessonSectionSpec {
    pub heading: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LessonFile {
    pub lesson_id: String,
    pub theme: String,
    pub skill: ExerciseSkill,
    pub title: String,
    pub rights_tag: ExerciseRights,
    pub sections: Vec<LessonSectionSpec>,
    pub boards: Vec<LessonBoardSpec>,
    #[serde(default)]
    pub practice_items: Vec<LessonPracticeItemSpec>,
}

impl LessonFile {
    pub fn parse_json_str(raw: &str) -> Result<Self, &'static str> {
        let parsed: Self = serde_json::from_str(raw).map_err(|_| "INVALID_LESSON_JSON")?;
        parsed.validate()?;
        Ok(parsed)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.lesson_id)
            || !id(&self.theme)
            || self.title.trim().is_empty()
            || self.title.chars().count() > 200
            || self.sections.is_empty()
            || self.sections.len() > 32
            || self.boards.is_empty()
            || self.boards.len() > 64
            || self.practice_items.len() > 32
        {
            return Err("INVALID_LESSON");
        }
        for s in &self.sections {
            if s.heading.trim().is_empty()
                || s.heading.chars().count() > 160
                || s.body.trim().is_empty()
                || s.body.chars().count() > 8000
            {
                return Err("INVALID_LESSON_SECTION");
            }
        }
        let mut seen_ordinals = std::collections::BTreeSet::new();
        for b in &self.boards {
            if !(0..=256).contains(&b.ordinal)
                || !seen_ordinals.insert(b.ordinal)
                || b.caption.trim().is_empty()
                || b.caption.chars().count() > 400
                || b.lines.len() > 16
            {
                return Err("INVALID_LESSON_BOARD");
            }
            position_key(&b.root_fen).map_err(|_| "INVALID_LESSON_FEN")?;
            for line in &b.lines {
                if line.len() > 32 {
                    return Err("INVALID_LESSON_LINE");
                }
                let rep = replay(&ReplayRequest {
                    root_fen: b.root_fen.clone(),
                    moves: line.clone(),
                })
                .map_err(|_| "ILLEGAL_LESSON_LINE")?;
                if rep.first_illegal_ply.is_some() {
                    return Err("ILLEGAL_LESSON_LINE");
                }
            }
        }
        for p in &self.practice_items {
            if !(0..=256).contains(&p.ordinal)
                || !seen_ordinals.insert(p.ordinal)
                || !id(&p.exercise_version_id)
            {
                return Err("INVALID_LESSON_PRACTICE_ITEM");
            }
        }
        Ok(())
    }

    pub fn content_digest(&self) -> Result<String, &'static str> {
        let canonical = serde_json::to_string(self).map_err(|_| "INVALID_LESSON_JSON")?;
        Ok(sha256_hex(&canonical))
    }

    /// Collects every normalized `position_key` referenced in teaching boards and lines.
    pub fn teaching_position_keys(&self) -> Result<Vec<(i32, String)>, &'static str> {
        let mut out = Vec::new();
        for b in &self.boards {
            let root_key = position_key(&b.root_fen).map_err(|_| "INVALID_LESSON_FEN")?;
            out.push((b.ordinal, root_key));
            for line in &b.lines {
                let rep = replay(&ReplayRequest {
                    root_fen: b.root_fen.clone(),
                    moves: line.clone(),
                })
                .map_err(|_| "ILLEGAL_LESSON_LINE")?;
                for fen in rep.legal_fens.iter().skip(1) {
                    let k = position_key(fen).map_err(|_| "INVALID_LESSON_FEN")?;
                    out.push((b.ordinal, k));
                }
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct LessonRoutingConfig {
    pub min_sample: u64,
    pub weak_error_threshold: f64,
    pub max_recommendations: usize,
}

impl Default for LessonRoutingConfig {
    fn default() -> Self {
        Self {
            min_sample: 5,
            weak_error_threshold: 0.40,
            max_recommendations: 2,
        }
    }
}

impl LessonRoutingConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=100).contains(&self.min_sample)
            || !self.weak_error_threshold.is_finite()
            || !(0.05..=0.95).contains(&self.weak_error_threshold)
            || !(1..=10).contains(&self.max_recommendations)
        {
            return Err("INVALID_LESSON_ROUTING_SETTINGS");
        }
        Ok(())
    }

    pub fn from_settings_value(value: Option<&Value>) -> Result<Self, &'static str> {
        let Some(v) = value else {
            return Ok(Self::default());
        };
        let cfg: Self =
            serde_json::from_value(v.clone()).map_err(|_| "INVALID_LESSON_ROUTING_SETTINGS")?;
        cfg.validate()?;
        Ok(cfg)
    }
}
