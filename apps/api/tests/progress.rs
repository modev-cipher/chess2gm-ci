use std::collections::BTreeSet;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, TrustedProxies, router,
    settings::{self, GameAnalysisConfig, SettingsSpec},
    storage::{Repository, benchmarks::build_forms, migrate},
};
use chess2gm_contracts::progress::ProgressSummaryResponse;
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;

const MANIFEST_1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

async fn isolated_db(prefix: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    let suffix = format!("{:08x}", rand_u32());
    let db = format!("{prefix}_{suffix}");
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db}")))
        .execute(&admin)
        .await
        .unwrap();
    let db_url = replace_db(&url, &db);
    let pool = PgPoolOptions::new()
        .max_connections(6)
        .connect(&db_url)
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    (pool, db)
}

async fn drop_db(pool: PgPool, db: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE {db} WITH (FORCE)")))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
}

fn replace_db(url: &str, name: &str) -> String {
    let base = url.split('?').next().unwrap_or(url);
    let prefix = base.rsplit_once('/').map(|(p, _)| p).unwrap_or(base);
    format!("{prefix}/{name}")
}

fn rand_u32() -> u32 {
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    u32::from_le_bytes(b)
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn progress_summary_unmerged_verdicts_config_separation_and_open_block_isolation() {
    let (pool, db_name) = isolated_db("progress_t034").await;
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_1)
        .unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{\"v\":1}'::jsonb)")
        .bind(MANIFEST_1)
        .execute(&pool)
        .await
        .unwrap();

    let p1 = repo.create_guest(30).await.unwrap();
    let ga_cfg = GameAnalysisConfig::default();
    let cfg_ver = ga_cfg.config_version(MANIFEST_1);
    let spec = SettingsSpec {
        baseline_rule: Some(json!({
            "ruleVersion": "bl-v1",
            "windowDays": 90,
            "minGames": 2,
            "recentGames": 5
        })),
        game_analysis: Some(serde_json::to_value(&ga_cfg).unwrap()),
        reliable_change_criteria: Some(json!({
            "version": "rc-test-v1",
            "rateMinSample": 10,
            "rateConfidenceZ": 1.96,
            "rateMinEffect": 0.0,
            "relativeBaseFloor": 0.10,
            "relativeMinSample": 10,
            "ratingMinGames": 2,
            "ratingUncertaintyMultiple": 1.96,
            "ratingDefaultUncertainty": 30.0,
            "ratingMaxUncertainty": 150.0
        })),
        ..Default::default()
    };
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(
        &mut conn,
        &spec,
        "Configure reliable change and baseline for T-034 test",
    )
    .await
    .unwrap();
    drop(conn);

    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        trusted_proxies: TrustedProxies::default(),
        audit_engine_verified: true,
        ..AppState::default()
    });

    // 1. Empty account returns valid honest empty states and NO merged field (`T-034-02`).
    let empty_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/progress/summary")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_resp.status(), StatusCode::OK);
    let empty_bytes = empty_resp.into_body().collect().await.unwrap().to_bytes();
    let parsed_empty: ProgressSummaryResponse = serde_json::from_slice(&empty_bytes).unwrap();
    let raw_empty: Value = serde_json::from_slice(&empty_bytes).unwrap();
    let top_keys: BTreeSet<&str> = raw_empty
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        top_keys,
        BTreeSet::from([
            "projectionVersion",
            "reliableChangeVersion",
            "realGames",
            "benchmarks",
            "training",
            "timeSpent"
        ]),
        "Parts must stay cleanly separate with no merged summary field"
    );
    assert_eq!(
        parsed_empty.real_games[0].reason.as_deref(),
        Some("NO_BASELINE")
    );
    assert_eq!(
        parsed_empty.benchmarks[0].reason.as_deref(),
        Some("NO_BASELINE")
    );
    assert!(
        parsed_empty.benchmarks[0]
            .labels
            .contains(&"positions not shown before on chess2gm".to_owned())
    );
    let training_json = serde_json::to_string(&parsed_empty.training).unwrap();
    assert!(training_json.contains("Practice activity and short-term performance only"));
    assert!(!training_json.contains("IMPROVED"));

    // 2. Real games baseline + post-baseline window under matching config_version -> rating IMPROVED, middlegame IMPROVED!
    sqlx::query("INSERT INTO c2gm.import_jobs(import_id, principal_id, platform, username, idempotency_key, state, max_games, counts) VALUES('imp-1', $1, 'LICHESS', 'gm_user', 'k-imp-1', 'COMPLETE', 50, '{\"stored\":4}'::jsonb)")
        .bind(&p1.principal_id)
        .execute(&pool)
        .await
        .unwrap();

    let start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    for (n, (idx, rating, days_ago, mg_exact, mg_moves)) in [
        ("g1", 1500, 10, 4, 20),
        ("g2", 1500, 9, 4, 20),
        ("g3", 1720, 2, 19, 20),
        ("g4", 1720, 1, 19, 20),
    ]
    .into_iter()
    .enumerate()
    {
        sqlx::query(
            "INSERT INTO c2gm.source_games(
               source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
               player_color, player_rating, opponent_rating, time_control, game_result,
               variant, played_at, content_sha256
             ) VALUES($1, $2, 'LICHESS', $3, $4, '[\"e2e4\",\"e7e5\"]'::jsonb, 'w', $5, 1500, '300+0', '1-0', 'STANDARD', clock_timestamp() - make_interval(days => $6), $7)",
        )
        .bind(idx)
        .bind(&p1.principal_id)
        .bind(format!("ext-{idx}"))
        .bind(start_fen)
        .bind(rating)
        .bind(days_ago)
        .bind(format!("{:064x}", n + 1))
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
            "totalPlayerMoves": mg_moves,
            "moveQualityByPhase": {
                "opening": { "moves": 0, "exact": 0, "smallLoss": 0, "mistake": 0, "blunder": 0, "mateBandEvents": 0 },
                "middlegame": { "moves": mg_moves, "exact": mg_exact, "smallLoss": 0, "mistake": 0, "blunder": 0, "mateBandEvents": 0 },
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

    // Seed baseline strictly covering g1..g2 (`played_at` between 11 and 8 days ago), so g3..g4 are post-baseline!
    sqlx::query(
        "INSERT INTO c2gm.game_baselines(
           baseline_id, principal_id, time_control_class, handle, platform, rule_version,
           period_start, period_end, game_count, config_version, figures
         ) VALUES(
           'gbl-fixed', $1, 'BLITZ', 'gm_user', 'LICHESS', 'bl-v1',
           clock_timestamp() - interval '11 days',
           clock_timestamp() - interval '8 days',
           2, $2,
           $3
         )",
    )
    .bind(&p1.principal_id)
    .bind(&cfg_ver)
    .bind(json!({
        "totalPlayerMoves": 40,
        "openingExactRate": null,
        "openingMoves": 0,
        "middlegameExactRate": 0.20,
        "middlegameMoves": 40,
        "endgameExactRate": null,
        "endgameMoves": 0,
        "conversionOpportunities": 0,
        "conversionsHeld": 0,
        "latestRating": 1500,
        "earliestRatingInPeriod": 1500
    }))
    .execute(&pool)
    .await
    .unwrap();

    // Wait — seed an OPEN benchmark block with a resolved run & activity event, and confirm `GET /api/progress/summary` is byte-identical BEFORE & AFTER (`T-034-02`)!
    let summary_before_open_bytes = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/progress/summary")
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

    let summary_before: ProgressSummaryResponse =
        serde_json::from_slice(&summary_before_open_bytes).unwrap();
    let mg_area = summary_before
        .real_games
        .iter()
        .find(|a| a.area == "MIDDLEGAME_EXACT")
        .unwrap();
    assert_eq!(
        mg_area.verdict,
        chess2gm_contracts::progress::ReliableChangeVerdict::Improved
    );
    assert!(mg_area.change.as_ref().unwrap().percentage_points.unwrap() > 70.0);
    let rating_area = summary_before
        .real_games
        .iter()
        .find(|a| a.area == "RATING")
        .unwrap();
    assert_eq!(
        rating_area.verdict,
        chess2gm_contracts::progress::ReliableChangeVerdict::Improved
    );
    assert!(
        rating_area
            .change
            .as_ref()
            .unwrap()
            .relative_percent
            .is_none()
    );

    // Open deferred benchmark block + activity event inside open block!
    let fen = "7k/8/8/8/8/8/4Q3/4K3 w - - 0 1";
    let pkey = position_key(fen).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key) VALUES('p-op', $1, $2, '{}'::jsonb, 'SYNTHETIC', $3)")
        .bind(fen)
        .bind(json!({"startFen": fen, "moves": [], "completeness": "PARTIAL"}))
        .bind(&pkey)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id, pool, source, rights_tag) VALUES('it-op', 'BENCHMARK', '{}'::jsonb, 'SYNTHETIC')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES('ev-op', 'p-op', '{\"kind\":\"RUBRIC\",\"key\":{\"accepted\":[\"e2e7\"],\"explanation\":\"x\"}}'::jsonb, 'VALIDATED', $1, 'it-op', 1, 'TACTICS', 'fork', 'DECISION', 'RUBRIC', 'DEFERRED', 'SINGLE', 'ONE_PLY', 2, 'EXACT_POSITION', true, 'NEXT_MOVE', '{\"question\":\"q\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb)",
    )
    .bind(VERIFY_SHA)
    .execute(&pool)
    .await
    .unwrap();
    let _ = build_forms(&pool, "t034-fam", Some(2), None, true).await;

    sqlx::query("INSERT INTO c2gm.training_blocks(block_id, principal_id, duration_ms, kind) VALUES('blk-op-sum', $1, NULL, 'BENCHMARK')")
        .bind(&p1.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.runs(run_id, principal_id, position_id, exercise_version_id, mode, drill, analysis_origin, block_id, purpose, review_policy, counts_toward_mastery) VALUES('r-op-sum', $1, 'p-op', 'ev-op', 'STANDARD', 'NEXT_MOVE', 'FIRST_EXPOSURE', 'blk-op-sum', 'BENCHMARK', 'DEFERRED', true)")
        .bind(&p1.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    let op_snap = json!({
        "schemaVersion": "2.1.0",
        "runId": "r-op-sum",
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED"
    })
    .to_string();
    let mut tx_op = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.submissions(submission_id, run_id, principal_id, mode, attempt_index, initial_submission_id, idempotency_key, manifest_sha256, snapshot, canonical_bytes, snapshot_sha256)
         VALUES('s-op-sum', 'r-op-sum', $1, 'STANDARD', 1, 's-op-sum', 'k-op-sum', $2, $3::jsonb, convert_to($3, 'UTF8'), encode(sha256(convert_to(E'chess2gm.snapshot.v2\\n', 'UTF8') || convert_to($3, 'UTF8')), 'hex'))",
    )
    .bind(&p1.principal_id)
    .bind(MANIFEST_1)
    .bind(&op_snap)
    .execute(&mut *tx_op)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id, submission_id, manifest_sha256, input_sha256, state)
         SELECT 'j-op-sum', submission_id, manifest_sha256, snapshot_sha256, 'FAILED'
         FROM c2gm.submissions WHERE submission_id='s-op-sum'",
    )
    .execute(&mut *tx_op)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.resolutions(run_id, initial_submission_id, initial_audit_id, final_submission_id, outcome, verification_kind, final_audit_id, challenge_ids)
         VALUES('r-op-sum', 's-op-sum', NULL, 's-op-sum', 'CLOSED_NOT_ASSESSED', 'REVIEW_POLICY', NULL, '[]'::jsonb)",
    )
    .execute(&mut *tx_op)
    .await
    .unwrap();
    tx_op.commit().await.unwrap();
    sqlx::query("INSERT INTO c2gm.activity_events(event_id, principal_id, kind, purpose, skill, theme, depth, run_id, exercise_version_id, settings_version_id, started_at, duration_ms, capped) VALUES('ae-op-1', $1, 'ITEM_ATTEMPT', 'BENCHMARK', 'TACTICS', 'fork', 'DECISION', 'r-op-sum', 'ev-op', $2, clock_timestamp(), 42000, false)")
        .bind(&p1.principal_id)
        .bind("foundation-provisional-3")
        .execute(&pool)
        .await
        .unwrap();

    let summary_during_open_bytes = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/progress/summary")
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
        summary_before_open_bytes, summary_during_open_bytes,
        "GET /api/progress/summary must be byte-identical while deferred benchmark block is open"
    );

    // 3. Test comparable vs incomparable benchmark results!
    sqlx::query("UPDATE c2gm.training_blocks SET closed_at=clock_timestamp(), abandoned=false WHERE block_id='blk-op-sum'")
        .execute(&pool)
        .await
        .unwrap();
    // Seed a synthetic pair of benchmark_forms + benchmark_sessions + benchmark_results (STANDARD vs STANDARD, plus GUIDED incomparable).
    for (fid, pos, q) in [
        ("bf-1", "bp-1", POS_F1),
        ("bf-2", "bp-2", POS_F2),
        ("bf-3", "bp-3", POS_F3),
    ] {
        let pk = position_key(q).unwrap();
        sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key) VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', $4)")
            .bind(pos).bind(q).bind(json!({"startFen":q,"moves":[],"completeness":"PARTIAL"})).bind(&pk).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.items(item_id, pool, source, rights_tag) VALUES($1, 'BENCHMARK', '{}'::jsonb, 'SYNTHETIC')")
            .bind(pos).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,verification_sha256,item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt) VALUES($1,$2,'{\"kind\":\"RUBRIC\",\"key\":{\"accepted\":[\"e1f1\"],\"explanation\":\"x\"}}'::jsonb,'VALIDATED',$3,$4,1,'TACTICS','fork','DECISION','RUBRIC','DEFERRED','SINGLE','ONE_PLY',2,'EXACT_POSITION',true,'NEXT_MOVE','{\"question\":\"q\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb)")
            .bind(format!("{pos}-v1")).bind(pos).bind(VERIFY_SHA).bind(pos).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.benchmark_forms(form_id, form_family, skill_mix, difficulty_band) VALUES($1, 'fam', '{\"TACTICS\":1}'::jsonb, 2)")
            .bind(fid).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.benchmark_form_items(form_id, item_id, exercise_version_id, ordinal) VALUES($1, $2, $3, 1)")
            .bind(fid).bind(pos).bind(format!("{pos}-v1")).execute(&pool).await.unwrap();
    }
    for (bid, fid, rid, kind, mode, score) in [
        ("blk-res-1", "bf-1", "res-1", "BASELINE", "STANDARD", 2.0),
        ("blk-res-2", "bf-2", "res-2", "RETEST", "STANDARD", 18.0),
        ("blk-res-3", "bf-3", "res-3", "RETEST", "GUIDED", 19.0),
    ] {
        sqlx::query("INSERT INTO c2gm.training_blocks(block_id, principal_id, duration_ms, kind, closed_at) VALUES($1, $2, NULL, 'BENCHMARK', clock_timestamp())")
            .bind(bid).bind(&p1.principal_id).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.benchmark_sessions(block_id, principal_id, form_id, conditions) VALUES($1, $2, $3, $4)")
            .bind(bid).bind(&p1.principal_id).bind(fid).bind(json!({"mode":mode,"timeLimits":null,"deviceClass":"DESKTOP"})).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.benchmark_results(result_id, principal_id, block_id, form_id, kind, conditions, figures, served_members) VALUES($1, $2, $3, $4, $5, $6, $7, 20)")
            .bind(rid).bind(&p1.principal_id).bind(bid).bind(fid).bind(kind)
            .bind(json!({"mode":mode,"timeLimits":null,"deviceClass":"DESKTOP"}))
            .bind(json!({
                "totalItems": 20, "assessed": 20, "unassessed": 0, "repeatExposure": 0,
                "score": score, "maxScore": 20.0, "accuracy": score / 20.0,
                "perSkill": { "TACTICS": { "assessed": 20, "score": score } }
            }))
            .execute(&pool).await.unwrap();
    }

    let after_bench = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/progress/summary")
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
    let parsed_after: ProgressSummaryResponse = serde_json::from_slice(&after_bench).unwrap();
    assert_eq!(parsed_after.time_spent.len(), 1);
    assert_eq!(parsed_after.time_spent[0].total_ms, 42_000);
    let std_bench = parsed_after
        .benchmarks
        .iter()
        .find(|b| b.area == "OVERALL" && b.conditions["mode"] == "STANDARD")
        .unwrap();
    assert_eq!(
        std_bench.verdict,
        chess2gm_contracts::progress::ReliableChangeVerdict::Improved
    );
    let guided_bench = parsed_after
        .benchmarks
        .iter()
        .find(|b| b.area == "OVERALL" && b.conditions["mode"] == "GUIDED")
        .unwrap();
    assert_eq!(
        guided_bench.verdict,
        chess2gm_contracts::progress::ReliableChangeVerdict::NotEnoughData
    );
    assert_eq!(guided_bench.reason.as_deref(), Some("NO_COMPARABLE_RETEST"));

    drop_db(pool, &db_name).await;
}

const POS_F1: &str = "7k/8/8/8/8/8/P3Q3/4K3 w - - 0 1";
const POS_F2: &str = "7k/8/8/8/8/8/1P2Q3/4K3 w - - 0 1";
const POS_F3: &str = "7k/8/8/8/8/8/2P1Q3/4K3 w - - 0 1";
