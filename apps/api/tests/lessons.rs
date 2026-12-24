use std::path::PathBuf;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, TrustedProxies,
    allocation::engine::{
        AllocationEvidenceRow, AllocationGoal, AllocationSettings, SKILLS, allocate,
    },
    billing::entitlements::recompute_account_entitlement,
    lessons::LessonFile,
    router,
    storage::{
        Repository, StorageError,
        exposures::is_unseen,
        lessons::{import_lesson_file, import_lesson_path},
        migrate,
    },
};
use chess2gm_contracts::exercise::ExerciseRights;
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, Row, postgres::PgPoolOptions};
use tower::ServiceExt;

const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const FORK_ROOT_FEN: &str = "r3k3/8/8/3N4/8/8/8/6K1 w - - 0 1";
const PRACTICE_FEN: &str = "6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1";

async fn isolated_db(prefix: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    let db = format!("{prefix}_{:08x}", u32::from_le_bytes(b));
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db}")))
        .execute(&admin)
        .await
        .unwrap();
    let base = url.split('?').next().unwrap_or(&url);
    let prefix_url = base.rsplit_once('/').map(|(p, _)| p).unwrap_or(base);
    let pool = PgPoolOptions::new()
        .max_connections(6)
        .connect(&format!("{prefix_url}/{db}"))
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

async fn grant_pro(pool: &PgPool, principal_id: &str, account_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.account_principals(principal_id, account_id, role) VALUES($1, $2, 'PRIMARY') ON CONFLICT DO NOTHING")
        .bind(principal_id)
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at) VALUES($1, $2, 'PRO', 'test', clock_timestamp() + interval '30 days')")
        .bind(format!("grant-{account_id}"))
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    recompute_account_entitlement(&mut tx, account_id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[allow(clippy::too_many_arguments)]
async fn seed_question_item(
    pool: &PgPool,
    item_id: &str,
    pos_id: &str,
    ev_id: &str,
    fen: &str,
    pool_name: &str,
    skill: &str,
    theme: &str,
    owner: Option<&str>,
    default_policy: &str,
) {
    let pkey = position_key(fen).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id, position_key) VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', $4, $5) ON CONFLICT DO NOTHING")
        .bind(pos_id)
        .bind(fen)
        .bind(json!({"startFen": fen, "moves": [], "completeness": "PARTIAL"}))
        .bind(owner)
        .bind(&pkey)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag) VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC') ON CONFLICT DO NOTHING")
        .bind(item_id)
        .bind(pool_name)
        .bind(owner)
        .execute(pool)
        .await
        .unwrap();
    let truth = json!({
        "kind": "KEYED_ANSWER",
        "answer": { "type": "BAND", "band": "EQUAL" },
        "verification": {
            "verificationId": format!("ver-{ev_id}"),
            "manifestSha256": VERIFY_SHA,
            "depth": null,
            "marginCp": null,
            "readings": []
        },
        "explanation": "Back-rank mate threat neutralised cleanly."
    });
    let prompt = json!({
        "question": "Assess this position",
        "closedAnswer": {"type": "BAND", "options": []},
        "reasons": [],
        "freeTextReason": false
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES($1, $2, $3, 'VALIDATED', $4, $5, 1, $6, $7, 'DECISION', 'KEYED_ANSWER', $8, 'SINGLE', 'CLOSED_ANSWER', 2, 'SAME_THEME', false, 'QUESTION', $9)",
    )
    .bind(ev_id)
    .bind(pos_id)
    .bind(truth)
    .bind(VERIFY_SHA)
    .bind(item_id)
    .bind(skill)
    .bind(theme)
    .bind(default_policy)
    .bind(prompt)
    .execute(pool)
    .await
    .unwrap();
}

fn question_snapshot(run_id: &str, pos_id: &str, root_fen: &str, answer: &str) -> String {
    json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": pos_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": root_fen,
        "drill": "QUESTION",
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": root_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 0, "input": "ROOT"
            }
        },
        "history": { "startFen": root_fen, "moves": [], "completeness": "PARTIAL" },
        "elapsedMs": 1500,
        "candidateIds": [],
        "committedNodeId": null,
        "question": null,
        "response": { "kind": "CLOSED_ANSWER", "answer": { "type": "BAND", "band": answer } },
        "reasonChoiceId": null,
        "freeTextReason": null
    })
    .to_string()
}

async fn req(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"));
    let payload = if let Some(v) = body {
        b = b.header(header::CONTENT_TYPE, "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    let resp = app.clone().oneshot(b.body(payload).unwrap()).await.unwrap();
    let st = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn lessons_import_isolation_exposures_attempts_and_routing() {
    let (pool, db_name) = isolated_db("lessons_t029").await;
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();
    let guest = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &guest.principal_id, "acct-lesson-pro").await;

    // 1. Seed a shared TRAINING item for embedded practice and an extra benchmark item.
    seed_question_item(
        &pool,
        "item-tr-fork",
        "pos-tr-fork",
        "ev-tr-fork",
        PRACTICE_FEN,
        "TRAINING",
        "TACTICS",
        "fork",
        None,
        "STAGED",
    )
    .await;
    let bench_fen = "4k3/8/8/8/8/8/3Q4/4K3 w - - 0 1";
    seed_question_item(
        &pool,
        "item-bench-1",
        "pos-bench-1",
        "ev-bench-1",
        bench_fen,
        "BENCHMARK",
        "TACTICS",
        "fork",
        None,
        "DEFERRED",
    )
    .await;

    // 2. Import seed curriculum lesson directory via `import_lesson_path` and verify idempotency.
    let seed_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/lessons");
    let first = import_lesson_path(&pool, &seed_dir).await.unwrap();
    assert_eq!(first.len(), 1);
    assert!(first[0].created);
    assert_eq!(first[0].theme, "fork");
    assert_eq!(first[0].teaching_positions, 4); // root + 3 plies in fork-basics.json

    let second = import_lesson_path(&pool, &seed_dir).await.unwrap();
    assert_eq!(second.len(), 1);
    assert!(!second[0].created);
    assert_eq!(second[0].lesson_version_id, first[0].lesson_version_id);

    // 3. Bidirectional pool isolation:
    // (a) A BENCHMARK item colliding with a lesson teaching position is rejected by guard_pool_separation().
    let pkey_fork = position_key(FORK_ROOT_FEN).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key) VALUES('pos-collide-b', $1, $2, '{}'::jsonb, 'SYNTHETIC', $3)")
        .bind(FORK_ROOT_FEN)
        .bind(json!({"startFen": FORK_ROOT_FEN, "moves": [], "completeness": "PARTIAL"}))
        .bind(&pkey_fork)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id, pool, source, rights_tag) VALUES('item-collide-b', 'BENCHMARK', '{}'::jsonb, 'SYNTHETIC')")
        .execute(&pool)
        .await
        .unwrap();
    let bench_collide = sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES('ev-collide-b', 'pos-collide-b', '{\"kind\":\"CLOSED_ANSWER\",\"accepted\":[\"EQUAL\"],\"explanation\":\"x\"}'::jsonb, 'VALIDATED', $1, 'item-collide-b', 1, 'TACTICS', 'fork', 'DECISION', 'KEYED_ANSWER', 'DEFERRED', 'SINGLE', 'CLOSED_ANSWER', 2, 'SAME_THEME', false, 'QUESTION', '{\"question\":\"q\",\"closedAnswer\":{\"type\":\"BAND\"},\"reasons\":[],\"freeTextReason\":false}'::jsonb)",
    )
    .bind(VERIFY_SHA)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        bench_collide
            .as_database_error()
            .and_then(|d| d.code())
            .as_deref(),
        Some("23514"),
        "BENCHMARK must not reuse a lesson position: {bench_collide}"
    );

    // (b) A lesson importing a board colliding with an existing BENCHMARK position is rejected!
    let mut bad_lesson: LessonFile =
        serde_json::from_str(&std::fs::read_to_string(seed_dir.join("fork-basics.json")).unwrap())
            .unwrap();
    bad_lesson.lesson_id = "les-collide".into();
    bad_lesson.theme = "pin".into();
    bad_lesson.boards[0].root_fen = bench_fen.into();
    bad_lesson.boards[0].lines.clear();
    let err = import_lesson_file(&pool, &bad_lesson).await.unwrap_err();
    assert!(
        matches!(err, StorageError::Invalid("POOL_POSITION_DISJOINT")),
        "Lesson board colliding with benchmark must fail POOL_POSITION_DISJOINT, got {err:?}"
    );

    // (c) Attaching a BENCHMARK exercise as a lesson practice item is also rejected!
    let mut bad_practice: LessonFile =
        serde_json::from_str(&std::fs::read_to_string(seed_dir.join("fork-basics.json")).unwrap())
            .unwrap();
    bad_practice.lesson_id = "les-bad-practice".into();
    bad_practice.theme = "skewer".into();
    bad_practice.boards[0].root_fen = "4k3/8/8/8/8/8/2Q5/4K3 w - - 0 1".into();
    bad_practice.boards[0].lines.clear();
    bad_practice.practice_items = vec![chess2gm_api::lessons::LessonPracticeItemSpec {
        ordinal: 1,
        item_id: None,
        exercise_version_id: Some("ev-bench-1".into()),
        label: Some("Must fail".into()),
    }];
    let err_p = import_lesson_file(&pool, &bad_practice).await.unwrap_err();
    assert!(
        matches!(
            err_p,
            StorageError::Invalid("POOL_POSITION_DISJOINT" | "INVALID_LESSON_PRACTICE_ITEM")
        ),
        "Benchmark item in lesson practice items must be rejected, got {err_p:?}"
    );

    // (d) Attaching a private (user-owned) TRAINING item as a lesson practice item is also rejected!
    seed_question_item(
        &pool,
        "item-priv-1",
        "pos-priv-1",
        "ev-priv-1",
        "4k3/8/8/8/8/8/1Q6/4K3 w - - 0 1",
        "TRAINING",
        "TACTICS",
        "fork",
        Some(&guest.principal_id),
        "STAGED",
    )
    .await;
    bad_practice.practice_items = vec![chess2gm_api::lessons::LessonPracticeItemSpec {
        ordinal: 1,
        item_id: None,
        exercise_version_id: Some("ev-priv-1".into()),
        label: Some("Private item".into()),
    }];
    let err_priv = import_lesson_file(&pool, &bad_practice).await.unwrap_err();
    assert!(
        matches!(
            err_priv,
            StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM")
        ),
        "Private item in shared lesson practice items must be rejected, got {err_priv:?}"
    );

    // 4. Create a PUBLISHED lesson for theme "pin" with an embedded PRACTICE_ITEM (even BEFORE attaching "fork" or let's attach "ev-tr-fork" to v2 of "fork"!).
    let mut fork_v2: LessonFile =
        serde_json::from_str(&std::fs::read_to_string(seed_dir.join("fork-basics.json")).unwrap())
            .unwrap();
    fork_v2.rights_tag = ExerciseRights::Synthetic;
    fork_v2.practice_items = vec![chess2gm_api::lessons::LessonPracticeItemSpec {
        ordinal: 1,
        item_id: None,
        exercise_version_id: Some("ev-tr-fork".into()),
        label: Some("Check knight fork defense".into()),
    }];
    let imp_v2 = import_lesson_file(&pool, &fork_v2).await.unwrap();
    assert!(imp_v2.created);
    assert_eq!(imp_v2.version_number, 2);

    // 5. Before viewing the lesson, verify plan routing recommends `fork` once weak non-lesson FIRST_EXPOSURE errors >= minSample (5)!
    seed_question_item(
        &pool,
        "item-slot-ok",
        "pos-slot-ok",
        "ev-slot-ok",
        "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
        "TRAINING",
        "ENDGAME",
        "rook_endgame",
        None,
        "STAGED",
    )
    .await;
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        trusted_proxies: TrustedProxies::default(),
        audit_engine_verified: true,
        ..AppState::default()
    });
    let weak_fens = [
        "6k1/5ppp/8/8/8/8/1P6/4R1K1 w - - 0 1",
        "6k1/5ppp/8/8/8/8/2P5/4R1K1 w - - 0 1",
        "6k1/5ppp/8/8/8/8/3P4/4R1K1 w - - 0 1",
        "6k1/5ppp/8/8/8/8/4P3/4R1K1 w - - 0 1",
        "6k1/5ppp/8/8/8/8/6P1/4R1K1 w - - 0 1",
    ];
    for (i, fen_norm) in weak_fens.iter().enumerate() {
        let pid = format!("pos-weak-{i}");
        let iid = format!("item-weak-{i}");
        let evid = format!("ev-weak-{i}");
        seed_question_item(
            &pool,
            &iid,
            &pid,
            &evid,
            fen_norm,
            "TRAINING",
            "TACTICS",
            "fork",
            None,
            "IMMEDIATE",
        )
        .await;
        let (st_r, run_r) = req(
            &app,
            Method::POST,
            "/api/runs",
            &guest.secret,
            Some(json!({
                "commandKey": format!("weak-run-{i}"),
                "positionId": pid,
                "exerciseVersionId": evid,
                "mode": "STANDARD",
                "drill": "QUESTION",
                "linkedRunId": null
            })),
        )
        .await;
        assert_eq!(st_r, StatusCode::CREATED, "{run_r}");
        let rid = run_r["runId"].as_str().unwrap();
        let snap_w = question_snapshot(rid, &pid, fen_norm, "WHITE_BETTER");
        let (st_s, sub_s) = req(
            &app,
            Method::POST,
            &format!("/api/runs/{rid}/submissions"),
            &guest.secret,
            Some(json!({
                "submissionId": format!("sub-weak-{i}"),
                "idempotencyKey": format!("sub-weak-k-{i}"),
                "expectedPreviousSubmissionId": null,
                "snapshot": snap_w,
            })),
        )
        .await;
        assert_eq!(st_s, StatusCode::OK, "{sub_s}");
    }

    // POST /api/plans recommends the `fork` lesson before it is viewed!
    let (st_plan1, plan1) = req(
        &app,
        Method::POST,
        "/api/plans",
        &guest.secret,
        Some(json!({"commandKey": "plan-rec-1", "minutes": 9})),
    )
    .await;
    assert_eq!(st_plan1, StatusCode::CREATED, "{plan1}");
    let recs = plan1["recommendedLessons"].as_array().unwrap();
    assert_eq!(recs.len(), 1, "expected fork recommendation: {plan1}");
    assert_eq!(recs[0]["theme"], "fork");
    assert_eq!(recs[0]["reason"], "WEAK_THEME_FIRST_EXPOSURE");
    assert_eq!(recs[0]["sampleSize"], 5);

    // 6. GET /api/lessons/fork records `LESSON` exposures for board & line AND `LESSON_VIEW` activity!
    let (st_get, lesson_view) = req(
        &app,
        Method::GET,
        "/api/lessons/fork?durationMs=12000",
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_get, StatusCode::OK, "{lesson_view}");
    assert_eq!(lesson_view["lessonVersionId"], imp_v2.lesson_version_id);
    assert!(lesson_view["exposuresRecorded"].as_u64().unwrap() >= 4);

    // Verify all 4 positions from `fork-basics.json` (root + d5c7 + e8d7 + c7a8) are now seen!
    let line_last_fen = chess2gm_domain::replay(&chess2gm_contracts::ReplayRequest {
        root_fen: FORK_ROOT_FEN.into(),
        moves: vec!["d5c7".into(), "e8d7".into(), "c7a8".into()],
    })
    .unwrap()
    .legal_fens
    .pop()
    .unwrap();
    let mut tx_ex = pool.begin().await.unwrap();
    assert!(
        !is_unseen(&mut tx_ex, &guest.principal_id, Some(&pkey_fork))
            .await
            .unwrap()
    );
    assert!(
        !is_unseen(
            &mut tx_ex,
            &guest.principal_id,
            Some(&position_key(&line_last_fen).unwrap())
        )
        .await
        .unwrap()
    );
    tx_ex.commit().await.unwrap();

    // Verify LESSON_VIEW activity event was logged.
    let lv_row = sqlx::query(
        "SELECT kind, theme::text AS theme, duration_ms
         FROM c2gm.activity_events
         WHERE principal_id = $1 AND kind = 'LESSON_VIEW'",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(lv_row.get::<String, _>("theme"), "fork");
    assert_eq!(lv_row.get::<i32, _>("duration_ms"), 12000);

    // Subsequent plan suppresses `fork` recommendation inside 7-day cooldown!
    let (st_plan2, plan2) = req(
        &app,
        Method::POST,
        "/api/plans",
        &guest.secret,
        Some(json!({"commandKey": "plan-rec-2", "minutes": 9})),
    )
    .await;
    assert_eq!(st_plan2, StatusCode::CREATED, "{plan2}");
    assert!(
        plan2["recommendedLessons"].as_array().unwrap().is_empty(),
        "recently viewed lesson should respect 7-day cooldown: {plan2}"
    );

    // 7. Start an embedded lesson practice run via HTTP: forces LESSON_ATTEMPT, IMMEDIATE, countsTowardMastery = false!
    let lv_id = &imp_v2.lesson_version_id;
    let (st_run, run_body) = req(
        &app,
        Method::POST,
        &format!("/api/lessons/{lv_id}/items/1/run"),
        &guest.secret,
        Some(json!({"commandKey": "les-run-1", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st_run, StatusCode::CREATED, "{run_body}");
    assert_eq!(run_body["runContext"]["purpose"], "LESSON_ATTEMPT");
    assert_eq!(run_body["runContext"]["effectiveReviewPolicy"], "IMMEDIATE");
    assert_eq!(run_body["runContext"]["countsTowardMastery"], false);

    // Replay with identical commandKey returns identical run; mismatched command fails 409.
    let (st_run_dup, run_dup) = req(
        &app,
        Method::POST,
        &format!("/api/lessons/{lv_id}/items/1/run"),
        &guest.secret,
        Some(json!({"commandKey": "les-run-1", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st_run_dup, StatusCode::CREATED);
    assert_eq!(run_dup["runId"], run_body["runId"]);

    let (st_run_conflict, _) = req(
        &app,
        Method::POST,
        &format!("/api/lessons/{lv_id}/items/1/run"),
        &guest.secret,
        Some(json!({"commandKey": "les-run-1", "mode": "GUIDED"})),
    )
    .await;
    assert_eq!(st_run_conflict, StatusCode::CONFLICT);

    // Submit the lesson practice run immediately; verify IMMEDIATE resolution + counts_toward_mastery = false!
    let les_run_id = run_body["runId"].as_str().unwrap();
    let snap = question_snapshot(les_run_id, "pos-tr-fork", PRACTICE_FEN, "EQUAL");
    let (st_sub, sub_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{les_run_id}/submissions"),
        &guest.secret,
        Some(json!({
            "submissionId": "sub-les-1",
            "idempotencyKey": "sub-les-key-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": snap,
        })),
    )
    .await;
    assert_eq!(st_sub, StatusCode::OK, "{sub_body}");

    let counts: bool = sqlx::query_scalar(
        "SELECT counts_toward_mastery FROM c2gm.outcome_records WHERE run_id = $1",
    )
    .bind(les_run_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        !counts,
        "LESSON_ATTEMPT outcomes never count toward mastery"
    );

    // Verify Allocation engine explicitly ignores `LESSON_ATTEMPT` rows!
    let mut base_rows = vec![AllocationEvidenceRow {
        skill: "ENDGAME".into(),
        depth: "DECISION".into(),
        purpose: "PRACTICE".into(),
        decision_full: 1,
        decision_partial: 1,
        decision_not_yet: 2,
        justification_full: 1,
        justification_partial: 0,
        justification_not_yet: 1,
    }];
    let alloc_without = allocate(
        &base_rows,
        &[],
        None::<&AllocationGoal>,
        &AllocationSettings::default(),
    );
    base_rows.push(AllocationEvidenceRow {
        skill: SKILLS[0].into(), // TACTICS
        depth: "DECISION".into(),
        purpose: "LESSON_ATTEMPT".into(),
        decision_full: 0,
        decision_partial: 0,
        decision_not_yet: 100,
        justification_full: 0,
        justification_partial: 0,
        justification_not_yet: 100,
    });
    let alloc_with = allocate(
        &base_rows,
        &[],
        None::<&AllocationGoal>,
        &AllocationSettings::default(),
    );
    assert!(
        (alloc_without.skill_shares["TACTICS"].share - alloc_with.skill_shares["TACTICS"].share)
            .abs()
            < 1e-12,
        "allocation must ignore LESSON_ATTEMPT error counts"
    );

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn lesson_import_resolves_item_id_idempotently_and_bumps_on_v3() {
    let (pool, db_name) = isolated_db("lessons_item_id").await;
    let fen = "6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1";
    let pkey = position_key(fen).unwrap();

    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key) VALUES('pos-res-1', $1, $2, '{}'::jsonb, 'SYNTHETIC', $3)")
        .bind(fen)
        .bind(json!({"startFen": fen, "moves": [], "completeness": "PARTIAL"}))
        .bind(&pkey)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id, pool, source, rights_tag) VALUES('item-res-1', 'TRAINING', '{}'::jsonb, 'SYNTHETIC')")
        .execute(&pool)
        .await
        .unwrap();

    let insert_ver = |ver_id: String, ver_num: i64, status: String| {
        let pool = pool.clone();
        async move {
            let truth = json!({
                "kind": "KEYED_ANSWER",
                "answer": { "type": "BAND", "band": "EQUAL" },
                "verification": { "verificationId": format!("v-{ver_id}"), "manifestSha256": VERIFY_SHA, "depth": null, "marginCp": null, "readings": [] },
                "explanation": "x"
            });
            let prompt = json!({
                "question": "Assess",
                "closedAnswer": {"type": "BAND", "options": []},
                "reasons": [],
                "freeTextReason": false
            });
            sqlx::query(
                "INSERT INTO c2gm.exercise_versions(
                   exercise_version_id, position_id, rubric, status, verification_sha256,
                   item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
                   interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
                 ) VALUES($1, 'pos-res-1', $2, $3, $4, 'item-res-1', $5, 'TACTICS', 'pin', 'DECISION', 'KEYED_ANSWER', 'STAGED', 'SINGLE', 'CLOSED_ANSWER', 2, 'SAME_THEME', false, 'QUESTION', $6)",
            )
            .bind(ver_id)
            .bind(truth)
            .bind(status)
            .bind(VERIFY_SHA)
            .bind(ver_num)
            .bind(prompt)
            .execute(&pool)
            .await
            .unwrap();
        }
    };

    let tmp_dir = std::env::temp_dir().join(format!("c2gm-lesson-itemid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let lesson_path = tmp_dir.join("pin.json");
    std::fs::write(
        &lesson_path,
        json!({
            "lessonId": "les-pin-1",
            "theme": "pin",
            "skill": "TACTICS",
            "title": "Absolute Pins",
            "rightsTag": "SYNTHETIC",
            "sections": [{ "heading": "Concept", "body": "Pinned pieces cannot move." }],
            "boards": [{
                "ordinal": 0,
                "rootFen": "4k3/4r3/8/8/8/8/4R3/4K3 w - - 0 1",
                "lines": [],
                "caption": "Rook pins rook to king."
            }],
            "practiceItems": [{ "ordinal": 1, "itemId": "item-res-1", "label": "Practice pin" }]
        })
        .to_string(),
    )
    .unwrap();

    // Missing VALIDATED version (only DRAFT v1) must fail cleanly without creating a lesson row.
    insert_ver("item-res-1-v1".into(), 1, "DRAFT".into()).await;
    assert!(matches!(
        import_lesson_path(&pool, &lesson_path).await,
        Err(StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM"))
    ));
    let lesson_count: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.lessons")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(lesson_count, 0);

    // Promote to v2 VALIDATED -> imports lesson v1 linked to item-res-1-v2.
    insert_ver("item-res-1-v2".into(), 2, "VALIDATED".into()).await;
    let first = import_lesson_path(&pool, &lesson_path).await.unwrap();
    assert_eq!(first.len(), 1);
    assert!(first[0].created);
    assert_eq!(first[0].version_number, 1);

    // Re-importing unchanged lesson with item still at v2 is a no-op.
    let second = import_lesson_path(&pool, &lesson_path).await.unwrap();
    assert!(!second[0].created);
    assert_eq!(second[0].lesson_version_id, first[0].lesson_version_id);

    // Bump item to v3 VALIDATED -> re-importing creates immutable lesson v2 pointing to v3!
    insert_ver("item-res-1-v3".into(), 3, "VALIDATED".into()).await;
    let third = import_lesson_path(&pool, &lesson_path).await.unwrap();
    assert!(third[0].created);
    assert_eq!(third[0].version_number, 2);
    assert_ne!(third[0].lesson_version_id, first[0].lesson_version_id);

    let v1_ev: String = sqlx::query_scalar(
        "SELECT exercise_version_id::text FROM c2gm.lesson_positions WHERE lesson_version_id = $1 AND role = 'PRACTICE_ITEM'",
    )
    .bind(&first[0].lesson_version_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let v2_ev: String = sqlx::query_scalar(
        "SELECT exercise_version_id::text FROM c2gm.lesson_positions WHERE lesson_version_id = $1 AND role = 'PRACTICE_ITEM'",
    )
    .bind(&third[0].lesson_version_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(v1_ev, "item-res-1-v2", "old lesson version stays immutable");
    assert_eq!(v2_ev, "item-res-1-v3", "new lesson version links to -v3");

    // Mixed itemId + exerciseVersionId resolving to the same exercise_version_id is rejected.
    let mixed_dup_lesson: LessonFile = serde_json::from_value(json!({
        "lessonId": "les-mixed-dup",
        "theme": "pin",
        "skill": "TACTICS",
        "title": "Mixed Duplicate",
        "rightsTag": "SYNTHETIC",
        "sections": [{ "heading": "Concept", "body": "Duplicate check." }],
        "boards": [{
            "ordinal": 0,
            "rootFen": "4k3/4r3/8/8/8/8/4R3/4K3 w - - 0 1",
            "lines": [],
            "caption": "Board."
        }],
        "practiceItems": [
            { "ordinal": 1, "itemId": "item-res-1", "label": "Via itemId" },
            { "ordinal": 2, "exerciseVersionId": "item-res-1-v3", "label": "Via versionId" }
        ]
    }))
    .unwrap();
    assert!(matches!(
        import_lesson_file(&pool, &mixed_dup_lesson).await,
        Err(StorageError::Invalid("DUPLICATE_LESSON_PRACTICE_ITEM"))
    ));

    // Newer DRAFT v4 supersedes VALIDATED v3 in current_exercise_versions -> itemId import rejects.
    insert_ver("item-res-1-v4".into(), 4, "DRAFT".into()).await;
    assert!(matches!(
        import_lesson_path(&pool, &lesson_path).await,
        Err(StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM"))
    ));

    // Pure exerciseVersionId lesson keeps content_sha256 bit-identical to LessonFile::content_digest().
    let explicit_lesson: LessonFile = serde_json::from_value(json!({
        "lessonId": "les-explicit-1",
        "theme": "skewer",
        "skill": "TACTICS",
        "title": "Explicit Version Pin",
        "rightsTag": "SYNTHETIC",
        "sections": [{ "heading": "Concept", "body": "Pinned pieces cannot move." }],
        "boards": [{
            "ordinal": 0,
            "rootFen": "4k3/3r4/8/8/8/8/3R4/4K3 w - - 0 1",
            "lines": [],
            "caption": "Explicit board."
        }],
        "practiceItems": [{ "ordinal": 1, "exerciseVersionId": "item-res-1-v3", "label": "Pinned" }]
    }))
    .unwrap();
    let expected_digest = explicit_lesson.content_digest().unwrap();
    let imp_explicit = import_lesson_file(&pool, &explicit_lesson).await.unwrap();
    assert!(imp_explicit.created);
    let stored_digest: String = sqlx::query_scalar(
        "SELECT content_sha256 FROM c2gm.lesson_versions WHERE lesson_version_id = $1",
    )
    .bind(&imp_explicit.lesson_version_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored_digest, expected_digest);

    let _ = std::fs::remove_dir_all(&tmp_dir);
    drop_db(pool, &db_name).await;
}
