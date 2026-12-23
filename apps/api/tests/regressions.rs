//! Regression tests for security, erasure, export withholding, principal isolation,
//! concurrency convergence, progress manifests, and playout verification.
use std::{future::Future, pin::Pin, str::FromStr, sync::Arc};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig, TrustedProxies,
    billing::BillingConfig,
    erasure::{ERASURE_CONFIRMATION_PHRASE, process_pending_erasures},
    identity::{CompositeIdentityPort, InMemoryMailer},
    playout::{
        PlayOutConfig,
        opponent::{OpponentTurnOutcome, PlayOutBand, PlayOutOpponent, SelectedReply, TargetBand},
    },
    progression::{consistency, schedule::due_reviews_for_scope},
    router,
    settings::{self, GameAnalysisConfig, SettingsSpec},
    storage::{Repository, accounts::HandoffCipher, migrate},
};
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tokio::task::JoinSet;
use tower::ServiceExt;

const ORIGIN: &str = "https://practice.example";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const MANIFEST_DEFAULT: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const MANIFEST_NEWER: &str = "2222222222222222222222222222222222222222222222222222222222222222";

async fn isolated_db(name: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    let db_name = format!("c2gm_reg_{name}_{:08x}", u32::from_le_bytes(b));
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

    let opts = PgConnectOptions::from_str(&url).unwrap().database(&db_name);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    (pool, db_name)
}

async fn drop_db(pool: PgPool, db_name: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").unwrap();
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

fn app_for(
    pool: PgPool,
    mailer: Option<Arc<InMemoryMailer>>,
    manifest: &str,
    playout_opp: Option<Arc<dyn PlayOutOpponent>>,
    webhook_secret: Option<String>,
) -> Router {
    let mut composite = CompositeIdentityPort::new(true);
    if let Some(m) = mailer {
        composite = composite.with_mailer(m);
    }
    let mut repo = Repository::new(pool.clone(), 4, 16, 64)
        .unwrap()
        .with_default_manifest(manifest)
        .unwrap();
    if let Some(opp) = playout_opp {
        repo = repo.with_playout_opponent(opp);
    }
    let billing = BillingConfig {
        webhook_secret,
        ..BillingConfig::default()
    };
    router(AppState {
        database: Some(pool),
        repository: Some(repo),
        guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
        trusted_proxies: TrustedProxies::default(),
        handoff_cipher: HandoffCipher::from_key_bytes([7u8; 32]).unwrap(),
        identity: Some(Arc::new(composite)),
        billing,
        audit_engine_verified: true,
    })
}

async fn req(
    app: &Router,
    method: Method,
    uri: &str,
    headers_kv: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (k, v) in headers_kv {
        builder = builder.header(*k, *v);
    }
    let payload = if let Some(v) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(builder.body(payload).unwrap())
        .await
        .unwrap();
    let (parts, raw) = res.into_parts();
    let bytes = raw.collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (parts.status, parts.headers, json)
}

struct AuditChallengeSeed<'a> {
    principal: &'a str,
    run_id: &'a str,
    sub_id: &'a str,
    audit_id: &'a str,
    challenge_id: &'a str,
    attempt_id: &'a str,
    verif_id: &'a str,
    snap_json: &'a str,
}

async fn finish_single_audit_with_challenge(
    pool: &PgPool,
    repo: &Repository,
    seed: AuditChallengeSeed<'_>,
) {
    let accepted = repo
        .accept_submission(
            seed.principal,
            seed.sub_id,
            &format!("ik-{}", seed.sub_id),
            MANIFEST_DEFAULT,
            seed.snap_json,
        )
        .await
        .unwrap();

    let (claimed_job, token): (String, i64) =
        sqlx::query_as("SELECT job_id::text, lease_token FROM c2gm.claim_job('reg-worker', 60)")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(claimed_job, accepted.job_id);

    sqlx::query(
        "UPDATE c2gm.work_units SET state = 'COMPLETE', result = '{\"ok\":true}'::jsonb, accepted_lease_token = $2 WHERE job_id = $1",
    )
    .bind(&claimed_job)
    .bind(token)
    .execute(pool)
    .await
    .unwrap();

    let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1, 'reg-worker', $2, $3)")
        .bind(&claimed_job)
        .bind(token)
        .bind(MANIFEST_DEFAULT)
        .fetch_one(pool)
        .await
        .unwrap();
    assert!(sealed);

    let fault_evidence = json!({
        "positionKey": position_key(START_FEN).unwrap()
    });
    let faults = json!([{
        "faultId": "flt-reg-1",
        "code": "OMITTED_FORCING_REPLY",
        "nodeId": "root",
        "severity": "MAJOR",
        "reason": "Missed forcing reply.",
        "evidence": fault_evidence
    }]);
    let finished: bool = sqlx::query_scalar(
        "SELECT c2gm.finish_audit($1, 'reg-worker', $2, $3, 'COMPLETE', $4, NULL, '{}'::jsonb)",
    )
    .bind(&claimed_job)
    .bind(token)
    .bind(seed.audit_id)
    .bind(&faults)
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(finished);

    sqlx::query(
        "INSERT INTO c2gm.challenges(challenge_id, run_id, source_audit_id, fault_ids, legal_ancestor_fen)
         VALUES($1, $2, $3, '[\"flt-reg-1\"]'::jsonb, $4)",
    )
    .bind(seed.challenge_id)
    .bind(seed.run_id)
    .bind(seed.audit_id)
    .bind(START_FEN)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.challenge_attempts(attempt_id, challenge_id, moves)
         VALUES($1, $2, '[\"e2e4\"]'::jsonb)",
    )
    .bind(seed.attempt_id)
    .bind(seed.challenge_id)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.challenge_verifications(
           verification_id, challenge_id, accepted_attempt_id, manifest_sha256, remaining_fault_ids, evidence
         ) VALUES($1, $2, $3, $4, '[]'::jsonb, '{}'::jsonb)",
    )
    .bind(seed.verif_id)
    .bind(seed.challenge_id)
    .bind(seed.attempt_id)
    .bind(MANIFEST_DEFAULT)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn erasure_deletes_magic_link_tokens_isolates_poison_job_and_exports_withheld_tables() {
    let (pool, db_name) = isolated_db("magic_export").await;

    // 1. Every PL/pgSQL / SQL function in schema c2gm must pin search_path (`0043`).
    let missing_search_path: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM pg_catalog.pg_proc p
         JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
         WHERE n.nspname = 'c2gm'
           AND p.prokind IN ('f', 'p')
           AND (p.proconfig IS NULL
                OR NOT EXISTS (
                  SELECT 1 FROM pg_catalog.unnest(p.proconfig) AS cfg
                  WHERE cfg LIKE 'search_path=%'
                ))",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(missing_search_path, 0);

    let mailer = Arc::new(InMemoryMailer::default());
    let app = app_for(
        pool.clone(),
        Some(mailer.clone()),
        MANIFEST_DEFAULT,
        None,
        None,
    );

    // 2. Sign up via Magic Link + issue a second unconsumed magic-link token/challenge for same email.
    let email = "magic-erase@example.com";
    let (_, _, s1) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[],
        Some(json!({"email": email, "transport": "bearer"})),
    )
    .await;
    let t1 = mailer.take_last(email).unwrap();
    let (st_done, _, done) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/complete",
        &[],
        Some(json!({"state": s1["state"], "token": t1, "transport": "bearer"})),
    )
    .await;
    assert_eq!(st_done, StatusCode::OK, "{done}");
    let bearer = format!("Bearer {}", done["secret"].as_str().unwrap());
    let (st_sess, _, sess_body) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &bearer)],
        None,
    )
    .await;
    assert_eq!(st_sess, StatusCode::OK, "{sess_body}");
    let prin_id = sess_body["principalId"].as_str().unwrap().to_owned();

    let (_, _, _) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[],
        Some(json!({"email": email, "transport": "bearer"})),
    )
    .await;
    let mt_before: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.email_magic_tokens WHERE email_normalized = $1",
    )
    .bind(email)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(mt_before, 2);

    // 3. Seed resolved + unresolved runs with work_units, audit_baselines, and challenge_verifications.
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let base_snap: Value = serde_json::from_str(fixtures[0]["input"].as_str().unwrap()).unwrap();
    let root_fen = base_snap["rootFen"].as_str().unwrap().to_owned();
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}'::jsonb)",
    )
    .bind(MANIFEST_DEFAULT)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES('pos-exp', $1, $2, '{}'::jsonb, 'SYNTHETIC', $3)",
    )
    .bind(&root_fen)
    .bind(&base_snap["history"])
    .bind(position_key(&root_fen).unwrap())
    .execute(&pool)
    .await
    .unwrap();

    let repo = Repository::new(pool.clone(), 4, 16, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_DEFAULT)
        .unwrap();

    for (rid, sub_id, aud_id, ch_id, att_id, ver_id) in [
        (
            "run-res", "sub-res", "aud-res", "ch-res", "ca-res", "cv-res",
        ),
        (
            "run-unres",
            "sub-unres",
            "aud-unres",
            "ch-unres",
            "ca-unres",
            "cv-unres",
        ),
    ] {
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id, principal_id, position_id, mode, drill, analysis_origin)
             VALUES($1, $2, 'pos-exp', 'STANDARD', 'MIXED', 'FIRST_EXPOSURE')",
        )
        .bind(rid)
        .bind(&prin_id)
        .execute(&pool)
        .await
        .unwrap();
        let mut s = base_snap.clone();
        s["runId"] = json!(rid);
        s["positionId"] = json!("pos-exp");
        finish_single_audit_with_challenge(
            &pool,
            &repo,
            AuditChallengeSeed {
                principal: &prin_id,
                run_id: rid,
                sub_id,
                audit_id: aud_id,
                challenge_id: ch_id,
                attempt_id: att_id,
                verif_id: ver_id,
                snap_json: &s.to_string(),
            },
        )
        .await;
    }

    sqlx::query(
        "INSERT INTO c2gm.help_commands(event_id, run_id, submission_id, command_key, tier)
         VALUES('hlp-res', 'run-res', 'sub-res', 'hlp-key-res', 'PINPOINT')",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.resolutions(
           run_id, initial_submission_id, initial_audit_id, final_submission_id, outcome, verification_kind, final_audit_id, challenge_ids
         ) VALUES('run-res', 'sub-res', 'aud-res', 'sub-res', 'ASSISTED_CORRECTION', 'CHALLENGES', NULL, '[\"ch-res\"]'::jsonb)",
    )
    .execute(&pool)
    .await
    .unwrap();

    // 4. Export includes resolved workUnits / auditBaselines / challengeVerifications and withholds unresolved ones!
    let (st_ex, _, ex_created) = req(
        &app,
        Method::POST,
        "/api/account/export",
        &[("authorization", &bearer)],
        None,
    )
    .await;
    assert_eq!(st_ex, StatusCode::CREATED, "{ex_created}");
    let exp_id = ex_created["exportId"].as_str().unwrap();
    let (st_dl, _, dl) = req(
        &app,
        Method::GET,
        &format!("/api/account/export/{exp_id}"),
        &[("authorization", &bearer)],
        None,
    )
    .await;
    assert_eq!(st_dl, StatusCode::OK);
    let withheld = dl["manifest"]["withheld"].as_array().unwrap();
    for (kind, id) in [
        ("audit", "aud-unres"),
        ("workUnit", ""),
        ("auditBaseline", "sub-unres"),
        ("challengeVerification", "cv-unres"),
    ] {
        assert!(
            withheld
                .iter()
                .any(|w| w["kind"] == kind && (id.is_empty() || w["id"] == id)),
            "expected {kind} ({id}) in withheld manifest: {withheld:?}"
        );
    }
    let recs = &dl["archive"]["records"];
    assert_eq!(recs["auditBaselines"].as_array().unwrap().len(), 1);
    assert_eq!(recs["auditBaselines"][0]["submissionId"], "sub-res");
    assert_eq!(recs["challengeVerifications"].as_array().unwrap().len(), 1);
    assert_eq!(
        recs["challengeVerifications"][0]["verificationId"],
        "cv-res"
    );
    assert_eq!(recs["workUnits"].as_array().unwrap().len(), 1);

    // 5. Enqueue poison job BEFORE real account erasure -> batch must isolate failure and complete valid job!
    sqlx::query(
        "INSERT INTO c2gm.erasure_jobs(
           erasure_id, owner_kind, owner_id, target_account_id, target_principals, state, created_at
         ) VALUES('erase-poison', 'GUEST', 'ghost', NULL, '[]'::jsonb, 'PENDING_DELETE', clock_timestamp() - interval '1 hour')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let (st_er, _, er_body) = req(
        &app,
        Method::POST,
        "/api/account/erase",
        &[("authorization", &bearer)],
        Some(json!({"confirmation": ERASURE_CONFIRMATION_PHRASE})),
    )
    .await;
    assert_eq!(st_er, StatusCode::ACCEPTED);
    let real_erasure_id = er_body["erasureId"].as_str().unwrap();

    let batch_res = process_pending_erasures(&pool, 50).await;
    assert!(
        batch_res.is_err(),
        "poison job error must still be surfaced after processing remaining jobs"
    );
    let (poison_state, real_state): (String, String) = (
        sqlx::query_scalar("SELECT state FROM c2gm.erasure_jobs WHERE erasure_id = 'erase-poison'")
            .fetch_one(&pool)
            .await
            .unwrap(),
        sqlx::query_scalar("SELECT state FROM c2gm.erasure_jobs WHERE erasure_id = $1")
            .bind(real_erasure_id)
            .fetch_one(&pool)
            .await
            .unwrap(),
    );
    assert_eq!(poison_state, "FAILED");
    assert_eq!(real_state, "COMPLETE");

    // 6. Verify BOTH MagicLink tokens (plaintext emails!) and sign_in_challenges are completely erased!
    let mt_after: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.email_magic_tokens WHERE email_normalized = $1",
    )
    .bind(email)
    .fetch_one(&pool)
    .await
    .unwrap();
    let sc_after: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.sign_in_challenges WHERE provider = 'MAGIC_LINK'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(mt_after, 0);
    assert_eq!(sc_after, 0);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn scope_webhooks_progress_manifest_due_reviews_and_concurrency_regressions() {
    let (pool, db_name) = isolated_db("scope_prog").await;

    // Seed two evaluator manifests so ordering differs from configured default.
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor, created_at)
         VALUES($1, '{\"v\":1}'::jsonb, clock_timestamp() - interval '2 days'),
               ($2, '{\"v\":2}'::jsonb, clock_timestamp())",
    )
    .bind(MANIFEST_DEFAULT)
    .bind(MANIFEST_NEWER)
    .execute(&pool)
    .await
    .unwrap();

    // Tighten webhook limit to 1/min; bad signatures must NEVER consume rate_limit_buckets.
    let mut spec = SettingsSpec::default();
    spec.limits.webhook_per_minute = 1;
    let ga_cfg = GameAnalysisConfig::default();
    spec.game_analysis = Some(serde_json::to_value(&ga_cfg).unwrap());
    spec.baseline_rule = Some(json!({
        "ruleVersion": "bl-v1",
        "windowDays": 90,
        "minGames": 2,
        "recentGames": 5
    }));
    spec.reliable_change_criteria = Some(json!({
        "version": "rc-reg-v1",
        "rateMinSample": 10,
        "rateConfidenceZ": 1.96,
        "rateMinEffect": 0.0,
        "relativeBaseFloor": 0.10,
        "relativeMinSample": 10,
        "ratingMinGames": 2,
        "ratingUncertaintyMultiple": 1.96,
        "ratingDefaultUncertainty": 30.0,
        "ratingMaxUncertainty": 150.0
    }));
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Regression test settings")
        .await
        .unwrap();
    drop(conn);

    let app = app_for(
        pool.clone(),
        None,
        MANIFEST_DEFAULT,
        None,
        Some("whsec_MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=".to_owned()),
    );

    for i in 0..3 {
        let (st, _, body) = req(
            &app,
            Method::POST,
            "/webhooks/polar",
            &[("content-type", "application/json")],
            Some(json!({"attempt": i})),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{body}");
    }
    let webhook_buckets: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.rate_limit_buckets WHERE bucket_key LIKE 'webhook_polar:%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(webhook_buckets, 0);

    // Create Guest G + Guest X (unrelated tenant).
    let (_, _, g_body) = req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    let guest_p = g_body["principalId"].as_str().unwrap().to_owned();
    let guest_sec = g_body["secret"].as_str().unwrap().to_owned();

    let (_, _, x_body) = req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    let player_x = x_body["principalId"].as_str().unwrap().to_owned();

    // Seed personal item/position for Guest G AND unrelated private validated item for Player X (same theme "fork").
    let fen_g = "7k/8/8/8/8/8/4Q3/4K3 w - - 0 1";
    let fen_x = "7k/8/8/8/8/8/3Q4/4K3 w - - 0 1";
    for (owner, pid, iid, ev_id, fen, sg_id) in [
        (&guest_p, "pos-g", "it-g", "ev-g", fen_g, "sg-g"),
        (&player_x, "pos-x", "it-x", "ev-x", fen_x, "sg-x"),
    ] {
        sqlx::query(
            "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id, position_key)
             VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', $4, $5)",
        )
        .bind(pid)
        .bind(fen)
        .bind(json!({"startFen": fen, "moves": [], "completeness": "PARTIAL"}))
        .bind(owner)
        .bind(position_key(fen).unwrap())
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag)
             VALUES($1, 'TRAINING', $2, '{}'::jsonb, 'SYNTHETIC')",
        )
        .bind(iid)
        .bind(owner)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.exercise_versions(
               exercise_version_id, position_id, rubric, status, verification_sha256,
               item_id, version_number, skill, theme, depth, truth_source_type,
               default_review_policy, interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
             ) VALUES($1, $2, '{\"kind\":\"PREPARED_SOLUTION\",\"move\":\"e2e7\",\"keyReply\":null,\"verification\":{\"verificationId\":\"v1\",\"manifestSha256\":\"1111111111111111111111111111111111111111111111111111111111111111\",\"readings\":[]},\"explanation\":\"x\"}'::jsonb, 'VALIDATED', $3, $4, 1, 'TACTICS', 'fork', 'DECISION', 'PREPARED_SOLUTION', 'IMMEDIATE', 'SINGLE', 'ONE_PLY', 2, 'SAME_THEME', false, 'NEXT_MOVE', '{\"question\":\"Best?\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb)",
        )
        .bind(ev_id)
        .bind(pid)
        .bind(MANIFEST_DEFAULT)
        .bind(iid)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.source_games(
               source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
               player_color, time_control, game_result, variant, played_at, content_sha256
             ) VALUES($1, $2, 'LICHESS', $1, $3, '[\"e2e4\",\"e7e5\"]'::jsonb, 'w', '300+0', '1-0', 'STANDARD', clock_timestamp(), $4)",
        )
        .bind(sg_id)
        .bind(owner)
        .bind(START_FEN)
        .bind(MANIFEST_DEFAULT)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.position_sources(
               position_id, principal_id, source_game_id, ply, source_sha256, mining_version, revision_id
             ) VALUES($1, $2, $3, 1, $4, 'v1', 'rev1')",
        )
        .bind(pid)
        .bind(owner)
        .bind(sg_id)
        .bind(MANIFEST_DEFAULT)
        .execute(&pool)
        .await
        .unwrap();
    }

    let settings_ver: String = sqlx::query_scalar(
        "SELECT settings_version_id::text FROM c2gm.settings_versions ORDER BY created_at DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    // Also keep it-g on Guest G & set weekly target = 5 on Guest G BEFORE claim.
    sqlx::query("INSERT INTO c2gm.kept_positions(principal_id, item_id) VALUES($1, 'it-g')")
        .bind(&guest_p)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.review_schedule(
           principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
         ) VALUES($1, 'it-g', 'fork', 'RETENTION', clock_timestamp() - interval '1 hour', 0, $2, clock_timestamp())",
    )
    .bind(&guest_p)
    .bind(&settings_ver)
    .execute(&pool)
    .await
    .unwrap();
    consistency::set_weekly_target(&pool, &guest_p, 5, "UTC", true)
        .await
        .unwrap();

    // Sign up Account A + claim Guest G (`CLAIMED`).
    let (_, _, t_start) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject": "reg-scope-user", "transport": "bearer"})),
    )
    .await;
    let (_, _, t_done) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": t_start["state"], "token": "reg-scope-user", "transport": "bearer"})),
    )
    .await;
    let acct_id = t_done["accountId"].as_str().unwrap().to_owned();
    let acct_auth = format!("Bearer {}", t_done["secret"].as_str().unwrap());
    // 1) GET /api/session initializes primary principal and must NOT lock or materialize `account_entitlements`.
    let (st_sess, _, sess_body) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &acct_auth)],
        None,
    )
    .await;
    assert_eq!(st_sess, StatusCode::OK, "{sess_body}");
    assert_eq!(sess_body["tier"], "FREE");
    let acct_p = sess_body["principalId"].as_str().unwrap().to_owned();
    let (st_cl, _, cl_body) = req(
        &app,
        Method::POST,
        "/api/account/claim",
        &[("authorization", &acct_auth)],
        Some(json!({"guestSecret": guest_sec})),
    )
    .await;
    assert_eq!(st_cl, StatusCode::OK, "{cl_body}");
    assert_eq!(cl_body["action"], "CLAIMED", "{cl_body}");
    let ent_rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.account_entitlements WHERE account_id = $1")
            .bind(&acct_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(ent_rows, 0);

    // 2) Claimed account can start a run on claimed guest's personal position, NEVER on Player X's!
    let (st_own_pers, _, own_pers_body) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &acct_auth)],
        Some(json!({
            "commandKey": "start-claimed-pers",
            "positionId": "pos-g",
            "exerciseVersionId": "ev-g",
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null,
            "purpose": "PRACTICE"
        })),
    )
    .await;
    assert_eq!(st_own_pers, StatusCode::CREATED, "{own_pers_body}");

    let (st_other_pers, _, _) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &acct_auth)],
        Some(json!({
            "commandKey": "start-foreign-pers",
            "positionId": "pos-x",
            "exerciseVersionId": "ev-x",
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null,
            "purpose": "PRACTICE"
        })),
    )
    .await;
    assert_eq!(st_other_pers, StatusCode::NOT_FOUND);

    // 3) due_reviews_for_scope TRANSFER never returns Player X's private item!
    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag)
         VALUES('it-seed-tr', 'TRAINING', NULL, '{}'::jsonb, 'SYNTHETIC')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.review_schedule(
           principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
         ) VALUES($1, 'it-seed-tr', 'fork', 'TRANSFER', clock_timestamp() - interval '1 hour', 0, $2, clock_timestamp())",
    )
    .bind(&acct_p)
    .bind(&settings_ver)
    .execute(&pool)
    .await
    .unwrap();
    let due = due_reviews_for_scope(&pool, &acct_p).await.unwrap();
    assert_eq!(due.transfer.len(), 1);
    assert_ne!(due.transfer[0].item_id.as_deref(), Some("it-x"));
    assert!(!due.transfer[0].available);

    // 4) Weekly target set on acct_p deterministically overrides guest_p in the same week.
    consistency::set_weekly_target(&pool, &acct_p, 2, "UTC", true)
        .await
        .unwrap();
    let cons = consistency::consistency_summary(&pool, &acct_p)
        .await
        .unwrap();
    assert_eq!(cons.current_target_days, Some(2));

    // 5) Multi-principal kept cleanup clears kept_positions & review_schedule for ALL principals in scope.
    sqlx::query("INSERT INTO c2gm.kept_positions(principal_id, item_id) VALUES($1, 'it-g')")
        .bind(&acct_p)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.review_schedule(
           principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
         ) VALUES($1, 'it-g', 'fork', 'RETENTION', clock_timestamp() - interval '1 hour', 0, $2, clock_timestamp())",
    )
    .bind(&acct_p)
    .bind(&settings_ver)
    .execute(&pool)
    .await
    .unwrap();
    let (st_del_kept, _, _) = req(
        &app,
        Method::DELETE,
        "/api/kept/it-g",
        &[("authorization", &acct_auth)],
        None,
    )
    .await;
    assert_eq!(st_del_kept, StatusCode::OK);
    let left_sched: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.review_schedule
         WHERE item_id = 'it-g' AND principal_id IN (SELECT c2gm.principal_scope($1))",
    )
    .bind(&acct_p)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left_sched, 0);

    // 6) Concurrent PUT /api/repertoire/moves converges with 0 5xx.
    let mut rep_set = JoinSet::new();
    for _ in 0..8 {
        let a = app.clone();
        let h = acct_auth.clone();
        rep_set.spawn(async move {
            req(
                &a,
                Method::PUT,
                "/api/repertoire/moves",
                &[("authorization", &h)],
                Some(json!({"side": "w", "rootFen": START_FEN, "moveUci": "e2e4"})),
            )
            .await
            .0
        });
    }
    while let Some(res) = rep_set.join_next().await {
        assert_eq!(res.unwrap(), StatusCode::CREATED);
    }

    // 7) Progress summary resolves default manifest SHA instead of newest row by timestamp.
    let cfg_ver = ga_cfg.config_version(MANIFEST_DEFAULT);
    for (idx, days_ago, mg_exact, rating) in [
        ("g-m1", 10i32, 4i32, 1500i32),
        ("g-m2", 9i32, 4, 1500),
        ("g-m3", 2i32, 18, 1650),
        ("g-m4", 1i32, 18, 1680),
    ] {
        sqlx::query(
            "INSERT INTO c2gm.source_games(
               source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
               player_color, player_rating, opponent_rating, time_control, game_result,
               variant, played_at, content_sha256
             ) VALUES($1, $2, 'LICHESS', $1, $3, '[\"e2e4\",\"e7e5\"]'::jsonb, 'w', $4, 1500, '300+0', '1-0', 'STANDARD', clock_timestamp() - make_interval(days => $5), $6)",
        )
        .bind(idx)
        .bind(&acct_p)
        .bind(START_FEN)
        .bind(rating)
        .bind(days_ago)
        .bind(MANIFEST_DEFAULT)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.game_measures(source_game_id, config_version, measures)
             VALUES($1, $2, $3)",
        )
        .bind(idx)
        .bind(&cfg_ver)
        .bind(json!({
            "schemaVersion": "1.0",
            "configVersion": cfg_ver,
            "phaseRuleVersion": "material-v1",
            "totalPlayerMoves": 20,
            "moveQualityByPhase": {
                "opening": { "moves": 0, "exact": 0, "smallLoss": 0, "mistake": 0, "blunder": 0, "mateBandEvents": 0 },
                "middlegame": { "moves": 20, "exact": mg_exact, "smallLoss": 0, "mistake": 0, "blunder": 0, "mateBandEvents": 0 },
                "endgame": { "moves": 0, "exact": 0, "smallLoss": 0, "mistake": 0, "blunder": 0, "mateBandEvents": 0 }
            },
            "timeUse": null,
            "conversion": null,
            "judgedSituations": { "validated": false }
        }))
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO c2gm.game_baselines(
           baseline_id, principal_id, time_control_class, handle, platform, rule_version,
           period_start, period_end, game_count, config_version, figures
         ) VALUES(
           'bl-default', $1, 'BLITZ', 'reg_u', 'LICHESS', 'bl-v1',
           clock_timestamp() - interval '11 days',
           clock_timestamp() - interval '8 days',
           2, $2,
           '{\"totalPlayerMoves\":40,\"openingExactRate\":null,\"openingMoves\":0,\"middlegameExactRate\":0.20,\"middlegameMoves\":40,\"endgameExactRate\":null,\"endgameMoves\":0,\"conversionOpportunities\":0,\"conversionsHeld\":0,\"latestRating\":1500,\"earliestRatingInPeriod\":1500}'::jsonb
         )",
    )
    .bind(&acct_p)
    .bind(&cfg_ver)
    .execute(&pool)
    .await
    .unwrap();

    let (st_sum, _, sum_body) = req(
        &app,
        Method::GET,
        "/api/progress/summary",
        &[("authorization", &acct_auth)],
        None,
    )
    .await;
    assert_eq!(st_sum, StatusCode::OK, "{sum_body}");
    let mg = sum_body["realGames"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["area"] == "MIDDLEGAME_EXACT")
        .unwrap();
    assert_eq!(mg["verdict"], "IMPROVED");

    drop_db(pool, &db_name).await;
}

struct BogusOpponent {
    reply_uci: String,
    reply_fen: String,
}

impl PlayOutOpponent for BogusOpponent {
    fn evaluate_and_reply<'a>(
        &'a self,
        _attempt_id: &'a str,
        _ply: i32,
        _fen_after_player: &'a str,
        _player_is_white: bool,
        _target_band: TargetBand,
        _stop_on_changed: bool,
        _cfg: &'a PlayOutConfig,
    ) -> Pin<Box<dyn Future<Output = OpponentTurnOutcome> + Send + 'a>> {
        let uci = self.reply_uci.clone();
        let fen = self.reply_fen.clone();
        Box::pin(async move {
            OpponentTurnOutcome::Evaluated {
                player_band_after_move: PlayOutBand::Win,
                reply: Some(SelectedReply {
                    uci,
                    resulting_fen: fen,
                    player_band_after: PlayOutBand::Win,
                    engine_banded: true,
                    in_tablebase: false,
                }),
                engine_banded: true,
            }
        })
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn playout_rejects_illegal_opponent_reply_and_blocks_claimed_guest_playout_writes() {
    let (pool, db_name) = isolated_db("playout_guard").await;
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}'::jsonb)",
    )
    .bind(MANIFEST_DEFAULT)
    .execute(&pool)
    .await
    .unwrap();

    let fen = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1";
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES('pos-po-g', $1, $2, '{}'::jsonb, 'SYNTHETIC', $3)",
    )
    .bind(fen)
    .bind(json!({"startFen": fen, "moves": [], "completeness": "COMPLETE"}))
    .bind(position_key(fen).unwrap())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, source, rights_tag) VALUES('it-po-g', 'TRAINING', '{}'::jsonb, 'SYNTHETIC')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES('ev-po-g', 'pos-po-g', '{\"kind\":\"RUBRIC\",\"key\":{\"accepted\":[\"e2e3\"],\"explanation\":\"x\"}}'::jsonb, 'VALIDATED', $1, 'it-po-g', 1, 'ENDGAME', 'kp', 'DECISION', 'RUBRIC', 'DEFERRED', 'PLAY_OUT', 'MOVE_SEQUENCE', 2, 'EXACT_POSITION', false, 'PLAY_OUT', '{\"question\":\"Hold?\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb)",
    )
    .bind(MANIFEST_DEFAULT)
    .execute(&pool)
    .await
    .unwrap();

    let illegal_app = app_for(
        pool.clone(),
        None,
        MANIFEST_DEFAULT,
        Some(Arc::new(BogusOpponent {
            reply_uci: "e8e1".into(),
            reply_fen: fen.into(),
        })),
        None,
    );

    // Sign up Account A + grant PRO + create Guest G + claim Guest G.
    let (_, _, st_a) = req(
        &illegal_app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject": "po-reg-user", "transport": "bearer"})),
    )
    .await;
    let (_, _, dn_a) = req(
        &illegal_app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": st_a["state"], "token": "po-reg-user", "transport": "bearer"})),
    )
    .await;
    let acct_id = dn_a["accountId"].as_str().unwrap().to_owned();
    let auth_a = format!("Bearer {}", dn_a["secret"].as_str().unwrap());
    let (st_sess_a, _, _) = req(
        &illegal_app,
        Method::GET,
        "/api/session",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(st_sess_a, StatusCode::OK);
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES('gr-po-reg', $1, 'PRO', 'test', clock_timestamp() + interval '7 days')",
    )
    .bind(&acct_id)
    .execute(&pool)
    .await
    .unwrap();

    let (_, _, g_body) = req(
        &illegal_app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    let guest_p = g_body["principalId"].as_str().unwrap().to_owned();
    let guest_sec = g_body["secret"].as_str().unwrap().to_owned();

    // Seed an active playout attempt belonging to Guest G BEFORE claiming.
    sqlx::query(
        "INSERT INTO c2gm.runs(
           run_id, principal_id, position_id, exercise_version_id, mode, drill, analysis_origin, purpose, review_policy, counts_toward_mastery
         ) VALUES('run-po-g', $1, 'pos-po-g', 'ev-po-g', 'STANDARD', 'PLAY_OUT', 'FIRST_EXPOSURE', 'PRACTICE', 'DEFERRED', true)",
    )
    .bind(&guest_p)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.playout_attempts(
           attempt_id, run_id, principal_id, attempt_number, purpose, state, starting_fen, current_fen, target_band, current_ply, player_turn, engine_banded
         ) VALUES('att-po-guest', 'run-po-g', $1, 1, 'PRACTICE', 'ACTIVE', $2, $2, 'HOLD', 0, true, true)",
    )
    .bind(&guest_p)
    .bind(fen)
    .execute(&pool)
    .await
    .unwrap();
    let (st_cl, _, cl_body) = req(
        &illegal_app,
        Method::POST,
        "/api/account/claim",
        &[("authorization", &auth_a)],
        Some(json!({"guestSecret": guest_sec})),
    )
    .await;
    assert_eq!(st_cl, StatusCode::OK, "{cl_body}");
    assert_eq!(cl_body["action"], "CLAIMED", "{cl_body}");

    // Claimed guest's playout attempt cannot be mutated under Account A.
    let (st_claimed_po, _, claimed_po_body) = req(
        &illegal_app,
        Method::POST,
        "/api/playouts/att-po-guest/moves",
        &[("authorization", &auth_a)],
        Some(json!({"commandKey": "try-claimed-po", "move": "e2e3"})),
    )
    .await;
    assert_eq!(st_claimed_po, StatusCode::NOT_FOUND, "{claimed_po_body}");

    // Start real Account A playout -> illegal opponent move must fail 422 without corrupting DB.
    let (_, _, run_a) = req(
        &illegal_app,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "po-reg-run",
            "positionId": "pos-po-g",
            "exerciseVersionId": "ev-po-g",
            "mode": "STANDARD",
            "drill": "PLAY_OUT",
            "linkedRunId": null,
            "purpose": "PRACTICE"
        })),
    )
    .await;
    let run_id_a = run_a["runId"].as_str().unwrap();
    let (st_start_po, _, po_att) = req(
        &illegal_app,
        Method::POST,
        &format!("/api/runs/{run_id_a}/playout"),
        &[("authorization", &auth_a)],
        Some(json!({"commandKey": "po-reg-start"})),
    )
    .await;
    assert_eq!(st_start_po, StatusCode::CREATED, "{po_att}");
    let att_id_a = po_att["attemptId"].as_str().unwrap();

    let (st_bad_opp, _, bad_opp_body) = req(
        &illegal_app,
        Method::POST,
        &format!("/api/playouts/{att_id_a}/moves"),
        &[("authorization", &auth_a)],
        Some(json!({"commandKey": "po-bad-opp", "move": "e2e3"})),
    )
    .await;
    assert_eq!(
        st_bad_opp,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{bad_opp_body}"
    );
    assert_eq!(bad_opp_body["error"]["code"], "INVALID_OPPONENT_MOVE");

    // Also reject a legal opponent move whose resulting_fen disagrees with deterministic replay.
    let wrong_fen_app = app_for(
        pool.clone(),
        None,
        MANIFEST_DEFAULT,
        Some(Arc::new(BogusOpponent {
            reply_uci: "e8d7".into(),
            reply_fen: START_FEN.into(),
        })),
        None,
    );
    let (st_bad_fen, _, bad_fen_body) = req(
        &wrong_fen_app,
        Method::POST,
        &format!("/api/playouts/{att_id_a}/moves"),
        &[("authorization", &auth_a)],
        Some(json!({"commandKey": "po-bad-fen", "move": "e2e3"})),
    )
    .await;
    assert_eq!(
        st_bad_fen,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{bad_fen_body}"
    );
    assert_eq!(bad_fen_body["error"]["code"], "INVALID_OPPONENT_MOVE");

    let mv_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.playout_moves WHERE attempt_id = $1")
            .bind(att_id_a)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(mv_count, 0);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn erasure_deletes_owned_item_statistics_withdrawn_chains_and_lock_orders_avoid_deadlock() {
    let (pool, db_name) = isolated_db("erase_stats_locks").await;
    let app = app_for(
        pool.clone(),
        None,
        MANIFEST_DEFAULT,
        None,
        Some("whsec_MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=".to_owned()),
    );

    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}')",
    )
    .bind(MANIFEST_DEFAULT)
    .execute(&pool)
    .await
    .unwrap();

    // Sign up user A (erasure + item_statistics + withdrawn_from chain)
    let (_, _, st_a) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject":"stat-erase-a","transport":"bearer"})),
    )
    .await;
    let (_, _, done_a) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": st_a["state"], "token": "stat-erase-a", "transport": "bearer"})),
    )
    .await;
    let acct_a = done_a["accountId"].as_str().unwrap().to_owned();
    let bearer_a = format!("Bearer {}", done_a["secret"].as_str().unwrap());
    let (_, _, sess_a) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &bearer_a)],
        None,
    )
    .await;
    let prin_a = sess_a["principalId"].as_str().unwrap().to_owned();

    // Seed owned position, item, item_statistics, and two withdrawn-chained exercise_versions + key_verification.
    let pkey = position_key(START_FEN).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id, position_key) VALUES('pos-er-1', $1, $2, '{}'::jsonb, 'SYNTHETIC', $3, $4)")
        .bind(START_FEN)
        .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "PARTIAL"}))
        .bind(&prin_a)
        .bind(&pkey)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag) VALUES('itm-er-1', 'TRAINING', $1, '{}'::jsonb, 'USABLE')")
        .bind(&prin_a)
        .execute(&pool)
        .await
        .unwrap();
    for (ev_id, ver_num, status, withdrawn_from) in [
        ("ev-er-parent", 1i32, "VALIDATED", None),
        ("ev-er-child", 2i32, "DRAFT", Some("ev-er-parent")),
    ] {
        sqlx::query(
            "INSERT INTO c2gm.exercise_versions(
               exercise_version_id, position_id, rubric, status, verification_sha256,
               item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
               interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt, withdrawn_from
             ) VALUES($1, 'pos-er-1', '{\"kind\":\"RUBRIC\",\"key\":{\"accepted\":[\"e2e4\"],\"explanation\":\"x\"}}'::jsonb, $2, $3, 'itm-er-1', $4, 'TACTICS', 'fork', 'FLUENCY', 'RUBRIC', 'IMMEDIATE', 'SINGLE', 'ONE_PLY', 2, 'EXACT_POSITION', false, 'NEXT_MOVE', '{\"question\":\"q\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb, $5)",
        )
        .bind(ev_id)
        .bind(status)
        .bind(MANIFEST_DEFAULT)
        .bind(ver_num)
        .bind(withdrawn_from)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query("INSERT INTO c2gm.key_verifications(verification_id, exercise_version_id, manifest_sha256, depth, margin_cp, readings, result, details) VALUES('kv-er-1', 'ev-er-child', $1, 10, 50, '[]'::jsonb, 'PASS', '{}'::jsonb)")
        .bind(MANIFEST_DEFAULT)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.item_statistics(item_id, level_band, projection_version, attempts, decision_counts) VALUES('itm-er-1', 2, 'p1', 1, '{\"FULL\":1,\"PARTIAL\":0,\"NOT_YET\":0}'::jsonb)")
        .execute(&pool)
        .await
        .unwrap();

    chess2gm_api::erasure::initiate_account_erasure(&pool, &acct_a)
        .await
        .unwrap();
    assert_eq!(process_pending_erasures(&pool, 1).await.unwrap(), 1);
    for table in [
        "item_statistics",
        "key_verifications",
        "exercise_versions",
        "items",
        "positions",
    ] {
        let cnt: i64 =
            sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM c2gm.{table}")))
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(cnt, 0, "expected {table} empty after batch_size=1 erasure");
    }

    // Concurrent lock-order test: PRO account running plan/export/recompute/erasure concurrently never hits 40P01 deadlock.
    let (_, _, st_b) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject":"lock-race-b","transport":"bearer"})),
    )
    .await;
    let (_, _, done_b) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": st_b["state"], "token": "lock-race-b", "transport": "bearer"})),
    )
    .await;
    let acct_b = done_b["accountId"].as_str().unwrap().to_owned();
    let bearer_b = format!("Bearer {}", done_b["secret"].as_str().unwrap());
    let (_, _, sess_b) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &bearer_b)],
        None,
    )
    .await;
    let prin_b = sess_b["principalId"].as_str().unwrap().to_owned();

    sqlx::query("INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at) VALUES('gr-lock-b', $1, 'PRO', 'test', clock_timestamp() + interval '30 days')")
        .bind(&acct_b)
        .execute(&pool)
        .await
        .unwrap();
    {
        let mut tx = pool.begin().await.unwrap();
        chess2gm_api::billing::entitlements::recompute_account_entitlement(&mut tx, &acct_b)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    let mut set = JoinSet::new();
    for i in 0..8 {
        let app_c = app.clone();
        let bearer_c = bearer_b.clone();
        let pool_c = pool.clone();
        let acct_c = acct_b.clone();
        let prin_c = prin_b.clone();
        set.spawn(async move {
            match i % 4 {
                0 => {
                    let (st, _, _) = req(
                        &app_c,
                        Method::POST,
                        "/api/account/export",
                        &[("authorization", &bearer_c)],
                        None,
                    )
                    .await;
                    assert!(
                        st != StatusCode::SERVICE_UNAVAILABLE,
                        "export failed/deadlocked: {st}"
                    );
                }
                1 => {
                    let (st, _, _) = req(
                        &app_c,
                        Method::POST,
                        "/api/plans",
                        &[("authorization", &bearer_c)],
                        Some(json!({"commandKey": format!("ck-plan-{i}"), "minutes": 6})),
                    )
                    .await;
                    assert!(
                        st != StatusCode::SERVICE_UNAVAILABLE,
                        "plan failed/deadlocked: {st}"
                    );
                }
                2 => {
                    let _ = chess2gm_api::allocation::plan::create_plan(
                        &pool_c,
                        &prin_c,
                        &format!("ck-dir-{i}"),
                        6,
                    )
                    .await;
                }
                _ => {
                    let mut tx = pool_c.begin().await.unwrap();
                    chess2gm_api::billing::entitlements::recompute_account_entitlement(
                        &mut tx, &acct_c,
                    )
                    .await
                    .unwrap();
                    tx.commit().await.unwrap();
                }
            }
        });
    }
    while let Some(res) = set.join_next().await {
        res.unwrap();
    }

    // Foreign-account subscription_id on order.refunded must NOT revoke account B's active subscription,
    // and delayed checkout.created ('OPEN') must NOT downgrade an 'EXPIRED' checkout row.
    let now_secs = chess2gm_api::billing::webhook_verify::unix_now_secs();
    let ts_str = time::OffsetDateTime::from_unix_timestamp(now_secs)
        .unwrap()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let (_, _, st_c) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject":"polar-iso-c","transport":"bearer"})),
    )
    .await;
    let (_, _, done_c) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": st_c["state"], "token": "polar-iso-c", "transport": "bearer"})),
    )
    .await;
    let acct_c = done_c["accountId"].as_str().unwrap().to_owned();
    sqlx::query("INSERT INTO c2gm.polar_subscriptions(polar_subscription_id, account_id, polar_customer_id, status, last_provider_event_at) VALUES('sub-b-active', $1, 'cust-b', 'ACTIVE', clock_timestamp())")
        .bind(&acct_b)
        .execute(&pool)
        .await
        .unwrap();
    let wh_foreign = chess2gm_api::billing::webhook_verify::VerifiedPolarWebhook {
        webhook_id: "wh-foreign-order".into(),
        timestamp_secs: now_secs,
        event_type: "order.refunded".into(),
        event_timestamp: ts_str.clone(),
        data: json!({
            "id": "ord-c-1",
            "customer_id": "cust-c",
            "metadata": { "account_id": acct_c },
            "subscription_id": "sub-b-active",
            "amount": 1200,
            "refunded_amount": 1200,
            "currency": "usd",
            "status": "refunded"
        }),
    };
    assert!(
        chess2gm_api::billing::inbox::ingest_and_process(&pool, &wh_foreign, b"{}")
            .await
            .is_err(),
        "order referencing foreign account's subscription must not link or revoke it"
    );
    let sub_b_status: String = sqlx::query_scalar(
        "SELECT status FROM c2gm.polar_subscriptions WHERE polar_subscription_id = 'sub-b-active'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(sub_b_status, "ACTIVE");

    sqlx::query("INSERT INTO c2gm.billing_checkouts(checkout_id, account_id, plan_key, idempotency_key, polar_checkout_id, state, expires_at) VALUES('chk-exp-1', $1, 'pro_monthly', 'ik-chk-exp', 'pchk-exp-1', 'EXPIRED', clock_timestamp() + interval '1 hour')")
        .bind(&acct_b)
        .execute(&pool)
        .await
        .unwrap();
    let wh_late_open = chess2gm_api::billing::webhook_verify::VerifiedPolarWebhook {
        webhook_id: "wh-late-open".into(),
        timestamp_secs: now_secs,
        event_type: "checkout.created".into(),
        event_timestamp: ts_str,
        data: json!({
            "id": "pchk-exp-1",
            "status": "open"
        }),
    };
    chess2gm_api::billing::inbox::ingest_and_process(&pool, &wh_late_open, b"{}")
        .await
        .unwrap();
    let chk_state: String = sqlx::query_scalar(
        "SELECT state FROM c2gm.billing_checkouts WHERE checkout_id = 'chk-exp-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(chk_state, "EXPIRED");

    drop_db(pool, &db_name).await;
}
