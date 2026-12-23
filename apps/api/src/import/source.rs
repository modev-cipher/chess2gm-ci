use std::future::Future;

use chess2gm_contracts::game::GamePlatform;
use serde_json::{Value, json};
use sqlx::PgPool;

use super::{chesscom::ChessComSource, http::ProviderHttpClient, lichess::LichessSource};

pub struct PageRequest<'a> {
    pub platform: GamePlatform,
    pub username: &'a str,
    pub cursor: Option<&'a Value>,
    pub limit: usize,
    pub since_unix_ms: Option<i64>,
}

pub struct GamePage {
    pub games: Vec<String>,
    pub next_cursor: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceError {
    Unavailable,
    InvalidCursor,
    UnknownHandle,
    RateLimited { retry_after_seconds: u32 },
    RedirectRefused,
    ResponseTooLarge,
}

impl SourceError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Unavailable => "IMPORT_SOURCE_UNAVAILABLE",
            Self::InvalidCursor => "IMPORT_CURSOR_INVALID",
            Self::UnknownHandle => "UNKNOWN_HANDLE",
            Self::RateLimited { .. } => "PROVIDER_RATE_LIMITED",
            Self::RedirectRefused => "IMPORT_REDIRECT_REFUSED",
            Self::ResponseTooLarge => "IMPORT_RESPONSE_TOO_LARGE",
        }
    }
}

pub trait GameSource: Send + Sync {
    fn fetch_page(
        &self,
        request: PageRequest<'_>,
    ) -> impl Future<Output = Result<GamePage, SourceError>> + Send;
}

pub struct FixtureGameSource {
    pages: Vec<Vec<String>>,
}

impl FixtureGameSource {
    pub fn new(pages: Vec<Vec<String>>) -> Self {
        Self { pages }
    }
}

impl GameSource for FixtureGameSource {
    async fn fetch_page(&self, request: PageRequest<'_>) -> Result<GamePage, SourceError> {
        let index = match request.cursor {
            None => 0,
            Some(cursor) => cursor
                .as_u64()
                .and_then(|index| usize::try_from(index).ok())
                .filter(|&index| index < self.pages.len())
                .ok_or(SourceError::InvalidCursor)?,
        };
        Ok(GamePage {
            games: self
                .pages
                .get(index)
                .into_iter()
                .flatten()
                .take(request.limit)
                .cloned()
                .collect(),
            next_cursor: (index + 1 < self.pages.len()).then(|| json!(index + 1)),
        })
    }
}

#[derive(Clone)]
pub struct LiveGameSource {
    lichess: LichessSource,
    chesscom: ChessComSource,
}

impl LiveGameSource {
    pub fn production(pool: PgPool) -> Result<Self, &'static str> {
        let http = ProviderHttpClient::production(pool)?;
        Ok(Self::from_http(http))
    }

    pub fn from_http(http: ProviderHttpClient) -> Self {
        Self {
            lichess: LichessSource::new(http.clone()),
            chesscom: ChessComSource::new(http),
        }
    }
}

impl GameSource for LiveGameSource {
    async fn fetch_page(&self, request: PageRequest<'_>) -> Result<GamePage, SourceError> {
        match request.platform {
            GamePlatform::Lichess => self.lichess.fetch_page(request).await,
            GamePlatform::ChessCom => self.chesscom.fetch_page(request).await,
            GamePlatform::Curated => Err(SourceError::Unavailable),
        }
    }
}

pub(crate) fn pgn_header_value<'a>(pgn: &'a str, tag: &str) -> Option<&'a str> {
    let mut saw_header = false;
    for raw_line in pgn.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            if saw_header {
                break;
            }
            continue;
        }
        if !line.starts_with('[') {
            break;
        }
        saw_header = true;
        let inner = line.strip_prefix('[')?.strip_suffix(']')?;
        let (name, rest) = inner.split_once(char::is_whitespace)?;
        if name == tag {
            return rest.trim().strip_prefix('"')?.strip_suffix('"');
        }
    }
    None
}

pub(crate) fn pgn_result_is_terminal(pgn: &str) -> bool {
    matches!(
        pgn_header_value(pgn, "Result"),
        Some("1-0" | "0-1" | "1/2-1/2")
    )
}

pub(crate) fn pgn_played_at_ms(pgn: &str) -> Option<i64> {
    let date_str = pgn_header_value(pgn, "UTCDate")?;
    let time_str = pgn_header_value(pgn, "UTCTime")?;
    let mut d = date_str.split('.');
    let year: i32 = d.next()?.parse().ok()?;
    let month_num: u8 = d.next()?.parse().ok()?;
    let day: u8 = d.next()?.parse().ok()?;
    if d.next().is_some() {
        return None;
    }
    let mut t = time_str.split(':');
    let hour: u8 = t.next()?.parse().ok()?;
    let min: u8 = t.next()?.parse().ok()?;
    let sec: u8 = t.next()?.parse().ok()?;
    if t.next().is_some() {
        return None;
    }
    let month = time::Month::try_from(month_num).ok()?;
    let date = time::Date::from_calendar_date(year, month, day).ok()?;
    let time = time::Time::from_hms(hour, min, sec).ok()?;
    let secs = time::PrimitiveDateTime::new(date, time)
        .assume_utc()
        .unix_timestamp();
    secs.checked_mul(1000)
}
