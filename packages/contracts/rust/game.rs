use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GamePlatform {
    ChessCom,
    Lichess,
    Curated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerColor {
    #[serde(rename = "w")]
    White,
    #[serde(rename = "b")]
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GameVariant {
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameResult {
    #[serde(rename = "1-0")]
    White,
    #[serde(rename = "0-1")]
    Black,
    #[serde(rename = "1/2-1/2")]
    Draw,
    #[serde(rename = "*")]
    Unknown,
}

impl GameResult {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::White => "1-0",
            Self::Black => "0-1",
            Self::Draw => "1/2-1/2",
            Self::Unknown => "*",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NormalizedGame {
    pub game_id: String,
    pub platform: GamePlatform,
    pub root_fen: String,
    pub moves: Vec<String>,
    pub player_color: PlayerColor,
    pub player_rating: Option<u32>,
    pub opponent_rating: Option<u32>,
    pub clocks_seconds: Option<Vec<Option<f64>>>,
    pub source_url: Option<String>,
    pub result: GameResult,
    pub variant: GameVariant,
    pub time_control: Option<String>,
    pub played_at: Option<String>,
    pub content_sha256: String,
}

impl NormalizedGame {
    pub fn content_digest(&self) -> Result<String, serde_json::Error> {
        let mut value = serde_json::to_value(self)?;
        if let Some(fields) = value.as_object_mut() {
            for field in ["gameId", "sourceUrl", "contentSha256"] {
                fields.remove(field);
            }
        }
        let bytes = serde_json::to_vec(&value)?;
        let mut digest = Sha256::new();
        digest.update(b"chess2gm.normalized-game.v2\n");
        digest.update(bytes);
        Ok(format!("{:x}", digest.finalize()))
    }
}
