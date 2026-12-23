use std::num::NonZeroU32;

use chess2gm_contracts::game::GamePlatform;
use serde::{Deserialize, Serialize};

pub mod chesscom;
pub mod http;
pub mod lichess;
pub mod source;
pub mod worker;

pub const DEFAULT_MAX_GAMES: NonZeroU32 = NonZeroU32::new(2000).unwrap();

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportCounts {
    pub fetched: u32,
    pub stored: u32,
    pub duplicates: u32,
    pub unsupported: u32,
    pub refused: u32,
}

pub(crate) fn platform_name(platform: GamePlatform) -> Option<&'static str> {
    match platform {
        GamePlatform::ChessCom => Some("CHESS_COM"),
        GamePlatform::Lichess => Some("LICHESS"),
        GamePlatform::Curated => None,
    }
}

pub(crate) fn valid_username(username: &str) -> bool {
    (2..=30).contains(&username.len())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
