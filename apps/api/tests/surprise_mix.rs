//! PostgreSQL & HTTP integration tests for surprise-mix practice, level API, projection trigger,
//! hiding guarantees, FIND_THE_WIN/STAGED grading, guest claim continuity, export, and erasure.
use std::{
    collections::{BTreeSet, HashSet},
    str::FromStr,
};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    billing::entitlements::recompute_account_entitlement,
    erasure::{initiate_account_erasure, process_pending_erasures},
    export::{create_export_job, get_export_one_time},
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, migrate},
};
use chess2gm_contracts::ReplayRequest;
use chess2gm_domain::replay;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, Row, postgres::PgConnectOptions};
use tower::ServiceExt;

#[path = "support/scope.rs"]
mod scope;

const MANIFEST: &str = "b363dd9c92d345da9be85f7b1df27bf984d28692a14ac93a4e084bcdcf87d108";

const FORBIDDEN_START_KEYS: &[&str] = &[
    "theme",
    "skill",
    "band",
    "difficultyBand",
    "depth",
    "role",
    "requestedRole",
    "servedRole",
    "level",
    "fallback",
    "bag",
    "bagNumber",
    "slot",
    "positionKind",
];

fn fen_for(idx: u8) -> (String, String) {
    assert!(idx < 128, "fen_for supports 0..128 distinct FENs");
    let files = [
        (idx & (1 << 0)) != 0,
        (idx & (1 << 1)) != 0,
        (idx & (1 << 2)) != 0,
        false, // d-file stays open so d1d8 and d1d2 are always legal
        (idx & (1 << 3)) != 0,
        (idx & (1 << 4)) != 0,
        (idx & (1 << 5)) != 0,
        (idx & (1 << 6)) != 0,
    ];
    let mut rank2 = String::new();
    let mut empty = 0u8;
    for occupied in files {
        if occupied {
            if empty > 0 {
                rank2.push((b'0' + empty) as char);
                empty = 0;
            }
            rank2.push('P');
        } else {
            empty += 1;
        }
    }
    if empty > 0 {
        rank2.push((b'0' + empty) as char);
    }
    let board = format!("6k1/5ppp/8/8/8/8/{rank2}/3R2K1");
    (format!("{board} w - - 0 1"), format!("{board} w - -"))
}

struct ItemSeed<'a> {
    id: &'a str,
    fen_idx: u8,
    pool: &'a str,
    owner: Option<&'a str>,
    rights: &'a str,
    pos_rights: &'a str,
    access: &'a str,
    position_kind: &'a str,
    theme: &'a str,
    depth: &'a str,
    band: i16,
    drill: &'a str,
    policy: &'a str,
    interaction: &'a str,
    answer_kind: &'a str,
    status: &'a str,
    prompt: Value,
    version_number: i64,
    version_suffix: &'a str,
}

impl<'a> ItemSeed<'a> {
    fn eligible(id: &'a str, fen_idx: u8) -> Self {
        Self {
            id,
            fen_idx,
            pool: "TRAINING",
            owner: None,
            rights: "SYNTHETIC",
            pos_rights: "SYNTHETIC",
            access: "FREE",
            position_kind: "STANDARD",
            theme: "back-rank-mate",
            depth: "FLUENCY",
            band: 3,
            drill: "NEXT_MOVE",
            policy: "IMMEDIATE",
            interaction: "SINGLE",
            answer_kind: "ONE_PLY",
            status: "VALIDATED",
            prompt: json!({
                "question": null,
                "closedAnswer": null,
                "reasons": [],
                "freeTextReason": false
            }),
            version_number: 1,
            version_suffix: "v1",
        }
    }
}

async fn seed_item(pool: &PgPool, seed: &ItemSeed<'_>) -> (String, String, String) {
    let (fen, key) = fen_for(seed.fen_idx);
    let pos_id = format!("{}-pos", seed.id);
    let ev_id = format!("{}-{}", seed.id, seed.version_suffix);
    let source_id = if seed.access == "PRO" {
        "book-test-source"
    } else {
        "c2gm-own-test"
    };
    let history = json!({
        "startFen": fen,
        "moves": [],
        "completeness": "PARTIAL"
    });
    let rubric = json!({
        "kind": "PREPARED_SOLUTION",
        "move": "d1d8",
        "keyReply": null,
        "verification": {
            "verificationId": format!("kv-{ev_id}"),
            "manifestSha256": MANIFEST,
            "depth": 20,
            "marginCp": 100,
            "readings": []
        },
        "explanation": "Rd8# is checkmate."
    });

    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, owner_principal_id, root_fen, history, provenance, rights_status, position_key)
         VALUES ($1, $2, $3, $4, '{\"kind\":\"COMPOSED\"}'::jsonb, $5, $6)
         ON CONFLICT (position_id) DO NOTHING",
    )
    .bind(&pos_id)
    .bind(seed.owner)
    .bind(&fen)
    .bind(&history)
    .bind(seed.pos_rights)
    .bind(&key)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag, access_tier, position_kind)
         VALUES ($1, $2, $3, jsonb_build_object('sourceId', $4::text), $5, $6, $7)
         ON CONFLICT (item_id) DO NOTHING",
    )
    .bind(seed.id)
    .bind(seed.pool)
    .bind(seed.owner)
    .bind(source_id)
    .bind(seed.rights)
    .bind(seed.access)
    .bind(seed.position_kind)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type,
           default_review_policy, interaction, answer_kind, difficulty_band,
           review_form, must_know, drill, prompt
         ) VALUES (
           $1, $2, $3, $4, $5,
           $6, $7, 'TACTICS', $8, $9, 'PREPARED_SOLUTION',
           $10, $11, $12, $13,
           'SAME_THEME', false, $14, $15
         )",
    )
    .bind(&ev_id)
    .bind(&pos_id)
    .bind(&rubric)
    .bind(seed.status)
    .bind((seed.status == "VALIDATED").then_some(MANIFEST))
    .bind(seed.id)
    .bind(seed.version_number)
    .bind(seed.theme)
    .bind(seed.depth)
    .bind(seed.policy)
    .bind(seed.interaction)
    .bind(seed.answer_kind)
    .bind(seed.band)
    .bind(seed.drill)
    .bind(&seed.prompt)
    .execute(pool)
    .await
    .unwrap();

    (seed.id.to_owned(), pos_id, ev_id)
}

async fn isolated(name: &str) -> (Router, PgPool, Repository) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let drop_ddl: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(drop_ddl))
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

    let pool = PgPool::connect_with(PgConnectOptions::from_str(&url).unwrap().database(name))
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"v\":1}')",
    )
    .bind(MANIFEST)
    .execute(&pool)
    .await
    .unwrap();
    let repo = Repository::new(pool.clone(), 4, 8, 64).unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        audit_engine_verified: true,
        ..AppState::default()
    });
    (app, pool, repo)
}

async fn drop_isolated(pool: PgPool, name: &str) {
    pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let drop_ddl: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(drop_ddl))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

async fn req(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"));
    let payload = match body {
        Some(value) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(payload).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn assert_no_mix_leaks(value: &Value) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                assert!(
                    !FORBIDDEN_START_KEYS.contains(&k.as_str()),
                    "start response leaked forbidden key {k}: {value}"
                );
                assert_no_mix_leaks(v);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_no_mix_leaks(item);
            }
        }
        _ => {}
    }
}

fn one_ply_snapshot(run_id: &str, position_id: &str, root_fen: &str, mv: &str) -> String {
    let next_fen = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: vec![mv.to_owned()],
    })
    .unwrap()
    .last_legal_fen;
    json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": position_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": root_fen,
        "drill": "NEXT_MOVE",
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": root_fen,
                "firstCorruptionPly": null, "corruption": null, "children": ["n1"],
                "enteredAtMs": 0, "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1", "parentId": "root", "ply": 1, "mode": "STANDARD", "move": mv,
                "declaredEval": null, "strictlyLegal": true, "strictFen": next_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 500, "input": "DRAG"
            }
        },
        "history": { "startFen": root_fen, "moves": [], "completeness": "PARTIAL" },
        "elapsedMs": 1200,
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "response": { "kind": "TREE" },
        "reasonChoiceId": null,
        "freeTextReason": null
    })
    .to_string()
}

async fn attach_account(pool: &PgPool, principal_id: &str, account_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES($1)")
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.account_principals(principal_id, account_id, role) VALUES($1,$2,'PRIMARY')",
    )
    .bind(principal_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    recompute_account_entitlement(&mut tx, account_id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn grant_pro(pool: &PgPool, account_id: &str, grant_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES($1,$2,'PRO','test',clock_timestamp() + interval '30 days')",
    )
    .bind(grant_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    recompute_account_entitlement(&mut tx, account_id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn mix_projection_follows_validate_replace_withdraw_delete_and_filters() {
    let (_, pool, _) = isolated("surprise_mix_projection").await;
    sqlx::query("INSERT INTO c2gm.principals(principal_id, kind) VALUES('mix-owner', 'ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();

    // Eligible NEXT_MOVE and FIND_THE_WIN (even STAGED) are included.
    let mut ok = ItemSeed::eligible("mix-ok-1", 0);
    ok.drill = "FIND_THE_WIN";
    ok.policy = "STAGED";
    let (_, _, v1) = seed_item(&pool, &ok).await;
    let row: (String, String) = sqlx::query_as(
        "SELECT exercise_version_id::text, selection_key
         FROM c2gm.mix_items WHERE item_id = 'mix-ok-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.0, v1);
    assert_eq!(row.1.len(), 32);

    // Replace with newer VALIDATED version -> row updates.
    let mut ok_v2 = ItemSeed::eligible("mix-ok-1", 0);
    ok_v2.version_number = 2;
    ok_v2.version_suffix = "v2";
    ok_v2.band = 4;
    let (_, _, v2) = seed_item(&pool, &ok_v2).await;
    let replaced: (String, i16) = sqlx::query_as(
        "SELECT exercise_version_id::text, difficulty_band
         FROM c2gm.mix_items WHERE item_id = 'mix-ok-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(replaced, (v2.clone(), 4));

    // Withdraw via newer DRAFT version -> row disappears.
    let mut withdrawn = ItemSeed::eligible("mix-ok-1", 0);
    withdrawn.version_number = 3;
    withdrawn.version_suffix = "v3";
    withdrawn.status = "DRAFT";
    let (_, _, v3) = seed_item(&pool, &withdrawn).await;
    let count_after_withdraw: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.mix_items WHERE item_id = 'mix-ok-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count_after_withdraw, 0);

    // Deleting the DRAFT version restores v2 in mix_items via AFTER DELETE trigger.
    sqlx::query("DELETE FROM c2gm.exercise_versions WHERE exercise_version_id = $1")
        .bind(&v3)
        .execute(&pool)
        .await
        .unwrap();
    let restored: String = sqlx::query_scalar(
        "SELECT exercise_version_id::text FROM c2gm.mix_items WHERE item_id = 'mix-ok-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(restored, v2);

    // Ineligible items never enter mix_items.
    let mut bad_question = ItemSeed::eligible("mix-bad-q", 1);
    bad_question.prompt =
        json!({"question": "What?", "closedAnswer": null, "reasons": [], "freeTextReason": false});
    seed_item(&pool, &bad_question).await;

    let mut bad_reason = ItemSeed::eligible("mix-bad-r", 2);
    bad_reason.prompt = json!({"question": null, "closedAnswer": null, "reasons": [{"id": "r1", "label": "pin"}], "freeTextReason": false});
    seed_item(&pool, &bad_reason).await;

    let mut bad_free_text = ItemSeed::eligible("mix-bad-ft", 3);
    bad_free_text.prompt =
        json!({"question": null, "closedAnswer": null, "reasons": [], "freeTextReason": true});
    seed_item(&pool, &bad_free_text).await;

    let mut bad_closed = ItemSeed::eligible("mix-bad-ca", 4);
    bad_closed.prompt = json!({
        "question": null,
        "closedAnswer": {"type": "SQUARE", "options": []},
        "reasons": [],
        "freeTextReason": false
    });
    seed_item(&pool, &bad_closed).await;

    let mut bad_drill = ItemSeed::eligible("mix-bad-drill", 5);
    bad_drill.drill = "QUESTION";
    seed_item(&pool, &bad_drill).await;

    let mut bad_kind = ItemSeed::eligible("mix-bad-ak", 6);
    bad_kind.answer_kind = "TREE";
    seed_item(&pool, &bad_kind).await;

    let mut bad_bench = ItemSeed::eligible("mix-bad-bench", 7);
    bad_bench.pool = "BENCHMARK";
    seed_item(&pool, &bad_bench).await;

    let mut bad_rights = ItemSeed::eligible("mix-bad-rights", 8);
    bad_rights.rights = "PENDING";
    seed_item(&pool, &bad_rights).await;

    let mut bad_owned = ItemSeed::eligible("mix-bad-owned", 9);
    bad_owned.owner = Some("mix-owner");
    seed_item(&pool, &bad_owned).await;

    let rows: Vec<(String, bool)> =
        sqlx::query_as("SELECT item_id::text, fits_mix FROM c2gm.mix_items ORDER BY item_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    let fitting: Vec<&str> = rows
        .iter()
        .filter(|(_, fits)| *fits)
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(fitting, vec!["mix-ok-1"]);
    let all_ids: Vec<&str> = rows.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        all_ids,
        vec![
            "mix-bad-ak",
            "mix-bad-ca",
            "mix-bad-drill",
            "mix-bad-ft",
            "mix-bad-q",
            "mix-bad-r",
            "mix-ok-1",
        ]
    );

    drop_isolated(pool, "surprise_mix_projection").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn two_bags_level_change_hiding_and_exhaustion() {
    let (app, pool, repo) = isolated("surprise_mix_bags").await;
    let mut next_fen = 0u8;
    let themes = ["fork", "pin", "skewer", "back-rank-mate"];
    for band in 1..=5i16 {
        for i in 0..8 {
            let id = format!("std-b{band}-{i}");
            let mut seed = ItemSeed::eligible(&id, next_fen);
            next_fen += 1;
            seed.band = band;
            seed.theme = themes[i % themes.len()];
            seed.depth = if band <= 2 { "FLUENCY" } else { "DECISION" };
            if band == 4 && i == 0 {
                seed.drill = "FIND_THE_WIN";
                seed.policy = "STAGED";
            }
            seed_item(&pool, &seed).await;
        }
    }
    for i in 0..10 {
        let id = format!("sound-{i}");
        let mut seed = ItemSeed::eligible(&id, next_fen);
        next_fen += 1;
        seed.position_kind = "NO_TACTIC";
        seed.band = if i < 5 { 3 } else { 4 };
        seed.theme = themes[i % themes.len()];
        seed_item(&pool, &seed).await;
    }

    let guest = repo.create_guest(30).await.unwrap();

    // Default level is MEDIUM with null source.
    let (status, lvl) = req(
        &app,
        Method::GET,
        "/api/practice/level",
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(lvl, json!({"level": "MEDIUM", "source": null}));

    for bad in [
        json!({"commandKey": "lvl-bad-1", "level": "EXPERT"}),
        json!({"commandKey": "lvl-bad-2", "level": "HARD", "extra": true}),
        json!({"level": "HARD"}),
    ] {
        let (status, _) = req(
            &app,
            Method::PUT,
            "/api/practice/level",
            &guest.secret,
            Some(bad),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    // Serve first 20 items: exact bag match, zero metadata leaks, always NEXT_MOVE / IMMEDIATE.
    let mut seen_positions = HashSet::new();
    let mut first_run_id = String::new();
    for slot in 0..20 {
        if slot == 5 {
            // Change level mid-bag: must apply to slot 5 without creating bag 2.
            let (status, put_lvl) = req(
                &app,
                Method::PUT,
                "/api/practice/level",
                &guest.secret,
                Some(json!({"commandKey": "lvl-hard", "level": "HARD"})),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{put_lvl}");
            assert_eq!(put_lvl, json!({"level": "HARD", "source": "PLAYER"}));

            let (status, replay_lvl) = req(
                &app,
                Method::PUT,
                "/api/practice/level",
                &guest.secret,
                Some(json!({"commandKey": "lvl-hard", "level": "HARD"})),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(replay_lvl, put_lvl);

            let (status, conflict_lvl) = req(
                &app,
                Method::PUT,
                "/api/practice/level",
                &guest.secret,
                Some(json!({"commandKey": "lvl-hard", "level": "EASY"})),
            )
            .await;
            assert_eq!(status, StatusCode::CONFLICT);
            assert_eq!(conflict_lvl["error"]["code"], "IDEMPOTENCY_CONFLICT");
        }

        let (status, run) = req(
            &app,
            Method::POST,
            "/api/practice/next",
            &guest.secret,
            Some(json!({"commandKey": format!("mix-s1-{slot}"), "mode": "STANDARD"})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{run}");
        assert_eq!(run["drill"], "NEXT_MOVE");
        assert_eq!(run["runContext"]["effectiveReviewPolicy"], "IMMEDIATE");
        assert_no_mix_leaks(&run);
        if slot == 0 {
            first_run_id = run["runId"].as_str().unwrap().to_owned();
        }
        assert!(seen_positions.insert(run["position"]["positionId"].as_str().unwrap().to_owned()));
    }

    let bag_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.practice_bags WHERE principal_id = $1")
            .bind(&guest.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        bag_count, 1,
        "level change mid-bag must not start a new bag"
    );

    let bag1_roles: Vec<String> = sqlx::query_scalar(
        "SELECT roles FROM c2gm.practice_bags WHERE principal_id = $1 AND bag_number = 1",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let servings1 = sqlx::query(
        "SELECT slot, level, requested_role, served_role
         FROM c2gm.practice_servings
         WHERE principal_id = $1 AND bag_number = 1
         ORDER BY slot ASC",
    )
    .bind(&guest.principal_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(servings1.len(), 20);
    for (idx, row) in servings1.iter().enumerate() {
        assert_eq!(row.get::<i16, _>("slot") as usize, idx);
        assert_eq!(row.get::<String, _>("requested_role"), bag1_roles[idx]);
        let expected_level = if idx < 5 { "MEDIUM" } else { "HARD" };
        assert_eq!(row.get::<String, _>("level"), expected_level);
    }

    // Replaying an earlier commandKey returns the same run and consumes no slot.
    let (status, replay) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(json!({"commandKey": "mix-s1-0", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let bag2_check_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.practice_bags WHERE principal_id = $1")
            .bind(&guest.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(bag2_check_before, 1);
    assert_eq!(replay["runId"], first_run_id);

    // 21st call creates bag 2 and continues at slot 0.
    let (status, run21) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(json!({"commandKey": "mix-s2-0", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{run21}");
    assert_no_mix_leaks(&run21);

    let bag2_roles: Vec<String> = sqlx::query_scalar(
        "SELECT roles FROM c2gm.practice_bags WHERE principal_id = $1 AND bag_number = 2",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let s21: (i32, i16, String) = sqlx::query_as(
        "SELECT bag_number, slot, requested_role
         FROM c2gm.practice_servings
         WHERE run_id = $1",
    )
    .bind(run21["runId"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(s21, (2, 0, bag2_roles[0].clone()));

    drop_isolated(pool, "surprise_mix_bags").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn fallbacks_access_tier_concurrency_find_the_win_grading_claim_export_and_erasure() {
    let (app, pool, repo) = isolated("surprise_mix_e2e").await;

    // Tiny bank: 1 FREE FIND_THE_WIN/STAGED band-3 item and 1 PRO item.
    // No NO_TACTIC items exist, so any SOUND request must fall back and record served_role = OWN / fallback reason.
    let mut ftw = ItemSeed::eligible("ftw-free-1", 0);
    ftw.drill = "FIND_THE_WIN";
    ftw.policy = "STAGED";
    ftw.band = 3;
    ftw.theme = "back-rank-mate";
    let (_, ftw_pos, _) = seed_item(&pool, &ftw).await;
    let (ftw_fen, _) = fen_for(0);

    let mut pro = ItemSeed::eligible("pro-only-1", 1);
    pro.access = "PRO";
    pro.band = 3;
    pro.theme = "skewer";
    let (_, pro_pos, _) = seed_item(&pool, &pro).await;

    // Set practiceMix to 100% SOUND so fallback from empty NO_TACTIC role to OWN is deterministic.
    let mut conn = pool.acquire().await.unwrap();
    let spec = SettingsSpec {
        practice_mix: Some(json!({ "own": 0, "easier": 0, "harder": 0, "sound": 20 })),
        ..SettingsSpec::default()
    };
    settings::apply(&mut conn, &spec, "Force SOUND bag for fallback test")
        .await
        .unwrap();
    drop(conn);

    // FREE player gets only ftw-free-1, then NO_CURATED_CONTENT.
    let free = repo.create_guest(30).await.unwrap();
    let (status, free_run) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &free.secret,
        Some(json!({"commandKey": "free-1", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{free_run}");
    assert_eq!(free_run["position"]["positionId"], ftw_pos);
    assert_eq!(free_run["drill"], "NEXT_MOVE");
    assert_eq!(free_run["runContext"]["effectiveReviewPolicy"], "IMMEDIATE");
    assert_no_mix_leaks(&free_run);

    let fallback_row: (String, String, Option<String>) = sqlx::query_as(
        "SELECT requested_role, served_role, fallback
         FROM c2gm.practice_servings WHERE run_id = $1",
    )
    .bind(free_run["runId"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        fallback_row,
        (
            "SOUND".to_owned(),
            "OWN".to_owned(),
            Some("SOUND_TO_OWN".to_owned())
        )
    );

    let (status, empty) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &free.secret,
        Some(json!({"commandKey": "free-2", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(empty["error"]["code"], "NO_CURATED_CONTENT");

    // Wrong answer on FIND_THE_WIN/STAGED served as NEXT_MOVE/IMMEDIATE grades NOT_YET.
    let free_run_id = free_run["runId"].as_str().unwrap();
    let (status, wrong) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{free_run_id}/submissions"),
        &free.secret,
        Some(json!({
            "submissionId": "sub-ftw-wrong",
            "idempotencyKey": "k-ftw-wrong",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(free_run_id, &ftw_pos, &ftw_fen, "d1d2")
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{wrong}");
    assert_eq!(wrong["decision"], "NOT_YET");

    let (status, wrong_receipt) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{free_run_id}/receipt"),
        &free.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{wrong_receipt}");
    assert_eq!(
        wrong_receipt["resolution"]["outcome"],
        "CLOSED_WITHOUT_CORRECTION"
    );
    assert_eq!(
        wrong_receipt["finalAudit"]["primaryFault"],
        "decision-not-full"
    );

    let mut previous = free_run_id.to_owned();
    for (key, mode) in [("again-1", "STANDARD"), ("again-2", "STRICT_OTB")] {
        let (status, again) = req(
            &app,
            Method::POST,
            "/api/runs",
            &free.secret,
            Some(json!({
                "commandKey": key, "positionId": ftw_pos, "exerciseVersionId": null,
                "mode": mode, "drill": "NEXT_MOVE", "linkedRunId": previous
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{again}");
        assert_eq!(again["drill"], "NEXT_MOVE");
        assert_eq!(again["runContext"]["effectiveReviewPolicy"], "IMMEDIATE");
        assert_no_mix_leaks(&again);
        previous = again["runId"].as_str().unwrap().to_owned();
    }
    let (status, _) = req(
        &app,
        Method::POST,
        "/api/runs",
        &free.secret,
        Some(json!({
            "commandKey": "again-explicit", "positionId": ftw_pos,
            "exerciseVersionId": "ftw-free-1-v1", "mode": "STANDARD",
            "drill": "NEXT_MOVE", "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // PRO player gets both items concurrently on distinct slots and positions.
    let pro_guest = repo.create_guest(30).await.unwrap();
    attach_account(&pool, &pro_guest.principal_id, "acct-mix-pro").await;
    grant_pro(&pool, "acct-mix-pro", "grant-mix-pro").await;

    let app_a = app.clone();
    let app_b = app.clone();
    let sec_a = pro_guest.secret.clone();
    let sec_b = pro_guest.secret.clone();
    let (res_a, res_b) = tokio::join!(
        req(
            &app_a,
            Method::POST,
            "/api/practice/next",
            &sec_a,
            Some(json!({"commandKey": "conc-a", "mode": "STANDARD"})),
        ),
        req(
            &app_b,
            Method::POST,
            "/api/practice/next",
            &sec_b,
            Some(json!({"commandKey": "conc-b", "mode": "STANDARD"})),
        ),
    );
    assert_eq!(res_a.0, StatusCode::CREATED, "{:?}", res_a.1);
    assert_eq!(res_b.0, StatusCode::CREATED, "{:?}", res_b.1);
    let pos_set: BTreeSet<&str> = [
        res_a.1["position"]["positionId"].as_str().unwrap(),
        res_b.1["position"]["positionId"].as_str().unwrap(),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        pos_set,
        BTreeSet::from([ftw_pos.as_str(), pro_pos.as_str()])
    );

    let slots: Vec<i16> = sqlx::query_scalar(
        "SELECT slot FROM c2gm.practice_servings WHERE principal_id = $1 ORDER BY slot ASC",
    )
    .bind(&pro_guest.principal_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(slots, vec![0, 1]);

    // Right answer on FIND_THE_WIN/STAGED grades FULL.
    let ftw_pro_run = if res_a.1["position"]["positionId"] == ftw_pos {
        &res_a.1
    } else {
        &res_b.1
    };
    let ftw_pro_run_id = ftw_pro_run["runId"].as_str().unwrap();
    let (status, right) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{ftw_pro_run_id}/submissions"),
        &pro_guest.secret,
        Some(json!({
            "submissionId": "sub-ftw-right",
            "idempotencyKey": "k-ftw-right",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(ftw_pro_run_id, &ftw_pos, &ftw_fen, "d1d8")
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{right}");
    assert_eq!(right["decision"], "FULL");

    // Seed one more item, claim a guest who started a bag into a fresh account, verify bag continuity.
    let mut extra = ItemSeed::eligible("extra-free-1", 2);
    extra.band = 3;
    extra.theme = "pin";
    seed_item(&pool, &extra).await;

    let guest_claim = repo.create_guest(30).await.unwrap();
    let account_claim = repo.create_guest(30).await.unwrap();
    attach_account(&pool, &account_claim.principal_id, "acct-mix-claim").await;

    let (status, g_run) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest_claim.secret,
        Some(json!({"commandKey": "gc-1", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{g_run}");

    let (status, _) = req(
        &app,
        Method::PUT,
        "/api/practice/level",
        &guest_claim.secret,
        Some(json!({"commandKey": "gc-lvl", "level": "EASY"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    scope::link_principals_for_test(
        &pool,
        &account_claim.principal_id,
        &guest_claim.principal_id,
    )
    .await
    .unwrap();

    let (status, a_run) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &account_claim.secret,
        Some(json!({"commandKey": "ac-1", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{a_run}");

    let claimed_serving: (String, i32, i16, String) = sqlx::query_as(
        "SELECT bag_principal_id::text, bag_number, slot, level
         FROM c2gm.practice_servings WHERE run_id = $1",
    )
    .bind(a_run["runId"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        claimed_serving,
        (guest_claim.principal_id.clone(), 1, 1, "EASY".to_owned())
    );

    // Export includes practiceLevels and withholds the open bag and unresolved practiceServings.
    let (status, _) = req(
        &app,
        Method::PUT,
        "/api/practice/level",
        &pro_guest.secret,
        Some(json!({"commandKey": "pro-lvl-1", "level": "MEDIUM"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let exp_job = create_export_job(&pool, "ACCOUNT", "acct-mix-pro", &pro_guest.principal_id)
        .await
        .unwrap();
    let downloaded = get_export_one_time(&pool, "ACCOUNT", "acct-mix-pro", &exp_job.export_id)
        .await
        .unwrap();
    let archive = downloaded.archive.unwrap();
    let records = &archive["records"];
    assert_eq!(records["practiceLevels"].as_array().unwrap().len(), 1);
    assert_eq!(records["practiceBags"].as_array().unwrap().len(), 0);
    assert_eq!(records["practiceServings"].as_array().unwrap().len(), 0);
    let withheld = archive["manifest"]["withheld"].as_array().unwrap();
    assert!(
        withheld
            .iter()
            .any(|w| w["kind"] == "practiceServing" && w["reason"] == "UNRESOLVED_RUN")
    );

    assert!(withheld.iter().any(|w| w["kind"] == "practiceBag"));

    // Erasure deletes practice_servings, practice_bags, and practice_levels without touching mix_items.
    let erased = initiate_account_erasure(&pool, "acct-mix-claim")
        .await
        .unwrap();
    process_pending_erasures(&pool, 100).await.unwrap();
    for table in ["practice_servings", "practice_bags", "practice_levels"] {
        let remaining: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM c2gm.{table} WHERE principal_id = ANY($1)"
        )))
        .bind(&erased.target_principals)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(remaining, 0, "{table} should be erased");
    }
    let mix_remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.mix_items")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(mix_remaining, 3, "shared mix_items must remain untouched");

    drop_isolated(pool, "surprise_mix_e2e").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn an_account_finishes_the_bags_of_both_claimed_guests_and_exports_them() {
    let (app, pool, repo) = isolated("surprise_mix_claims").await;
    let themes = ["fork", "pin", "skewer", "back-rank-mate"];
    for index in 0..60_u8 {
        let id = format!("claim-{index}");
        let mut seed = ItemSeed::eligible(&id, index);
        seed.theme = themes[usize::from(index) % themes.len()];
        seed_item(&pool, &seed).await;
    }
    let account = repo.create_guest(30).await.unwrap();
    attach_account(&pool, &account.principal_id, "acct-mix-two").await;
    grant_pro(&pool, "acct-mix-two", "grant-mix-two").await;
    let first = repo.create_guest(30).await.unwrap();
    let second = repo.create_guest(30).await.unwrap();

    let play = async |secret: &str, key: String| {
        let (status, run) = req(
            &app,
            Method::POST,
            "/api/practice/next",
            secret,
            Some(json!({"commandKey": key, "mode": "STANDARD"})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{key}: {run}");
        let run_id = run["runId"].as_str().unwrap();
        let (status, body) = req(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/submissions"),
            secret,
            Some(json!({
                "submissionId": format!("sub-{key}"),
                "idempotencyKey": format!("idem-{key}"),
                "expectedPreviousSubmissionId": null,
                "snapshot": one_ply_snapshot(
                    run_id,
                    run["position"]["positionId"].as_str().unwrap(),
                    run["position"]["rootFen"].as_str().unwrap(),
                    "d1d8",
                )
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{key}: {body}");
    };
    for turn in 0..5 {
        play(&first.secret, format!("first-{turn}")).await;
    }
    for turn in 0..2 {
        play(&second.secret, format!("second-{turn}")).await;
    }
    for guest in [&first, &second] {
        scope::link_principals_for_test(&pool, &account.principal_id, &guest.principal_id)
            .await
            .unwrap();
    }
    for turn in 0..34 {
        play(&account.secret, format!("account-{turn}")).await;
    }

    let bags: Vec<(String, i32, i64)> = sqlx::query_as(
        "SELECT bag_principal_id::text, bag_number, count(*)
         FROM c2gm.practice_servings GROUP BY 1, 2 ORDER BY 2, 3",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(bags.len(), 3, "{bags:?}");
    assert_eq!((bags[0].1, bags[0].2), (1, 20));
    assert_eq!((bags[1].1, bags[1].2), (1, 20));
    assert_eq!(bags[2], (account.principal_id.clone(), 2, 1));

    let served: Vec<String> = sqlx::query_scalar(
        "SELECT theme::text FROM c2gm.practice_servings
         WHERE principal_id = $1 ORDER BY serving_number",
    )
    .bind(&account.principal_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        served.windows(3).all(|w| w[0] != w[1] || w[1] != w[2]),
        "{served:?}"
    );

    let job = create_export_job(&pool, "ACCOUNT", "acct-mix-two", &account.principal_id)
        .await
        .unwrap();
    let archive = get_export_one_time(&pool, "ACCOUNT", "acct-mix-two", &job.export_id)
        .await
        .unwrap()
        .archive
        .unwrap();
    let records = &archive["records"];
    assert_eq!(records["practiceBags"].as_array().unwrap().len(), 2);
    assert_eq!(records["practiceServings"].as_array().unwrap().len(), 40);
    let withheld = archive["manifest"]["withheld"].as_array().unwrap();
    for kind in ["practiceBag", "practiceServing"] {
        assert_eq!(withheld.iter().filter(|w| w["kind"] == kind).count(), 1);
    }

    drop_isolated(pool, "surprise_mix_claims").await;
}
