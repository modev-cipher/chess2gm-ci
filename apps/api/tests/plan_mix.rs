//! PostgreSQL & HTTP integration tests for PRO session plan surprise-mix integration,
//! hiding across responses/receipts/sessions/export, review caps, non-fitting items,
//! duplicate-position guards, exhaustion, missed-easy adjustments, legacy plans, and concurrency.
use std::{collections::BTreeSet, str::FromStr};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    billing::entitlements::recompute_account_entitlement,
    export::{create_export_job, get_export_one_time},
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, migrate},
};
use chess2gm_contracts::ReplayRequest;
use chess2gm_domain::replay;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const MANIFEST: &str = "b363dd9c92d345da9be85f7b1df27bf984d28692a14ac93a4e084bcdcf87d108";

const FORBIDDEN_PLAN_KEYS: &[&str] = &[
    "allocation",
    "reasons",
    "itemId",
    "exerciseVersionId",
    "positionId",
    "rootFen",
    "kind",
    "purpose",
    "targetSkill",
    "source",
    "theme",
    "skill",
    "depth",
    "difficultyBand",
    "role",
    "requestedRole",
    "servedRole",
    "fallback",
    "bag",
    "bagNumber",
    "slot",
    "positionKind",
];

fn rank_from_bits(bits: u8, piece: char) -> String {
    let files = [
        (bits & (1 << 0)) != 0,
        (bits & (1 << 1)) != 0,
        (bits & (1 << 2)) != 0,
        false,
        (bits & (1 << 3)) != 0,
        (bits & (1 << 4)) != 0,
        (bits & (1 << 5)) != 0,
        (bits & (1 << 6)) != 0,
    ];
    let mut rank = String::new();
    let mut empty = 0u8;
    for occupied in files {
        if occupied {
            if empty > 0 {
                rank.push((b'0' + empty) as char);
                empty = 0;
            }
            rank.push(piece);
        } else {
            empty += 1;
        }
    }
    if empty > 0 {
        rank.push((b'0' + empty) as char);
    }
    rank
}

fn fen_for(idx: u16) -> (String, String) {
    assert!(idx < 16384);
    let r2 = rank_from_bits((idx & 0x7f) as u8, 'P');
    let r3 = rank_from_bits(((idx >> 7) & 0x7f) as u8, 'P');
    let board = format!("6k1/5ppp/8/8/8/{r3}/{r2}/3R2K1");
    (format!("{board} w - - 0 1"), format!("{board} w - -"))
}

struct Seed<'a> {
    id: &'a str,
    fen_idx: u16,
    access: &'a str,
    position_kind: &'a str,
    skill: &'a str,
    theme: &'a str,
    depth: &'a str,
    band: i16,
    drill: &'a str,
    policy: &'a str,
    answer_kind: &'a str,
    prompt: Value,
}

impl<'a> Seed<'a> {
    fn fit(id: &'a str, fen_idx: u16) -> Self {
        Self {
            id,
            fen_idx,
            access: "FREE",
            position_kind: "STANDARD",
            skill: "TACTICS",
            theme: "back-rank-mate",
            depth: "FLUENCY",
            band: 3,
            drill: "NEXT_MOVE",
            policy: "IMMEDIATE",
            answer_kind: "ONE_PLY",
            prompt: json!({
                "question": null,
                "closedAnswer": null,
                "reasons": [],
                "freeTextReason": false
            }),
        }
    }
}

async fn seed_item(pool: &PgPool, seed: &Seed<'_>) -> (String, String, String, String) {
    let (fen, key) = fen_for(seed.fen_idx);
    let pos_id = format!("{}-pos", seed.id);
    let ev_id = format!("{}-v1", seed.id);
    let source_id = if seed.access == "PRO" {
        "book-plan-mix"
    } else {
        "c2gm-own-plan-mix"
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
        "explanation": "Rd8#."
    });

    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES ($1, $2, $3, '{\"kind\":\"COMPOSED\"}'::jsonb, 'SYNTHETIC', $4)
         ON CONFLICT (position_id) DO NOTHING",
    )
    .bind(&pos_id)
    .bind(&fen)
    .bind(&history)
    .bind(&key)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, source, rights_tag, access_tier, position_kind)
         VALUES ($1, 'TRAINING', jsonb_build_object('sourceId', $2::text), 'SYNTHETIC', $3, $4)",
    )
    .bind(seed.id)
    .bind(source_id)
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
           $1, $2, $3, 'VALIDATED', $4,
           $5, 1, $6, $7, $8, 'PREPARED_SOLUTION',
           $9, 'SINGLE', $10, $11,
           'SAME_THEME', false, $12, $13
         )",
    )
    .bind(&ev_id)
    .bind(&pos_id)
    .bind(&rubric)
    .bind(MANIFEST)
    .bind(seed.id)
    .bind(seed.skill)
    .bind(seed.theme)
    .bind(seed.depth)
    .bind(seed.policy)
    .bind(seed.answer_kind)
    .bind(seed.band)
    .bind(seed.drill)
    .bind(&seed.prompt)
    .execute(pool)
    .await
    .unwrap();

    (seed.id.to_owned(), pos_id, ev_id, key)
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

async fn grant_pro(pool: &PgPool, principal_id: &str, account_id: &str) {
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
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES($1,$2,'PRO','test',clock_timestamp() + interval '30 days')",
    )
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

fn assert_no_forbidden_keys(value: &Value, forbidden: &[&str]) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                assert!(
                    !forbidden.contains(&k.as_str()),
                    "payload leaked forbidden key {k}: {value}"
                );
                assert_no_forbidden_keys(v, forbidden);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_no_forbidden_keys(item, forbidden);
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

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn hiding_unstarted_plan_mix_bag_restart_and_session_reveal() {
    let (app, pool, repo) = isolated("plan_mix_hiding_serve").await;
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-pm-hide").await;

    let (rev_item, _, _, _) = seed_item(&pool, &Seed::fit("pm-rev", 0)).await;
    let mut fixed = Seed::fit("pm-fix", 1);
    fixed.skill = "ENDGAME";
    fixed.prompt = json!({
        "question": "Find the mating move.",
        "closedAnswer": null,
        "reasons": [],
        "freeTextReason": false
    });
    seed_item(&pool, &fixed).await;

    let mut mix_t = Seed::fit("pm-mix-t", 2);
    mix_t.skill = "TACTICS";
    mix_t.band = 3;
    mix_t.drill = "FIND_THE_WIN";
    mix_t.policy = "STAGED";
    seed_item(&pool, &mix_t).await;

    let mut mix_e = Seed::fit("pm-mix-e", 3);
    mix_e.skill = "STRATEGY";
    mix_e.band = 3;
    seed_item(&pool, &mix_e).await;

    let mut mix_extra = Seed::fit("pm-mix-extra", 4);
    mix_extra.skill = "OPENING";
    mix_extra.band = 3;
    seed_item(&pool, &mix_extra).await;

    let sv_id: String =
        sqlx::query_scalar("SELECT settings_version_id::text FROM c2gm.settings_versions LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.review_schedule(
           principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
         ) VALUES ($1, $2, 'back-rank-mate', 'RETENTION', clock_timestamp() - interval '1 hour', 0, $3, clock_timestamp() - interval '2 days')",
    )
    .bind(&pro.principal_id)
    .bind(&rev_item)
    .bind(&sv_id)
    .execute(&pool)
    .await
    .unwrap();

    let (st, plan) = req(
        &app,
        Method::POST,
        "/api/plans",
        &pro.secret,
        Some(json!({"commandKey": "pm-plan-1", "minutes": 12})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{plan}");
    assert_no_forbidden_keys(&plan, FORBIDDEN_PLAN_KEYS);
    let plan_id = plan["planId"].as_str().unwrap();

    let receipt: Value = sqlx::query_scalar(
        "SELECT result FROM c2gm.command_receipts
         WHERE principal_id = $1 AND operation = 'CREATE_SESSION_PLAN' AND command_key = 'pm-plan-1'",
    )
    .bind(&pro.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_no_forbidden_keys(&receipt, FORBIDDEN_PLAN_KEYS);

    let bags_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.practice_bags WHERE principal_id = $1")
            .bind(&pro.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let servings_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.practice_servings WHERE principal_id = $1")
            .bind(&pro.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((bags_before, servings_before), (0, 0));

    let stored_items: Value =
        sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
            .bind(plan_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let stored_arr = stored_items.as_array().unwrap();
    let mix_slot = stored_arr
        .iter()
        .find(|s| s["kind"] == "MIX")
        .expect("expected a MIX slot");
    assert!(mix_slot.get("itemId").is_none());
    assert!(mix_slot.get("exerciseVersionId").is_none());
    let mix_ord = mix_slot["ordinal"].as_u64().unwrap();
    let target_skill = mix_slot["targetSkill"].as_str().unwrap().to_owned();

    // Export hides sessionPlans items to [{ordinal}] and removes allocation & reasons.
    let exp = create_export_job(&pool, "ACCOUNT", "acct-pm-hide", &pro.principal_id)
        .await
        .unwrap();
    let archive = get_export_one_time(&pool, "ACCOUNT", "acct-pm-hide", &exp.export_id)
        .await
        .unwrap()
        .archive
        .unwrap();
    let exp_plans = archive["records"]["sessionPlans"].as_array().unwrap();
    assert_eq!(exp_plans.len(), 1);
    assert!(exp_plans[0].get("allocation").is_none());
    assert!(exp_plans[0].get("reasons").is_none());
    for item in exp_plans[0]["items"].as_array().unwrap() {
        let obj = item.as_object().unwrap();
        assert_eq!(obj.len(), 1);
        assert!(obj.contains_key("ordinal"));
    }

    // Starting the MIX slot follows the bag and target skill.
    let (st, mix_run) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{mix_ord}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "pm-start-mix", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{mix_run}");
    assert_eq!(mix_run["drill"], "NEXT_MOVE");
    assert_eq!(mix_run["runContext"]["effectiveReviewPolicy"], "IMMEDIATE");
    let mix_run_id = mix_run["runId"].as_str().unwrap();

    let bag_slot_0: String = sqlx::query_scalar(
        "SELECT roles[1] FROM c2gm.practice_bags WHERE principal_id = $1 AND bag_number = 1",
    )
    .bind(&pro.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let serving: (i16, String, Option<String>, Option<String>, Option<i32>) = sqlx::query_as(
        "SELECT slot, requested_role, fallback, plan_id::text, plan_ordinal
         FROM c2gm.practice_servings WHERE run_id = $1",
    )
    .bind(mix_run_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(serving.0, 0);
    assert_eq!(serving.1, bag_slot_0);
    assert_eq!(serving.3.as_deref(), Some(plan_id));
    assert_eq!(serving.4, Some(mix_ord as i32));
    let served_skill: String = sqlx::query_scalar(
        "SELECT ev.skill FROM c2gm.runs r
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = r.exercise_version_id
         WHERE r.run_id = $1",
    )
    .bind(mix_run_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    if served_skill != target_skill {
        assert!(
            serving
                .2
                .as_deref()
                .is_some_and(|f| f.contains("SKILL_RELAXED")),
            "expected SKILL_RELAXED fallback for target {target_skill} vs {served_skill}: {:?}",
            serving.2
        );
    }

    // Restarting the MIX slot reuses the item without consuming a bag slot or new serving.
    let (st, restart) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{mix_ord}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "pm-restart-mix", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{restart}");
    assert_eq!(
        restart["position"]["positionId"],
        mix_run["position"]["positionId"]
    );
    assert_eq!(restart["drill"], "NEXT_MOVE");
    assert_eq!(restart["runContext"]["effectiveReviewPolicy"], "IMMEDIATE");
    let serving_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.practice_servings WHERE principal_id = $1")
            .bind(&pro.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(serving_count, 1);

    // Session view hides itemId/exerciseVersionId/purpose for ALL plan slots until resolved.
    let (st, sess) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &pro.secret,
        Some(json!({"commandKey": "pm-sess-1", "kind": "DAILY", "mode": "STANDARD", "planId": plan_id})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{sess}");
    let sess_id = sess["sessionId"].as_str().unwrap();
    for slot in sess["slots"].as_array().unwrap() {
        assert!(slot["itemId"].is_null());
        assert!(slot["exerciseVersionId"].is_null());
        assert!(slot["purpose"].is_null());
    }

    let (st, s_run) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{sess_id}/next"),
        &pro.secret,
        Some(json!({"commandKey": "pm-sess-n1"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{s_run}");
    let s_run_id = s_run["runId"].as_str().unwrap();
    let (st, sess_mid) = req(
        &app,
        Method::GET,
        &format!("/api/sessions/{sess_id}"),
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    for slot in sess_mid["slots"].as_array().unwrap() {
        assert!(slot["itemId"].is_null());
        assert!(slot["exerciseVersionId"].is_null());
        assert!(slot["purpose"].is_null());
    }

    let (st, sub) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{s_run_id}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "sub-pm-s1",
            "idempotencyKey": "k-pm-s1",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(
                s_run_id,
                s_run["position"]["positionId"].as_str().unwrap(),
                s_run["position"]["rootFen"].as_str().unwrap(),
                "d1d8",
            )
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{sub}");

    let (st, sess_after) = req(
        &app,
        Method::GET,
        &format!("/api/sessions/{sess_id}"),
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let resolved_slot = sess_after["slots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["resolved"] == true)
        .expect("slot 1 resolved");
    assert!(resolved_slot["itemId"].is_string());
    assert!(resolved_slot["exerciseVersionId"].is_string());
    assert!(resolved_slot["purpose"].is_string());

    drop_isolated(pool, "plan_mix_hiding_serve").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn reviews_cap_shuffle_non_fitting_items_and_shared_position_key() {
    let (app, pool, repo) = isolated("plan_mix_composition").await;
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-pm-comp").await;

    let sv_id: String =
        sqlx::query_scalar("SELECT settings_version_id::text FROM c2gm.settings_versions LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();

    // 4 due reviews, 6 unseen fitting items, 1 CLOSED_ANSWER question item, 1 DEEP_ANALYSIS tree item.
    for i in 0..4u16 {
        let (item_id, _, _, _) = seed_item(&pool, &Seed::fit(&format!("rev-{i}"), i)).await;
        sqlx::query(
            "INSERT INTO c2gm.review_schedule(
               principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
             ) VALUES ($1, $2, 'back-rank-mate', 'RETENTION', clock_timestamp() - interval '2 hours', 0, $3, clock_timestamp() - interval '2 days')",
        )
        .bind(&pro.principal_id)
        .bind(&item_id)
        .bind(&sv_id)
        .execute(&pool)
        .await
        .unwrap();
    }
    let skills = [
        "TACTICS",
        "CALCULATION",
        "POSITIONAL",
        "STRATEGY",
        "ENDGAME",
        "OPENING",
    ];
    for (i, skill) in skills.iter().enumerate() {
        let id = format!("fit-{i}");
        let mut s = Seed::fit(&id, 10 + i as u16);
        s.skill = skill;
        seed_item(&pool, &s).await;
    }

    let mut question = Seed::fit("nonfit-q", 30);
    question.skill = "POSITIONAL";
    question.answer_kind = "CLOSED_ANSWER";
    question.drill = "QUESTION";
    question.prompt = json!({
        "question": "Which square?",
        "closedAnswer": {"type": "SQUARE", "options": [{"id": "a", "label": "d8"}]},
        "reasons": [],
        "freeTextReason": false
    });
    seed_item(&pool, &question).await;

    let mut deep = Seed::fit("nonfit-deep", 31);
    deep.skill = "STRATEGY";
    deep.depth = "DEEP_ANALYSIS";
    deep.answer_kind = "TREE";
    seed_item(&pool, &deep).await;

    // Over 25 4-slot plans: reviews <= ceil(4/2) = 2, and reviews are not always ordinal 1.
    let mut saw_review_after_first = false;
    for i in 0..25 {
        let (st, plan) = req(
            &app,
            Method::POST,
            "/api/plans",
            &pro.secret,
            Some(json!({"commandKey": format!("comp-p-{i}"), "minutes": 12})),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{plan}");
        let items: Value =
            sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
                .bind(plan["planId"].as_str().unwrap())
                .fetch_one(&pool)
                .await
                .unwrap();
        let arr = items.as_array().unwrap();
        let review_count = arr.iter().filter(|s| s["kind"] == "REVIEW").count();
        assert!(review_count <= 2, "expected <= ceil(4/2) reviews: {items}");
        if arr
            .iter()
            .any(|s| s["kind"] == "REVIEW" && s["ordinal"] != 1)
        {
            saw_review_after_first = true;
        }
    }
    assert!(saw_review_after_first, "reviews should be shuffled");

    // Over 25 18-slot plans (where DEEP_ANALYSIS rounds to >= 1 slot per skill), both appear.
    let mut saw_q = false;
    let mut saw_deep = false;
    for i in 0..25 {
        let (st, plan) = req(
            &app,
            Method::POST,
            "/api/plans",
            &pro.secret,
            Some(json!({"commandKey": format!("comp-wide-{i}"), "minutes": 54})),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{plan}");
        let items: Value =
            sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
                .bind(plan["planId"].as_str().unwrap())
                .fetch_one(&pool)
                .await
                .unwrap();
        let arr = items.as_array().unwrap();
        if arr.iter().any(|s| s["itemId"] == "nonfit-q") {
            saw_q = true;
        }
        if arr.iter().any(|s| s["itemId"] == "nonfit-deep") {
            saw_deep = true;
        }
    }
    assert!(saw_q, "CLOSED_ANSWER question item should appear in plans");
    assert!(saw_deep, "DEEP_ANALYSIS tree item should appear in plans");

    // Duplicate position_key shared by FREE and PRO items never appears twice in one plan.
    let (_, pool2, repo2) = isolated("plan_mix_shared_pos").await;
    let pro2 = repo2.create_guest(30).await.unwrap();
    grant_pro(&pool2, &pro2.principal_id, "acct-pm-dup").await;
    let mut free_dup = Seed::fit("dup-free", 50);
    free_dup.prompt =
        json!({"question": "q1", "closedAnswer": null, "reasons": [], "freeTextReason": false});
    free_dup.skill = "TACTICS";
    let (_, _, _, shared_key) = seed_item(&pool2, &free_dup).await;

    let mut pro_dup = Seed::fit("dup-pro", 50);
    pro_dup.access = "PRO";
    pro_dup.skill = "ENDGAME";
    pro_dup.prompt =
        json!({"question": "q2", "closedAnswer": null, "reasons": [], "freeTextReason": false});
    seed_item(&pool2, &pro_dup).await;

    let (app2, _, _) = isolated_router(pool2.clone(), repo2.clone());
    let (st, dup_plan) = req(
        &app2,
        Method::POST,
        "/api/plans",
        &pro2.secret,
        Some(json!({"commandKey": "dup-p", "minutes": 12})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{dup_plan}");
    let dup_items: Value =
        sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
            .bind(dup_plan["planId"].as_str().unwrap())
            .fetch_one(&pool2)
            .await
            .unwrap();
    let ev_ids: Vec<String> = dup_items
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["exerciseVersionId"].as_str().map(str::to_owned))
        .collect();
    let pos_keys: Vec<String> = sqlx::query_scalar(
        "SELECT p.position_key
         FROM c2gm.exercise_versions ev
         JOIN c2gm.positions p ON p.position_id = ev.position_id
         WHERE ev.exercise_version_id = ANY($1)",
    )
    .bind(&ev_ids)
    .fetch_all(&pool2)
    .await
    .unwrap();
    let uniq: BTreeSet<&str> = pos_keys.iter().map(String::as_str).collect();
    assert_eq!(
        pos_keys.len(),
        uniq.len(),
        "shared position appeared twice: {shared_key}"
    );
    assert_eq!(pos_keys.len(), 1);

    drop_isolated(pool2, "plan_mix_shared_pos").await;
    drop_isolated(pool, "plan_mix_composition").await;
}

fn isolated_router(pool: PgPool, repo: Repository) -> (Router, PgPool, Repository) {
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        audit_engine_verified: true,
        ..AppState::default()
    });
    (app, pool, repo)
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn exhaustion_session_skip_legacy_plan_and_concurrent_slot_start() {
    let (app, pool, repo) = isolated("plan_mix_edge").await;
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-pm-edge").await;

    let (_, _, _, _) = seed_item(&pool, &Seed::fit("edge-fit-1", 0)).await;
    let mut fixed = Seed::fit("edge-fix-1", 1);
    fixed.skill = "ENDGAME";
    fixed.prompt =
        json!({"question": "Fixed?", "closedAnswer": null, "reasons": [], "freeTextReason": false});
    let (_, fixed_pos, fixed_ev, _) = seed_item(&pool, &fixed).await;

    let (st, plan) = req(
        &app,
        Method::POST,
        "/api/plans",
        &pro.secret,
        Some(json!({"commandKey": "edge-plan", "minutes": 6})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{plan}");
    let plan_id = plan["planId"].as_str().unwrap();
    let stored: Value =
        sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
            .bind(plan_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let mix_ord = stored
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == "MIX")
        .unwrap()["ordinal"]
        .as_u64()
        .unwrap();

    // Free practice consumes the only fitting item before the MIX slot starts.
    let (st, free_run) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &pro.secret,
        Some(json!({"commandKey": "edge-drain", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{free_run}");

    let (st, empty_slot) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{mix_ord}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "edge-mix-empty", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{empty_slot}");
    assert_eq!(empty_slot["error"]["code"], "NO_CURATED_CONTENT");

    // Session next skips the empty MIX slot and starts the FIXED slot.
    let (st, sess) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &pro.secret,
        Some(json!({"commandKey": "edge-sess", "kind": "DAILY", "mode": "STANDARD", "planId": plan_id})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{sess}");
    let sess_id = sess["sessionId"].as_str().unwrap();
    let (st, started_fix) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{sess_id}/next"),
        &pro.secret,
        Some(json!({"commandKey": "edge-sess-n1"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{started_fix}");
    assert_eq!(started_fix["position"]["positionId"], fixed_pos);

    // Resolve the fixed slot -> only empty MIX slot remains -> next returns NO_CURATED_CONTENT.
    let fix_run_id = started_fix["runId"].as_str().unwrap();
    let (st, _) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{fix_run_id}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "sub-edge-fix",
            "idempotencyKey": "k-edge-fix",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(
                fix_run_id,
                &fixed_pos,
                started_fix["position"]["rootFen"].as_str().unwrap(),
                "d1d8",
            )
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, all_empty) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{sess_id}/next"),
        &pro.secret,
        Some(json!({"commandKey": "edge-sess-n2"})),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{all_empty}");
    assert_eq!(all_empty["error"]["code"], "NO_CURATED_CONTENT");

    // Legacy stored plan (no "kind", with exerciseVersionId) still starts.
    let sv_id: String =
        sqlx::query_scalar("SELECT settings_version_id::text FROM c2gm.settings_versions LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.session_plans(
           plan_id, principal_id, settings_version_id, idempotency_key,
           parent_plan_id, minutes, allocation, reasons, items, difficulty_suggestion
         ) VALUES (
           'legacy-plan-1', $1, $2, 'legacy-k', NULL, 3, '{}'::jsonb, '{}'::jsonb, $3, NULL
         )",
    )
    .bind(&pro.principal_id)
    .bind(&sv_id)
    .bind(json!([{
        "ordinal": 1,
        "itemId": "edge-fix-1",
        "exerciseVersionId": fixed_ev,
        "purpose": "REVIEW",
        "source": "DUE_REVIEW",
        "reasons": ["DUE_REVIEW"]
    }]))
    .execute(&pool)
    .await
    .unwrap();
    let (st, leg_run) = req(
        &app,
        Method::POST,
        "/api/plans/legacy-plan-1/slots/1/runs",
        &pro.secret,
        Some(json!({"commandKey": "legacy-start", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{leg_run}");
    let stored_purpose: String =
        sqlx::query_scalar("SELECT purpose FROM c2gm.runs WHERE run_id=$1")
            .bind(leg_run["runId"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored_purpose, "REVIEW");

    // Concurrent start of the same MIX slot creates exactly 1 serving row.
    seed_item(&pool, &Seed::fit("edge-conc-1", 2)).await;
    let (st, conc_plan) = req(
        &app,
        Method::POST,
        "/api/plans",
        &pro.secret,
        Some(json!({"commandKey": "conc-plan", "minutes": 3})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{conc_plan}");
    let conc_plan_id = conc_plan["planId"].as_str().unwrap().to_owned();
    let url_a = format!("/api/plans/{conc_plan_id}/slots/1/runs");
    let url_b = url_a.clone();
    let (r_a, r_b) = tokio::join!(
        req(
            &app,
            Method::POST,
            &url_a,
            &pro.secret,
            Some(json!({"commandKey": "conc-slot-a", "mode": "STANDARD"})),
        ),
        req(
            &app,
            Method::POST,
            &url_b,
            &pro.secret,
            Some(json!({"commandKey": "conc-slot-b", "mode": "STANDARD"})),
        ),
    );
    assert_eq!(r_a.0, StatusCode::CREATED, "{:?}", r_a.1);
    assert_eq!(r_b.0, StatusCode::CREATED, "{:?}", r_b.1);
    assert_eq!(
        r_a.1["position"]["positionId"],
        r_b.1["position"]["positionId"]
    );
    let slot_servings: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.practice_servings WHERE plan_id = $1 AND plan_ordinal = 1",
    )
    .bind(&conc_plan_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(slot_servings, 1);

    drop_isolated(pool, "plan_mix_edge").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn missed_easy_raises_lowers_and_resets_on_level_change() {
    let (app, pool, repo) = isolated("plan_mix_missed_easy").await;
    let guest = repo.create_guest(30).await.unwrap();

    // Force easier=10, own=10 so every bag serves 10 EASIER items deterministically.
    let mut conn = pool.acquire().await.unwrap();
    let spec = SettingsSpec {
        immediate_rate_per_minute: 1000,
        practice_mix: Some(json!({ "own": 10, "easier": 10, "harder": 0, "sound": 0 })),
        ..SettingsSpec::default()
    };
    settings::apply(&mut conn, &spec, "Easier test shares")
        .await
        .unwrap();
    drop(conn);

    for i in 0..80u16 {
        let easy_id = format!("me-easy-{i}");
        let mut s = Seed::fit(&easy_id, i);
        s.band = 2; // EASIER at MEDIUM
        seed_item(&pool, &s).await;
        let own_id = format!("me-own-{i}");
        let mut own = Seed::fit(&own_id, 200 + i);
        own.band = 3; // OWN at MEDIUM
        seed_item(&pool, &own).await;
    }

    let play = async |prefix: &str, slots: std::ops::Range<i32>, wrong_easy: bool| {
        for slot in slots {
            let (st, run) = req(
                &app,
                Method::POST,
                "/api/practice/next",
                &guest.secret,
                Some(json!({"commandKey": format!("{prefix}-{slot}"), "mode": "STANDARD"})),
            )
            .await;
            assert_eq!(st, StatusCode::CREATED, "{run}");
            let run_id = run["runId"].as_str().unwrap();
            let served_role: String = sqlx::query_scalar(
                "SELECT served_role FROM c2gm.practice_servings WHERE run_id = $1",
            )
            .bind(run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
            let mv = if wrong_easy && served_role == "EASIER" {
                "d1d2"
            } else {
                "d1d8"
            };
            let (st, sub) = req(
                &app,
                Method::POST,
                &format!("/api/runs/{run_id}/submissions"),
                &guest.secret,
                Some(json!({
                    "submissionId": format!("sub-{prefix}-{slot}"),
                    "idempotencyKey": format!("k-{prefix}-{slot}"),
                    "expectedPreviousSubmissionId": null,
                    "snapshot": one_ply_snapshot(
                        run_id,
                        run["position"]["positionId"].as_str().unwrap(),
                        run["position"]["rootFen"].as_str().unwrap(),
                        mv,
                    )
                })),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{sub}");
        }
    };

    // Bag 1: miss all 10 EASIER -> bag 2 gets easier_added = 1.
    play("b1", 0..20, true).await;
    play("b2", 0..20, false).await;
    let b2_added: i16 = sqlx::query_scalar(
        "SELECT easier_added FROM c2gm.practice_bags WHERE principal_id = $1 AND bag_number = 2",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(b2_added, 1);

    // Nine old misses in 21 answers no longer add a turn once the player solves them again.
    let (st, _) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(json!({"commandKey": "b3-0", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let b3_added: i16 = sqlx::query_scalar(
        "SELECT easier_added FROM c2gm.practice_bags WHERE principal_id = $1 AND bag_number = 3",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(b3_added, 1);

    // Bag 3 is solved too, so the extra turn goes away.
    play("b3", 1..20, false).await;

    let (st, _) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(json!({"commandKey": "b4-0", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let b4_added: i16 = sqlx::query_scalar(
        "SELECT easier_added FROM c2gm.practice_bags WHERE principal_id = $1 AND bag_number = 4",
    )
    .bind(&guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(b4_added, 0);

    play("b4", 1..20, true).await;
    play("b5", 0..1, true).await;
    let level = req(
        &app,
        Method::PUT,
        "/api/practice/level",
        &guest.secret,
        Some(json!({"commandKey": "me-lvl-hard", "level": "HARD"})),
    )
    .await;
    assert_eq!(level.0, StatusCode::OK);
    play("b5", 1..20, true).await;
    play("b6", 0..1, true).await;
    let added: Vec<i16> = sqlx::query_scalar(
        "SELECT easier_added FROM c2gm.practice_bags
         WHERE principal_id = $1 AND bag_number IN (5, 6) ORDER BY bag_number",
    )
    .bind(&guest.principal_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(added, [1, 1]);

    drop_isolated(pool, "plan_mix_missed_easy").await;
}

async fn stored_kinds(pool: &PgPool, plan_id: &str) -> Vec<String> {
    let items: Value = sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id=$1")
        .bind(plan_id)
        .fetch_one(pool)
        .await
        .unwrap();
    let mut kinds: Vec<String> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|slot| slot["kind"].as_str().unwrap().to_owned())
        .collect();
    kinds.sort();
    kinds
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn small_pool_fills_every_slot_without_promising_one_position_twice() {
    let (app, pool, repo) = isolated("plan_mix_small_pool").await;
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-pm-small").await;

    seed_item(&pool, &Seed::fit("only-fit", 1)).await;
    for (i, skill) in ["ENDGAME", "ENDGAME", "TACTICS"].iter().enumerate() {
        let id = format!("only-question-{i}");
        let mut item = Seed::fit(&id, 20 + i as u16);
        item.skill = skill;
        item.depth = "DECISION";
        item.prompt["question"] = json!("Find the move.");
        seed_item(&pool, &item).await;
    }

    for attempt in 0..12 {
        let (st, plan) = req(
            &app,
            Method::POST,
            "/api/plans",
            &pro.secret,
            Some(json!({"commandKey": format!("small-{attempt}"), "minutes": 12})),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{plan}");
        assert_eq!(
            stored_kinds(&pool, plan["planId"].as_str().unwrap()).await,
            ["FIXED", "FIXED", "FIXED", "MIX"]
        );
    }

    drop_isolated(pool, "plan_mix_small_pool").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn started_review_looks_like_practice_and_same_level_keeps_its_number() {
    let (app, pool, repo) = isolated("plan_mix_review_hint").await;
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-pm-hint").await;
    let (item_id, _, _, _) = seed_item(&pool, &Seed::fit("hint-review", 1)).await;
    sqlx::query(
        "INSERT INTO c2gm.review_schedule(
           principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
         ) SELECT $1, $2, 'back-rank-mate', 'RETENTION', clock_timestamp() - interval '2 hours', 0,
                  settings_version_id, clock_timestamp() - interval '2 days'
           FROM c2gm.settings_versions LIMIT 1",
    )
    .bind(&pro.principal_id)
    .bind(&item_id)
    .execute(&pool)
    .await
    .unwrap();

    let (st, plan) = req(
        &app,
        Method::POST,
        "/api/plans",
        &pro.secret,
        Some(json!({"commandKey": "hint-plan", "minutes": 3})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{plan}");
    let plan_id = plan["planId"].as_str().unwrap();
    assert_eq!(stored_kinds(&pool, plan_id).await, ["REVIEW"]);
    let (st, run) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/1/runs"),
        &pro.secret,
        Some(json!({"commandKey": "hint-start", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{run}");
    assert!(!run.to_string().contains("REVIEW"), "{run}");
    let purpose: String = sqlx::query_scalar("SELECT purpose FROM c2gm.runs WHERE run_id=$1")
        .bind(run["runId"].as_str().unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(purpose, "REVIEW");

    for (key, level, rows) in [
        ("lvl-1", "HARD", 1_i64),
        ("lvl-2", "HARD", 1),
        ("lvl-3", "EASY", 2),
        ("lvl-4", "HARD", 3),
    ] {
        let (st, _) = req(
            &app,
            Method::PUT,
            "/api/practice/level",
            &pro.secret,
            Some(json!({"commandKey": key, "level": level})),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM c2gm.practice_levels WHERE principal_id=$1")
                .bind(&pro.principal_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, rows, "{key}");
    }

    drop_isolated(pool, "plan_mix_review_hint").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn a_skill_with_one_position_left_is_promised_once() {
    let (app, pool, repo) = isolated("plan_mix_rare_skill").await;
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-pm-rare").await;
    let mut rare = Seed::fit("rare-opening", 1);
    rare.skill = "OPENING";
    seed_item(&pool, &rare).await;
    for i in 0..30u16 {
        seed_item(&pool, &Seed::fit(&format!("common-{i}"), 10 + i)).await;
    }
    for attempt in 0..5 {
        let (st, plan) = req(
            &app,
            Method::POST,
            "/api/plans",
            &pro.secret,
            Some(json!({"commandKey": format!("rare-{attempt}"), "minutes": 60})),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{plan}");
        let (slots, openings): (i64, i64) = sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE slot->>'targetSkill' = 'OPENING')
             FROM c2gm.session_plans, jsonb_array_elements(items) slot WHERE plan_id = $1",
        )
        .bind(plan["planId"].as_str().unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!((slots, openings), (20, 1));
    }
    drop_isolated(pool, "plan_mix_rare_skill").await;
}
