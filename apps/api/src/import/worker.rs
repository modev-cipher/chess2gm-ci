use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use chess2gm_contracts::game::{GamePlatform, NormalizedGame, PlayerColor};
use chess2gm_domain::pgn::{NormalizeError, NormalizeLimits, normalize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, types::Json};
use tokio::{sync::watch, time};

use crate::observe::ObserveHandle;

use super::{
    ImportCounts, platform_name,
    source::{GameSource, PageRequest, SourceError},
};

const MAX_PAGE_GAMES: usize = 50;
const MAX_PAGE_BYTES: usize = 2_097_152;
const MAX_CURSOR_BYTES: usize = 8192;

#[derive(Clone, Copy)]
pub struct ImportWorkerTiming {
    lease_seconds: i32,
    poll: Duration,
}

impl ImportWorkerTiming {
    pub fn new(lease_seconds: i32, poll: Duration) -> Option<Self> {
        ((1..=300).contains(&lease_seconds) && !poll.is_zero()).then_some(Self {
            lease_seconds,
            poll,
        })
    }
}

pub async fn supervise_imports(
    pool: PgPool,
    source: impl GameSource,
    timing: ImportWorkerTiming,
    stop: watch::Receiver<bool>,
) -> Result<(), sqlx::Error> {
    supervise_imports_with_observe(pool, source, timing, stop, None).await
}

pub async fn supervise_imports_with_observe(
    pool: PgPool,
    source: impl GameSource,
    timing: ImportWorkerTiming,
    mut stop: watch::Receiver<bool>,
    observe: Option<Arc<ObserveHandle>>,
) -> Result<(), sqlx::Error> {
    let worker = crate::identity::random_hex(16)
        .map(|hex| format!("import-{hex}"))
        .unwrap_or_else(|_| format!("import-pid-{}", std::process::id()));
    loop {
        let job = tokio::select! {
            biased;
            _ = stop.wait_for(|stop| *stop) => return Ok(()),
            job = claim(&pool, &worker, timing.lease_seconds) => job,
        };
        let idle = match job {
            Ok(Some(job)) => {
                let job_id = job.import_id.clone();
                let started = Instant::now();
                if let Some(obs) = &observe {
                    obs.log_job_event(&job_id, "import", "CLAIMED", None, None);
                }
                tokio::select! {
                    biased;
                    _ = stop.wait_for(|stop| *stop) => return Ok(()),
                    result = import_page(&pool, &source, &worker, job, timing) => {
                        let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                        match &result {
                            Ok((state, err_code)) => {
                                if let Some(obs) = &observe {
                                    obs.log_job_event(&job_id, "import", state, Some(elapsed), *err_code);
                                    if *state != "QUEUED" {
                                        obs.record_job_outcome("import", state);
                                    }
                                }
                                false
                            }
                            Err(err) => {
                                log_database_error(err);
                                if let Some(obs) = &observe {
                                    obs.log_job_event(&job_id, "import", "FAILED", Some(elapsed), Some("DATABASE_ERROR"));
                                    obs.record_job_outcome("import", "FAILED");
                                }
                                true
                            }
                        }
                    }
                }
            }
            Ok(None) => true,
            Err(error) => {
                log_database_error(&error);
                true
            }
        };
        if idle {
            tokio::select! {
                biased;
                _ = stop.wait_for(|stop| *stop) => return Ok(()),
                _ = time::sleep(timing.poll) => {}
            }
        }
    }
}

fn log_database_error(error: &sqlx::Error) {
    let code = error.as_database_error().and_then(|db| db.code());
    eprintln!(
        "Import worker database operation failed ({})",
        code.as_deref().unwrap_or("connection")
    );
}

#[derive(sqlx::FromRow)]
struct Job {
    import_id: String,
    principal_id: String,
    platform: String,
    username: String,
    cursor: Option<Value>,
    counts: Json<ImportCounts>,
    lease_token: i64,
    max_games: i64,
}

async fn claim(
    pool: &PgPool,
    worker: &str,
    lease_seconds: i32,
) -> Result<Option<Job>, sqlx::Error> {
    sqlx::query_as(
        "WITH candidate AS (
           SELECT j.import_id FROM c2gm.import_jobs j
           WHERE (
               (j.state='QUEUED' AND (j.available_at IS NULL OR j.available_at<=clock_timestamp()))
               OR (j.state='RUNNING' AND j.lease_until<=clock_timestamp())
             )
             AND NOT EXISTS(
               SELECT FROM c2gm.provider_cooldowns pc
               WHERE pc.provider=j.platform AND pc.not_before>clock_timestamp()
             )
             AND EXISTS(SELECT FROM c2gm.principals p WHERE p.principal_id=j.principal_id
               AND p.erased_at IS NULL AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp()))
           ORDER BY COALESCE(j.available_at, j.created_at), j.created_at, j.import_id
           LIMIT 1 FOR UPDATE OF j SKIP LOCKED
         )
         UPDATE c2gm.import_jobs j
         SET state='RUNNING',lease_owner=$1,lease_token=j.lease_token+1,
             lease_until=clock_timestamp()+make_interval(secs => $2::integer),
             available_at=NULL
         FROM candidate WHERE j.import_id=candidate.import_id
         RETURNING j.import_id::text,j.principal_id::text,j.platform,j.username,
                   j.cursor,j.counts,j.lease_token,j.max_games",
    )
    .bind(worker)
    .bind(lease_seconds)
    .fetch_optional(pool)
    .await
}

async fn import_page(
    pool: &PgPool,
    source: &impl GameSource,
    worker: &str,
    job: Job,
    timing: ImportWorkerTiming,
) -> Result<(&'static str, Option<&'static str>), sqlx::Error> {
    let max_games = u32::try_from(job.max_games)
        .map_err(|_| sqlx::Error::Protocol("Invalid import bound".into()))?;
    let remaining = max_games.saturating_sub(job.counts.fetched) as usize;
    if remaining == 0 {
        return save_page(pool, worker, job, Vec::new(), None).await;
    }
    let platform = match job.platform.as_str() {
        "CHESS_COM" => GamePlatform::ChessCom,
        "LICHESS" => GamePlatform::Lichess,
        _ => {
            fail(pool, &job, worker, "IMPORT_PLATFORM_INVALID").await?;
            return Ok(("FAILED", Some("IMPORT_PLATFORM_INVALID")));
        }
    };
    let since_unix_ms: Option<i64> = sqlx::query_scalar(
        "SELECT (EXTRACT(EPOCH FROM MAX(newest_played_at)) * 1000)::bigint
         FROM c2gm.import_watermarks
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND platform = $2
           AND lower(username) = lower($3)",
    )
    .bind(&job.principal_id)
    .bind(&job.platform)
    .bind(&job.username)
    .fetch_one(pool)
    .await?;
    let cursor = job.cursor.as_ref().filter(|cursor| !cursor.is_null());
    let deadline = Duration::from_secs(timing.lease_seconds as u64) / 2;
    let page = match time::timeout(
        deadline,
        source.fetch_page(PageRequest {
            platform,
            username: &job.username,
            cursor,
            limit: remaining.min(MAX_PAGE_GAMES),
            since_unix_ms,
        }),
    )
    .await
    {
        Ok(Ok(page)) => page,
        Ok(Err(SourceError::RateLimited {
            retry_after_seconds,
        })) => {
            requeue_rate_limited(pool, &job, worker, retry_after_seconds).await?;
            return Ok(("QUEUED", Some("RATE_LIMITED")));
        }
        Ok(Err(error)) => {
            let code = error.code();
            fail(pool, &job, worker, code).await?;
            return Ok(("FAILED", Some(code)));
        }
        Err(_) => {
            fail(pool, &job, worker, "IMPORT_SOURCE_TIMEOUT").await?;
            return Ok(("FAILED", Some("IMPORT_SOURCE_TIMEOUT")));
        }
    };
    let page_bytes = page
        .games
        .iter()
        .fold(0usize, |sum, game| sum.saturating_add(game.len()));
    if page.games.len() > remaining.min(MAX_PAGE_GAMES) || page_bytes > MAX_PAGE_BYTES {
        fail(pool, &job, worker, "IMPORT_PAGE_LIMIT").await?;
        return Ok(("FAILED", Some("IMPORT_PAGE_LIMIT")));
    }
    if let Some(next) = &page.next_cursor
        && (next.is_null()
            || Some(next) == cursor
            || next.to_string().len() > MAX_CURSOR_BYTES
            || page.games.is_empty())
    {
        fail(pool, &job, worker, "IMPORT_CURSOR_INVALID").await?;
        return Ok(("FAILED", Some("IMPORT_CURSOR_INVALID")));
    }
    let username = job.username.clone();
    let games = tokio::task::spawn_blocking(move || {
        page.games
            .into_iter()
            .map(|pgn| normalize_entry(&pgn, &username, platform))
            .collect()
    })
    .await;
    let Ok(games) = games else {
        fail(pool, &job, worker, "IMPORT_NORMALIZATION_FAILED").await?;
        return Ok(("FAILED", Some("IMPORT_NORMALIZATION_FAILED")));
    };
    save_page(pool, worker, job, games, page.next_cursor).await
}

enum EntryError {
    Unsupported,
    Refused,
}

fn normalize_entry(
    pgn: &str,
    username: &str,
    platform: GamePlatform,
) -> Result<NormalizedGame, EntryError> {
    match normalize(pgn, username, NormalizeLimits::default()) {
        Ok(game) if game.platform == platform => Ok(game),
        Err(NormalizeError::UnsupportedVariant) => Err(EntryError::Unsupported),
        _ => Err(EntryError::Refused),
    }
}

async fn save_page(
    pool: &PgPool,
    worker: &str,
    job: Job,
    games: Vec<Result<NormalizedGame, EntryError>>,
    cursor: Option<Value>,
) -> Result<(&'static str, Option<&'static str>), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let active: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.principals WHERE principal_id=$1 AND erased_at IS NULL
         AND (expires_at IS NULL OR expires_at>clock_timestamp()) FOR SHARE",
    )
    .bind(&job.principal_id)
    .fetch_optional(&mut *tx)
    .await?;
    if active.is_none() {
        tx.rollback().await?;
        return Ok(("CANCELLED", None));
    }
    let locked: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.import_jobs WHERE import_id=$1 AND state='RUNNING'
         AND lease_owner=$2 AND lease_token=$3 AND lease_until>clock_timestamp() FOR UPDATE",
    )
    .bind(&job.import_id)
    .bind(worker)
    .bind(job.lease_token)
    .fetch_optional(&mut *tx)
    .await?;
    if locked.is_none() {
        tx.rollback().await?;
        return Ok(("CANCELLED", None));
    }
    let mut counts = job.counts.0;
    let mut max_played_at: Option<String> = None;
    for game in games {
        counts.fetched += 1;
        match game {
            Ok(game) => match store_game(&mut tx, &job.principal_id, &game).await? {
                StoredGame::New | StoredGame::Revision => {
                    counts.stored += 1;
                    if let Some(played_at) = &game.played_at
                        && max_played_at
                            .as_deref()
                            .is_none_or(|current| played_at.as_str() > current)
                    {
                        max_played_at = Some(played_at.clone());
                    }
                }
                StoredGame::Duplicate => counts.duplicates += 1,
            },
            Err(EntryError::Unsupported) => counts.unsupported += 1,
            Err(EntryError::Refused) => counts.refused += 1,
        }
    }
    if let Some(newest_played_at) = max_played_at {
        sqlx::query(
            "INSERT INTO c2gm.import_watermarks(principal_id, platform, username, newest_played_at, updated_at)
             VALUES ($1, $2, $3, $4::text::timestamptz, clock_timestamp())
             ON CONFLICT (principal_id, platform, username) DO UPDATE
             SET newest_played_at = GREATEST(c2gm.import_watermarks.newest_played_at, EXCLUDED.newest_played_at),
                 updated_at = clock_timestamp()",
        )
        .bind(&job.principal_id)
        .bind(&job.platform)
        .bind(job.username.to_ascii_lowercase())
        .bind(&newest_played_at)
        .execute(&mut *tx)
        .await?;
    }
    let state = if cursor.is_none() || i64::from(counts.fetched) >= job.max_games {
        "COMPLETE"
    } else {
        "QUEUED"
    };
    let updated = sqlx::query(
        "UPDATE c2gm.import_jobs SET state=$4,counts=$5,cursor=$6,lease_owner=NULL,lease_until=NULL,available_at=NULL
         WHERE import_id=$1 AND lease_owner=$2 AND lease_token=$3 AND lease_until>clock_timestamp()
           AND EXISTS (SELECT FROM c2gm.principals p WHERE p.principal_id=import_jobs.principal_id
             AND p.erased_at IS NULL AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp()))",
    )
    .bind(&job.import_id)
    .bind(worker)
    .bind(job.lease_token)
    .bind(state)
    .bind(Json(counts))
    .bind(cursor)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 1 {
        tx.commit().await?;
        Ok((state, None))
    } else {
        tx.rollback().await?;
        Ok(("CANCELLED", None))
    }
}

async fn requeue_rate_limited(
    pool: &PgPool,
    job: &Job,
    worker: &str,
    retry_after_seconds: u32,
) -> Result<(), sqlx::Error> {
    let retry_secs = i32::try_from(retry_after_seconds.clamp(1, 3600)).unwrap_or(60);
    sqlx::query(
        "UPDATE c2gm.import_jobs
         SET state='QUEUED',
             available_at=clock_timestamp()+make_interval(secs => $4),
             lease_owner=NULL,
             lease_until=NULL,
             error_code=NULL
         WHERE import_id=$1 AND state='RUNNING' AND lease_owner=$2 AND lease_token=$3
           AND lease_until>clock_timestamp()",
    )
    .bind(&job.import_id)
    .bind(worker)
    .bind(job.lease_token)
    .bind(retry_secs)
    .execute(pool)
    .await?;
    Ok(())
}

async fn fail(
    pool: &PgPool,
    job: &Job,
    worker: &str,
    reason: &'static str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE c2gm.import_jobs SET state='FAILED',error_code=$4,lease_owner=NULL,lease_until=NULL
         WHERE import_id=$1 AND state='RUNNING' AND lease_owner=$2 AND lease_token=$3
           AND lease_until>clock_timestamp()",
    )
    .bind(&job.import_id)
    .bind(worker)
    .bind(job.lease_token)
    .bind(reason)
    .execute(pool)
    .await?;
    Ok(())
}

enum StoredGame {
    New,
    Revision,
    Duplicate,
}

async fn store_game(
    connection: &mut PgConnection,
    principal: &str,
    game: &NormalizedGame,
) -> Result<StoredGame, sqlx::Error> {
    let platform = platform_name(game.platform)
        .ok_or_else(|| sqlx::Error::Protocol("Invalid normalized import platform".into()))?;
    let color = match game.player_color {
        PlayerColor::White => "w",
        PlayerColor::Black => "b",
    };
    let inserted = sqlx::query(
        "INSERT INTO c2gm.source_games(source_game_id,principal_id,platform,upstream_game_id,root_fen,
            moves,clocks_seconds,player_color,player_rating,opponent_rating,time_control,game_result,
            variant,source_url,played_at,content_sha256)
         SELECT gen_random_uuid()::text,$1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,'STANDARD',$12,
                $13::text::timestamptz,$14
         WHERE NOT EXISTS(SELECT FROM c2gm.source_games
           WHERE principal_id=$1 AND platform=$2 AND content_sha256=$14)
         ON CONFLICT (principal_id,platform,upstream_game_id) DO NOTHING",
    ).bind(principal).bind(platform).bind(&game.game_id).bind(&game.root_fen)
        .bind(json!(game.moves)).bind(game.clocks_seconds.as_ref().map(Json)).bind(color)
        .bind(game.player_rating.map(|rating| rating as i32))
        .bind(game.opponent_rating.map(|rating| rating as i32))
        .bind(&game.time_control).bind(game.result.as_str())
        .bind(&game.source_url).bind(&game.played_at).bind(&game.content_sha256)
        .execute(&mut *connection).await?;
    if inserted.rows_affected() == 1 {
        return Ok(StoredGame::New);
    }
    let retained: Option<(String, String)> = sqlx::query_as(
        "SELECT source_game_id::text,content_sha256::text FROM c2gm.source_games
         WHERE principal_id=$1 AND platform=$2 AND upstream_game_id=$3",
    )
    .bind(principal)
    .bind(platform)
    .bind(&game.game_id)
    .fetch_optional(&mut *connection)
    .await?;
    let Some((source_game_id, digest)) = retained else {
        return Ok(StoredGame::Duplicate);
    };
    if digest == game.content_sha256 {
        return Ok(StoredGame::Duplicate);
    }
    let revision = sqlx::query(
        "INSERT INTO c2gm.source_game_revisions(
           revision_id, source_game_id, content_sha256, moves, clocks_seconds
         )
         VALUES (gen_random_uuid()::text, $1, $2, $3, $4)
         ON CONFLICT (source_game_id, content_sha256) DO NOTHING",
    )
    .bind(&source_game_id)
    .bind(&game.content_sha256)
    .bind(json!(game.moves))
    .bind(game.clocks_seconds.as_ref().map(Json))
    .execute(connection)
    .await?;
    Ok(if revision.rows_affected() == 1 {
        StoredGame::Revision
    } else {
        StoredGame::Duplicate
    })
}
