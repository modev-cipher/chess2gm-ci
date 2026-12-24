pub mod analysis;
pub mod baseline;
pub mod cache;
pub mod measures;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TimeControlClass {
    Bullet,
    Blitz,
    Rapid,
    Classical,
    Unknown,
}

impl TimeControlClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bullet => "BULLET",
            Self::Blitz => "BLITZ",
            Self::Rapid => "RAPID",
            Self::Classical => "CLASSICAL",
            Self::Unknown => "UNKNOWN",
        }
    }

    pub fn from_db(raw: &str) -> Self {
        match raw {
            "BULLET" => Self::Bullet,
            "BLITZ" => Self::Blitz,
            "RAPID" => Self::Rapid,
            "CLASSICAL" => Self::Classical,
            _ => Self::Unknown,
        }
    }
}

/// Maps PGN `TimeControl` (`<baseSeconds>+<increment>` or minutes/seconds) to a standard class.
/// Assumes 40 moves for increment estimation in line with online platform classifications.
pub fn classify_time_control(raw: Option<&str>) -> TimeControlClass {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return TimeControlClass::Unknown;
    };
    let lower = s.to_ascii_lowercase();
    if lower == "bullet" {
        return TimeControlClass::Bullet;
    }
    if lower == "blitz" {
        return TimeControlClass::Blitz;
    }
    if lower == "rapid" {
        return TimeControlClass::Rapid;
    }
    if lower == "classical" {
        return TimeControlClass::Classical;
    }

    let (base_part, inc_part) = match s.split_once('+') {
        Some((b, i)) => (b.trim(), i.trim()),
        None => (s, "0"),
    };
    let Ok(base) = base_part.parse::<u64>() else {
        return TimeControlClass::Unknown;
    };
    let inc = inc_part.parse::<u64>().unwrap_or(0);
    let est_seconds = base.saturating_add(40u64.saturating_mul(inc));
    if est_seconds < 180 {
        TimeControlClass::Bullet
    } else if est_seconds < 600 {
        TimeControlClass::Blitz
    } else if est_seconds < 1800 {
        TimeControlClass::Rapid
    } else {
        TimeControlClass::Classical
    }
}
