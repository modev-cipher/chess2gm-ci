use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use chess2gm_api::storage::{
    commands::run_start_view,
    exercises::{
        ExerciseItem, ExercisePosition, ExerciseVersionDraft, ItemAccess, insert_exercise_version,
        insert_item, insert_position,
    },
    exposures::{ExposureSource, ShownBoard, is_unseen, record_shown},
};
use chess2gm_api::{
    AppState, router,
    storage::{GuestCredentials, Repository, migrate},
};
use chess2gm_contracts::{
    exercise::{ExerciseMetadata, ExercisePool, ExerciseRights},
    views::RunStartView,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};
use std::{path::Path, str::FromStr};
use tower::ServiceExt;

#[path = "support/planning.rs"]
mod planning;
#[path = "support/scope.rs"]
mod scope;

const ROOT_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async fn fixture() -> (Router, PgPool, Repository) {
    let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    migrated_fixture(pool).await
}

async fn isolated_submission_fixture(name: &str) -> (Router, PgPool, Repository) {
    migrated_fixture(isolated_database(name).await).await
}

async fn isolated_database(name: &str) -> PgPool {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let create: String = sqlx::query_scalar("SELECT format('CREATE DATABASE %I',$1::text)")
        .bind(name)
        .fetch_one(&admin)
        .await
        .unwrap();
    // PostgreSQL quotes the bound name as an identifier before it is used in DDL.
    sqlx::query(AssertSqlSafe(create))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let options = PgConnectOptions::from_str(&url).unwrap().database(name);
    PgPool::connect_with(options).await.unwrap()
}

async fn drop_isolated_database(pool: PgPool, name: &str) {
    pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let drop_database: String = sqlx::query_scalar("SELECT format('DROP DATABASE %I',$1::text)")
        .bind(name)
        .fetch_one(&admin)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(drop_database))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

async fn migrated_fixture(pool: PgPool) -> (Router, PgPool, Repository) {
    migrate(&pool).await.unwrap();
    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        ..AppState::default()
    });
    (app, pool, repo)
}

fn run_input(command_key: &str, position_id: &str) -> Value {
    json!({"commandKey":command_key,"positionId":position_id,"exerciseVersionId":null,"mode":"STANDARD","drill":"MIXED","linkedRunId":null})
}

async fn seed_run_context_exercise(pool: &PgPool, fixture: &Value, verified: bool) -> String {
    let x = &fixture["exercise"];
    let s = &fixture["snapshot"];
    let version_id = x["exerciseVersionId"].as_str().unwrap();
    let item_id = x["itemId"].as_str().unwrap().to_owned();
    let position = ExercisePosition {
        position_id: x["positionId"].as_str().unwrap().into(),
        root_fen: s["rootFen"].as_str().unwrap().into(),
        history: serde_json::from_value(s["history"].clone()).unwrap(),
        provenance: json!({"fixture":fixture["id"]}),
        rights: ExerciseRights::Synthetic,
        owner_principal_id: None,
    };
    let mut fields = x.as_object().unwrap().clone();
    for key in [
        "exerciseVersionId",
        "positionId",
        "positionKey",
        "source",
        "pool",
    ] {
        fields.remove(key);
    }
    fields.insert("versionNumber".into(), json!(1));
    let draft_id = format!("{version_id}-draft");
    let draft = ExerciseVersionDraft {
        exercise_version_id: draft_id.clone(),
        position_id: position.position_id.clone(),
        metadata: serde_json::from_value::<ExerciseMetadata>(Value::Object(fields)).unwrap(),
        truth: fixture["truth"].clone(),
    };
    let item = ExerciseItem {
        item_id,
        pool: ExercisePool::Training,
        owner_principal_id: None,
        source: serde_json::from_value(x["source"].clone()).unwrap(),
        access: ItemAccess::Free,
    };
    let mut tx = pool.begin().await.unwrap();
    insert_item(&mut tx, &item).await.unwrap();
    insert_position(&mut tx, &position).await.unwrap();
    insert_exercise_version(&mut tx, &draft).await.unwrap();
    if verified {
        sqlx::query(
            "INSERT INTO c2gm.exercise_versions(
                exercise_version_id,position_id,rubric,status,verification_sha256,item_id,version_number,
                skill,theme,depth,truth_source_type,default_review_policy,interaction,answer_kind,
                difficulty_band,review_form,must_know,drill,prompt
             ) SELECT $1,position_id,rubric,'VALIDATED',$2,item_id,2,
                skill,theme,depth,truth_source_type,default_review_policy,interaction,answer_kind,
                difficulty_band,review_form,must_know,drill,prompt
             FROM c2gm.exercise_versions WHERE exercise_version_id=$3",
        ).bind(version_id).bind("a".repeat(64)).bind(&draft_id).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    if verified {
        version_id.to_owned()
    } else {
        draft_id
    }
}

fn expected_prompt_order(run: &str, choices: &Value) -> Vec<Value> {
    let mut result = choices.as_array().unwrap().clone();
    result.sort_by_cached_key(|value| {
        let id = value["id"].as_str().unwrap();
        Sha256::digest(format!("chess2gm.prompt-order.v1\n{run}\n{id}")).to_vec()
    });
    result
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn start_run_freezes_context_and_projects_only_the_prompt_for_each_answer_kind() {
    let (app, pool, repo) = isolated_submission_fixture("run_context_exercises").await;
    let guest = repo.create_guest(1).await.unwrap();
    let fixtures: Vec<Value> = serde_json::from_str(include_str!(
        "../../../docs/specification/six-skill-exemplars.json"
    ))
    .unwrap();
    for index in [0, 1, 2, 5, 8] {
        let mut fixture = fixtures[index].clone();
        let goal = &mut fixture["exercise"];
        if index == 5 {
            goal["prompt"]["closedAnswer"] = json!({"type":"PLAN","options":[
                {"id":"expand","text":"Expand on the queenside."},
                {"id":"centralize","text":"Centralize a piece."},
                {"id":"maintain","text":"Maintain the tension."}
            ]});
            goal["prompt"]["reasons"] = json!([
                {"id":"space","text":"Gain space."},
                {"id":"mobility","text":"Improve piece mobility."}
            ]);
            fixture["truth"]["answer"] = json!({"type":"PLAN","optionId":"centralize"});
        }
        let goal = &fixture["exercise"];
        let verified = index != 1;
        let version_id = seed_run_context_exercise(&pool, &fixture, verified).await;
        let mut input = run_input(
            fixture["id"].as_str().unwrap(),
            goal["positionId"].as_str().unwrap(),
        );
        input["exerciseVersionId"] = json!(version_id);
        input["drill"] = goal["drill"].clone();
        input["purpose"] = json!(if index == 8 { "REVIEW" } else { "PRACTICE" });
        let accepted = start(&app, &guest, &input).await;
        assert_eq!(accepted.status(), StatusCode::CREATED);
        let view = response_body(accepted).await;
        serde_json::from_value::<RunStartView>(view.clone()).unwrap();
        assert_eq!(view["runContext"]["purpose"], input["purpose"]);
        assert_eq!(
            view["runContext"]["effectiveReviewPolicy"],
            goal["defaultReviewPolicy"]
        );
        assert_eq!(view["runContext"]["countsTowardMastery"], verified);
        let run_id = view["runId"].as_str().unwrap();
        let mut prompt = goal["prompt"].clone();
        prompt["reasons"] = json!(expected_prompt_order(run_id, &prompt["reasons"]));
        if prompt["closedAnswer"].is_object() {
            prompt["closedAnswer"]["options"] = json!(expected_prompt_order(
                run_id,
                &prompt["closedAnswer"]["options"]
            ));
        }
        assert_eq!(
            view["exercise"],
            json!({
                "interaction":goal["interaction"],"answerKind":goal["answerKind"],"prompt":prompt,
            })
        );
        for hidden in [
            "skill",
            "theme",
            "truthSourceType",
            "verification",
            "keyReply",
            "optionId",
        ] {
            assert!(
                !view.to_string().contains(&format!("\"{hidden}\"")),
                "disclosed {hidden}"
            );
        }
        assert_eq!(response_body(start(&app, &guest, &input).await).await, view);
        let mut connection = pool.acquire().await.unwrap();
        assert_eq!(
            serde_json::to_value(run_start_view(&mut connection, run_id).await.unwrap()).unwrap(),
            view
        );
        let context: (String, String, bool) = sqlx::query_as(
            "SELECT purpose,review_policy,counts_toward_mastery FROM c2gm.runs WHERE run_id=$1",
        )
        .bind(run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            json!(context),
            json!([input["purpose"], goal["defaultReviewPolicy"], verified])
        );
        for change in [
            "UPDATE c2gm.runs SET purpose='CALIBRATION' WHERE run_id=$1",
            "UPDATE c2gm.runs SET review_policy='DEFERRED' WHERE run_id=$1",
            "UPDATE c2gm.runs SET counts_toward_mastery=NOT counts_toward_mastery WHERE run_id=$1",
        ] {
            assert!(
                sqlx::query(change)
                    .bind(run_id)
                    .execute(&pool)
                    .await
                    .is_err()
            );
        }
        input["purpose"] = json!(if index == 8 { "PRACTICE" } else { "REVIEW" });
        assert_eq!(
            start(&app, &guest, &input).await.status(),
            StatusCode::CONFLICT
        );
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn client_cannot_supply_review_policy_or_server_only_purpose() {
    let (app, pool, repo) = isolated_submission_fixture("run_context_client_limits").await;
    let guest = repo.create_guest(1).await.unwrap();
    position(&pool, "context-position", None).await;
    let mut input = run_input("context", "context-position");
    input["purpose"] = json!("BENCHMARK");
    assert_eq!(
        start(&app, &guest, &input).await.status(),
        StatusCode::BAD_REQUEST
    );
    input["purpose"] = json!("PRACTICE");
    input["reviewPolicy"] = json!("IMMEDIATE");
    assert_eq!(
        start(&app, &guest, &input).await.status(),
        StatusCode::BAD_REQUEST
    );
    input.as_object_mut().unwrap().remove("reviewPolicy");
    let first = response_body(start(&app, &guest, &input).await).await;
    assert_eq!(
        first["runContext"],
        json!({
            "purpose":"PRACTICE","effectiveReviewPolicy":"STAGED","countsTowardMastery":false,
        })
    );
    assert_eq!(first["exercise"], Value::Null);
    input.as_object_mut().unwrap().remove("purpose");
    assert_eq!(
        response_body(start(&app, &guest, &input).await).await,
        first
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn run_context_upgrade_preserves_legacy_receipts_and_checks_server_context() {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query("CREATE DATABASE run_context_upgrade_fixture")
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let options = PgConnectOptions::from_str(&url)
        .unwrap()
        .database("run_context_upgrade_fixture");
    let pool = PgPool::connect_with(options).await.unwrap();
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let prior = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 19)
            .cloned()
            .collect(),
    );
    prior.run(&pool).await.unwrap();
    let repository = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let guest = repository.create_guest(1).await.unwrap();
    position(&pool, "legacy-position", None).await;
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,verification_sha256)
         VALUES('legacy-version','legacy-position','{}','VALIDATED',$1)",
    ).bind("a".repeat(64)).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin)
         VALUES('legacy-run',$1,'legacy-position','legacy-version','STANDARD','MIXED','FIRST_EXPOSURE')",
    ).bind(&guest.principal_id).execute(&pool).await.unwrap();
    let historical_view = json!({"runId":"legacy-run","mode":"STANDARD","drill":"MIXED","position":{
        "positionId":"legacy-position","rootFen":ROOT_FEN,
        "history":{"startFen":ROOT_FEN,"moves":[],"completeness":"PARTIAL"}
    }});
    let intent = json!([
        "legacy-position",
        "legacy-version",
        "STANDARD",
        "MIXED",
        null
    ]);
    let digest = format!("{:x}", Sha256::digest(serde_json::to_vec(&intent).unwrap()));
    sqlx::query(
        "INSERT INTO c2gm.command_receipts(principal_id,operation,command_key,request_sha256,result)
         VALUES($1,'START_RUN','legacy-command',$2,$3)",
    ).bind(&guest.principal_id).bind(digest).bind(&historical_view).execute(&pool).await.unwrap();

    let (app, pool, _) = migrated_fixture(pool).await;
    let legacy: (Option<String>,Option<String>,Option<bool>) = sqlx::query_as(
        "SELECT purpose,review_policy,counts_toward_mastery FROM c2gm.runs WHERE run_id='legacy-run'",
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(legacy, (None, None, None));
    let mut input = run_input("legacy-command", "legacy-position");
    input["exerciseVersionId"] = json!("legacy-version");
    assert_eq!(
        response_body(start(&app, &guest, &input).await).await,
        historical_view
    );
    input["commandKey"] = json!("legacy-exercise-new-run");
    let new = response_body(start(&app, &guest, &input).await).await;
    assert_eq!(
        new["exercise"],
        json!({"interaction":"SINGLE","answerKind":"TREE","prompt":null})
    );
    assert_eq!(
        new["runContext"],
        json!({
            "purpose":"PRACTICE","effectiveReviewPolicy":"STAGED","countsTowardMastery":true
        })
    );

    for (purpose, policy, counts) in [
        ("BENCHMARK", "IMMEDIATE", true),
        ("LESSON_ATTEMPT", "STAGED", true),
        ("CALIBRATION", "STAGED", true),
    ] {
        let clause = sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin,
                 purpose,review_policy,counts_toward_mastery)
             VALUES('invalid',$1,'legacy-position','STANDARD','MIXED','FIRST_EXPOSURE',$2,$3,$4)",
        )
        .bind(&guest.principal_id)
        .bind(purpose)
        .bind(policy)
        .bind(counts)
        .execute(&pool)
        .await
        .unwrap_err();
        assert_eq!(
            clause
                .as_database_error()
                .and_then(|error| error.code())
                .as_deref(),
            Some("23514")
        );
    }
    drop(app);
    drop_isolated_database(pool, "run_context_upgrade_fixture").await;
}

async fn position(pool: &PgPool, id: &str, owner: Option<&str>) {
    sqlx::query("INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,owner_principal_id) VALUES($1,$2,$3,'{}','SYNTHETIC',$4)")
        .bind(id).bind(ROOT_FEN).bind(json!({"startFen":ROOT_FEN,"moves":[],"completeness":"PARTIAL"})).bind(owner).execute(pool).await.unwrap();
}

async fn keyed_position(pool: &PgPool, id: &str, fen: &str) -> String {
    let position = ExercisePosition {
        position_id: id.into(),
        root_fen: fen.into(),
        history: serde_json::from_value(
            json!({"startFen":fen,"moves":[],"completeness":"PARTIAL"}),
        )
        .unwrap(),
        provenance: json!({}),
        rights: ExerciseRights::Synthetic,
        owner_principal_id: None,
    };
    let mut tx = pool.begin().await.unwrap();
    let key = insert_position(&mut tx, &position).await.unwrap();
    tx.commit().await.unwrap();
    key
}

async fn start_exposure_run(
    app: &Router,
    guest: &GuestCredentials,
    command: &str,
    position: &str,
    mode: &str,
) -> Value {
    let mut input = run_input(command, position);
    input["mode"] = json!(mode);
    let response = start(app, guest, &input).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    response_body(response).await
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn shown_boards_are_deduplicated_and_repeat_exposure_uses_player_scope() {
    let database = "shown_boards";
    let (app, pool, repo) = isolated_submission_fixture(database).await;
    let viewer = repo.create_guest(1).await.unwrap();
    let other = repo.create_guest(1).await.unwrap();
    let linked = repo.create_guest(1).await.unwrap();
    let root_key = keyed_position(&pool, "first-record", ROOT_FEN).await;
    assert_eq!(
        root_key,
        keyed_position(&pool, "second-record", &ROOT_FEN.replace("0 1", "8 5")).await
    );
    let first = start_exposure_run(&app, &viewer, "first", "first-record", "STANDARD").await;
    assert_eq!(
        first,
        start_exposure_run(&app, &viewer, "first", "first-record", "STANDARD").await
    );
    let other_first =
        start_exposure_run(&app, &other, "same-board", "second-record", "STANDARD").await;
    let repeat = start_exposure_run(&app, &viewer, "second", "second-record", "STANDARD").await;
    for (view, origin) in [
        (&first, "FIRST_EXPOSURE"),
        (&other_first, "FIRST_EXPOSURE"),
        (&repeat, "REPEAT_EXPOSURE"),
    ] {
        let row: (String, String, String) = sqlx::query_as(
            "SELECT r.analysis_origin,e.position_key,e.purpose FROM c2gm.runs r
             JOIN c2gm.exposures e USING(run_id) WHERE r.run_id=$1 AND e.principal_id=r.principal_id",
        ).bind(view["runId"].as_str().unwrap()).fetch_one(&pool).await.unwrap();
        assert_eq!(row, (origin.into(), root_key.clone(), "PRACTICE".into()));
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM c2gm.exposures")
            .fetch_one(&pool)
            .await
            .unwrap(),
        3
    );

    let moves = vec!["e2e4".into(), "e7e5".into(), "g1f3".into()];
    let replay = chess2gm_domain::replay(&chess2gm_contracts::ReplayRequest {
        root_fen: ROOT_FEN.into(),
        moves: moves.clone(),
    })
    .unwrap();
    let lesson_key = keyed_position(&pool, "lesson-intermediate", &replay.legal_fens[1]).await;
    let lines = [moves];
    let boards = [ShownBoard {
        root_fen: ROOT_FEN,
        lines: &lines,
    }];
    let mut tx = pool.begin().await.unwrap();
    assert!(
        is_unseen(&mut tx, &viewer.principal_id, Some(&lesson_key))
            .await
            .unwrap()
    );
    assert!(
        !is_unseen(&mut tx, &viewer.principal_id, None)
            .await
            .unwrap()
    );
    assert_eq!(
        record_shown(
            &mut tx,
            &viewer.principal_id,
            &boards,
            ExposureSource::Lesson
        )
        .await
        .unwrap(),
        4
    );
    assert_eq!(
        record_shown(
            &mut tx,
            &viewer.principal_id,
            &boards,
            ExposureSource::Review
        )
        .await
        .unwrap(),
        0
    );
    assert!(
        !is_unseen(&mut tx, &viewer.principal_id, Some(&lesson_key))
            .await
            .unwrap()
    );
    assert!(
        is_unseen(&mut tx, &linked.principal_id, Some(&lesson_key))
            .await
            .unwrap()
    );
    let illegal = [vec![
        "d2d4".into(),
        "d7d5".into(),
        "a8a8".into(),
        "g1f3".into(),
    ]];
    assert_eq!(
        record_shown(
            &mut tx,
            &viewer.principal_id,
            &[ShownBoard {
                root_fen: ROOT_FEN,
                lines: &illegal
            }],
            ExposureSource::PlayOut
        )
        .await
        .unwrap(),
        2
    );
    tx.commit().await.unwrap();
    let lesson_keys: Vec<String> = sqlx::query_scalar(
        "SELECT position_key FROM c2gm.exposures WHERE source='LESSON' ORDER BY position_key",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let mut expected: Vec<String> = replay
        .legal_fens
        .iter()
        .map(|fen| chess2gm_domain::position_key(fen).unwrap())
        .collect();
    expected.sort();
    assert_eq!(lesson_keys, expected);

    scope::link_principals_for_test(&pool, &viewer.principal_id, &linked.principal_id)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    assert!(
        !is_unseen(&mut tx, &linked.principal_id, Some(&lesson_key))
            .await
            .unwrap()
    );
    tx.commit().await.unwrap();
    let view = start_exposure_run(
        &app,
        &linked,
        "from-lesson",
        "lesson-intermediate",
        "STANDARD",
    )
    .await;
    let origin: String =
        sqlx::query_scalar("SELECT analysis_origin FROM c2gm.runs WHERE run_id=$1")
            .bind(view["runId"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(origin, "REPEAT_EXPOSURE");

    position(&pool, "without-key", None).await;
    let keyless = start_exposure_run(&app, &viewer, "keyless", "without-key", "STANDARD").await;
    let keyless = keyless["runId"].as_str().unwrap();
    assert!(
        !sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT FROM c2gm.exposures WHERE run_id=$1)")
            .bind(keyless)
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    for (source, run_id, purpose) in [
        ("RUN", None, Some("PRACTICE")),
        ("RUN", Some(keyless), None),
        ("LESSON", Some(keyless), None),
        ("LESSON", None, Some("PRACTICE")),
        ("UNKNOWN", None, None),
    ] {
        let error = sqlx::query("INSERT INTO c2gm.exposures(principal_id,position_key,source,run_id,purpose) VALUES($1,$2,$3,$4,$5)")
            .bind(&viewer.principal_id).bind(&root_key).bind(source).bind(run_id).bind(purpose).execute(&pool).await.unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().code().as_deref(),
            Some("23514")
        );
    }
    let immutable =
        sqlx::query("UPDATE c2gm.exposures SET shown_at=clock_timestamp() WHERE source='LESSON'")
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(
        immutable.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    drop(app);
    drop_isolated_database(pool, database).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn guided_submission_records_verified_tree_boards_for_its_player() {
    let database = "shown_entered_trees";
    let (_, pool, repo) = isolated_submission_fixture(database).await;
    let app = evaluator_app(&pool, &repo, JOB_MANIFEST).await;
    let root_key = keyed_position(&pool, "same-opening", ROOT_FEN).await;
    let alternate = chess2gm_domain::replay(&chess2gm_contracts::ReplayRequest {
        root_fen: ROOT_FEN.into(),
        moves: vec!["d2d4".into()],
    })
    .unwrap();
    for (principal, mode) in [
        ("guided", "GUIDED"),
        ("standard", "STANDARD"),
        ("strict", "STRICT_OTB"),
    ] {
        let guest = repo.create_guest(1).await.unwrap();
        let view = start_exposure_run(&app, &guest, principal, "same-opening", mode).await;
        let mut snapshot = submission_snapshot(&view);
        let verified = snapshot["nodes"]["n1"]["strictFen"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut branch = snapshot["nodes"]["n1"].clone();
        branch["nodeId"] = json!("n2");
        branch["move"] = json!("d2d4");
        branch["strictFen"] = json!(alternate.last_legal_fen);
        snapshot["nodes"]["n2"] = branch;
        snapshot["nodes"]["n1"]["strictFen"] = json!(ROOT_FEN);
        snapshot["nodes"]["root"]["children"] = json!(["n1", "n2"]);
        snapshot["candidateIds"] = json!(["n1", "n2"]);
        let run_id = view["runId"].as_str().unwrap();
        let input = submission_command(principal, "submit-tree", None, &snapshot);
        for duplicate in [false, true] {
            let response = submit(&app, &guest, run_id, &input).await;
            assert_eq!(response.status(), StatusCode::ACCEPTED);
            assert_eq!(response_body(response).await["duplicate"], duplicate);
        }
        let keys: Vec<String> = sqlx::query_scalar("SELECT position_key FROM c2gm.exposures WHERE source='OWN_LINE' AND principal_id=$1 ORDER BY position_key")
            .bind(&guest.principal_id).fetch_all(&pool).await.unwrap();
        if mode == "GUIDED" {
            let mut expected = vec![
                root_key.clone(),
                chess2gm_domain::position_key(&verified).unwrap(),
                chess2gm_domain::position_key(&alternate.last_legal_fen).unwrap(),
            ];
            expected.sort();
            assert_eq!(keys, expected);
        } else {
            assert!(keys.is_empty());
        }
    }
    drop(app);
    drop_isolated_database(pool, database).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn exposure_upgrade_recovers_board_releases_from_matching_start_receipts() {
    let database = "shown_exposure_upgrade";
    let pool = isolated_database(database).await;
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let prior = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 25)
            .cloned()
            .collect(),
    );
    prior.run(&pool).await.unwrap();
    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let guest = repo.create_guest(1).await.unwrap();
    let shown_key = keyed_position(&pool, "shown", ROOT_FEN).await;
    let held_fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
    let held_key = keyed_position(&pool, "held", held_fen).await;
    for run in ["shown", "held"] {
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery)
             VALUES($1,$2,$1,'STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
        ).bind(run).bind(&guest.principal_id).execute(&pool).await.unwrap();
    }
    let receipt = json!({"runId":"shown","position":{"positionId":"shown","rootFen":ROOT_FEN}});
    sqlx::query(
        "INSERT INTO c2gm.command_receipts(principal_id,operation,command_key,request_sha256,result)
         VALUES($1,'START_RUN','stored-start',$2,$3)",
    ).bind(&guest.principal_id).bind("e".repeat(64)).bind(&receipt).execute(&pool).await.unwrap();
    let read_runs = "SELECT to_jsonb(r) FROM c2gm.runs r ORDER BY run_id";
    let mut original: Vec<Value> = sqlx::query_scalar(read_runs)
        .fetch_all(&pool)
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    migrate(&pool).await.unwrap();
    for row in &mut original {
        for field in ["session_id", "session_ordinal"] {
            row[field] = Value::Null;
        }
    }
    assert_eq!(
        sqlx::query_scalar::<_, Value>(read_runs)
            .fetch_all(&pool)
            .await
            .unwrap(),
        original
    );
    let row: (String, String, String, bool) = sqlx::query_as(
        "SELECT e.run_id::text,e.position_key,e.purpose,e.shown_at=c.created_at
         FROM c2gm.exposures e JOIN c2gm.command_receipts c USING(principal_id)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        row,
        ("shown".into(), shown_key.clone(), "PRACTICE".into(), true)
    );
    let mut tx = pool.begin().await.unwrap();
    assert!(
        !is_unseen(&mut tx, &guest.principal_id, Some(&shown_key))
            .await
            .unwrap()
    );
    assert!(
        is_unseen(&mut tx, &guest.principal_id, Some(&held_key))
            .await
            .unwrap()
    );
    tx.commit().await.unwrap();
    drop_isolated_database(pool, database).await;
}

async fn start(app: &Router, guest: &GuestCredentials, input: &Value) -> Response {
    app.clone()
        .oneshot(
            Request::post("/api/runs")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                .body(Body::from(input.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn response_body(response: Response) -> Value {
    serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

fn draft_snapshot(run_view: &Value) -> Value {
    let history = run_view["position"]["history"].clone();
    let root_fen = &run_view["position"]["rootFen"];
    let mode = &run_view["mode"];
    json!({"schemaVersion":"2.0.0","treeId":"draft-fixture","runId":run_view["runId"],
        "positionId":run_view["position"]["positionId"],"mode":mode,"lifecycle":"DRAFT","rootFen":root_fen,
        "drill":run_view["drill"],"nodes":{"root":{"nodeId":"root","parentId":null,"ply":0,
        "mode":mode,"move":null,"declaredEval":null,"strictlyLegal":true,"strictFen":root_fen,
        "firstCorruptionPly":null,"corruption":null,"children":[],"enteredAtMs":0,"input":"ROOT"}},
        "candidateIds":[],"committedNodeId":null,"question":null,"elapsedMs":0,"history":history})
}

fn submission_snapshot(run_view: &Value) -> Value {
    let mut snapshot = draft_snapshot(run_view);
    snapshot["lifecycle"] = json!("SUBMITTED");
    snapshot["nodes"]["root"]["children"] = json!(["n1"]);
    snapshot["candidateIds"] = json!(["n1"]);
    snapshot["committedNodeId"] = json!("n1");
    snapshot["nodes"]["n1"] = json!({"nodeId":"n1","parentId":"root","ply":1,
        "mode":run_view["mode"],"move":"e2e4","declaredEval":null,"strictlyLegal":true,
        "strictFen":"rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
        "firstCorruptionPly":null,"corruption":null,"children":[],"enteredAtMs":1,"input":"DRAG"});
    snapshot
}

async fn submit(app: &Router, guest: &GuestCredentials, run_id: &str, input: &Value) -> Response {
    app.clone()
        .oneshot(
            Request::post(format!("/api/runs/{run_id}/submissions"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                .body(Body::from(input.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn submission_without_a_server_evaluator_does_not_accept_an_attempt() {
    let (app, pool, repo) = isolated_submission_fixture("commit_configuration_fixture").await;
    let guest = repo.create_guest(1).await.unwrap();
    position(&pool, "commit-configuration-position", None).await;
    let run = response_body(
        start(
            &app,
            &guest,
            &run_input("start", "commit-configuration-position"),
        )
        .await,
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();
    let input = json!({"submissionId":"commit-config-id","idempotencyKey":"commit-config-key",
        "expectedPreviousSubmissionId":null,"snapshot":submission_snapshot(&run).to_string()});
    let response = submit(&app, &guest, run_id, &input).await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        response_body(response).await["error"]["code"],
        "EVALUATOR_UNAVAILABLE"
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions WHERE run_id=$1")
        .bind(run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

async fn evaluator_app(pool: &PgPool, repo: &Repository, hash: &str) -> Router {
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}') ON CONFLICT DO NOTHING")
        .bind(hash).execute(pool).await.unwrap();
    router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone().with_default_manifest(hash).unwrap()),
        ..AppState::default()
    })
}

fn submission_command(id: &str, key: &str, previous: Option<&str>, snapshot: &Value) -> Value {
    json!({
        "submissionId":id,"idempotencyKey":key,"expectedPreviousSubmissionId":previous,
        "snapshot":snapshot.to_string(),
    })
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn version_21_writes_require_the_exercise_kind_and_preserve_replayed_evidence() {
    let (_, pool, repo) = isolated_submission_fixture("stored_snapshot_versions").await;
    let app = evaluator_app(&pool, &repo, &"2".repeat(64)).await;
    let guest = repo.create_guest(1).await.unwrap();
    let fixtures: Vec<Value> = serde_json::from_str(include_str!(
        "../../../docs/specification/six-skill-exemplars.json"
    ))
    .unwrap();
    for index in [2, 5, 8] {
        let fixture = &fixtures[index];
        let version_id = seed_run_context_exercise(&pool, fixture, true).await;
        let mut snapshot = fixture["snapshot"].clone();
        let mut input = run_input(
            fixture["id"].as_str().unwrap(),
            snapshot["positionId"].as_str().unwrap(),
        );
        input["exerciseVersionId"] = json!(version_id);
        input["drill"] = snapshot["drill"].clone();
        input["mode"] = snapshot["mode"].clone();
        let response = start(&app, &guest, &input).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let view = response_body(response).await;
        let run_id = view["runId"].as_str().unwrap();
        snapshot["runId"] = json!(run_id);
        let mut previous = None;
        if index == 2 {
            let mut draft = snapshot.clone();
            draft["lifecycle"] = json!("DRAFT");
            let save = json!({"commandKey":"versioned-draft","draftId":null,"expectedRevision":0,"snapshot":draft.to_string()});
            assert_eq!(
                draft_request(&app, &guest, run_id, Some(&save))
                    .await
                    .status(),
                StatusCode::OK
            );
            let before = response_body(draft_request(&app, &guest, run_id, None).await).await;
            let mut tampered = snapshot.clone();
            tampered["nodes"]["n1"]["strictFen"] = snapshot["rootFen"].clone();
            let denied = submit(
                &app,
                &guest,
                run_id,
                &submission_command("tampered", "tampered", None, &tampered),
            )
            .await;
            assert_eq!(denied.status(), StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(
                response_body(denied).await["error"]["code"],
                "LEGALITY_EVIDENCE_MISMATCH"
            );
            assert_eq!(
                response_body(draft_request(&app, &guest, run_id, None).await).await,
                before
            );

            let mut closed = snapshot.clone();
            closed["nodes"] = json!({"root":snapshot["nodes"]["root"]});
            closed["nodes"]["root"]["children"] = json!([]);
            closed["candidateIds"] = json!([]);
            closed["committedNodeId"] = Value::Null;
            closed["response"] =
                json!({"kind":"CLOSED_ANSWER","answer":{"type":"BAND","band":"EQUAL"}});
            let denied = submit(
                &app,
                &guest,
                run_id,
                &submission_command("wrong-kind", "wrong-kind", None, &closed),
            )
            .await;
            assert_eq!(denied.status(), StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(
                response_body(denied).await["error"]["code"],
                "ANSWER_KIND_MISMATCH"
            );

            let mut old = tampered;
            old["schemaVersion"] = json!("2.0.0");
            for field in ["response", "reasonChoiceId", "freeTextReason"] {
                old.as_object_mut().unwrap().remove(field);
            }
            let response = submit(
                &app,
                &guest,
                run_id,
                &submission_command("old-capture", "old-capture", None, &old),
            )
            .await;
            assert_eq!(response.status(), StatusCode::ACCEPTED);
            let (saved, facts): (Value,Value) = sqlx::query_as(
                "SELECT s.snapshot,l.facts FROM c2gm.submissions s JOIN c2gm.submission_legality l USING(submission_id)
                 WHERE s.submission_id='old-capture'",
            ).fetch_one(&pool).await.unwrap();
            assert_eq!(saved, old);
            assert_eq!(
                facts["n1"]["strictFen"],
                snapshot["nodes"]["n1"]["strictFen"]
            );
            assert_ne!(facts["n1"]["strictFen"], saved["nodes"]["n1"]["strictFen"]);
            previous = Some("old-capture");
        }
        let id = format!("versioned-{index}");
        let mut command = submission_command(&id, &id, previous, &snapshot);
        if previous.is_some() {
            command["blindRevision"] = json!(true);
        }
        let expected_immediate = index == 5;
        let expected_playout_route = index == 8;
        let accepted = submit(&app, &guest, run_id, &command).await;
        let accepted_legacy = if expected_playout_route {
            assert_eq!(accepted.status(), StatusCode::CONFLICT);
            assert_eq!(
                response_body(accepted).await["error"]["code"],
                "PLAY_OUT_ROUTE_REQUIRED"
            );
            let legacy = repo
                .accept_submission(
                    &guest.principal_id,
                    &id,
                    &id,
                    &"2".repeat(64),
                    &snapshot.to_string(),
                )
                .await
                .unwrap();
            assert_eq!(legacy.attempt_index, 1);
            Some(legacy)
        } else if expected_immediate {
            assert_eq!(accepted.status(), StatusCode::OK);
            let review = response_body(accepted).await;
            assert_eq!(review["stage"], "IMMEDIATE_REVIEW");
            assert_eq!(review["resolutionOutcome"], "INITIAL_SUCCESS");
            None
        } else {
            assert_eq!(accepted.status(), StatusCode::ACCEPTED);
            let accepted = response_body(accepted).await;
            assert_eq!(
                accepted["attemptIndex"],
                if previous.is_some() { 2 } else { 1 }
            );
            Some(chess2gm_api::storage::AcceptedSubmission {
                submission_id: accepted["submissionId"].as_str().unwrap().into(),
                job_id: accepted["jobId"].as_str().unwrap().into(),
                attempt_index: accepted["attemptIndex"].as_i64().unwrap() as i32,
                duplicate: accepted["duplicate"].as_bool().unwrap(),
            })
        };
        let (saved, bytes, digest, facts): (Value, Vec<u8>, String, Value) = sqlx::query_as(
            "SELECT s.snapshot,s.canonical_bytes,s.snapshot_sha256::text,l.facts
             FROM c2gm.submissions s JOIN c2gm.submission_legality l USING(submission_id)
             WHERE s.submission_id=$1",
        )
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
        let (_, expected_bytes, expected_digest) =
            chess2gm_contracts::canonical::snapshot_bytes(&snapshot.to_string()).unwrap();
        assert_eq!(
            (saved, bytes, digest),
            (snapshot.clone(), expected_bytes, expected_digest)
        );
        assert_eq!(
            facts.as_object().unwrap().len(),
            snapshot["nodes"].as_object().unwrap().len()
        );
        if expected_immediate {
            let replay = submit(&app, &guest, run_id, &command).await;
            assert_eq!(replay.status(), StatusCode::OK);
            let replay = response_body(replay).await;
            assert_eq!(replay["stage"], "IMMEDIATE_REVIEW");
            assert_eq!(replay["resolutionOutcome"], "INITIAL_SUCCESS");
            let count: i64 =
                sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions WHERE run_id=$1")
                    .bind(run_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            assert_eq!(count, 1);
        } else {
            let accepted = accepted_legacy.unwrap();
            let first = previous.unwrap_or(&id);
            sqlx::query(
                "INSERT INTO c2gm.resolutions(run_id,initial_submission_id,final_submission_id,outcome,verification_kind)
                 VALUES($1,$2,$3,'GIVEN_UP','GIVE_UP')",
            ).bind(run_id).bind(first).bind(&id).execute(&pool).await.unwrap();
            let replay = if expected_playout_route {
                repo.accept_submission(
                    &guest.principal_id,
                    &id,
                    &id,
                    &"2".repeat(64),
                    &snapshot.to_string(),
                )
                .await
                .unwrap()
            } else {
                let replay = submit(&app, &guest, run_id, &command).await;
                assert_eq!(replay.status(), StatusCode::ACCEPTED);
                let replay = response_body(replay).await;
                chess2gm_api::storage::AcceptedSubmission {
                    submission_id: replay["submissionId"].as_str().unwrap().into(),
                    job_id: replay["jobId"].as_str().unwrap().into(),
                    attempt_index: replay["attemptIndex"].as_i64().unwrap() as i32,
                    duplicate: replay["duplicate"].as_bool().unwrap(),
                }
            };
            assert!(replay.duplicate);
            assert_eq!(replay.job_id, accepted.job_id);
            assert_eq!(replay.submission_id, accepted.submission_id);
            assert_eq!(replay.attempt_index, accepted.attempt_index);
        }
    }
    position(&pool, "no-exercise", None).await;
    let view =
        response_body(start(&app, &guest, &run_input("no-exercise", "no-exercise")).await).await;
    let mut capture = submission_snapshot(&view);
    capture["schemaVersion"] = json!("2.1.0");
    capture["response"] = json!({"kind":"TREE"});
    let denied = submit(
        &app,
        &guest,
        view["runId"].as_str().unwrap(),
        &submission_command("unbound", "unbound", None, &capture),
    )
    .await;
    assert_eq!(denied.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        response_body(denied).await["error"]["code"],
        "SNAPSHOT_EXERCISE_REQUIRED"
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn versioned_submission_migration_keeps_existing_bytes_and_legality_rows() {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query("CREATE DATABASE submission_v21_upgrade_fixture")
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let options = PgConnectOptions::from_str(&url)
        .unwrap()
        .database("submission_v21_upgrade_fixture");
    let pool = PgPool::connect_with(options).await.unwrap();
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let prior = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 20)
            .cloned()
            .collect(),
    );
    prior.run(&pool).await.unwrap();
    // Starting a run reads the item access level, which this older schema does not have yet.
    sqlx::query("ALTER TABLE c2gm.items ADD COLUMN access_tier text NOT NULL DEFAULT 'FREE'")
        .execute(&pool)
        .await
        .unwrap();
    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let app = evaluator_app(&pool, &repo, &"3".repeat(64)).await;
    let guest = repo.create_guest(1).await.unwrap();
    position(&pool, "old-snapshot-position", None).await;
    let view = response_body(
        start(
            &app,
            &guest,
            &run_input("before-migration", "old-snapshot-position"),
        )
        .await,
    )
    .await;
    let run = view["runId"].as_str().unwrap();
    let snapshot = submission_snapshot(&view);
    let command = submission_command("pre-upgrade", "pre-upgrade", None, &snapshot);
    assert_eq!(
        submit(&app, &guest, run, &command).await.status(),
        StatusCode::ACCEPTED
    );
    let evidence_sql =
        "SELECT s.canonical_bytes,s.snapshot_sha256::text,l.facts FROM c2gm.submissions s
         JOIN c2gm.submission_legality l USING(submission_id) WHERE s.submission_id='pre-upgrade'";
    let before: (Vec<u8>, String, Value) =
        sqlx::query_as(evidence_sql).fetch_one(&pool).await.unwrap();
    sqlx::query("ALTER TABLE c2gm.items DROP COLUMN access_tier")
        .execute(&pool)
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    let after: (Vec<u8>, String, Value) =
        sqlx::query_as(evidence_sql).fetch_one(&pool).await.unwrap();
    assert_eq!(after, before);
    let constraints: Vec<String> = sqlx::query_scalar(
        "SELECT conname::text FROM pg_constraint WHERE conrelid='c2gm.submissions'::regclass
         AND contype='c' AND pg_get_constraintdef(oid) LIKE '%schemaVersion%2.0.0%'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(constraints, ["submission_snapshot_version"]);
    let replay = response_body(submit(&app, &guest, run, &command).await).await;
    assert_eq!(replay["duplicate"], true);
    drop(app);
    drop_isolated_database(pool, "submission_v21_upgrade_fixture").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn commits_pin_attempt_one_and_replay_through_later_commits_and_resolution() {
    let (_, pool, repo) = isolated_submission_fixture("commit_chain_fixture").await;
    let first_manifest = "1".repeat(64);
    let app = evaluator_app(&pool, &repo, &first_manifest).await;
    let guest = repo.create_guest(1).await.unwrap();
    let other = repo.create_guest(1).await.unwrap();
    let id = "commit-chain-position";
    position(&pool, id, None).await;
    let run = response_body(start(&app, &guest, &run_input("start", id)).await).await;
    let run_id = run["runId"].as_str().unwrap();
    let draft = draft_snapshot(&run);
    let saved = json!({"commandKey":"save","draftId":null,"expectedRevision":0,"snapshot":draft.to_string()});
    assert_eq!(
        draft_request(&app, &guest, run_id, Some(&saved))
            .await
            .status(),
        StatusCode::OK
    );
    let first_snapshot = submission_snapshot(&run);
    let first = json!({"submissionId":"commit-chain-one","idempotencyKey":"chain-one",
        "expectedPreviousSubmissionId":null,"snapshot":first_snapshot.to_string()});
    let mut invalid = first.clone();
    invalid["manifestSha256"] = json!(&first_manifest);
    assert_eq!(
        submit(&app, &guest, run_id, &invalid).await.status(),
        StatusCode::BAD_REQUEST
    );
    let response = submit(&app, &guest, run_id, &first).await;
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let accepted = response_body(response).await;
    let mut replay = accepted.clone();
    replay["duplicate"] = json!(true);
    assert_eq!(
        accepted,
        json!({"submissionId":"commit-chain-one","jobId":accepted["jobId"],"attemptIndex":1,"duplicate":false})
    );
    assert_eq!(
        response_body(submit(&app, &guest, run_id, &first).await).await,
        replay
    );
    assert_eq!(
        submit(&app, &other, run_id, &first).await.status(),
        StatusCode::NOT_FOUND
    );
    let wrong_path = submit(&app, &guest, "another-run", &first).await;
    assert_eq!(wrong_path.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        response_body(wrong_path).await["error"]["code"],
        "RUN_CONTEXT_MISMATCH"
    );

    let mut later_snapshot = first_snapshot.clone();
    later_snapshot["elapsedMs"] = json!(90);
    let mut second = json!({"submissionId":"commit-chain-two","idempotencyKey":"chain-two",
        "expectedPreviousSubmissionId":null,"snapshot":later_snapshot.to_string()});
    let stale = submit(&app, &guest, run_id, &second).await;
    assert_eq!(stale.status(), StatusCode::CONFLICT);
    assert_eq!(
        response_body(stale).await["error"]["code"],
        "STALE_SUBMISSION"
    );
    let retained = response_body(draft_request(&app, &guest, run_id, None).await).await;
    assert_eq!(
        serde_json::from_str::<Value>(retained["snapshot"].as_str().unwrap()).unwrap(),
        draft
    );

    second["expectedPreviousSubmissionId"] = json!("commit-chain-one");
    let full = router(AppState {
        database: Some(pool.clone()),
        repository: Some(Repository::new(pool.clone(), 2, 1, 64).unwrap()),
        ..AppState::default()
    });
    let blocked = submit(&full, &guest, run_id, &second).await;
    assert_eq!(blocked.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        response_body(blocked).await,
        json!({"error":{"code":"ADMISSION_UNAVAILABLE","retryable":true}})
    );

    let app = evaluator_app(&pool, &repo, &"2".repeat(64)).await;
    let accepted_second = submit(&app, &guest, run_id, &second).await;
    assert_eq!(accepted_second.status(), StatusCode::ACCEPTED);
    assert_eq!(response_body(accepted_second).await["attemptIndex"], 2);
    assert_eq!(
        response_body(submit(&app, &guest, run_id, &first).await).await,
        replay
    );

    let attempts = sqlx::query_as::<_, (i32, String, Option<String>, String, Value)>(
        "SELECT attempt_index,initial_submission_id::text,previous_submission_id::text,manifest_sha256::text,snapshot
         FROM c2gm.submissions WHERE run_id=$1 ORDER BY attempt_index",
    ).bind(run_id).fetch_all(&pool).await.unwrap();
    assert_eq!(
        attempts,
        [
            (
                1,
                "commit-chain-one".into(),
                None,
                first_manifest.clone(),
                first_snapshot
            ),
            (
                2,
                "commit-chain-one".into(),
                Some("commit-chain-one".into()),
                first_manifest,
                later_snapshot.clone()
            ),
        ]
    );
    let mut changed = first.clone();
    changed["snapshot"] = json!(later_snapshot.to_string());
    let conflict = submit(&app, &guest, run_id, &changed).await;
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert_eq!(
        response_body(conflict).await["error"]["code"],
        "IDEMPOTENCY_CONFLICT"
    );
    changed = first.clone();
    changed["expectedPreviousSubmissionId"] = json!("commit-chain-two");
    assert_eq!(
        response_body(submit(&app, &guest, run_id, &changed).await).await["error"]["code"],
        "IDEMPOTENCY_CONFLICT"
    );

    sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,final_submission_id,outcome,verification_kind)
        VALUES($1,'commit-chain-one','commit-chain-two','GIVEN_UP','GIVE_UP')").bind(run_id).execute(&pool).await.unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        ..AppState::default()
    });
    assert_eq!(
        response_body(submit(&app, &guest, run_id, &first).await).await,
        replay
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn two_distinct_concurrent_first_commits_create_one_attempt() {
    let (_, pool, repo) = isolated_submission_fixture("commit_race_fixture").await;
    let app = evaluator_app(&pool, &repo, &"1".repeat(64)).await;
    let guest = repo.create_guest(1).await.unwrap();
    let id = "commit-race-position";
    position(&pool, id, None).await;
    let run = response_body(start(&app, &guest, &run_input("start", id)).await).await;
    let run_id = run["runId"].as_str().unwrap();
    let input = |id: &str| {
        json!({"submissionId":id,"idempotencyKey":id,"expectedPreviousSubmissionId":null,
        "snapshot":submission_snapshot(&run).to_string()})
    };
    let first = input("commit-race-one");
    let second = input("commit-race-two");
    let (a, b) = tokio::join!(
        submit(&app, &guest, run_id, &first),
        submit(&app, &guest, run_id, &second)
    );
    let (accepted, stale) = if a.status() == StatusCode::ACCEPTED {
        (a, b)
    } else {
        (b, a)
    };
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert_eq!(response_body(accepted).await["attemptIndex"], 1);
    assert_eq!(stale.status(), StatusCode::CONFLICT);
    assert_eq!(
        response_body(stale).await["error"]["code"],
        "STALE_SUBMISSION"
    );
    let attempts: Vec<i32> =
        sqlx::query_scalar("SELECT attempt_index FROM c2gm.submissions WHERE run_id=$1")
            .bind(run_id)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(attempts, [1]);
}

async fn draft_request(
    app: &Router,
    guest: &GuestCredentials,
    run_id: &str,
    input: Option<&Value>,
) -> Response {
    let path = format!("/api/runs/{run_id}/draft");
    let request = if let Some(input) = input {
        Request::put(path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(input.to_string()))
    } else {
        Request::get(path).body(Body::empty())
    };
    let mut request = request.unwrap();
    request.headers_mut().insert(
        header::AUTHORIZATION,
        format!("Bearer {}", guest.secret).parse().unwrap(),
    );
    app.clone().oneshot(request).await.unwrap()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn draft_reload_and_retry_preserve_one_revision_and_two_distinct_forks() {
    let (app, pool, repo) = fixture().await;
    let guest = repo.create_guest(1).await.unwrap();
    let other = repo.create_guest(1).await.unwrap();
    let id = "command-draft-position";
    position(&pool, id, None).await;
    let started = start(&app, &guest, &run_input("make-run", id)).await;
    assert_eq!(started.status(), StatusCode::CREATED);
    let started = response_body(started).await;
    let run_id = started["runId"].as_str().unwrap();
    let mut snapshot = draft_snapshot(&started);
    let mut input = json!({"commandKey":"draft-key","draftId":null,"expectedRevision":0,"snapshot":snapshot.to_string()});
    assert_eq!(
        draft_request(&app, &guest, run_id, None).await.status(),
        StatusCode::NOT_FOUND
    );
    let first = draft_request(&app, &guest, run_id, Some(&input)).await;
    assert_eq!(first.status(), StatusCode::OK);
    let first = response_body(first).await;
    assert_eq!(first["revision"], 1);
    assert_eq!(first["forked"], false);
    let loaded = response_body(draft_request(&app, &guest, run_id, None).await).await;
    assert_eq!(loaded["draftId"], first["draftId"]);
    assert_eq!(
        serde_json::from_str::<Value>(loaded["snapshot"].as_str().unwrap()).unwrap(),
        snapshot
    );
    assert_eq!(loaded["conflicts"], json!([]));

    input["commandKey"] = json!("save-revision-two");
    input["draftId"] = first["draftId"].clone();
    input["expectedRevision"] = json!(1);
    snapshot["elapsedMs"] = json!(2000);
    input["snapshot"] = json!(snapshot.to_string());
    let second = response_body(draft_request(&app, &guest, run_id, Some(&input)).await).await;
    assert_eq!(
        second,
        json!({"draftId":first["draftId"],"revision":2,"forked":false})
    );

    input["commandKey"] = json!("save-first-fork");
    snapshot["elapsedMs"] = json!(1000);
    input["snapshot"] = json!(snapshot.to_string());
    let fork = response_body(draft_request(&app, &guest, run_id, Some(&input)).await).await;
    assert_eq!(fork["forked"], true);
    assert_eq!(fork["revision"], 1);
    input["snapshot"] = json!(serde_json::to_string_pretty(&snapshot).unwrap());
    assert_eq!(
        response_body(draft_request(&app, &guest, run_id, Some(&input)).await).await,
        fork
    );
    input["commandKey"] = json!("save-second-fork");
    snapshot["elapsedMs"] = json!(1500);
    input["snapshot"] = json!(snapshot.to_string());
    let another_fork = response_body(draft_request(&app, &guest, run_id, Some(&input)).await).await;
    assert_eq!(another_fork["forked"], true);
    assert_ne!(another_fork["draftId"], fork["draftId"]);
    let latest = response_body(draft_request(&app, &guest, run_id, None).await).await;
    assert_eq!(latest["draftId"], another_fork["draftId"]);
    assert_eq!(
        latest["conflicts"],
        json!([
            {"draftId":fork["draftId"],"revision":1},
            {"draftId":first["draftId"],"revision":2},
        ])
    );
    assert_eq!(
        draft_request(&app, &other, run_id, None).await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        draft_request(&app, &other, run_id, Some(&input))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM c2gm.drafts WHERE run_id=$1),
        (SELECT count(*) FROM c2gm.submissions WHERE run_id=$1)",
    )
    .bind(run_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (3, 0));

    sqlx::query("INSERT INTO c2gm.resolutions(run_id,outcome,verification_kind) VALUES($1,'GIVEN_UP','GIVE_UP')")
        .bind(run_id).execute(&pool).await.unwrap();
    assert_eq!(
        response_body(draft_request(&app, &guest, run_id, Some(&input)).await).await,
        another_fork
    );
    input["commandKey"] = json!("new-after-resolution");
    assert_eq!(
        draft_request(&app, &guest, run_id, Some(&input))
            .await
            .status(),
        StatusCode::CONFLICT
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn draft_commands_bind_context_and_preserve_mode_specific_capture() {
    let (app, pool, repo) = fixture().await;
    let guest = repo.create_guest(1).await.unwrap();
    let id = "command-draft-mode-position";
    position(&pool, id, None).await;
    let mut command = run_input("standard", id);
    let standard = response_body(start(&app, &guest, &command).await).await;
    command["commandKey"] = json!("strict");
    command["mode"] = json!("STRICT_OTB");
    let strict = response_body(start(&app, &guest, &command).await).await;
    let run_id = standard["runId"].as_str().unwrap();
    let mut snapshot = draft_snapshot(&standard);
    let mut input = json!({"commandKey":"checked","draftId":null,"expectedRevision":0,"snapshot": " ".repeat(2_097_153)});
    assert_eq!(
        draft_request(&app, &guest, run_id, Some(&input))
            .await
            .status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );

    input["snapshot"] = json!(draft_snapshot(&strict).to_string());
    let mismatch = draft_request(&app, &guest, run_id, Some(&input)).await;
    assert_eq!(mismatch.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        response_body(mismatch).await["error"]["code"],
        "RUN_CONTEXT_MISMATCH"
    );

    snapshot["nodes"]["root"]["children"] = json!(["n1"]);
    snapshot["candidateIds"] = json!(["n1"]);
    snapshot["nodes"]["n1"] = json!({"nodeId":"n1","parentId":"root","ply":1,"mode":"STANDARD",
        "move":"e2e5","declaredEval":null,"strictlyLegal":true,"strictFen":ROOT_FEN,
        "firstCorruptionPly":null,"corruption":null,"children":[],"enteredAtMs":1,"input":"DRAG"});
    input["snapshot"] = json!(snapshot.to_string());
    let assisted = draft_request(&app, &guest, run_id, Some(&input)).await;
    assert_eq!(assisted.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        response_body(assisted).await["error"]["code"],
        "ILLEGAL_ASSISTED_TREE"
    );

    let strict_run = strict["runId"].as_str().unwrap();
    snapshot["runId"] = json!(strict_run);
    snapshot["mode"] = json!("STRICT_OTB");
    snapshot["nodes"]["root"]["mode"] = json!("STRICT_OTB");
    let illegal = &mut snapshot["nodes"]["n1"];
    illegal["mode"] = json!("STRICT_OTB");
    illegal["strictlyLegal"] = json!(false);
    illegal["strictFen"] = Value::Null;
    illegal["firstCorruptionPly"] = json!(1);
    illegal["corruption"] = json!("ILLEGAL_GEOMETRY");
    input["snapshot"] = json!(snapshot.to_string());
    assert_eq!(
        draft_request(&app, &guest, strict_run, Some(&input))
            .await
            .status(),
        StatusCode::OK
    );
    let loaded = response_body(draft_request(&app, &guest, strict_run, None).await).await;
    assert_eq!(
        serde_json::from_str::<Value>(loaded["snapshot"].as_str().unwrap()).unwrap(),
        snapshot
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn concurrent_run_start_and_lost_response_replay_create_one_run() {
    let (app, pool, repo) = fixture().await;
    let guest = repo.create_guest(1).await.unwrap();
    let position_id = "command-concurrent-position";
    position(&pool, position_id, None).await;
    let input = run_input("run-key", position_id);
    let (first, second) = tokio::join!(start(&app, &guest, &input), start(&app, &guest, &input));
    assert_eq!(first.status(), StatusCode::CREATED);
    assert_eq!(second.status(), StatusCode::CREATED);
    let result = response_body(first).await;
    assert_eq!(response_body(second).await, result);
    assert_eq!(
        response_body(start(&app, &guest, &input).await).await,
        result
    );
    assert_eq!(result["position"]["rootFen"], ROOT_FEN);

    let mut changed = input.clone();
    changed["mode"] = json!("STRICT_OTB");
    let conflict = start(&app, &guest, &changed).await;
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert_eq!(
        response_body(conflict).await["error"]["code"],
        "IDEMPOTENCY_CONFLICT"
    );

    let origins: Vec<String> =
        sqlx::query_scalar("SELECT analysis_origin FROM c2gm.runs WHERE principal_id=$1")
            .bind(&guest.principal_id)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(origins, ["FIRST_EXPOSURE"]);

    let receipt_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.command_receipts WHERE principal_id=$1")
            .bind(&guest.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(receipt_count, 1);
    let update = sqlx::query("UPDATE c2gm.command_receipts SET result='{}' WHERE principal_id=$1")
        .bind(&guest.principal_id)
        .execute(&pool)
        .await;
    assert!(update.is_err());

    let mut linked = run_input("new-command", position_id);
    linked["linkedRunId"] = result["runId"].clone();
    linked["mode"] = json!("STRICT_OTB");
    let linked = start(&app, &guest, &linked).await;
    assert_eq!(linked.status(), StatusCode::CREATED);
    let linked_id = response_body(linked).await["runId"]
        .as_str()
        .unwrap()
        .to_owned();
    let (origin, previous): (String, String) =
        sqlx::query_as("SELECT analysis_origin,linked_run_id::text FROM c2gm.runs WHERE run_id=$1")
            .bind(linked_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(origin, "REPEAT_EXPOSURE");
    assert_eq!(previous, result["runId"].as_str().unwrap());
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn rejects_inaccessible_positions_invalid_exercises_and_mode_rules() {
    let (app, pool, repo) = fixture().await;
    let guest = repo.create_guest(1).await.unwrap();
    let other = repo.create_guest(1).await.unwrap();
    let private = "command-private-position";
    position(&pool, private, Some(&other.principal_id)).await;
    let public = "command-public-position";
    position(&pool, public, None).await;
    sqlx::query("INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,verification_sha256)
                 VALUES('command-unvalidated',$1,'{}','DRAFT',NULL),
                 ('command-validated',$1,'{}','VALIDATED',$2)")
        .bind(public).bind("e".repeat(64)).execute(&pool).await.unwrap();

    for id in [private, "absent-position"] {
        let response = start(&app, &guest, &run_input("reuse", id)).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(response_body(response).await["error"]["code"], "NOT_FOUND");
    }
    let mut input = run_input("reuse", public);
    input["exerciseVersionId"] = json!("command-unvalidated");
    let response = start(&app, &guest, &input).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        response_body(response).await["error"]["code"],
        "INVALID_EXERCISE_VERSION"
    );

    input["exerciseVersionId"] = json!("command-validated");
    input["mode"] = json!("STRICT_OTB");
    for (drill, code) in [
        ("ASSISTED_EVAL_BAR", "MODE_DRILL_MISMATCH"),
        ("TIMED_MIXED_BLOCK", "TIMED_BLOCK_ROUTE_REQUIRED"),
    ] {
        input["drill"] = json!(drill);
        let response = start(&app, &guest, &input).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(response_body(response).await["error"]["code"], code);
    }
    input["drill"] = json!("MIXED");
    input["principalId"] = json!(other.principal_id);
    assert_eq!(
        start(&app, &guest, &input).await.status(),
        StatusCode::BAD_REQUEST
    );
    input.as_object_mut().unwrap().remove("principalId");
    let valid = start(&app, &guest, &input).await;
    assert_eq!(valid.status(), StatusCode::CREATED);
    let valid_run = response_body(valid).await["runId"].clone();
    assert_eq!(
        start(&app, &other, &input).await.status(),
        StatusCode::CREATED
    );
    input["commandKey"] = json!("foreign-link");
    input["linkedRunId"] = valid_run;
    assert_eq!(
        start(&app, &other, &input).await.status(),
        StatusCode::NOT_FOUND
    );

    let run_count: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.runs WHERE position_id=$1")
        .bind(public)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(run_count, 2);
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn populated_0008_upgrade_preserves_old_runs_and_uses_player_scope() {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query("CREATE DATABASE command_receipt_upgrade_fixture")
        .execute(&admin)
        .await
        .unwrap();
    let options = PgConnectOptions::from_str(&url)
        .unwrap()
        .database("command_receipt_upgrade_fixture");
    let pool = PgPool::connect_with(options).await.unwrap();
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let old = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version <= 8)
            .cloned()
            .collect(),
    );
    old.run(&pool).await.unwrap();

    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let existing = repo.create_guest(1).await.unwrap();
    let next = repo.create_guest(1).await.unwrap();
    let id = "command-upgrade-position";
    position(&pool, id, None).await;
    let mut saved: Value = sqlx::query_scalar("INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin)
          VALUES('command-upgrade-run',$1,$2,'STANDARD','MIXED','FIRST_EXPOSURE') RETURNING to_jsonb(runs)")
        .bind(&existing.principal_id).bind(id).fetch_one(&pool).await.unwrap();
    migrate(&pool).await.unwrap();
    migrate(&pool).await.unwrap();
    let loaded: Value = sqlx::query_scalar(
        "SELECT to_jsonb(r) FROM c2gm.runs r WHERE run_id='command-upgrade-run'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    for field in [
        "purpose",
        "review_policy",
        "counts_toward_mastery",
        "session_id",
        "session_ordinal",
    ] {
        saved[field] = Value::Null;
    }
    assert_eq!(saved, loaded);

    scope::link_principals_for_test(&pool, &existing.principal_id, &next.principal_id)
        .await
        .unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        ..AppState::default()
    });
    let response = start(&app, &next, &run_input("after-upgrade", id)).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let (origin, owner): (String, String) =
        sqlx::query_as("SELECT analysis_origin,principal_id::text FROM c2gm.runs WHERE run_id=$1")
            .bind(response_body(response).await["runId"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(origin, "REPEAT_EXPOSURE");
    assert_eq!(owner, next.principal_id);

    let failed_command = run_input("reject-receipt", id);
    sqlx::query("ALTER TABLE c2gm.command_receipts ADD CHECK (command_key <> 'reject-receipt')")
        .execute(&pool)
        .await
        .unwrap();
    let failure = start(&app, &next, &failed_command).await;
    assert_eq!(failure.status(), StatusCode::SERVICE_UNAVAILABLE);
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM c2gm.runs WHERE principal_id=$1),
                (SELECT count(*) FROM c2gm.command_receipts WHERE principal_id=$1)",
    )
    .bind(&next.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 1));
    drop(app);
    pool.close().await;
    sqlx::query("DROP DATABASE command_receipt_upgrade_fixture")
        .execute(&admin)
        .await
        .unwrap();
}

struct JobFixture {
    app: Router,
    pool: PgPool,
    guest: GuestCredentials,
    run: Value,
}

const JOB_MANIFEST: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

impl JobFixture {
    async fn blind(database: &str) -> (Self, Value) {
        let (_, pool, _) = isolated_submission_fixture(database).await;
        let repo = Repository::new(pool.clone(), 2, 2, 2).unwrap();
        let app = evaluator_app(&pool, &repo, JOB_MANIFEST).await;
        let guest = repo.create_guest(1).await.unwrap();
        let exemplars: Vec<Value> = serde_json::from_str(include_str!(
            "../../../docs/specification/six-skill-exemplars.json"
        ))
        .unwrap();
        let exemplar = &exemplars[2];
        let version = seed_run_context_exercise(&pool, exemplar, true).await;
        let mut snapshot = exemplar["snapshot"].clone();
        let mut input = run_input("start-blind", snapshot["positionId"].as_str().unwrap());
        input["mode"] = snapshot["mode"].clone();
        input["drill"] = snapshot["drill"].clone();
        input["exerciseVersionId"] = json!(version);
        let candidate = start(&app, &guest, &input).await;
        assert_eq!(candidate.status(), StatusCode::CREATED);
        let run = response_body(candidate).await;
        snapshot["runId"] = run["runId"].clone();
        (
            Self {
                app,
                pool,
                guest,
                run,
            },
            snapshot,
        )
    }

    async fn new(database: &str) -> Self {
        let (_, pool, repo) = isolated_submission_fixture(database).await;
        let app = evaluator_app(&pool, &repo, JOB_MANIFEST).await;
        let guest = repo.create_guest(1).await.unwrap();
        position(&pool, "job-position", None).await;
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin)
             VALUES('job-run',$1,'job-position','STANDARD','MIXED','FIRST_EXPOSURE')",
        )
        .bind(&guest.principal_id)
        .execute(&pool)
        .await
        .unwrap();
        let mut connection = pool.acquire().await.unwrap();
        let run = serde_json::to_value(run_start_view(&mut connection, "job-run").await.unwrap())
            .unwrap();
        drop(connection);
        Self {
            app,
            pool,
            guest,
            run,
        }
    }

    fn run_id(&self) -> &str {
        self.run["runId"].as_str().unwrap()
    }

    async fn append(&self, id: &str, previous: Option<&str>) -> String {
        let input = json!({"submissionId":id,"idempotencyKey":format!("accept-{id}"),
            "expectedPreviousSubmissionId":previous,"snapshot":submission_snapshot(&self.run).to_string()});
        let response = submit(&self.app, &self.guest, self.run_id(), &input).await;
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        response_body(response).await["jobId"]
            .as_str()
            .unwrap()
            .into()
    }

    async fn request(&self, job: &str, cancel: bool) -> Response {
        job_request(&self.app, &self.guest, job, cancel).await
    }

    async fn state(&self) -> String {
        sqlx::query_scalar("SELECT state FROM c2gm.runs WHERE run_id=$1")
            .bind(self.run_id())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn blind_confirm(&self, player: &GuestCredentials, key: &str) -> Response {
        self.app
            .clone()
            .oneshot(
                Request::post(format!("/api/runs/{}/blind-check", self.run_id()))
                    .header(header::AUTHORIZATION, format!("Bearer {}", player.secret))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"commandKey":key,"action":"CONFIRM"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    async fn finish_blind_fixture(&self, job: &str, status: &str, flawed: bool) {
        if status == "COMPLETE" {
            seal_completed_fixture(&self.pool, job).await;
        }
        let faults = if flawed {
            json!([{"faultId":"required-proof","nodeId":"n1","code":"AUTHORED_REQUIRED_SLOT_UNMET"}])
        } else {
            json!([])
        };
        let mut tx = self.pool.begin().await.unwrap();
        let finished: bool = sqlx::query_scalar(
            "SELECT c2gm.finish_audit($1,'fixture-finisher',1,gen_random_uuid()::text,$2,$3,NULL,'{}')",
        ).bind(job).bind(status).bind(faults).fetch_one(&mut *tx).await.unwrap();
        assert!(finished);
        chess2gm_api::audit::stage::on_job_ended(&mut tx, self.run_id())
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    async fn drop_blind_database(self, database: &str) {
        drop(self.app);
        drop_isolated_database(self.pool, database).await;
    }
}

async fn claim_fixture_job(pool: &PgPool, expected: &str) {
    let claimed: String =
        sqlx::query_scalar("SELECT job_id::text FROM c2gm.claim_job('fixture-finisher',120)")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(claimed, expected);
}

async fn response_bytes(response: Response, expected_status: StatusCode) -> Vec<u8> {
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    assert_eq!(
        status,
        expected_status,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    bytes
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn blind_revision_uses_its_reserved_slot_and_job_responses_ignore_original_assessment() {
    let mut first_responses = None;
    for (label, status, flawed) in [
        ("blind_revision_running", "RUNNING", true),
        ("blind_revision_flawed", "COMPLETE", true),
        ("blind_revision_sound", "COMPLETE", false),
        ("blind_revision_failed", "FAILED", false),
    ] {
        let (fixture, snapshot) = JobFixture::blind(label).await;
        let first = submission_command("first", "first-command", None, &snapshot);
        let accepted = submit(&fixture.app, &fixture.guest, fixture.run_id(), &first).await;
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        let original_job = response_body(accepted).await["jobId"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(fixture.state().await, "BLIND_CHECK");
        claim_fixture_job(&fixture.pool, &original_job).await;
        if status != "RUNNING" {
            fixture
                .finish_blind_fixture(&original_job, status, status == "COMPLETE" && flawed)
                .await;
        }
        assert_eq!(fixture.state().await, "BLIND_CHECK");
        let read = fixture.request(&original_job, false).await;
        assert_eq!(read.headers()[header::RETRY_AFTER], "1");
        let observed = (
            response_bytes(read, StatusCode::OK).await,
            response_bytes(
                fixture.request(&original_job, true).await,
                StatusCode::CONFLICT,
            )
            .await,
            response_bytes(
                recover_job(&fixture, "first", "blind-recover").await,
                StatusCode::CONFLICT,
            )
            .await,
        );
        assert_eq!(observed.1, observed.2);
        assert_eq!(
            serde_json::from_slice::<Value>(&observed.1).unwrap()["error"]["code"],
            "BLIND_CHECK_PENDING"
        );
        if let Some(expected) = &first_responses {
            assert_eq!(&observed, expected);
        } else {
            first_responses = Some(observed);
        }
        let allocated: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.audit_jobs")
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
        assert_eq!(allocated, 1);
        let actual: String =
            sqlx::query_scalar("SELECT state FROM c2gm.audit_jobs WHERE job_id=$1")
                .bind(&original_job)
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
        assert_eq!(actual, status);

        let mut revision =
            submission_command("revised", "revise-command", Some("first"), &snapshot);
        let denied = submit(&fixture.app, &fixture.guest, fixture.run_id(), &revision).await;
        assert_eq!(denied.status(), StatusCode::CONFLICT);
        revision["blindRevision"] = json!(true);
        let accepted = submit(&fixture.app, &fixture.guest, fixture.run_id(), &revision).await;
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        let acceptance = response_body(accepted).await;
        let later_job = acceptance["jobId"].as_str().unwrap();
        assert_eq!(
            acceptance,
            json!({"jobId":later_job,"submissionId":"revised","attemptIndex":2,"duplicate":false})
        );
        let replay = submit(&fixture.app, &fixture.guest, fixture.run_id(), &revision).await;
        assert_eq!(replay.status(), StatusCode::ACCEPTED);
        assert_eq!(
            response_body(replay).await,
            json!({"jobId":later_job,"submissionId":"revised","attemptIndex":2,"duplicate":true})
        );
        revision["blindRevision"] = json!(false);
        let conflict = submit(&fixture.app, &fixture.guest, fixture.run_id(), &revision).await;
        assert_eq!(conflict.status(), StatusCode::CONFLICT);
        assert_eq!(
            response_body(conflict).await["error"]["code"],
            "IDEMPOTENCY_CONFLICT"
        );
        let link: (String, String, i64) = sqlx::query_as(
            "SELECT s.blind_revision_of::text,j.state,
                      (SELECT count(*) FROM c2gm.review_events WHERE run_id=s.run_id AND kind='BLIND_CHECK_CONFIRMED')
             FROM c2gm.submissions s JOIN c2gm.audit_jobs j USING(submission_id) WHERE s.submission_id='revised'",
        ).fetch_one(&fixture.pool).await.unwrap();
        assert_eq!(link, ("first".into(), "QUEUED".into(), 1));

        if status == "RUNNING" {
            let cancel = fixture.request(&original_job, true).await;
            assert_eq!(cancel.status(), StatusCode::CONFLICT);
            assert_eq!(
                response_body(cancel).await["error"]["code"],
                "AUDIT_REQUIRED"
            );
            fixture
                .finish_blind_fixture(&original_job, "COMPLETE", true)
                .await;
        }
        claim_fixture_job(&fixture.pool, later_job).await;
        fixture
            .finish_blind_fixture(later_job, "COMPLETE", false)
            .await;
        if status == "FAILED" {
            assert_eq!(fixture.state().await, "RECOVERABLE_ERROR");
            let recovery = recover_job(&fixture, "first", "blind-recover").await;
            assert_eq!(recovery.status(), StatusCode::ACCEPTED);
            assert_eq!(fixture.state().await, "AUDITING");
            let recovered = response_body(recovery).await;
            let recovered_job = recovered["jobId"].as_str().unwrap();
            claim_fixture_job(&fixture.pool, recovered_job).await;
            fixture
                .finish_blind_fixture(recovered_job, "COMPLETE", false)
                .await;
        }
        assert_eq!(fixture.state().await, "RESOLVED");
        let outcome: String =
            sqlx::query_scalar("SELECT outcome FROM c2gm.resolutions WHERE run_id=$1")
                .bind(fixture.run_id())
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
        assert_eq!(
            outcome,
            if flawed {
                "UNASSISTED_CORRECTION"
            } else {
                "INITIAL_SUCCESS"
            }
        );
        let mut invalid = submission_command("late", "late-command", Some("revised"), &snapshot);
        invalid["blindRevision"] = json!(true);
        let response = submit(&fixture.app, &fixture.guest, fixture.run_id(), &invalid).await;
        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(
            response_body(response).await["error"]["code"],
            "BLIND_CHECK_UNAVAILABLE"
        );
        fixture.drop_blind_database(label).await;
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn an_inactive_player_no_longer_holds_blind_check_capacity() {
    let (fixture, snapshot) = JobFixture::blind("blind_capacity_lapses").await;
    let other = Repository::new(fixture.pool.clone(), 2, 2, 2)
        .unwrap()
        .create_guest(1)
        .await
        .unwrap();
    position(&fixture.pool, "capacity-position", None).await;
    let other_run = response_body(
        start(
            &fixture.app,
            &other,
            &run_input("other-run", "capacity-position"),
        )
        .await,
    )
    .await;
    let other_id = other_run["runId"].as_str().unwrap();
    let first = submission_command("first", "first-command", None, &snapshot);
    let accepted = submit(&fixture.app, &fixture.guest, fixture.run_id(), &first).await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let job = response_body(accepted).await["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    claim_fixture_job(&fixture.pool, &job).await;
    fixture.finish_blind_fixture(&job, "COMPLETE", false).await;
    assert_eq!(fixture.state().await, "BLIND_CHECK");
    let ordinary = submission_command("occupied", "occupy", None, &submission_snapshot(&other_run));
    let response = submit(&fixture.app, &other, other_id, &ordinary).await;
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let second_run = response_body(
        start(
            &fixture.app,
            &other,
            &run_input("other-second-run", "capacity-position"),
        )
        .await,
    )
    .await;
    let second_id = second_run["runId"].as_str().unwrap();
    let second = submission_command("second", "second", None, &submission_snapshot(&second_run));
    let refused = submit(&fixture.app, &other, second_id, &second).await;
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    sqlx::query("UPDATE c2gm.principals SET expires_at=clock_timestamp() WHERE principal_id=$1")
        .bind(&fixture.guest.principal_id)
        .execute(&fixture.pool)
        .await
        .unwrap();
    let admitted = submit(&fixture.app, &other, second_id, &second).await;
    assert_eq!(admitted.status(), StatusCode::ACCEPTED);
    fixture.drop_blind_database("blind_capacity_lapses").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn blind_confirmation_is_idempotent_and_admission_reserves_global_capacity() {
    for (label, assessed_before, flawed) in [
        ("blind_confirm_pending", false, false),
        ("blind_confirm_sound", true, false),
        ("blind_confirm_flawed", true, true),
    ] {
        let (fixture, snapshot) = JobFixture::blind(label).await;
        let other = Repository::new(fixture.pool.clone(), 2, 2, 2)
            .unwrap()
            .create_guest(1)
            .await
            .unwrap();
        let foreign = fixture.blind_confirm(&other, "foreign-confirm").await;
        assert_eq!(foreign.status(), StatusCode::NOT_FOUND);
        let first = submission_command("first", "first-command", None, &snapshot);
        let precommit = fixture.blind_confirm(&fixture.guest, "confirm").await;
        assert_eq!(precommit.status(), StatusCode::CONFLICT);

        position(&fixture.pool, "capacity-position", None).await;
        let other_run = response_body(
            start(
                &fixture.app,
                &other,
                &run_input("other-run", "capacity-position"),
            )
            .await,
        )
        .await;
        let other_id = other_run["runId"].as_str().unwrap();
        let ordinary =
            submission_command("occupied", "occupy", None, &submission_snapshot(&other_run));
        let response = submit(&fixture.app, &other, other_id, &ordinary).await;
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        let occupied = response_body(response).await["jobId"]
            .as_str()
            .unwrap()
            .to_owned();
        let refused = submit(&fixture.app, &fixture.guest, fixture.run_id(), &first).await;
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            response_body(refused).await["error"]["code"],
            "ADMISSION_UNAVAILABLE"
        );
        assert_eq!(fixture.state().await, "ANALYZING");
        let written: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM c2gm.submissions WHERE run_id=$1),
                    (SELECT count(*) FROM c2gm.review_events WHERE run_id=$1)",
        )
        .bind(fixture.run_id())
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(written, (0, 0));
        claim_fixture_job(&fixture.pool, &occupied).await;
        assert!(sqlx::query_scalar::<_, bool>(
            "SELECT c2gm.finish_audit($1,'fixture-finisher',1,'occupied-ended','FAILED','[]',NULL,'{}')"
        ).bind(occupied).fetch_one(&fixture.pool).await.unwrap());

        let accepted = submit(&fixture.app, &fixture.guest, fixture.run_id(), &first).await;
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        let job = response_body(accepted).await["jobId"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(fixture.state().await, "BLIND_CHECK");
        let competing = submission_command(
            "competing",
            "competing",
            Some("occupied"),
            &submission_snapshot(&other_run),
        );
        let refused = submit(&fixture.app, &other, other_id, &competing).await;
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        claim_fixture_job(&fixture.pool, &job).await;
        if assessed_before {
            fixture.finish_blind_fixture(&job, "COMPLETE", flawed).await;
            assert_eq!(fixture.state().await, "BLIND_CHECK");
        }
        let first_response = response_bytes(
            fixture.blind_confirm(&fixture.guest, "confirm").await,
            StatusCode::OK,
        )
        .await;
        assert_eq!(
            serde_json::from_slice::<Value>(&first_response).unwrap(),
            json!({"runId":fixture.run_id(),"confirmed":true})
        );
        if !assessed_before {
            assert_eq!(fixture.state().await, "AUDITING");
            fixture.finish_blind_fixture(&job, "COMPLETE", flawed).await;
        }
        assert_eq!(
            fixture.state().await,
            if flawed { "SELF_CHECK" } else { "RESOLVED" }
        );
        assert_eq!(
            response_bytes(
                fixture.blind_confirm(&fixture.guest, "confirm").await,
                StatusCode::OK
            )
            .await,
            first_response
        );
        assert_eq!(
            fixture
                .blind_confirm(&fixture.guest, "new-confirm")
                .await
                .status(),
            StatusCode::CONFLICT
        );
        let events: Vec<String> = sqlx::query_scalar(
            "SELECT kind FROM c2gm.review_events WHERE run_id=$1 ORDER BY sequence",
        )
        .bind(fixture.run_id())
        .fetch_all(&fixture.pool)
        .await
        .unwrap();
        let mut expected = vec!["BLIND_CHECK_OFFERED", "BLIND_CHECK_CONFIRMED"];
        if flawed {
            expected.push("SELF_CHECK_OFFERED");
        }
        assert_eq!(events, expected);
        fixture.drop_blind_database(label).await;
    }
}

async fn job_request(app: &Router, guest: &GuestCredentials, job: &str, cancel: bool) -> Response {
    let request = if cancel {
        Request::post(format!("/api/jobs/{job}/cancel"))
    } else {
        Request::get(format!("/api/jobs/{job}"))
    };
    app.clone()
        .oneshot(
            request
                .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn assert_job_progress(response: Response, expected: &str) {
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let terminal = matches!(expected, "COMPLETE" | "PARTIAL" | "FAILED" | "CANCELLED");
    if terminal {
        assert!(!response.headers().contains_key(header::RETRY_AFTER));
        assert_eq!(
            response_body(response).await,
            json!({"kind":"AUDIT","state":expected})
        );
    } else {
        assert_eq!(response.headers()[header::RETRY_AFTER], "1");
        assert_eq!(
            response_body(response).await,
            json!({"kind":"AUDIT","state":expected,"retryAfterMs":1000})
        );
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn job_progress_only_exposes_scoped_operational_state() {
    let fixture = JobFixture::new("job_progress_fixture").await;
    let first = fixture.append("first", None).await;
    assert_job_progress(fixture.request(&first, false).await, "QUEUED").await;
    let other = Repository::new(fixture.pool.clone(), 2, 4, 64)
        .unwrap()
        .create_guest(1)
        .await
        .unwrap();
    for cancel in [false, true] {
        let missing = fixture.request("does-not-exist", cancel).await;
        let foreign = job_request(&fixture.app, &other, &first, cancel).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(foreign.status(), StatusCode::NOT_FOUND);
        assert_eq!(response_body(missing).await, response_body(foreign).await);
    }
    scope::link_principals_for_test(
        &fixture.pool,
        &fixture.guest.principal_id,
        &other.principal_id,
    )
    .await
    .unwrap();
    assert_job_progress(
        job_request(&fixture.app, &other, &first, false).await,
        "QUEUED",
    )
    .await;

    let claimed: String =
        sqlx::query_scalar("SELECT job_id::text FROM c2gm.claim_job('job-test-worker',30)")
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
    assert_eq!(claimed, first);
    assert_job_progress(fixture.request(&first, false).await, "RUNNING").await;
    let response = fixture.request(&first, true).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(response_body(response).await, json!({"state":"CANCELLED"}));
    assert_job_progress(fixture.request(&first, false).await, "CANCELLED").await;
    let state: String = sqlx::query_scalar("SELECT state FROM c2gm.runs WHERE run_id=$1")
        .bind(fixture.run_id())
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
    assert_eq!(state, "RECOVERABLE_ERROR");
    let snapshot_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions WHERE run_id=$1")
            .bind(fixture.run_id())
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
    assert_eq!(snapshot_count, 1);

    let mut previous = "first";
    for (id, state) in [
        ("complete", "COMPLETE"),
        ("partial", "PARTIAL"),
        ("failed", "FAILED"),
    ] {
        let job = fixture.append(id, Some(previous)).await;
        sqlx::query("UPDATE c2gm.audit_jobs SET state=$2 WHERE job_id=$1")
            .bind(&job)
            .bind(state)
            .execute(&fixture.pool)
            .await
            .unwrap();
        assert_job_progress(fixture.request(&job, false).await, state).await;
        let response = fixture.request(&job, true).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response_body(response).await, json!({"state":state}));
        previous = id;
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn job_cancellation_and_publication_serialize_under_the_run_lock() {
    let fixture = JobFixture::new("job_cancel_race_fixture").await;
    let first = fixture.append("first", None).await;
    let finish_sql = "SELECT c2gm.finish_audit($1,'fixture-finisher',1,$2,$3,'[]',NULL,'{}')";
    let mut finishing = fixture.pool.begin().await.unwrap();
    let finishing_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *finishing)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>(
            "SELECT job_id::text FROM c2gm.claim_job('fixture-finisher',30)"
        )
        .fetch_one(&fixture.pool)
        .await
        .unwrap(),
        first,
    );
    seal_completed_fixture(&fixture.pool, &first).await;
    assert!(
        sqlx::query_scalar::<_, bool>(finish_sql)
            .bind(&first)
            .bind("first-finished")
            .bind("COMPLETE")
            .fetch_one(&mut *finishing)
            .await
            .unwrap()
    );
    let cancellation = fixture.request(&first, true);
    let release_finish = async {
        wait_for_job_race(&fixture.pool, finishing_pid).await;
        finishing.commit().await.unwrap();
    };
    let (response, ()) = tokio::join!(cancellation, release_finish);
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response_body(response).await, json!({"state":"COMPLETE"}));

    let later = fixture.append("later", Some("first")).await;
    assert_eq!(
        sqlx::query_scalar::<_, String>(
            "SELECT job_id::text FROM c2gm.claim_job('fixture-finisher',30)"
        )
        .fetch_one(&fixture.pool)
        .await
        .unwrap(),
        later,
    );
    sqlx::raw_sql(
        "CREATE FUNCTION c2gm.pause_cancel_for_test() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock(64329001); RETURN NEW; END $$;
         CREATE TRIGGER pause_cancel_for_test AFTER UPDATE ON c2gm.audit_jobs
          FOR EACH ROW WHEN (NEW.state='CANCELLED') EXECUTE FUNCTION c2gm.pause_cancel_for_test()",
    )
    .execute(&fixture.pool)
    .await
    .unwrap();
    let mut gate = fixture.pool.begin().await.unwrap();
    let gate_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *gate)
        .await
        .unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(64329001)")
        .execute(&mut *gate)
        .await
        .unwrap();
    let cancellation = fixture.request(&later, true);
    let later_finish = async {
        let canceller_pid = wait_for_job_race(&fixture.pool, gate_pid).await;
        let finish = sqlx::query_scalar::<_, bool>(finish_sql)
            .bind(&later)
            .bind("stale-audit")
            .bind("PARTIAL")
            .fetch_one(&fixture.pool);
        let release_cancel = async {
            wait_for_job_race(&fixture.pool, canceller_pid).await;
            gate.commit().await.unwrap();
        };
        let (finished, ()) = tokio::join!(finish, release_cancel);
        assert!(!finished.unwrap());
    };
    let (response, ()) = tokio::join!(cancellation, later_finish);
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response_body(response).await, json!({"state":"CANCELLED"}));
    let audits: Vec<String> = sqlx::query_scalar("SELECT audit_id::text FROM c2gm.audits")
        .fetch_all(&fixture.pool)
        .await
        .unwrap();
    assert_eq!(audits, ["first-finished"]);
    let baseline: String = sqlx::query_scalar(
        "SELECT audit_id::text FROM c2gm.audit_baselines WHERE submission_id='first'",
    )
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(baseline, "first-finished");
}

async fn wait_for_job_race(pool: &PgPool, blocker: i32) -> i32 {
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let blocked: Option<i32> = sqlx::query_scalar(
                "SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) LIMIT 1",
            )
            .bind(blocker)
            .fetch_optional(pool)
            .await
            .unwrap();
            if let Some(blocked) = blocked {
                break blocked;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("expected the competing command to wait on its PostgreSQL lock")
}

async fn recover_job(fixture: &JobFixture, submission: &str, key: &str) -> Response {
    fixture
        .app
        .clone()
        .oneshot(
            Request::post(format!("/api/submissions/{submission}/recover"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {}", fixture.guest.secret),
                )
                .body(Body::from(json!({"commandKey":key}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn recovery_is_idempotent_bounded_and_keeps_the_original_attempt() {
    let fixture = JobFixture::new("recovery_bounds_fixture").await;
    let initial = fixture.append("first", None).await;
    assert_eq!(
        recover_job(&fixture, "missing", "recover").await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        recover_job(&fixture, "first", "still-live").await.status(),
        StatusCode::CONFLICT
    );
    let claimed: String =
        sqlx::query_scalar("SELECT job_id::text FROM c2gm.claim_job('recovery-test',30)")
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
    assert_eq!(claimed, initial);
    assert_eq!(
        recover_job(&fixture, "first", "running").await.status(),
        StatusCode::CONFLICT
    );
    let response = fixture.request(&initial, true).await;
    assert_eq!(response.status(), StatusCode::OK);

    sqlx::query("ALTER TABLE c2gm.command_receipts ADD CHECK (command_key<>'fail-receipt')")
        .execute(&fixture.pool)
        .await
        .unwrap();
    assert_eq!(
        recover_job(&fixture, "first", "fail-receipt")
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let after_rejected_receipt: (String, i64) = sqlx::query_as(
        "SELECT state,(SELECT count(*) FROM c2gm.audit_jobs WHERE kind='RECOVERY')
         FROM c2gm.runs WHERE run_id=$1",
    )
    .bind(fixture.run_id())
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(after_rejected_receipt, ("RECOVERABLE_ERROR".into(), 0));

    let (a, b) = tokio::join!(
        recover_job(&fixture, "first", "racing-a"),
        recover_job(&fixture, "first", "racing-b"),
    );
    let (accepted, rejected, winning_key) = if a.status() == StatusCode::ACCEPTED {
        (a, b, "racing-a")
    } else {
        (b, a, "racing-b")
    };
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert_eq!(rejected.status(), StatusCode::CONFLICT);
    let receipt = response_body(accepted).await;
    let recovery = receipt["jobId"].as_str().unwrap();
    assert_eq!(receipt, json!({"jobId":recovery,"state":"QUEUED"}));
    assert_eq!(
        response_body(recover_job(&fixture, "first", winning_key).await).await,
        receipt
    );
    let job: (String, String, String, bool) = sqlx::query_as(
        "SELECT j.kind,j.manifest_sha256::text,r.state,j.input_sha256=s.snapshot_sha256
         FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id)
         JOIN c2gm.runs r USING(run_id) WHERE j.job_id=$1",
    )
    .bind(recovery)
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(
        job,
        (
            "RECOVERY".into(),
            JOB_MANIFEST.into(),
            "AUDITING".into(),
            true
        )
    );
    let blocked = sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,kind)
        SELECT 'duplicate-live-job',submission_id,manifest_sha256,input_sha256,'RECOVERY'
        FROM c2gm.audit_jobs WHERE job_id=$1",
    )
    .bind(recovery)
    .execute(&fixture.pool)
    .await
    .unwrap_err();
    assert_eq!(
        blocked.as_database_error().unwrap().code().as_deref(),
        Some("23505")
    );

    let response = fixture.request(recovery, true).await;
    assert_eq!(response_body(response).await, json!({"state":"CANCELLED"}));
    let wrong_manifest: String = "a".repeat(64);
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(&wrong_manifest)
        .execute(&fixture.pool)
        .await
        .unwrap();
    let wrong = sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,kind)
         SELECT 'wrong-manifest',submission_id,$2,input_sha256,'RECOVERY'
         FROM c2gm.audit_jobs WHERE job_id=$1",
    )
    .bind(&initial)
    .bind(wrong_manifest)
    .execute(&fixture.pool)
    .await
    .unwrap_err();
    assert_eq!(
        wrong.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    let second = recover_job(&fixture, "first", "second-recovery").await;
    assert_eq!(second.status(), StatusCode::ACCEPTED);
    let second = response_body(second).await;
    assert_eq!(
        fixture
            .request(second["jobId"].as_str().unwrap(), true)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        recover_job(&fixture, "first", "beyond-limit")
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM c2gm.submissions),
            (SELECT count(*) FROM c2gm.audit_jobs WHERE kind='RECOVERY'),
            (SELECT count(*) FROM c2gm.audit_jobs WHERE kind='INITIAL')",
    )
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 2, 1));
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn successful_recovery_becomes_the_original_submission_baseline() {
    let fixture = JobFixture::new("recovery_baseline_fixture").await;
    let first = fixture.append("first", None).await;
    sqlx::query("UPDATE c2gm.audit_jobs SET state='FAILED' WHERE job_id=$1")
        .bind(first)
        .execute(&fixture.pool)
        .await
        .unwrap();
    let response = recover_job(&fixture, "first", "recover").await;
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let receipt = response_body(response).await;
    let recovery = receipt["jobId"].as_str().unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>(
            "SELECT job_id::text FROM c2gm.claim_job('fixture-finisher',30)"
        )
        .fetch_one(&fixture.pool)
        .await
        .unwrap(),
        recovery,
    );
    seal_completed_fixture(&fixture.pool, recovery).await;
    assert!(sqlx::query_scalar::<_, bool>(
        "SELECT c2gm.finish_audit($1,'fixture-finisher',1,'recovered-audit','COMPLETE','[]',NULL,'{}')",
    ).bind(recovery).fetch_one(&fixture.pool).await.unwrap());
    assert_eq!(
        recover_job(&fixture, "first", "new-after-baseline")
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        response_body(recover_job(&fixture, "first", "recover").await).await,
        receipt
    );
    let baseline: (String, String) =
        sqlx::query_as("SELECT submission_id::text,audit_id::text FROM c2gm.audit_baselines")
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
    assert_eq!(baseline, ("first".into(), "recovered-audit".into()));
}

async fn seal_completed_fixture(pool: &PgPool, job: &str) {
    let digest = planning::populate_fixture_plan(pool, job).await;
    sqlx::query(
        "UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=1 WHERE job_id=$1",
    ).bind(job).execute(pool).await.unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'fixture-finisher',1,$2)")
            .bind(job)
            .bind(digest)
            .fetch_one(pool)
            .await
            .unwrap()
    );
}
