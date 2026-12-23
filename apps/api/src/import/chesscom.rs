use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    http::{ImportProvider, ProviderHttpClient, encode_validated_username},
    source::{GamePage, PageRequest, SourceError, pgn_played_at_ms, pgn_result_is_terminal},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChessComCursor {
    months: Vec<(u32, u32)>,
    offset: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    since_ms: Option<i64>,
}

#[derive(Deserialize)]
struct ArchivesResponse {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct MonthGamesResponse {
    games: Vec<MonthGame>,
}

#[derive(Deserialize)]
struct MonthGame {
    #[serde(default)]
    pgn: Option<String>,
    #[serde(default)]
    end_time: Option<i64>,
}

#[derive(Clone)]
pub struct ChessComSource {
    http: ProviderHttpClient,
}

impl ChessComSource {
    pub fn new(http: ProviderHttpClient) -> Self {
        Self { http }
    }

    pub async fn fetch_page(&self, request: PageRequest<'_>) -> Result<GamePage, SourceError> {
        let encoded_username = encode_validated_username(request.username)?;
        let limit = request.limit.clamp(1, 50);

        let (mut months, mut offset, since_ms) = match request.cursor {
            None => {
                let archives_path = format!("/pub/player/{encoded_username}/games/archives");
                let resp: ArchivesResponse = self
                    .http
                    .get_json(ImportProvider::ChessCom, &archives_path)
                    .await?;
                let mut parsed = Vec::with_capacity(resp.archives.len());
                for raw_url in &resp.archives {
                    let ym = self.parse_archive_url(raw_url, request.username)?;
                    parsed.push(ym);
                }
                parsed.sort_unstable_by(|a, b| b.cmp(a));
                parsed.dedup();
                if let Some(since) = request.since_unix_ms
                    && let Some(wm_ym) = unix_ms_to_year_month(since)
                {
                    parsed.retain(|ym| *ym >= wm_ym);
                }
                (parsed, 0usize, request.since_unix_ms)
            }
            Some(raw) => {
                let cursor: ChessComCursor =
                    serde_json::from_value(raw.clone()).map_err(|_| SourceError::InvalidCursor)?;
                if cursor.months.is_empty()
                    || !cursor
                        .months
                        .iter()
                        .all(|&(y, m)| (2000..=2100).contains(&y) && (1..=12).contains(&m))
                {
                    return Err(SourceError::InvalidCursor);
                }
                (cursor.months, cursor.offset, cursor.since_ms)
            }
        };

        while !months.is_empty() {
            let (year, month) = months[0];
            let month_path = format!("/pub/player/{encoded_username}/games/{year:04}/{month:02}");
            let month_resp: MonthGamesResponse = self
                .http
                .get_json(ImportProvider::ChessCom, &month_path)
                .await?;

            let mut usable = Vec::new();
            for game in month_resp.games.into_iter().rev() {
                let Some(pgn) = game.pgn else {
                    continue;
                };
                if pgn.trim().is_empty() || !pgn_result_is_terminal(&pgn) {
                    continue;
                }
                if let Some(since) = since_ms {
                    if let Some(end_sec) = game.end_time {
                        if end_sec.saturating_mul(1000) <= since {
                            continue;
                        }
                    } else if let Some(pgn_ms) = pgn_played_at_ms(&pgn)
                        && pgn_ms <= since
                    {
                        continue;
                    }
                }
                usable.push(pgn);
            }

            if offset >= usable.len() {
                months.remove(0);
                offset = 0;
                continue;
            }

            let end = (offset + limit).min(usable.len());
            let games = usable[offset..end].to_vec();
            let next_cursor = if end < usable.len() {
                Some(json!(ChessComCursor {
                    months,
                    offset: end,
                    since_ms,
                }))
            } else if months.len() > 1 {
                months.remove(0);
                Some(json!(ChessComCursor {
                    months,
                    offset: 0,
                    since_ms,
                }))
            } else {
                None
            };

            return Ok(GamePage { games, next_cursor });
        }

        Ok(GamePage {
            games: Vec::new(),
            next_cursor: None,
        })
    }

    fn parse_archive_url(&self, raw_url: &str, username: &str) -> Result<(u32, u32), SourceError> {
        let parsed = url::Url::parse(raw_url).map_err(|_| SourceError::Unavailable)?;
        if parsed.query().is_some()
            || parsed.fragment().is_some()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(SourceError::Unavailable);
        }

        let prod_match = parsed.scheme() == "https"
            && parsed.host_str() == Some("api.chess.com")
            && parsed.port().is_none();
        let test_origin = url::Url::parse(self.http.origin_for(ImportProvider::ChessCom))
            .map_err(|_| SourceError::Unavailable)?;
        let loopback_match = self.http.is_loopback_test()
            && parsed.scheme() == test_origin.scheme()
            && parsed.host_str() == test_origin.host_str()
            && parsed.port() == test_origin.port();

        if !prod_match && !(self.http.is_loopback_test() && loopback_match) {
            return Err(SourceError::Unavailable);
        }

        let Some(segments) = parsed.path_segments() else {
            return Err(SourceError::Unavailable);
        };
        let parts: Vec<&str> = segments.collect();
        let [
            pub_seg,
            player_seg,
            path_user,
            games_seg,
            year_str,
            month_str,
        ] = parts.as_slice()
        else {
            return Err(SourceError::Unavailable);
        };
        if *pub_seg != "pub"
            || *player_seg != "player"
            || !path_user.eq_ignore_ascii_case(username)
            || *games_seg != "games"
            || year_str.len() != 4
            || month_str.len() != 2
            || !year_str.bytes().all(|b| b.is_ascii_digit())
            || !month_str.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(SourceError::Unavailable);
        }

        let year: u32 = year_str.parse().map_err(|_| SourceError::Unavailable)?;
        let month: u32 = month_str.parse().map_err(|_| SourceError::Unavailable)?;
        if !(2000..=2100).contains(&year) || !(1..=12).contains(&month) {
            return Err(SourceError::Unavailable);
        }
        Ok((year, month))
    }
}

fn unix_ms_to_year_month(unix_ms: i64) -> Option<(u32, u32)> {
    let secs = unix_ms.div_euclid(1000);
    let dt = time::OffsetDateTime::from_unix_timestamp(secs).ok()?;
    let year = u32::try_from(dt.year()).ok()?;
    let month = u32::from(u8::from(dt.month()));
    Some((year, month))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::postgres::PgPoolOptions;

    #[tokio::test]
    async fn archive_url_parser_accepts_valid_months_and_refuses_foreign_hosts() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://user:pass@127.0.0.1:5432/db")
            .unwrap();
        let http = ProviderHttpClient::new_for_loopback_test(
            pool,
            "http://127.0.0.1:1",
            "http://127.0.0.1:2",
        )
        .unwrap();
        let src = ChessComSource::new(http);

        assert_eq!(
            src.parse_archive_url(
                "https://api.chess.com/pub/player/stubplayer/games/2026/11",
                "StubPlayer"
            )
            .unwrap(),
            (2026, 11)
        );
        assert_eq!(
            src.parse_archive_url(
                "http://127.0.0.1:2/pub/player/stubplayer/games/2026/10",
                "StubPlayer"
            )
            .unwrap(),
            (2026, 10)
        );
        for bad in [
            "https://evil.example/pub/player/stubplayer/games/2026/11",
            "https://api.chess.com/pub/player/other/games/2026/11",
            "https://api.chess.com/pub/player/stubplayer/games/2026/13",
            "https://api.chess.com/pub/player/stubplayer/games/2026/11/pgn",
            "https://api.chess.com/pub/player/stubplayer/games/2026/11?extra=1",
        ] {
            assert!(src.parse_archive_url(bad, "StubPlayer").is_err(), "{bad}");
        }
    }
}
