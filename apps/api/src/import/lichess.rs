use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    http::{ImportProvider, ProviderHttpClient, encode_validated_username},
    source::{GamePage, PageRequest, SourceError, pgn_played_at_ms, pgn_result_is_terminal},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LichessCursor {
    until_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    since_ms: Option<i64>,
}

#[derive(Clone)]
pub struct LichessSource {
    http: ProviderHttpClient,
}

impl LichessSource {
    pub fn new(http: ProviderHttpClient) -> Self {
        Self { http }
    }

    pub async fn fetch_page(&self, request: PageRequest<'_>) -> Result<GamePage, SourceError> {
        let encoded_username = encode_validated_username(request.username)?;
        let limit = request.limit.clamp(1, 50);

        let (until_ms, since_ms) = match request.cursor {
            None => (None, request.since_unix_ms),
            Some(raw) => {
                let cursor: LichessCursor =
                    serde_json::from_value(raw.clone()).map_err(|_| SourceError::InvalidCursor)?;
                if cursor.until_ms <= 0 {
                    return Err(SourceError::InvalidCursor);
                }
                (Some(cursor.until_ms), cursor.since_ms)
            }
        };

        let mut path = format!(
            "/api/games/user/{encoded_username}?max={limit}&clocks=true&evals=false&opening=false&pgnInJson=false"
        );
        if let Some(until) = until_ms {
            path.push_str(&format!("&until={until}"));
        }
        if let Some(since) = since_ms {
            let since_exclusive = since.max(0).saturating_add(1);
            path.push_str(&format!("&since={since_exclusive}"));
        }

        let body = self
            .http
            .get_text(ImportProvider::Lichess, &path, "application/x-chess-pgn")
            .await?;

        let mut raw_games = split_multi_game_pgn(&body);
        if raw_games.len() > limit {
            raw_games.truncate(limit);
        }
        let raw_count = raw_games.len();

        let mut oldest_ts_ms: Option<i64> = None;
        let mut games = Vec::with_capacity(raw_count);
        for pgn in raw_games {
            if let Some(ts) = pgn_played_at_ms(&pgn) {
                oldest_ts_ms = Some(oldest_ts_ms.map_or(ts, |current| current.min(ts)));
            }
            if !pgn_result_is_terminal(&pgn) {
                continue;
            }
            games.push(pgn);
        }

        let next_cursor = if raw_count >= limit && !games.is_empty() {
            oldest_ts_ms.and_then(|oldest| {
                let next_until = oldest.saturating_sub(1);
                let strictly_older = until_ms.is_none_or(|prev| next_until < prev);
                let above_since = since_ms.is_none_or(|since| next_until > since);
                (next_until > 0 && strictly_older && above_since).then(|| {
                    json!(LichessCursor {
                        until_ms: next_until,
                        since_ms,
                    })
                })
            })
        } else {
            None
        };

        Ok(GamePage { games, next_cursor })
    }
}

pub(crate) fn split_multi_game_pgn(input: &str) -> Vec<String> {
    let mut games = Vec::new();
    let mut current = String::new();
    let mut in_brace = false;
    let mut prev_blank = true;

    for raw_line in input.split_inclusive('\n') {
        let line = raw_line.trim_end_matches(['\r', '\n']);
        let trimmed = line.trim_start();
        if !in_brace
            && prev_blank
            && (trimmed.starts_with("[Event ") || trimmed.starts_with("[Event\t"))
            && !current.trim().is_empty()
        {
            games.push(std::mem::take(&mut current));
        }
        current.push_str(raw_line);

        if !in_brace && trimmed.starts_with('[') {
            prev_blank = false;
            continue;
        }

        for byte in line.bytes() {
            if in_brace {
                if byte == b'}' {
                    in_brace = false;
                }
            } else if byte == b';' {
                break;
            } else if byte == b'{' {
                in_brace = true;
            }
        }
        prev_blank = trimmed.is_empty();
    }

    if !current.trim().is_empty() {
        games.push(current);
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_multi_game_pgn_ignores_event_headers_inside_comments() {
        let input = "\
[Event \"First\"]
[Site \"https://lichess.org/AbCdEf12\"]
[Result \"1-0\"]

1. e4 { comment with

[Event \"Fake Split\"]

inside } 1... e5 1-0


[Event \"Second\"]
[Site \"https://lichess.org/ZyXwVu34\"]
[Result \"*\"]

1. d4 d5 *
";
        let games = split_multi_game_pgn(input);
        assert_eq!(games.len(), 2);
        assert!(games[0].contains("Fake Split"));
        assert!(pgn_result_is_terminal(&games[0]));
        assert!(!pgn_result_is_terminal(&games[1]));
    }
}
