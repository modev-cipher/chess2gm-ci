use std::{
    collections::HashMap,
    num::NonZeroU32,
    path::Path,
    str::FromStr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{HeaderMap, Method, Request, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use chess2gm_api::{
    AppState,
    erasure::{initiate_guest_erasure, process_pending_erasures},
    export::{create_export_job, get_export_one_time},
    import::{
        chesscom::ChessComSource,
        http::{MAX_HTTP_RESPONSE_BYTES, ProviderHttpClient},
        source::{GameSource, LiveGameSource, PageRequest, SourceError},
        worker::{ImportWorkerTiming, supervise_imports},
    },
    router,
    storage::{GuestCredentials, Repository, migrate},
};
use chess2gm_contracts::game::GamePlatform;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};
use tokio::{net::TcpListener, sync::watch, task::JoinHandle, time};
use tower::ServiceExt;

const LICHESS_PAGE1: &str = include_str!("fixtures/lichess/page1.pgn");
const LICHESS_PAGE2: &str = include_str!("fixtures/lichess/page2.pgn");
const CHESSCOM_ARCHIVES: &str = include_str!("fixtures/chesscom/archives.json");
const CHESSCOM_2026_11: &str = include_str!("fixtures/chesscom/2026_11.json");
const CHESSCOM_2026_10: &str = include_str!("fixtures/chesscom/2026_10.json");
const WAIT: Duration = Duration::from_secs(10);

async fn isolated_db(prefix: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    let db_name = format!("{prefix}_{:08x}", u32::from_le_bytes(b));
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db_name}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let options = PgConnectOptions::from_str(&url).unwrap().database(&db_name);
    (PgPool::connect_with(options).await.unwrap(), db_name)
}

async fn drop_db(pool: PgPool, db_name: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

async fn fixture(prefix: &str) -> (PgPool, String, Router, GuestCredentials) {
    let (pool, db_name) = isolated_db(prefix).await;
    migrate(&pool).await.unwrap();
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_import_max_games(NonZeroU32::new(2000).unwrap());
    let guest = repo.create_guest(1).await.unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        ..AppState::default()
    });
    (pool, db_name, app, guest)
}

async fn api_request(
    app: &Router,
    method: Method,
    path: &str,
    guest: &GuestCredentials,
    body: Value,
) -> (StatusCode, Value) {
    let reply = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(if body.is_null() {
                    Body::empty()
                } else {
                    Body::from(body.to_string())
                })
                .unwrap(),
        )
        .await
        .unwrap();
    let status = reply.status();
    let bytes = reply.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap();
    (status, body)
}

async fn start_import(
    app: &Router,
    guest: &GuestCredentials,
    key: &str,
    platform: &str,
    username: &str,
) -> String {
    let (status, body) = api_request(
        app,
        Method::POST,
        "/api/imports",
        guest,
        json!({
            "commandKey": key,
            "platform": platform,
            "username": username,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    body["importId"].as_str().unwrap().to_owned()
}

async fn wait_for_terminal(pool: &PgPool, import_id: &str) -> (String, Option<String>, Value) {
    time::timeout(WAIT, async {
        loop {
            let (state, error_code, counts): (String, Option<String>, Value) = sqlx::query_as(
                "SELECT state, error_code, counts FROM c2gm.import_jobs WHERE import_id = $1",
            )
            .bind(import_id)
            .fetch_one(pool)
            .await
            .unwrap();
            if matches!(state.as_str(), "COMPLETE" | "FAILED" | "CANCELLED") {
                return (state, error_code, counts);
            }
            time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("import did not reach terminal state")
}

fn spawn_worker(
    pool: &PgPool,
    source: impl GameSource + 'static,
) -> (watch::Sender<bool>, JoinHandle<Result<(), sqlx::Error>>) {
    let (stop, signal) = watch::channel(false);
    let timing = ImportWorkerTiming::new(20, Duration::from_millis(10)).unwrap();
    (
        stop,
        tokio::spawn(supervise_imports(pool.clone(), source, timing, signal)),
    )
}

async fn stop_worker(stop: watch::Sender<bool>, handle: JoinHandle<Result<(), sqlx::Error>>) {
    stop.send_replace(true);
    time::timeout(WAIT, handle).await.unwrap().unwrap().unwrap();
}

async fn spawn_stub_server(router: Router) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let origin = format!("http://127.0.0.1:{}", addr.port());
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    (origin, handle)
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn cooldown_handles_429_with_retry_after_and_503_without_retry_after_across_workers() {
    let (pool, db_name, app, guest) = fixture("imp_cooldown").await;

    #[derive(Clone)]
    struct CooldownStub {
        calls: Arc<AtomicUsize>,
        mode: Arc<AtomicUsize>,
    }

    let stub = CooldownStub {
        calls: Arc::new(AtomicUsize::new(0)),
        mode: Arc::new(AtomicUsize::new(0)),
    };

    let stub_router = Router::new()
        .route(
            "/api/games/user/{username}",
            get(|State(st): State<CooldownStub>| async move {
                st.calls.fetch_add(1, Ordering::SeqCst);
                match st.mode.load(Ordering::SeqCst) {
                    0 => (
                        StatusCode::TOO_MANY_REQUESTS,
                        [(header::RETRY_AFTER, "7")],
                        "rate limited",
                    )
                        .into_response(),
                    1 => (StatusCode::SERVICE_UNAVAILABLE, "busy").into_response(),
                    _ => (StatusCode::OK, LICHESS_PAGE1).into_response(),
                }
            }),
        )
        .with_state(stub.clone());

    let (origin, server_handle) = spawn_stub_server(stub_router).await;
    let http1 = ProviderHttpClient::new_for_loopback_test(pool.clone(), &origin, &origin).unwrap();
    let http2 = ProviderHttpClient::new_for_loopback_test(pool.clone(), &origin, &origin).unwrap();
    let source1 = LiveGameSource::from_http(http1);
    let source2 = LiveGameSource::from_http(http2);

    let import_id = start_import(&app, &guest, "cd-1", "LICHESS", "StubPlayer").await;
    let (stop1, worker1) = spawn_worker(&pool, source1);

    // Wait until the 429 requeues the job with available_at set.
    time::timeout(WAIT, async {
        loop {
            let row: (String, bool, Option<String>) = sqlx::query_as(
                "SELECT state, available_at IS NOT NULL, error_code FROM c2gm.import_jobs WHERE import_id = $1",
            )
            .bind(&import_id)
            .fetch_one(&pool)
            .await
            .unwrap();
            if row == ("QUEUED".into(), true, None) && stub.calls.load(Ordering::SeqCst) == 1 {
                break;
            }
            time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    stop_worker(stop1, worker1).await;

    let cd_active: bool = sqlx::query_scalar(
        "SELECT not_before > clock_timestamp() FROM c2gm.provider_cooldowns WHERE provider = 'LICHESS'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(cd_active);

    // Second worker honours the shared DB cooldown without making an upstream HTTP request!
    let err = source2
        .fetch_page(PageRequest {
            platform: GamePlatform::Lichess,
            username: "StubPlayer",
            cursor: None,
            limit: 10,
            since_unix_ms: None,
        })
        .await
        .err()
        .expect("second worker must hit shared cooldown");
    assert!(matches!(err, SourceError::RateLimited { .. }));
    assert_eq!(stub.calls.load(Ordering::SeqCst), 1);

    // Simulate cooldown expiry & trigger 503 without Retry-After (default 60s).
    stub.mode.store(1, Ordering::SeqCst);
    sqlx::query("DELETE FROM c2gm.provider_cooldowns WHERE provider = 'LICHESS'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE c2gm.import_jobs SET available_at = clock_timestamp() - interval '1 second' WHERE import_id = $1")
        .bind(&import_id)
        .execute(&pool)
        .await
        .unwrap();

    let (stop2, worker2) = spawn_worker(&pool, source2.clone());
    time::timeout(WAIT, async {
        loop {
            let row: (String, bool, Option<String>) = sqlx::query_as(
                "SELECT state, COALESCE(available_at > clock_timestamp() + interval '30 seconds', false), error_code
                 FROM c2gm.import_jobs WHERE import_id = $1",
            )
            .bind(&import_id)
            .fetch_one(&pool)
            .await
            .unwrap();
            if row == ("QUEUED".into(), true, None) && stub.calls.load(Ordering::SeqCst) == 2 {
                break;
            }
            time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    // Expire cooldown again and let 200 OK complete the job.
    stub.mode.store(2, Ordering::SeqCst);
    sqlx::query("DELETE FROM c2gm.provider_cooldowns WHERE provider = 'LICHESS'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE c2gm.import_jobs SET available_at = clock_timestamp() - interval '1 second' WHERE import_id = $1")
        .bind(&import_id)
        .execute(&pool)
        .await
        .unwrap();

    let (state, error_code, counts) = wait_for_terminal(&pool, &import_id).await;
    stop_worker(stop2, worker2).await;
    assert_eq!(state, "COMPLETE");
    assert_eq!(error_code, None);
    assert_eq!(counts["stored"], 2);
    assert_eq!(stub.calls.load(Ordering::SeqCst), 3);

    server_handle.abort();
    drop(app);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn http_client_refuses_redirects_and_aborts_oversized_responses() {
    let (pool, db_name, app, guest) = fixture("imp_http_sec").await;

    let stub_router = Router::new().route(
        "/api/games/user/{username}",
        get(|AxumPath(username): AxumPath<String>| async move {
            if username.eq_ignore_ascii_case("redirectuser") {
                (
                    StatusCode::FOUND,
                    [(header::LOCATION, "https://evil.example/steal")],
                    "",
                )
                    .into_response()
            } else {
                let oversized = " ".repeat(MAX_HTTP_RESPONSE_BYTES + 1024);
                (StatusCode::OK, oversized).into_response()
            }
        }),
    );

    let (origin, server_handle) = spawn_stub_server(stub_router).await;
    let http = ProviderHttpClient::new_for_loopback_test(pool.clone(), &origin, &origin).unwrap();
    let source = LiveGameSource::from_http(http);

    let redir_id = start_import(&app, &guest, "redir-1", "LICHESS", "redirectuser").await;
    let (stop, worker_handle) = spawn_worker(&pool, source.clone());
    let (state1, err1, _) = wait_for_terminal(&pool, &redir_id).await;
    assert_eq!(state1, "FAILED");
    assert_eq!(err1.as_deref(), Some("IMPORT_REDIRECT_REFUSED"));

    let huge_id = start_import(&app, &guest, "huge-1", "LICHESS", "hugeuser").await;
    let (state2, err2, _) = wait_for_terminal(&pool, &huge_id).await;
    assert_eq!(state2, "FAILED");
    assert_eq!(err2.as_deref(), Some("IMPORT_RESPONSE_TOO_LARGE"));

    stop_worker(stop, worker_handle).await;
    server_handle.abort();
    drop(app);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn lichess_source_imports_pages_via_until_skips_ongoing_counts_variants_and_fails_404() {
    let (pool, db_name, app, guest) = fixture("imp_lichess").await;

    type ObservedQueries = Arc<Mutex<Vec<(Option<String>, String)>>>;
    let observed_queries: ObservedQueries = Arc::new(Mutex::new(Vec::new()));
    let queries_ref = observed_queries.clone();

    let stub_router = Router::new()
        .route(
            "/api/games/user/{username}",
            get(
                move |AxumPath(username): AxumPath<String>,
                      Query(params): Query<HashMap<String, String>>,
                      headers: HeaderMap| {
                    let queries_ref = queries_ref.clone();
                    async move {
                        let accept = headers
                            .get(header::ACCEPT)
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_owned();
                        queries_ref
                            .lock()
                            .unwrap()
                            .push((params.get("until").cloned(), accept));

                        if username.eq_ignore_ascii_case("ghostuser") {
                            return (StatusCode::NOT_FOUND, "No such user").into_response();
                        }
                        // `multiuser`: 50 games on page 1, then page 2 fixture on `until`.
                        assert_eq!(params.get("clocks").map(String::as_str), Some("true"));
                        assert_eq!(params.get("evals").map(String::as_str), Some("false"));
                        assert_eq!(params.get("opening").map(String::as_str), Some("false"));
                        assert_eq!(params.get("pgnInJson").map(String::as_str), Some("false"));
                        if params.contains_key("until") {
                            (
                                StatusCode::OK,
                                LICHESS_PAGE2.replace("StubPlayer", "multiuser"),
                            )
                                .into_response()
                        } else {
                            let mut body = String::new();
                            for idx in 0..50u32 {
                                let sec = 59 - idx;
                                body.push_str(&format!(
                                    "[Event \"Rated Blitz game\"]\n\
                                     [Site \"https://lichess.org/LiCh{:04}\"]\n\
                                     [White \"multiuser\"]\n\
                                     [Black \"Opponent{idx}\"]\n\
                                     [Result \"1-0\"]\n\
                                     [UTCDate \"2026.11.20\"]\n\
                                     [UTCTime \"10:00:{sec:02}\"]\n\
                                     [Variant \"Standard\"]\n\
                                     [TimeControl \"180+2\"]\n\n\
                                     1. e4 {{ [%clk 0:03:00] }} 1... e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0\n\n\n",
                                    idx + 1
                                ));
                            }
                            (StatusCode::OK, body).into_response()
                        }
                    }
                },
            ),
        );

    let (origin, server_handle) = spawn_stub_server(stub_router).await;
    let http = ProviderHttpClient::new_for_loopback_test(pool.clone(), &origin, &origin).unwrap();
    let source = LiveGameSource::from_http(http);
    let (stop, worker_handle) = spawn_worker(&pool, source);

    // Grant PRO entitlement so max_games allows multi-page (>50) Lichess import.
    {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO c2gm.accounts(account_id) VALUES('acct-li-pro') ON CONFLICT DO NOTHING",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.account_principals(principal_id, account_id, role)
             VALUES($1, 'acct-li-pro', 'PRIMARY') ON CONFLICT DO NOTHING",
        )
        .bind(&guest.principal_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
             VALUES('grant-li-pro', 'acct-li-pro', 'PRO', 'test pro', clock_timestamp() + interval '30 days')",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        chess2gm_api::billing::entitlements::recompute_account_entitlement(&mut tx, "acct-li-pro")
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    // 1. Multi-page Lichess import via `until`, plus Chess960 variant & `[Event` in comment.
    let multi_id = start_import(&app, &guest, "li-multi", "LICHESS", "multiuser").await;
    let (state, err, counts) = wait_for_terminal(&pool, &multi_id).await;
    assert_eq!(state, "COMPLETE", "{err:?}");
    assert_eq!(
        counts,
        json!({"fetched": 52, "stored": 51, "duplicates": 0, "unsupported": 1, "refused": 0})
    );

    // 2. Unknown user -> FAILED with UNKNOWN_HANDLE.
    let ghost_id = start_import(&app, &guest, "li-ghost", "LICHESS", "ghostuser").await;
    let (ghost_state, ghost_err, _) = wait_for_terminal(&pool, &ghost_id).await;
    assert_eq!(ghost_state, "FAILED");
    assert_eq!(ghost_err.as_deref(), Some("UNKNOWN_HANDLE"));

    {
        let q = observed_queries.lock().unwrap();
        assert!(
            q.iter()
                .any(|(until, accept)| until.is_none() && accept == "application/x-chess-pgn")
        );
        assert!(
            q.iter()
                .any(|(until, accept)| until.is_some() && accept == "application/x-chess-pgn")
        );
    }

    stop_worker(stop, worker_handle).await;
    server_handle.abort();
    drop(app);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn lichess_missing_clocks_and_ongoing_games_from_recorded_fixture() {
    let (pool, db_name, app, guest) = fixture("imp_lichess_fix").await;

    let stub_router = Router::new().route(
        "/api/games/user/{username}",
        get(|| async { (StatusCode::OK, LICHESS_PAGE1) }),
    );
    let (origin, server_handle) = spawn_stub_server(stub_router).await;
    let http = ProviderHttpClient::new_for_loopback_test(pool.clone(), &origin, &origin).unwrap();
    let source = LiveGameSource::from_http(http);
    let (stop, worker_handle) = spawn_worker(&pool, source);

    let import_id = start_import(&app, &guest, "li-rec", "LICHESS", "StubPlayer").await;
    let (state, err, counts) = wait_for_terminal(&pool, &import_id).await;
    assert_eq!(state, "COMPLETE", "{err:?}");
    assert_eq!(
        counts,
        json!({"fetched": 2, "stored": 2, "duplicates": 0, "unsupported": 0, "refused": 0})
    );

    let row_with_clocks: Option<Value> = sqlx::query_scalar(
        "SELECT clocks_seconds FROM c2gm.source_games WHERE principal_id = $1 AND upstream_game_id = 'LiCh1111'",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(row_with_clocks.is_some());

    let row_missing_clocks: Option<Value> = sqlx::query_scalar(
        "SELECT clocks_seconds FROM c2gm.source_games WHERE principal_id = $1 AND upstream_game_id = 'LiCh2222'",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row_missing_clocks, None);

    let ongoing_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM c2gm.source_games WHERE principal_id = $1 AND upstream_game_id = 'LiCh4444')",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!ongoing_exists);

    stop_worker(stop, worker_handle).await;
    server_handle.abort();
    drop(app);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn chesscom_source_imports_newest_first_across_months_handles_daily_variants_slicing_and_404()
{
    let (pool, db_name, app, guest) = fixture("imp_chesscom").await;

    let requests_log: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let log_ref = requests_log.clone();

    let stub_router = Router::new()
        .route(
            "/pub/player/{username}/games/archives",
            get({
                let log_ref = log_ref.clone();
                move |AxumPath(username): AxumPath<String>| {
                    let log_ref = log_ref.clone();
                    async move {
                        log_ref.lock().unwrap().push(format!("archives:{username}"));
                        if username.eq_ignore_ascii_case("unknownuser") {
                            return (StatusCode::NOT_FOUND, "{}").into_response();
                        }
                        if username.eq_ignore_ascii_case("eviluser") {
                            return (
                                StatusCode::OK,
                                json!({"archives": ["https://evil.example/pub/player/eviluser/games/2026/11"]})
                                    .to_string(),
                            )
                                .into_response();
                        }
                        (StatusCode::OK, CHESSCOM_ARCHIVES).into_response()
                    }
                }
            }),
        )
        .route(
            "/pub/player/{username}/games/{year}/{month}",
            get(
                move |AxumPath((username, year, month)): AxumPath<(String, String, String)>| {
                    let log_ref = log_ref.clone();
                    async move {
                        log_ref
                            .lock()
                            .unwrap()
                            .push(format!("month:{username}:{year}/{month}"));
                        match (year.as_str(), month.as_str()) {
                            ("2026", "11") => (StatusCode::OK, CHESSCOM_2026_11).into_response(),
                            ("2026", "10") => (StatusCode::OK, CHESSCOM_2026_10).into_response(),
                            _ => (StatusCode::NOT_FOUND, "{}").into_response(),
                        }
                    }
                },
            ),
        );

    let (origin, server_handle) = spawn_stub_server(stub_router).await;
    let http = ProviderHttpClient::new_for_loopback_test(pool.clone(), &origin, &origin).unwrap();

    // Direct intra-month slicing check with limit=1 (4 games across 2 months -> 4 pages, newest first).
    let chesscom = ChessComSource::new(http.clone());
    let mut cursor = None;
    let mut paged_games = Vec::new();
    for _ in 0..4 {
        let page = chesscom
            .fetch_page(PageRequest {
                platform: GamePlatform::ChessCom,
                username: "StubPlayer",
                cursor: cursor.as_ref(),
                limit: 1,
                since_unix_ms: None,
            })
            .await
            .unwrap();
        assert_eq!(page.games.len(), 1);
        paged_games.push(page.games[0].clone());
        cursor = page.next_cursor;
    }
    assert!(cursor.is_none());
    assert!(paged_games[0].contains("900000001"));
    assert!(paged_games[1].contains("900000002"));
    assert!(paged_games[2].contains("900000003"));
    assert!(paged_games[3].contains("900000004"));

    requests_log.lock().unwrap().clear();

    let source = LiveGameSource::from_http(http);
    let (stop, worker_handle) = spawn_worker(&pool, source);

    let ok_id = start_import(&app, &guest, "cc-ok", "CHESS_COM", "StubPlayer").await;
    let (state, err, counts) = wait_for_terminal(&pool, &ok_id).await;
    assert_eq!(state, "COMPLETE", "{err:?}");
    assert_eq!(
        counts,
        json!({"fetched": 4, "stored": 3, "duplicates": 0, "unsupported": 1, "refused": 0})
    );

    let log = requests_log.lock().unwrap().clone();
    assert_eq!(
        log,
        vec![
            "archives:stubplayer",
            "month:stubplayer:2026/11",
            "month:stubplayer:2026/10",
        ]
    );

    let daily_clocks: Option<Value> = sqlx::query_scalar(
        "SELECT clocks_seconds FROM c2gm.source_games WHERE principal_id = $1 AND upstream_game_id = 'daily:900000002'",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(daily_clocks, None);

    let live_clocks: Option<Value> = sqlx::query_scalar(
        "SELECT clocks_seconds FROM c2gm.source_games WHERE principal_id = $1 AND upstream_game_id = 'live:900000001'",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(live_clocks.is_some());

    let unk_id = start_import(&app, &guest, "cc-404", "CHESS_COM", "unknownuser").await;
    let (unk_state, unk_err, _) = wait_for_terminal(&pool, &unk_id).await;
    assert_eq!(unk_state, "FAILED");
    assert_eq!(unk_err.as_deref(), Some("UNKNOWN_HANDLE"));

    let evil_id = start_import(&app, &guest, "cc-evil", "CHESS_COM", "eviluser").await;
    let (evil_state, evil_err, _) = wait_for_terminal(&pool, &evil_id).await;
    assert_eq!(evil_state, "FAILED");
    assert_eq!(evil_err.as_deref(), Some("IMPORT_SOURCE_UNAVAILABLE"));

    stop_worker(stop, worker_handle).await;
    server_handle.abort();
    drop(app);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn incremental_watermarks_revisions_immutability_export_and_erasure() {
    let (pool, db_name, app, guest) = fixture("imp_rev_wm").await;
    let other_repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let other = other_repo.create_guest(1).await.unwrap();

    #[derive(Clone)]
    struct StubState {
        lichess_phase: Arc<AtomicUsize>,
        lichess_sinces: Arc<Mutex<Vec<Option<String>>>>,
        chesscom_phase: Arc<AtomicUsize>,
        chesscom_months: Arc<Mutex<Vec<String>>>,
    }

    let st = StubState {
        lichess_phase: Arc::new(AtomicUsize::new(0)),
        lichess_sinces: Arc::new(Mutex::new(Vec::new())),
        chesscom_phase: Arc::new(AtomicUsize::new(0)),
        chesscom_months: Arc::new(Mutex::new(Vec::new())),
    };

    let lichess_revised = LICHESS_PAGE1
        .replace("[WhiteElo \"1600\"]", "[WhiteElo \"1615\"]")
        .replace("[%clk 0:02:57]", "[%clk 0:02:56]");
    let lichess_newer = "[Event \"Rated Blitz game\"]\n\
[Site \"https://lichess.org/LiCh6666\"]\n\
[Date \"2026.11.21\"]\n\
[White \"StubPlayer\"]\n\
[Black \"OpponentNew\"]\n\
[Result \"1-0\"]\n\
[UTCDate \"2026.11.21\"]\n\
[UTCTime \"15:00:00\"]\n\
[WhiteElo \"1620\"]\n\
[BlackElo \"1590\"]\n\
[Variant \"Standard\"]\n\
[TimeControl \"180+2\"]\n\n\
1. e4 1... e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0\n";

    let stub_router = Router::new()
        .route(
            "/api/games/user/{username}",
            get({
                let lichess_revised = lichess_revised.clone();
                move |Query(params): Query<HashMap<String, String>>, State(st): State<StubState>| {
                    let lichess_revised = lichess_revised.clone();
                    async move {
                        st.lichess_sinces
                            .lock()
                            .unwrap()
                            .push(params.get("since").cloned());
                        match st.lichess_phase.load(Ordering::SeqCst) {
                            0 => (StatusCode::OK, LICHESS_PAGE1).into_response(),
                            1 => {
                                // Returns 1 newer game + 1 changed revision of LiCh1111.
                                let body = format!("{lichess_newer}\n\n{lichess_revised}");
                                (StatusCode::OK, body).into_response()
                            }
                            _ => (StatusCode::OK, lichess_revised).into_response(),
                        }
                    }
                }
            }),
        )
        .route(
            "/pub/player/{username}/games/archives",
            get(|| async { (StatusCode::OK, CHESSCOM_ARCHIVES) }),
        )
        .route(
            "/pub/player/{username}/games/{year}/{month}",
            get(
                |AxumPath((_, year, month)): AxumPath<(String, String, String)>,
                 State(st): State<StubState>| async move {
                    st.chesscom_months
                        .lock()
                        .unwrap()
                        .push(format!("{year}/{month}"));
                    match (st.chesscom_phase.load(Ordering::SeqCst), year.as_str(), month.as_str()) {
                        (0, "2026", "11") => (StatusCode::OK, CHESSCOM_2026_11).into_response(),
                        (0, "2026", "10") => (StatusCode::OK, CHESSCOM_2026_10).into_response(),
                        (1, "2026", "11") => {
                            let newer = json!({
                                "games": [
                                    {
                                        "url": "https://www.chess.com/game/live/900000001",
                                        "end_time": 1795183200,
                                        "pgn": "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[White \"StubPlayer\"]\n[Black \"OpponentCC1\"]\n[Result \"1-0\"]\n[UTCDate \"2026.11.20\"]\n[UTCTime \"14:00:00\"]\n[Link \"https://www.chess.com/game/live/900000001\"]\n\n1. e4 e5 1-0\n"
                                    },
                                    {
                                        "url": "https://www.chess.com/game/live/900000099",
                                        "end_time": 1795348800,
                                        "pgn": "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[White \"StubPlayer\"]\n[Black \"OpponentNewCC\"]\n[Result \"1-0\"]\n[UTCDate \"2026.11.22\"]\n[UTCTime \"12:00:00\"]\n[Link \"https://www.chess.com/game/live/900000099\"]\n\n1. d4 d5 2. c4 e6 1-0\n"
                                    }
                                ]
                            });
                            (StatusCode::OK, newer.to_string()).into_response()
                        }
                        _ => (StatusCode::NOT_FOUND, "{}").into_response(),
                    }
                },
            ),
        )
        .with_state(st.clone());

    let (origin, server_handle) = spawn_stub_server(stub_router).await;
    let http = ProviderHttpClient::new_for_loopback_test(pool.clone(), &origin, &origin).unwrap();
    let source = LiveGameSource::from_http(http);
    let (stop, worker_handle) = spawn_worker(&pool, source);

    // 1. Baseline Lichess import.
    let li1 = start_import(&app, &guest, "li-base", "LICHESS", "StubPlayer").await;
    let (s1, _, c1) = wait_for_terminal(&pool, &li1).await;
    assert_eq!(s1, "COMPLETE");
    assert_eq!(c1["stored"], 2);

    let (orig_id, orig_sha, orig_rating, orig_clocks): (
        String,
        String,
        Option<i32>,
        Option<Value>,
    ) = sqlx::query_as(
        "SELECT source_game_id::text, content_sha256::text, player_rating, clocks_seconds
             FROM c2gm.source_games WHERE principal_id = $1 AND upstream_game_id = 'LiCh1111'",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();

    let wm1_ms: i64 = sqlx::query_scalar(
        "SELECT (EXTRACT(EPOCH FROM newest_played_at) * 1000)::bigint
         FROM c2gm.import_watermarks
         WHERE principal_id = $1 AND platform = 'LICHESS' AND username = 'stubplayer'",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();

    // 2. Second Lichess import: sends `since = wm1_ms + 1`, adds 1 newer game + 1 revision of LiCh1111.
    st.lichess_phase.store(1, Ordering::SeqCst);
    let li2 = start_import(&app, &guest, "li-inc", "LICHESS", "StubPlayer").await;
    let (s2, _, c2) = wait_for_terminal(&pool, &li2).await;
    assert_eq!(s2, "COMPLETE");
    assert_eq!(c2["stored"], 2);

    let sinces = st.lichess_sinces.lock().unwrap().clone();
    assert_eq!(sinces[0], None);
    assert_eq!(sinces[1], Some((wm1_ms + 1).to_string()));

    // Verify source_games row for LiCh1111 is completely unchanged!
    let (after_sha, after_rating, after_clocks): (String, Option<i32>, Option<Value>) =
        sqlx::query_as(
            "SELECT content_sha256::text, player_rating, clocks_seconds
             FROM c2gm.source_games WHERE source_game_id = $1",
        )
        .bind(&orig_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        (after_sha, after_rating, after_clocks),
        (orig_sha, orig_rating, orig_clocks)
    );

    let rev_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT revision_id::text, content_sha256::text FROM c2gm.source_game_revisions WHERE source_game_id = $1",
    )
    .bind(&orig_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rev_rows.len(), 1);

    // Immutability trigger rejects UPDATE (even for owner) and DELETE for non-owner roles.
    assert!(
        sqlx::query(
            "UPDATE c2gm.source_game_revisions SET moves = '[]'::jsonb WHERE revision_id = $1"
        )
        .bind(&rev_rows[0].0)
        .execute(&pool)
        .await
        .is_err()
    );
    {
        let mut non_owner_tx = pool.begin().await.unwrap();
        sqlx::query("CREATE ROLE c2gm_rev_non_owner NOLOGIN")
            .execute(&mut *non_owner_tx)
            .await
            .unwrap();
        sqlx::query("GRANT USAGE ON SCHEMA c2gm TO c2gm_rev_non_owner")
            .execute(&mut *non_owner_tx)
            .await
            .unwrap();
        sqlx::query("GRANT SELECT, DELETE ON c2gm.source_game_revisions TO c2gm_rev_non_owner")
            .execute(&mut *non_owner_tx)
            .await
            .unwrap();
        sqlx::query("SET LOCAL ROLE c2gm_rev_non_owner")
            .execute(&mut *non_owner_tx)
            .await
            .unwrap();
        assert!(
            sqlx::query("DELETE FROM c2gm.source_game_revisions WHERE revision_id = $1")
                .bind(&rev_rows[0].0)
                .execute(&mut *non_owner_tx)
                .await
                .is_err(),
            "non-owner DELETE must be rejected by immutable_evidence trigger"
        );
        non_owner_tx.rollback().await.unwrap();
    }

    // 3. Re-seeing the same revision creates no duplicate revision!
    st.lichess_phase.store(2, Ordering::SeqCst);
    let li3 = start_import(&app, &guest, "li-resee", "LICHESS", "StubPlayer").await;
    let (s3, _, c3) = wait_for_terminal(&pool, &li3).await;
    assert_eq!(s3, "COMPLETE");
    assert_eq!(c3["stored"], 0);
    assert_eq!(c3["duplicates"], 2);
    let rev_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.source_game_revisions WHERE source_game_id = $1",
    )
    .bind(&orig_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rev_count, 1);

    // 4. Chess.com baseline + incremental fetch skips older month 2026/10 and old end_time <= watermark.
    let cc1 = start_import(&app, &guest, "cc-base", "CHESS_COM", "StubPlayer").await;
    let (cs1, _, _) = wait_for_terminal(&pool, &cc1).await;
    assert_eq!(cs1, "COMPLETE");
    st.chesscom_months.lock().unwrap().clear();

    st.chesscom_phase.store(1, Ordering::SeqCst);
    let cc2 = start_import(&app, &guest, "cc-inc", "CHESS_COM", "StubPlayer").await;
    let (cs2, _, cc2_counts) = wait_for_terminal(&pool, &cc2).await;
    assert_eq!(cs2, "COMPLETE");
    assert_eq!(cc2_counts["fetched"], 1);
    assert_eq!(cc2_counts["stored"], 1);
    assert_eq!(st.chesscom_months.lock().unwrap().as_slice(), ["2026/11"]);

    // Seed an unrelated principal's data to prove erasure isolation.
    sqlx::query(
        "INSERT INTO c2gm.import_watermarks(principal_id, platform, username, newest_played_at)
         VALUES ($1, 'LICHESS', 'otheruser', clock_timestamp())",
    )
    .bind(&other.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    // 5. Export includes sourceGameRevisions and importWatermarks.
    let exp = create_export_job(&pool, "GUEST", &guest.principal_id, &guest.principal_id)
        .await
        .unwrap();
    let downloaded = get_export_one_time(&pool, "GUEST", &guest.principal_id, &exp.export_id)
        .await
        .unwrap();
    let archive = downloaded.archive.unwrap();
    assert_eq!(
        archive["records"]["sourceGameRevisions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        archive["records"]["importWatermarks"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    stop_worker(stop, worker_handle).await;

    // 6. Erasure deletes source_game_revisions before source_games and deletes import_watermarks cleanly.
    initiate_guest_erasure(&pool, &guest.principal_id)
        .await
        .unwrap();
    let erased = process_pending_erasures(&pool, 50).await.unwrap();
    assert_eq!(erased, 1);

    let left_revs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.source_game_revisions r
         JOIN c2gm.source_games sg USING(source_game_id)
         WHERE sg.principal_id = $1",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let left_games: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.source_games WHERE principal_id = $1")
            .bind(&guest.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let left_wms: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.import_watermarks WHERE principal_id = $1")
            .bind(&guest.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let other_wms: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.import_watermarks WHERE principal_id = $1")
            .bind(&other.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((left_revs, left_games, left_wms, other_wms), (0, 0, 0, 1));

    server_handle.abort();
    drop(app);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn populated_upgrade_0044_to_0045_preserves_existing_imports_and_games() {
    let (pool, db_name) = isolated_db("imp_upg45").await;
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let pre_45 = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 45)
            .cloned()
            .collect(),
    );
    pre_45.run(&pool).await.unwrap();

    sqlx::query(
        "INSERT INTO c2gm.principals(principal_id, kind, expires_at)
         VALUES ('pre45-p', 'GUEST', clock_timestamp() + interval '1 day')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.source_games(
           source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
           player_color, game_result, variant, content_sha256
         ) VALUES (
           'pre45-g', 'pre45-p', 'LICHESS', 'UpGr1111',
           'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
           '[\"e2e4\",\"e7e5\"]'::jsonb, 'w', '1-0', 'STANDARD',
           'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
         )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.import_jobs(
           import_id, principal_id, platform, username, idempotency_key, state
         ) VALUES ('pre45-j', 'pre45-p', 'LICHESS', 'pre45user', 'k-pre45', 'QUEUED')",
    )
    .execute(&pool)
    .await
    .unwrap();

    migrate(&pool).await.unwrap();

    let (state, available_is_null): (String, bool) = sqlx::query_as(
        "SELECT state, available_at IS NULL FROM c2gm.import_jobs WHERE import_id = 'pre45-j'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((state, available_is_null), ("QUEUED".into(), true));

    sqlx::query(
        "INSERT INTO c2gm.source_game_revisions(
           revision_id, source_game_id, content_sha256, moves
         ) VALUES (
           'pre45-rev', 'pre45-g',
           'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
           '[\"e2e4\",\"e7e5\",\"g1f3\"]'::jsonb
         )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.import_watermarks(
           principal_id, platform, username, newest_played_at
         ) VALUES ('pre45-p', 'LICHESS', 'pre45user', clock_timestamp())",
    )
    .execute(&pool)
    .await
    .unwrap();

    drop_db(pool, &db_name).await;
}
