use std::{num::NonZeroU32, path::Path, str::FromStr, sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    import::{
        source::{FixtureGameSource, GamePage, GameSource, PageRequest, SourceError},
        worker::{ImportWorkerTiming, supervise_imports},
    },
    router,
    storage::{GuestCredentials, Repository, migrate},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};
use tokio::{
    sync::{Semaphore, watch},
    task::JoinHandle,
    time,
};
use tower::ServiceExt;

const FIRST: &str =
    include_str!("../../../packages/chess-domain/tests/fixtures/normalize/lichess.pgn");
const WAIT: Duration = Duration::from_secs(5);

fn second() -> String {
    FIRST.replace("AbCdEf12", "ZyXwVu34").replace("Kb7", "Ka7")
}

async fn database(name: &str) -> PgPool {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let drop_sql: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(drop_sql))
        .execute(&admin)
        .await
        .unwrap();
    let create: String = sqlx::query_scalar("SELECT format('CREATE DATABASE %I',$1::text)")
        .bind(name)
        .fetch_one(&admin)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(create))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let options = PgConnectOptions::from_str(&url).unwrap().database(name);
    PgPool::connect_with(options).await.unwrap()
}

async fn drop_database(pool: PgPool, name: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let drop_sql: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(drop_sql))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

async fn fixture(name: &str, max_games: u32) -> (PgPool, Router, GuestCredentials) {
    let pool = database(name).await;
    migrate(&pool).await.unwrap();
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_import_max_games(NonZeroU32::new(max_games).unwrap());
    let guest = repo.create_guest(1).await.unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        ..AppState::default()
    });
    (pool, app, guest)
}

async fn request(
    app: &Router,
    method: Method,
    path: &str,
    guest: &GuestCredentials,
    body: Value,
) -> (StatusCode, HeaderMap, Value) {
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
    let (parts, body) = reply.into_parts();
    let body = serde_json::from_slice(&body.collect().await.unwrap().to_bytes()).unwrap();
    (parts.status, parts.headers, body)
}

fn command(key: &str, username: &str) -> Value {
    json!({"commandKey":key,"platform":"LICHESS","username":username})
}

async fn start(app: &Router, guest: &GuestCredentials, key: &str) -> String {
    let (status, headers, body) = request(
        app,
        Method::POST,
        "/api/imports",
        guest,
        command(key, "FixtureWhite"),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(body["state"], "QUEUED");
    let id = body["importId"].as_str().unwrap().to_owned();
    assert_eq!(headers[header::LOCATION], format!("/api/imports/{id}"));
    id
}

async fn wait_for_state(pool: &PgPool, id: &str, expected: &str) {
    time::timeout(WAIT, async {
        loop {
            let (state, error): (String, Option<String>) =
                sqlx::query_as("SELECT state,error_code FROM c2gm.import_jobs WHERE import_id=$1")
                    .bind(id)
                    .fetch_one(pool)
                    .await
                    .unwrap();
            if state == expected {
                break;
            }
            assert!(
                !matches!(state.as_str(), "COMPLETE" | "FAILED" | "CANCELLED"),
                "expected {expected}, got {state} {error:?}"
            );
            time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("import state was not reached");
}

fn worker(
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

async fn progress(app: &Router, guest: &GuestCredentials, import: &str) -> Value {
    let (status, headers, body) = request(
        app,
        Method::GET,
        &format!("/api/imports/{import}"),
        guest,
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    body
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn import_routes_are_scoped_idempotent_and_admit_one_live_job() {
    let (pool, app, owner) = fixture("import_commands", 2000).await;
    let other = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .create_guest(1)
        .await
        .unwrap();
    let (first, replay) = tokio::join!(
        start(&app, &owner, "command"),
        start(&app, &owner, "command")
    );
    assert_eq!(first, replay);
    let (status, _, body) = request(
        &app,
        Method::POST,
        "/api/imports",
        &owner,
        command("command", "AnotherUser"),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "IDEMPOTENCY_CONFLICT");
    let (status, _, body) = request(
        &app,
        Method::POST,
        "/api/imports",
        &owner,
        command("different-command", "FixtureWhite"),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "IMPORT_ALREADY_ACTIVE");
    assert_eq!(
        request(
            &app,
            Method::POST,
            "/api/imports",
            &owner,
            command("invalid", "../site")
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut unsupported = command("invalid", "FixtureWhite");
    unsupported["platform"] = json!("CURATED");
    assert_eq!(
        request(&app, Method::POST, "/api/imports", &owner, unsupported)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let poll_uri = format!("/api/imports/{first}");
    let cancel_uri = format!("{poll_uri}/cancel");
    assert_eq!(
        request(&app, Method::GET, &poll_uri, &other, Value::Null)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request(&app, Method::POST, &cancel_uri, &other, Value::Null)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(progress(&app, &owner, &first).await["state"], "QUEUED");
    for _ in 0..2 {
        let (status, _, body) = request(&app, Method::POST, &cancel_uri, &owner, Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["state"], "CANCELLED");
    }
    assert_eq!(start(&app, &owner, "command").await, first);
    assert_ne!(start(&app, &owner, "fresh-command").await, first);
    drop(app);
    drop_database(pool, "import_commands").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn import_pages_keep_first_content_and_classify_duplicates_and_refusals() {
    let (pool, app, guest) = fixture("import_contents", 2000).await;
    let import = start(&app, &guest, "full").await;
    let source = FixtureGameSource::new(vec![
        vec![FIRST.into()],
        vec![
            FIRST.into(),
            FIRST.replace("AbCdEf12", "AaBbCc11"),
            FIRST.replace("1901", "1902"),
            FIRST.replace("From Position", "Atomic"),
            "not a game".into(),
        ],
    ]);
    let (stop, handle) = worker(&pool, source);
    wait_for_state(&pool, &import, "COMPLETE").await;
    stop_worker(stop, handle).await;
    assert_eq!(
        progress(&app, &guest, &import).await,
        json!({
            "state":"COMPLETE","counts":{"fetched":6,"stored":2,"duplicates":2,"unsupported":1,"refused":1},
            "errorCode":null,
        })
    );
    let rev_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.source_game_revisions r
         JOIN c2gm.source_games g USING(source_game_id)
         WHERE g.principal_id=$1",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rev_count, 1);
    let (upstream, moves, clocks, rating, opponent, timestamp): (
        String,
        Value,
        Option<Value>,
        Option<i32>,
        i32,
        bool,
    ) = sqlx::query_as(
        "SELECT upstream_game_id::text,moves,clocks_seconds,player_rating,opponent_rating,
                    played_at='2026-11-19 09:20:00+00'::timestamptz
             FROM c2gm.source_games WHERE principal_id=$1",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(upstream, "AbCdEf12");
    assert_eq!(moves, json!(["e5d6", "a8b7"]));
    assert_eq!(clocks, None);
    assert_eq!(rating, None);
    assert_eq!(opponent, 1901);
    assert!(timestamp);
    let again = start(&app, &guest, "another-import").await;
    let (stop, handle) = worker(&pool, FixtureGameSource::new(vec![vec![FIRST.into()]]));
    wait_for_state(&pool, &again, "COMPLETE").await;
    stop_worker(stop, handle).await;
    assert_eq!(
        progress(&app, &guest, &again).await["counts"]["duplicates"],
        1
    );
    assert_eq!(progress(&app, &guest, &again).await["counts"]["stored"], 0);
    drop(app);
    drop_database(pool, "import_contents").await;
}

struct HeldSecondPage {
    source: FixtureGameSource,
    admitted: Arc<Semaphore>,
    release: Arc<Semaphore>,
}

impl GameSource for HeldSecondPage {
    async fn fetch_page(&self, request: PageRequest<'_>) -> Result<GamePage, SourceError> {
        if request.cursor == Some(&json!(1)) {
            self.admitted.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
        self.source.fetch_page(request).await
    }
}

fn held_second_page() -> (HeldSecondPage, Arc<Semaphore>, Arc<Semaphore>) {
    let admitted = Arc::new(Semaphore::new(0));
    let release = Arc::new(Semaphore::new(0));
    (
        HeldSecondPage {
            source: FixtureGameSource::new(vec![vec![FIRST.into()], vec![second()]]),
            admitted: admitted.clone(),
            release: release.clone(),
        },
        admitted,
        release,
    )
}

async fn wait_for_page(gate: &Semaphore) {
    time::timeout(WAIT, gate.acquire())
        .await
        .unwrap()
        .unwrap()
        .forget();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn cancellation_after_a_committed_page_rejects_a_late_page() {
    let (pool, app, guest) = fixture("import_cancel", 2000).await;
    let import = start(&app, &guest, "cancel-me").await;
    let (source, admitted, release) = held_second_page();
    let (stop, handle) = worker(&pool, source);
    wait_for_page(&admitted).await;
    assert_eq!(progress(&app, &guest, &import).await["counts"]["stored"], 1);
    let (status, _, body) = request(
        &app,
        Method::POST,
        &format!("/api/imports/{import}/cancel"),
        &guest,
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state"], "CANCELLED");
    let next = start(&app, &guest, "after-cancel").await;
    release.add_permits(1);
    wait_for_page(&admitted).await;
    assert_eq!(progress(&app, &guest, &import).await["counts"]["stored"], 1);
    assert_eq!(
        progress(&app, &guest, &next).await["counts"]["duplicates"],
        1
    );
    let game_count: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.source_games")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(game_count, 1);
    stop_worker(stop, handle).await;
    drop(app);
    drop_database(pool, "import_cancel").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn crashed_import_resumes_after_its_last_durable_cursor() {
    let (pool, app, guest) = fixture("import_reclaim", 2000).await;
    let import = start(&app, &guest, "resume").await;
    let (source, admitted, _) = held_second_page();
    let (first_stop, first) = worker(&pool, source);
    wait_for_page(&admitted).await;
    first.abort();
    assert!(first.await.unwrap_err().is_cancelled());
    drop(first_stop);
    let expired = sqlx::query(
        "UPDATE c2gm.import_jobs SET lease_until=clock_timestamp()-interval '1 second'
         WHERE import_id=$1 AND state='RUNNING' AND cursor='1'::jsonb AND lease_token=2",
    )
    .bind(&import)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(expired.rows_affected(), 1);
    let (stop, handle) = worker(
        &pool,
        FixtureGameSource::new(vec![vec![FIRST.into()], vec![second()]]),
    );
    wait_for_state(&pool, &import, "COMPLETE").await;
    stop_worker(stop, handle).await;
    assert_eq!(
        progress(&app, &guest, &import).await["counts"],
        json!({"fetched":2,"stored":2,"duplicates":0,"unsupported":0,"refused":0})
    );
    let token: i64 =
        sqlx::query_scalar("SELECT lease_token FROM c2gm.import_jobs WHERE import_id=$1")
            .bind(&import)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(token, 3);
    drop(app);
    drop_database(pool, "import_reclaim").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn configured_import_bound_limits_the_first_page_and_prevents_another_claim() {
    let (pool, app, guest) = fixture("import_bound", 1).await;
    let import = start(&app, &guest, "bounded").await;
    let (stop, handle) = worker(
        &pool,
        FixtureGameSource::new(vec![vec![FIRST.into(), second()], vec![second()]]),
    );
    wait_for_state(&pool, &import, "COMPLETE").await;
    stop_worker(stop, handle).await;
    assert_eq!(
        progress(&app, &guest, &import).await["counts"],
        json!({"fetched":1,"stored":1,"duplicates":0,"unsupported":0,"refused":0})
    );
    let (token, bound): (i64, i64) =
        sqlx::query_as("SELECT lease_token,max_games FROM c2gm.import_jobs WHERE import_id=$1")
            .bind(&import)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((token, bound), (1, 1));
    drop(app);
    drop_database(pool, "import_bound").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn import_migration_requeues_one_compatibility_job_and_keeps_its_cursor() {
    let pool = database("import_upgrade").await;
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let prior = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 17)
            .cloned()
            .collect(),
    );
    prior.run(&pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('owner','ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.import_jobs(import_id,principal_id,platform,username,idempotency_key,state,cursor)
         VALUES('keep','owner','LICHESS','FixtureWhite','first','RUNNING','1'),
               ('second','owner','LICHESS','FixtureWhite','duplicate','QUEUED',NULL)",
    ).execute(&pool).await.unwrap();
    migrate(&pool).await.unwrap();
    let rows: Vec<(String, String, Option<Value>, Option<String>)> = sqlx::query_as(
        "SELECT import_id::text,state,cursor,error_code FROM c2gm.import_jobs ORDER BY import_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [
            ("keep".into(), "QUEUED".into(), Some(json!(1)), None),
            (
                "second".into(),
                "FAILED".into(),
                None,
                Some("LEGACY_IMPORT_CONFLICT".into())
            ),
        ]
    );
    drop_database(pool, "import_upgrade").await;
}
