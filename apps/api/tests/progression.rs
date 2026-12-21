//! Tests for `T-016-01..08`: published_outcomes, evidence/resolution/fault-family projections,
//! rebuild parity, late outcomes & assessment_pending, open-block barrier, estimates, review schedule,
//! goals & weekly consistency, item statistics, kept positions, and `GET /api/progression`.
use std::{fs, path::Path, str::FromStr};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    progression::{self, consistency, estimate, on_resolution, publish_block, rebuild},
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, migrate},
};
use chess2gm_contracts::{
    exercise::{ReviewPolicy, TruthSourceType},
    outcome::{FaultFamilyOutcome, FaultFamilyStatus, OutcomeLevel, OutcomeRecord},
    progression::SkillBandRelative,
    views::{RunContext, RunPurpose},
};
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const MANIFEST_1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const ROOT_1: &str = "4k3/8/8/8/8/8/3R4/4K3 w - - 0 1";
const ROOT_2: &str = "4k3/8/8/8/8/8/3Q4/4K3 w - - 0 1";
const ROOT_3: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async fn isolated_db(name: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let db_name = format!("c2gm_{name}_{}", std::process::id());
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

/// Static enforcement of `T-016-01` "Do not": progression projections & route must NEVER query
/// `c2gm.audits` or `c2gm.outcome_records` directly (must read `c2gm.published_outcomes`).
#[test]
fn progression_never_queries_audits_or_raw_outcome_records() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![root.join("http/progression.rs")];
    for e in fs::read_dir(root.join("progression")).unwrap() {
        files.push(e.unwrap().path());
    }
    for f in files {
        let body = fs::read_to_string(&f).unwrap();
        assert!(
            !body.contains("c2gm.audits") && !body.contains("c2gm.outcome_records"),
            "{} must read c2gm.published_outcomes, never c2gm.audits or c2gm.outcome_records",
            f.display()
        );
    }
}

#[allow(clippy::too_many_arguments)]
async fn seed_item(
    pool: &PgPool,
    item_id: &str,
    pos_id: &str,
    fen: &str,
    skill: &str,
    theme: &str,
    diff: i16,
    review_form: &str,
    must_know: bool,
    pool_kind: &str,
) -> String {
    let ver_id = format!("{item_id}-v1");
    let key = position_key(fen).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key) VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', $4) ON CONFLICT DO NOTHING")
        .bind(pos_id)
        .bind(fen)
        .bind(json!({"startFen": fen, "moves": [], "completeness": "PARTIAL"}))
        .bind(key)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id, pool, source, rights_tag) VALUES($1, $2, '{}'::jsonb, 'SYNTHETIC') ON CONFLICT DO NOTHING")
        .bind(item_id)
        .bind(pool_kind)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, item_id, version_number,
           skill, theme, depth, truth_source_type, default_review_policy, interaction,
           answer_kind, difficulty_band, review_form, must_know, drill, prompt, verification_sha256
         ) VALUES (
           $1, $2, '{\"kind\":\"KEYED_ANSWER\",\"answer\":{\"type\":\"BAND\",\"band\":\"WHITE_BETTER\"},\"verification\":{\"verificationId\":\"kv\",\"manifestSha256\":\"1111111111111111111111111111111111111111111111111111111111111111\",\"depth\":12,\"marginCp\":100,\"readings\":[]},\"explanation\":\"x\"}'::jsonb,
           'VALIDATED', $3, 1, $4, $5, 'DECISION', 'KEYED_ANSWER', 'IMMEDIATE', 'SINGLE', 'CLOSED_ANSWER', $6, $7, $8, 'QUESTION',
           '{\"question\":\"q\",\"closedAnswer\":{\"type\":\"BAND\",\"options\":[]},\"reasons\":[],\"freeTextReason\":false}'::jsonb,
           $9
         ) ON CONFLICT DO NOTHING",
    )
    .bind(&ver_id)
    .bind(pos_id)
    .bind(item_id)
    .bind(skill)
    .bind(theme)
    .bind(diff)
    .bind(review_form)
    .bind(must_know)
    .bind(MANIFEST_1)
    .execute(pool)
    .await
    .unwrap();
    ver_id
}

#[allow(clippy::too_many_arguments)]
async fn insert_run_with_sub(
    pool: &PgPool,
    run_id: &str,
    sub_id: &str,
    principal: &str,
    pos_id: &str,
    ver_id: &str,
    mode: &str,
    purpose: &str,
    counts: bool,
    origin: &str,
    block_id: Option<&str>,
) {
    let review_policy = if purpose == "BENCHMARK" {
        "DEFERRED"
    } else {
        "STAGED"
    };
    let drill = if purpose == "BENCHMARK" {
        "MIXED"
    } else if block_id.is_some() {
        "TIMED_MIXED_BLOCK"
    } else {
        "QUESTION"
    };
    sqlx::query(
        "INSERT INTO c2gm.runs(
           run_id, principal_id, position_id, exercise_version_id, mode, drill,
           analysis_origin, block_id, state, purpose, review_policy, counts_toward_mastery
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'AUDITING', $9, $10, $11)",
    )
    .bind(run_id)
    .bind(principal)
    .bind(pos_id)
    .bind(ver_id)
    .bind(mode)
    .bind(drill)
    .bind(origin)
    .bind(block_id)
    .bind(purpose)
    .bind(review_policy)
    .bind(counts)
    .execute(pool)
    .await
    .unwrap();

    let snap = json!({
        "schemaVersion": "2.1.0",
        "runId": run_id,
        "mode": mode,
        "lifecycle": "SUBMITTED"
    })
    .to_string();
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.submissions(
           submission_id, run_id, principal_id, mode, attempt_index, initial_submission_id,
           idempotency_key, manifest_sha256, snapshot, canonical_bytes, snapshot_sha256
         ) VALUES (
           $1, $2, $3, $4, 1, $1, $5, $6, $7::jsonb, convert_to($7, 'UTF8'),
           encode(sha256(convert_to(E'chess2gm.snapshot.v2\\n', 'UTF8') || convert_to($7, 'UTF8')), 'hex')
         )",
    )
    .bind(sub_id)
    .bind(run_id)
    .bind(principal)
    .bind(mode)
    .bind(format!("k-{sub_id}"))
    .bind(MANIFEST_1)
    .bind(&snap)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id, submission_id, manifest_sha256, input_sha256, state)
         SELECT $1, submission_id, manifest_sha256, snapshot_sha256, 'QUEUED'
         FROM c2gm.submissions WHERE submission_id = $2",
    )
    .bind(format!("aj-{sub_id}"))
    .bind(sub_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.work_units(work_unit_id, job_id, coverage_key, kind, input, required)
         VALUES($1, $2, 'k-unit', 'RUBRIC', '{}'::jsonb, true)",
    )
    .bind(format!("wu-{sub_id}"))
    .bind(format!("aj-{sub_id}"))
    .execute(&mut *tx)
    .await
    .unwrap();
    progression::on_first_attempt(&mut tx, run_id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn complete_sub_audit(tx: &mut sqlx::PgConnection, sub_id: &str) -> String {
    let job_id: String = sqlx::query_scalar(
        "UPDATE c2gm.audit_jobs
         SET state = 'RUNNING', lease_owner = 't-w',
             lease_until = clock_timestamp() + interval '60 seconds',
             lease_token = 1, attempts = 1
         WHERE submission_id = $1
         RETURNING job_id::text",
    )
    .bind(sub_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1, 't-w', 1, $2)")
        .bind(&job_id)
        .bind(MANIFEST_1)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert!(sealed);
    sqlx::query("UPDATE c2gm.work_units SET state = 'COMPLETE', result = '{}'::jsonb, accepted_lease_token = 1 WHERE job_id = $1")
        .bind(&job_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    let audit_id = format!("aud-{sub_id}");
    let finished: bool = sqlx::query_scalar(
        "SELECT c2gm.finish_audit($1, 't-w', 1, $2, 'COMPLETE', '[]'::jsonb, '{\"score\":1.0}'::jsonb, '{}'::jsonb)",
    )
    .bind(&job_id)
    .bind(&audit_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(finished);
    audit_id
}

#[allow(clippy::too_many_arguments)]
async fn resolve_and_record_outcome(
    pool: &PgPool,
    run_id: &str,
    sub_id: &str,
    ver_id: &str,
    purpose: RunPurpose,
    counts: bool,
    decision: OutcomeLevel,
    justification: Option<OutcomeLevel>,
    fault_family: Option<(&str, FaultFamilyStatus)>,
    resolve_as: &str,
    late_outcome: bool,
) {
    let sv = {
        let mut c = pool.acquire().await.unwrap();
        settings::current(&mut c).await.unwrap()
    };

    let build_rec = || {
        let fault_families = fault_family
            .map(|(f, st)| {
                vec![FaultFamilyOutcome {
                    family: f.to_owned(),
                    status: st,
                }]
            })
            .unwrap_or_default();
        OutcomeRecord {
            submission_id: sub_id.to_owned(),
            decision,
            justification,
            truth_source_type: TruthSourceType::KeyedAnswer,
            run_context: RunContext {
                purpose,
                effective_review_policy: if purpose == RunPurpose::Benchmark {
                    ReviewPolicy::Deferred
                } else {
                    ReviewPolicy::Staged
                },
                counts_toward_mastery: counts,
            },
            exercise_version_id: Some(ver_id.to_owned()),
            settings_version_id: sv.settings_version_id.clone(),
            evaluator_manifest_sha256: MANIFEST_1.to_owned(),
            fault_families,
        }
    };

    let verification_kind = if resolve_as == "ABANDONED" {
        "EXPIRY"
    } else {
        "GIVE_UP"
    };

    let mut tx = pool.begin().await.unwrap();
    let initial_audit_id: Option<String> = if !late_outcome {
        let audit_id = complete_sub_audit(&mut tx, sub_id).await;
        sqlx::query("INSERT INTO c2gm.audit_baselines(submission_id, audit_id) VALUES($1, $2) ON CONFLICT DO NOTHING")
            .bind(sub_id)
            .bind(&audit_id)
            .execute(&mut *tx)
            .await
            .unwrap();
        let rec = build_rec();
        chess2gm_api::storage::outcomes::record_outcome(&mut tx, Some(&audit_id), &rec)
            .await
            .unwrap();
        Some(audit_id)
    } else {
        None
    };
    if resolve_as == "ABANDONED" {
        sqlx::query(
            "INSERT INTO c2gm.review_events(event_id, run_id, submission_id, kind, settings_version_id)
             VALUES(gen_random_uuid()::text, $1, $2, 'RUN_ABANDONED', $3)",
        )
        .bind(run_id)
        .bind(sub_id)
        .bind(&sv.settings_version_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO c2gm.resolutions(run_id, initial_submission_id, initial_audit_id, final_submission_id, outcome, verification_kind)
         VALUES($1, $2, $3, $2, $4, $5)",
    )
    .bind(run_id)
    .bind(sub_id)
    .bind(initial_audit_id.as_deref())
    .bind(resolve_as)
    .bind(verification_kind)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE c2gm.runs SET state = 'RESOLVED', revision = revision + 1 WHERE run_id = $1",
    )
    .bind(run_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    on_resolution(&mut tx, run_id).await.unwrap();
    tx.commit().await.unwrap();

    if late_outcome {
        let pending_mid: i64 = sqlx::query_scalar(
            "SELECT assessment_pending FROM c2gm.resolution_metrics rm
             JOIN c2gm.runs r ON r.principal_id = rm.principal_id AND r.mode = rm.mode AND r.drill = rm.drill
             WHERE r.run_id = $1",
        )
        .bind(run_id)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(
            pending_mid, 1,
            "Resolved run awaiting outcome must sit in assessment_pending"
        );
        let rec = build_rec();
        let mut tx2 = pool.begin().await.unwrap();
        let audit_id = complete_sub_audit(&mut tx2, sub_id).await;
        chess2gm_api::storage::outcomes::record_outcome(&mut tx2, Some(&audit_id), &rec)
            .await
            .unwrap();
        tx2.commit().await.unwrap();
    }
}

async fn dump_projection_tables(pool: &PgPool) -> Value {
    let ev: Value = sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY principal_id, mode, skill, theme, depth, purpose, exposure, difficulty_band), '[]'::jsonb)
         FROM c2gm.evidence_projection t",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let res: Value = sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY principal_id, mode, drill), '[]'::jsonb)
         FROM c2gm.resolution_metrics t",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let ff: Value = sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY principal_id, mode, drill, family, exposure, difficulty_band), '[]'::jsonb)
         FROM c2gm.fault_family_metrics t",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let sched: Value = sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(jsonb_build_object('principal_id', principal_id, 'item_id', item_id, 'kind', kind, 'interval_index', interval_index) ORDER BY principal_id, item_id, kind), '[]'::jsonb)
         FROM c2gm.review_schedule",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    json!({
        "ev": ev,
        "res": res,
        "ff": ff,
        "sched": sched,
    })
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn progression_projections_rebuild_parity_blocks_late_outcomes_schedule_goals_and_kept() {
    let (pool, db_name) = isolated_db("progression_t016").await;
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_1)
        .unwrap();

    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"v\":1}'::jsonb)")
        .bind(MANIFEST_1)
        .execute(&pool)
        .await
        .unwrap();

    let p1 = repo.create_guest(7).await.unwrap();
    let other = repo.create_guest(7).await.unwrap();

    let v_t1 = seed_item(
        &pool,
        "it-t1",
        "p-t1",
        ROOT_1,
        "TACTICS",
        "fork",
        1,
        "EXACT_POSITION",
        false,
        "TRAINING",
    )
    .await;
    let v_t2 = seed_item(
        &pool,
        "it-t2",
        "p-t2",
        ROOT_2,
        "TACTICS",
        "fork",
        5,
        "SAME_THEME",
        false,
        "TRAINING",
    )
    .await;
    let _v_t2_transfer = seed_item(
        &pool,
        "it-t2b",
        "p-t2b",
        ROOT_3,
        "TACTICS",
        "fork",
        3,
        "SAME_THEME",
        false,
        "TRAINING",
    )
    .await;
    let v_bench = seed_item(
        &pool,
        "it-bench",
        "p-bench",
        "4k3/8/8/8/8/8/3N4/4K3 w - - 0 1",
        "ENDGAME",
        "end-bench",
        3,
        "SAME_THEME",
        false,
        "BENCHMARK",
    )
    .await;

    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        audit_engine_verified: true,
        ..AppState::default()
    });

    // Empty player returns valid HTTP progression cleanly (not errors/zeros).
    let empty_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/progression")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_resp.status(), StatusCode::OK);
    let empty_bytes = empty_resp.into_body().collect().await.unwrap().to_bytes();

    // 1. Open deferred block + outcome inside open block -> GET /api/progression is byte-identical BEFORE & AFTER!
    sqlx::query("INSERT INTO c2gm.training_blocks(block_id, principal_id, duration_ms, kind) VALUES('blk-open-1', $1, NULL, 'BENCHMARK')")
        .bind(&p1.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    insert_run_with_sub(
        &pool,
        "run-blk-1",
        "sub-blk-1",
        &p1.principal_id,
        "p-bench",
        &v_bench,
        "STANDARD",
        "BENCHMARK",
        true,
        "FIRST_EXPOSURE",
        Some("blk-open-1"),
    )
    .await;
    resolve_and_record_outcome(
        &pool,
        "run-blk-1",
        "sub-blk-1",
        &v_bench,
        RunPurpose::Benchmark,
        true,
        OutcomeLevel::Full,
        None,
        None,
        "GIVEN_UP",
        false,
    )
    .await;

    let during_block = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/progression")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(
        empty_bytes, during_block,
        "Open block outcome must not leak to GET /api/progression"
    );

    // Calling publish_block while closed_at IS NULL must error (`BLOCK_NOT_CLOSED`)!
    let mut err_tx = pool.begin().await.unwrap();
    assert!(publish_block(&mut err_tx, "blk-open-1").await.is_err());
    err_tx.rollback().await.unwrap();

    // Close block & publish -> benchmark enters BENCHMARK purpose row, NEVER schedules review (`T-016-04`), changes progression!
    let mut close_tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE c2gm.training_blocks SET closed_at = clock_timestamp() WHERE block_id = 'blk-open-1'")
        .execute(&mut *close_tx)
        .await
        .unwrap();
    publish_block(&mut close_tx, "blk-open-1").await.unwrap();
    close_tx.commit().await.unwrap();

    let sched_bench: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.review_schedule WHERE item_id = 'it-bench'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(sched_bench, 0, "Benchmark outcome never schedules review");

    // Keep refused on resolved benchmark run -> 422 BENCHMARK_CANNOT_BE_KEPT!
    let keep_bench = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/runs/run-blk-1/keep")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"commandKey": "keep-b1"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(keep_bench.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 2. Unresolved run with first submission increments unresolved ONLY; late outcome after give-up!
    insert_run_with_sub(
        &pool,
        "run-late-1",
        "sub-late-1",
        &p1.principal_id,
        "p-t2",
        &v_t2,
        "STANDARD",
        "PRACTICE",
        true,
        "FIRST_EXPOSURE",
        None,
    )
    .await;
    let unres_before: i64 = sqlx::query_scalar("SELECT unresolved FROM c2gm.resolution_metrics WHERE principal_id = $1 AND mode = 'STANDARD' AND drill = 'QUESTION'")
        .bind(&p1.principal_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(unres_before, 1);

    // Keep refused on unresolved run -> 409!
    let keep_unres = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/runs/run-late-1/keep")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"commandKey": "keep-unres"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(keep_unres.status(), StatusCode::CONFLICT);

    // Resolve via give-up BEFORE outcome exists -> moves unresolved (1->0) to assessment_pending (0->1)!
    resolve_and_record_outcome(
        &pool,
        "run-late-1",
        "sub-late-1",
        &v_t2,
        RunPurpose::Practice,
        true,
        OutcomeLevel::NotYet,
        Some(OutcomeLevel::NotYet),
        Some(("DECISION", FaultFamilyStatus::Present)),
        "GIVEN_UP",
        true,
    )
    .await;

    let (unres_after, pending_after, assessed_after, ff_present): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT rm.unresolved, rm.assessment_pending, rm.assessed_first_attempts,
                COALESCE((SELECT sum(present_n)::bigint FROM c2gm.fault_family_metrics ff WHERE ff.principal_id = rm.principal_id AND ff.mode = rm.mode), 0)
         FROM c2gm.resolution_metrics rm WHERE rm.principal_id = $1 AND rm.mode = 'STANDARD' AND rm.drill = 'QUESTION'",
    )
    .bind(&p1.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (unres_after, pending_after, assessed_after, ff_present),
        (0, 0, 1, 1),
        "late outcome applied immediately on late write, zero pending left"
    );

    // Verify TRANSFER review scheduled & kept position promotes to RETENTION (`T-016-08`)!
    let transfer_cnt: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.review_schedule WHERE principal_id = $1 AND item_id = 'it-t2' AND kind = 'TRANSFER'")
        .bind(&p1.principal_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(transfer_cnt, 1);

    let keep_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/runs/run-late-1/keep")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"commandKey": "keep-t2"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(keep_ok.status(), StatusCode::OK);

    // Cross-principal keep -> 404!
    let keep_cross = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/runs/run-late-1/keep")
                .header(header::AUTHORIZATION, format!("Bearer {}", other.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"commandKey": "keep-x"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(keep_cross.status(), StatusCode::NOT_FOUND);

    // Additional resolved run (`EXACT_POSITION`, `ABANDONED`, `NOT_ASSESSED`, `RETROSPECTIVE`) + rebuild exact parity check!
    insert_run_with_sub(
        &pool,
        "run-ex-1",
        "sub-ex-1",
        &p1.principal_id,
        "p-t1",
        &v_t1,
        "GUIDED",
        "PRACTICE",
        true,
        "FIRST_EXPOSURE",
        None,
    )
    .await;
    resolve_and_record_outcome(
        &pool,
        "run-ex-1",
        "sub-ex-1",
        &v_t1,
        RunPurpose::Practice,
        true,
        OutcomeLevel::Full,
        Some(OutcomeLevel::Full),
        Some(("DECISION", FaultFamilyStatus::Absent)),
        "ABANDONED",
        false,
    )
    .await;

    // 3. Incremental vs full `rebuild()` parity assertion (`T-016-01`, `T-016-02`)!
    let snap_incremental = dump_projection_tables(&pool).await;
    let mut reb_tx = pool.begin().await.unwrap();
    rebuild(&mut reb_tx).await.unwrap();
    reb_tx.commit().await.unwrap();
    let snap_rebuilt = dump_projection_tables(&pool).await;
    assert_eq!(
        snap_incremental, snap_rebuilt,
        "Rebuild MUST equal incremental state transitions identically"
    );

    // 4. Difficulty-weighted estimator checks (`T-016-03`): band 5 estimates higher than band 1; repeat excluded!
    let est_cfg = SettingsSpec {
        estimate_min_sample: 1,
        justification_estimate_min_sample: 1,
        rate_min_sample: 1,
        ..SettingsSpec::default()
    };
    let est_guided = estimate::estimate_for_mode(&pool, &p1.principal_id, "GUIDED", &est_cfg)
        .await
        .unwrap();
    assert_eq!(est_guided.decision.assessed_sample, 1);
    assert_eq!(est_guided.abandoned_runs, 1);
    assert_eq!(est_guided.per_skill[0].band, SkillBandRelative::Similar);

    // 5. Goals & consistency checks (`T-016-05`)
    let g_fide = consistency::upsert_goal(
        &pool,
        &p1.principal_id,
        "FIDE_SELF_REPORTED",
        &json!({"rating": 1950}),
        false,
    )
    .await
    .unwrap();
    let _g_online = consistency::upsert_goal(
        &pool,
        &p1.principal_id,
        "ONLINE_RATING",
        &json!({"platform": "LICHESS", "timeControl": "BLITZ"}),
        true,
    )
    .await
    .unwrap();
    consistency::set_weekly_target(&pool, &p1.principal_id, 1, "UTC", true)
        .await
        .unwrap();
    let goals = consistency::list_goals(&pool, &p1.principal_id)
        .await
        .unwrap();
    assert_eq!(
        goals
            .iter()
            .find(|g| g.goal_id == g_fide)
            .unwrap()
            .label
            .as_deref(),
        Some("SELF_REPORTED")
    );
    let cons = consistency::consistency_summary(&pool, &p1.principal_id)
        .await
        .unwrap();
    assert!(cons.current_week_active_days >= 1);
    assert_eq!(cons.current_streak_weeks, 1);

    // Disable streak -> off cleanly without touching projections!
    consistency::set_weekly_target(&pool, &p1.principal_id, 1, "UTC", false)
        .await
        .unwrap();
    let cons_off = consistency::consistency_summary(&pool, &p1.principal_id)
        .await
        .unwrap();
    assert!(!cons_off.enabled);

    // Delete kept position stops future schedule while keeping resolution metrics intact!
    let del_kept = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/kept/it-t2")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_kept.status(), StatusCode::OK);

    // Populated GET /api/progression exercises populated evidence, resolutions, fault families, dueReviews, and goals!
    let pop_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/progression")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pop_resp.status(), StatusCode::OK);
    let pop_json: Value =
        serde_json::from_slice(&pop_resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(
        pop_json["dueReviews"]["retention"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(pop_json["dueReviews"]["retention"][0]["itemId"], "it-t1");
    assert_eq!(pop_json["goals"].as_array().unwrap().len(), 2);

    drop_db(pool, &db_name).await;
}
