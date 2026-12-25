use std::{path::Path, str::FromStr};

use chess2gm_api::storage::{
    StorageError,
    exercises::{
        ExerciseItem, ExercisePosition, ExerciseVersionDraft, ItemAccess, exercise_version,
        insert_exercise_version, insert_item, insert_position,
    },
    migrate,
};
use chess2gm_contracts::exercise::{
    ExerciseMetadata, ExercisePool, ExerciseRights, ExerciseSkill, ExerciseSource, TruthSourceType,
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};

const ROOT: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const KEY: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -";

async fn database(name: &str) -> PgPool {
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
    let ddl: String = sqlx::query_scalar("SELECT format('CREATE DATABASE %I',$1::text)")
        .bind(name)
        .fetch_one(&admin)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(ddl))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    PgPool::connect_with(PgConnectOptions::from_str(&url).unwrap().database(name))
        .await
        .unwrap()
}

async fn drop_database(pool: PgPool, name: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let ddl: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(ddl))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

async fn fixture(name: &str) -> PgPool {
    let pool = database(name).await;
    migrate(&pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('owner','ACCOUNT'),('other','ACCOUNT')")
        .execute(&pool).await.unwrap();
    pool
}

fn exemplars() -> Vec<Value> {
    serde_json::from_str(include_str!(
        "../../../docs/specification/six-skill-exemplars.json"
    ))
    .unwrap()
}

fn item(id: &str, owner: Option<&str>, pool: ExercisePool) -> ExerciseItem {
    ExerciseItem {
        item_id: id.into(),
        owner_principal_id: owner.map(str::to_owned),
        pool,
        source: ExerciseSource {
            source_id: "synthetic".into(),
            rights_tag: ExerciseRights::Synthetic,
            locator: "exercise metadata fixture".into(),
        },
        access: ItemAccess::Free,
    }
}

fn position(id: &str, owner: Option<&str>) -> ExercisePosition {
    ExercisePosition {
        position_id: id.into(),
        root_fen: ROOT.into(),
        history: serde_json::from_value(json!({
            "startFen":ROOT,"moves":[],"completeness":"COMPLETE",
        }))
        .unwrap(),
        provenance: json!({}),
        rights: ExerciseRights::Synthetic,
        owner_principal_id: owner.map(str::to_owned),
    }
}

fn version(id: &str, item: &str, position: &str) -> ExerciseVersionDraft {
    ExerciseVersionDraft {
        exercise_version_id: id.into(),
        position_id: position.into(),
        metadata: serde_json::from_value(json!({
            "itemId":item,"versionNumber":1,"skill":"CALCULATION","theme":"alternatives",
            "depth":"DEEP_ANALYSIS","truthSourceType":"RUBRIC","defaultReviewPolicy":"STAGED",
            "interaction":"SINGLE","answerKind":"TREE","difficultyBand":3,
            "reviewForm":"SAME_THEME","mustKnow":false,"drill":"MIXED",
            "prompt":{"question":"Compare the replies.","closedAnswer":null,"reasons":[],"freeTextReason":false},
        })).unwrap(),
        truth: json!({"kind":"RUBRIC","rubric":{}}),
    }
}

fn is_check_violation(error: StorageError) -> bool {
    matches!(error, StorageError::Database(error)
        if error.as_database_error().and_then(|err| err.code()).as_deref() == Some("23514"))
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn stores_each_truth_source_and_normalizes_the_exemplar_positions() {
    let pool = fixture("exercise_sources").await;
    let mut seen = Vec::new();
    for exemplar in exemplars() {
        let exercise = &exemplar["exercise"];
        let snapshot = &exemplar["snapshot"];
        let truth_type: TruthSourceType =
            serde_json::from_value(exercise["truthSourceType"].clone()).unwrap();
        if !seen.contains(&truth_type) {
            seen.push(truth_type);
        }
        let position = ExercisePosition {
            position_id: exercise["positionId"].as_str().unwrap().into(),
            root_fen: snapshot["rootFen"].as_str().unwrap().into(),
            history: serde_json::from_value(snapshot["history"].clone()).unwrap(),
            provenance: json!({"fixture":exemplar["id"]}),
            rights: ExerciseRights::Synthetic,
            owner_principal_id: None,
        };
        let mut definition = exercise.as_object().unwrap().clone();
        for key in [
            "exerciseVersionId",
            "positionId",
            "positionKey",
            "source",
            "pool",
        ] {
            definition.remove(key);
        }
        definition.insert("versionNumber".into(), json!(1));
        let metadata: ExerciseMetadata = serde_json::from_value(Value::Object(definition)).unwrap();
        let version = ExerciseVersionDraft {
            exercise_version_id: exercise["exerciseVersionId"].as_str().unwrap().into(),
            position_id: position.position_id.clone(),
            metadata: metadata.clone(),
            truth: exemplar["truth"].clone(),
        };
        let item = ExerciseItem {
            item_id: metadata.item_id.clone(),
            pool: serde_json::from_value(exercise["pool"].clone()).unwrap(),
            owner_principal_id: None,
            source: serde_json::from_value(exercise["source"].clone()).unwrap(),
            access: ItemAccess::Free,
        };
        let mut tx = pool.begin().await.unwrap();
        insert_item(&mut tx, &item).await.unwrap();
        let key = insert_position(&mut tx, &position).await.unwrap();
        assert_eq!(key, exercise["positionKey"].as_str().unwrap());
        insert_exercise_version(&mut tx, &version).await.unwrap();
        tx.commit().await.unwrap();
        let stored = exercise_version(&pool, "owner", &version.exercise_version_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.position_key.as_deref(), Some(key.as_str()));
        assert_eq!(stored.item.as_ref(), Some(&item));
        assert_eq!(stored.metadata.as_ref(), Some(&metadata));
        assert_eq!(stored.truth_source_type, truth_type);
        assert_eq!(stored.truth, version.truth);
        assert_eq!(stored.status, "DRAFT");
        assert_eq!(
            serde_json::to_value(stored.metadata.unwrap().prompt).unwrap(),
            exercise["prompt"]
        );
    }
    assert_eq!(seen.len(), 6);
    drop_database(pool, "exercise_sources").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn refuses_incomplete_metadata_invalid_prompts_and_mismatched_owners() {
    let pool = fixture("exercise_guards").await;
    let mut connection = pool.acquire().await.unwrap();
    insert_item(
        &mut connection,
        &item("shared", None, ExercisePool::Training),
    )
    .await
    .unwrap();
    insert_item(
        &mut connection,
        &item("private", Some("owner"), ExercisePool::Training),
    )
    .await
    .unwrap();
    assert!(is_check_violation(
        insert_item(
            &mut connection,
            &item("benchmark", Some("owner"), ExercisePool::Benchmark)
        )
        .await
        .unwrap_err()
    ));
    assert_eq!(
        insert_position(&mut connection, &position("shared-position", None))
            .await
            .unwrap(),
        KEY
    );
    insert_position(&mut connection, &position("owner-position", Some("owner")))
        .await
        .unwrap();
    insert_position(&mut connection, &position("other-position", Some("other")))
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('unkeyed',$1,'{}','{}','SYNTHETIC')",
    )
    .bind(ROOT)
    .execute(&mut *connection)
    .await
    .unwrap();
    for (item_id, position_id) in [
        ("shared", "owner-position"),
        ("private", "shared-position"),
        ("private", "other-position"),
        ("shared", "unkeyed"),
    ] {
        assert!(
            is_check_violation(
                insert_exercise_version(&mut connection, &version("invalid", item_id, position_id))
                    .await
                    .unwrap_err()
            ),
            "{item_id} {position_id}"
        );
    }
    let error = sqlx::query(
        "INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,item_id)
         VALUES('partial','shared-position','{}','DRAFT','shared')",
    )
    .execute(&mut *connection)
    .await
    .unwrap_err();
    assert!(is_check_violation(error.into()));

    let mut invalid_prompt = version("bad-prompt", "shared", "shared-position");
    invalid_prompt.metadata.prompt.question = Some("x".repeat(301));
    assert!(matches!(
        insert_exercise_version(&mut connection, &invalid_prompt).await,
        Err(StorageError::Invalid("INVALID_EXERCISE_PROMPT"))
    ));
    assert!(
        sqlx::query("UPDATE c2gm.items SET pool='BENCHMARK' WHERE item_id='shared'")
            .execute(&mut *connection)
            .await
            .is_err()
    );
    insert_exercise_version(
        &mut connection,
        &version("owned", "private", "owner-position"),
    )
    .await
    .unwrap();
    assert!(
        exercise_version(&pool, "owner", "owned")
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        exercise_version(&pool, "other", "owned")
            .await
            .unwrap()
            .is_none()
    );
    let wrong_key = sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('wrong-key',$1,'{}','{}','SYNTHETIC',$2)",
    ).bind(ROOT).bind(KEY.replace(" w ", " b ")).execute(&mut *connection).await.unwrap_err();
    assert!(is_check_violation(wrong_key.into()));
    drop(connection);
    drop_database(pool, "exercise_guards").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn concurrent_versions_cannot_change_the_skill_of_one_item() {
    let pool = fixture("exercise_concurrent_versions").await;
    let mut first = pool.acquire().await.unwrap();
    let mut second = pool.acquire().await.unwrap();
    insert_item(&mut first, &item("item", None, ExercisePool::Training))
        .await
        .unwrap();
    insert_position(&mut first, &position("board", None))
        .await
        .unwrap();
    let one = version("version-one", "item", "board");
    let mut two = version("version-two", "item", "board");
    two.metadata.version_number = 2u64.try_into().unwrap();
    two.metadata.skill = ExerciseSkill::Strategy;
    let (a, b) = tokio::join!(
        insert_exercise_version(&mut first, &one),
        insert_exercise_version(&mut second, &two)
    );
    let refused = match (a, b) {
        (Ok(()), Err(error)) | (Err(error), Ok(())) => error,
        _ => panic!("one version must establish the item's skill"),
    };
    assert!(is_check_violation(refused));
    let stored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.exercise_versions WHERE item_id='item'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, 1);
    drop(first);
    drop(second);
    drop_database(pool, "exercise_concurrent_versions").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn populated_upgrade_keeps_unkeyed_positions_and_legacy_rubric_versions() {
    let pool = database("exercise_upgrade").await;
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let previous = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 18)
            .cloned()
            .collect(),
    );
    previous.run(&pool).await.unwrap();
    let raw = json!({"rubricId":"legacy","version":"1"});
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('legacy',$1,'{}','{}','SYNTHETIC')",
    )
    .bind(ROOT)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,verification_sha256)
         VALUES('legacy','legacy',$1,'VALIDATED',$2)",
    ).bind(&raw).bind("a".repeat(64)).execute(&pool).await.unwrap();
    migrate(&pool).await.unwrap();
    let stored = exercise_version(&pool, "any-viewer", "legacy")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.status, "VALIDATED");
    assert_eq!(stored.truth_source_type, TruthSourceType::Rubric);
    assert_eq!(stored.truth, raw);
    assert!(stored.position_key.is_none() && stored.metadata.is_none() && stored.item.is_none());
    drop_database(pool, "exercise_upgrade").await;
}

fn validated_run_fixtures_tree(run_id: &str, position_id: &str) -> String {
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut tree: Value = serde_json::from_str(fixtures[0]["input"].as_str().unwrap()).unwrap();
    tree["runId"] = json!(run_id);
    tree["positionId"] = json!(position_id);
    tree["history"] = json!({"startFen": ROOT, "moves": [], "completeness": "COMPLETE"});
    tree.to_string()
}

fn current_version_test_app(pool: PgPool, repo: chess2gm_api::storage::Repository) -> axum::Router {
    chess2gm_api::router(chess2gm_api::AppState {
        database: Some(pool),
        repository: Some(repo),
        guest: chess2gm_api::GuestConfig::default(),
        audit_engine_verified: true,
        ..chess2gm_api::AppState::default()
    })
}

fn start_run_body(
    command_key: &str,
    position_id: &str,
    exercise_version_id: &str,
    purpose: &str,
) -> Value {
    json!({
        "commandKey": command_key,
        "positionId": position_id,
        "exerciseVersionId": exercise_version_id,
        "mode": "STANDARD",
        "drill": "MIXED",
        "linkedRunId": null,
        "purpose": purpose,
    })
}

async fn post_run_json(
    app: &axum::Router,
    guest: &chess2gm_api::storage::GuestCredentials,
    body: &Value,
) -> (axum::http::StatusCode, Value) {
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let response = app
        .clone()
        .oneshot(
            axum::http::Request::post("/api/runs")
                .header(axum::http::header::CONTENT_TYPE, "application/json")
                .header(
                    axum::http::header::AUTHORIZATION,
                    format!("Bearer {}", guest.secret),
                )
                .body(axum::body::Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn insert_validated_item_version(
    pool: &PgPool,
    id: &str,
    item_id: &str,
    position_id: &str,
    version_number: u64,
) {
    let mut draft = version(id, item_id, position_id);
    draft.metadata.version_number = version_number.try_into().unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
            exercise_version_id,position_id,rubric,status,verification_sha256,item_id,version_number,
            skill,theme,depth,truth_source_type,default_review_policy,interaction,answer_kind,
            difficulty_band,review_form,must_know,drill,prompt
         )
         SELECT $1,$2,$3,'VALIDATED',$4,m->>'itemId',(m->>'versionNumber')::bigint,
                m->>'skill',m->>'theme',m->>'depth',m->>'truthSourceType',m->>'defaultReviewPolicy',
                m->>'interaction',m->>'answerKind',(m->>'difficultyBand')::smallint,m->>'reviewForm',
                (m->>'mustKnow')::boolean,m->>'drill',m->'prompt'
         FROM (SELECT $5::jsonb AS m) metadata",
    )
    .bind(&draft.exercise_version_id)
    .bind(&draft.position_id)
    .bind(&draft.truth)
    .bind("d".repeat(64))
    .bind(sqlx::types::Json(&draft.metadata))
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn current_version_and_withdrawal_govern_new_runs_only() {
    use chess2gm_api::storage::{
        Repository,
        exercises::{CurrentExerciseVersion, current_version},
    };

    let pool = fixture("current_version_withdrawal").await;
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"purpose\":\"REVIEW_FIXTURE\"}') ON CONFLICT DO NOTHING")
        .bind("c".repeat(64))
        .execute(&pool)
        .await
        .unwrap();
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let guest = repo.create_guest(1).await.unwrap();
    let app = current_version_test_app(pool.clone(), repo.clone());

    let mut conn = pool.acquire().await.unwrap();
    insert_item(&mut conn, &item("cv-item", None, ExercisePool::Training))
        .await
        .unwrap();
    insert_position(&mut conn, &position("cv-pos", None))
        .await
        .unwrap();
    assert_eq!(current_version(&mut conn, "cv-item").await.unwrap(), None);

    // Version 1 VALIDATED: run starts normally.
    insert_validated_item_version(&pool, "cv-v1", "cv-item", "cv-pos", 1).await;
    let cur = current_version(&mut conn, "cv-item")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        cur,
        CurrentExerciseVersion {
            exercise_version_id: "cv-v1".into(),
            position_id: "cv-pos".into(),
            item_id: "cv-item".into(),
            version_number: 1,
            status: "VALIDATED".into(),
            verification_sha256: Some("d".repeat(64)),
        }
    );

    let (status, v1_run) = post_run_json(
        &app,
        &guest,
        &json!({
            "commandKey": "start-v1",
            "positionId": "cv-pos",
            "exerciseVersionId": "cv-v1",
            "mode": "STANDARD",
            "drill": "MIXED",
            "linkedRunId": null,
            "purpose": "PRACTICE"
        }),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::CREATED);
    assert_eq!(v1_run["runContext"]["countsTowardMastery"], true);
    let existing_v1_run_id = v1_run["runId"].as_str().unwrap().to_owned();

    // Version 2 DRAFT withdraws the item for counted runs on v1 and v2.
    let mut v2 = version("cv-v2", "cv-item", "cv-pos");
    v2.metadata.version_number = 2u64.try_into().unwrap();
    insert_exercise_version(&mut conn, &v2).await.unwrap();
    let cur = current_version(&mut conn, "cv-item")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cur.exercise_version_id, "cv-v2");
    assert_eq!(cur.version_number, 2);
    assert_eq!(cur.status, "DRAFT");

    for (key, purpose) in [("v1-practice", "PRACTICE"), ("v1-review", "REVIEW")] {
        let (status, err) = post_run_json(
            &app,
            &guest,
            &start_run_body(key, "cv-pos", "cv-v1", purpose),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::CONFLICT);
        assert_eq!(err["error"]["code"], "ITEM_VERSION_NOT_CURRENT");
    }
    let uncounted_v1_err = sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('uncounted-v1',$1,'cv-pos','cv-v1','STANDARD','MIXED','FIRST_EXPOSURE','LESSON_ATTEMPT','STAGED',false)",
    )
    .bind(&guest.principal_id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(is_check_violation(StorageError::Database(uncounted_v1_err)));

    let db_err = sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('counted-v2',$1,'cv-pos','cv-v2','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(&guest.principal_id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(is_check_violation(StorageError::Database(db_err)));

    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('uncounted-v2-sql',$1,'cv-pos','cv-v2','STANDARD','MIXED','FIRST_EXPOSURE','LESSON_ATTEMPT','STAGED',false)",
    )
    .bind(&guest.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (status, v2_run) = post_run_json(
        &app,
        &guest,
        &start_run_body("v2-practice", "cv-pos", "cv-v2", "PRACTICE"),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::CREATED);
    assert_eq!(v2_run["runContext"]["countsTowardMastery"], false);

    // Run started on v1 before v2 still accepts its commit.
    let v1_tree = validated_run_fixtures_tree(&existing_v1_run_id, "cv-pos");
    let accepted = repo
        .accept_submission(
            &guest.principal_id,
            "commit-v1",
            "commit-v1-key",
            &"c".repeat(64),
            &v1_tree,
        )
        .await
        .unwrap();
    assert!(!accepted.duplicate);

    // Version 3 VALIDATED: only v3 may start new runs.
    insert_validated_item_version(&pool, "cv-v3", "cv-item", "cv-pos", 3).await;
    assert_eq!(
        current_version(&mut conn, "cv-item")
            .await
            .unwrap()
            .unwrap()
            .exercise_version_id,
        "cv-v3"
    );
    for (key, version_id) in [("v1-after-v3", "cv-v1"), ("v2-after-v3", "cv-v2")] {
        let (status, err) = post_run_json(
            &app,
            &guest,
            &start_run_body(key, "cv-pos", version_id, "PRACTICE"),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::CONFLICT);
        assert_eq!(err["error"]["code"], "ITEM_VERSION_NOT_CURRENT");
    }
    let (status, v3_run) = post_run_json(
        &app,
        &guest,
        &start_run_body("v3-start", "cv-pos", "cv-v3", "PRACTICE"),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::CREATED);
    assert_eq!(v3_run["runContext"]["countsTowardMastery"], true);

    // Legacy itemless version continues to work.
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,verification_sha256)
         VALUES('cv-legacy','cv-pos','{}','VALIDATED',$1)",
    )
    .bind("d".repeat(64))
    .execute(&pool)
    .await
    .unwrap();
    let (status, legacy_run) = post_run_json(
        &app,
        &guest,
        &start_run_body("legacy-start", "cv-pos", "cv-legacy", "PRACTICE"),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::CREATED);
    assert_eq!(legacy_run["runContext"]["countsTowardMastery"], true);
    drop(conn);
    drop(repo);
    drop(app);
    drop_database(pool, "current_version_withdrawal").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn concurrent_version_insert_and_run_start_serialize_per_item() {
    use chess2gm_api::storage::Repository;

    let pool = fixture("concurrent_current_version").await;
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let guest = repo.create_guest(1).await.unwrap();
    let app = current_version_test_app(pool.clone(), repo);

    let mut conn = pool.acquire().await.unwrap();
    insert_item(&mut conn, &item("race-item", None, ExercisePool::Training))
        .await
        .unwrap();
    insert_position(&mut conn, &position("race-pos", None))
        .await
        .unwrap();
    insert_validated_item_version(&pool, "race-v1", "race-item", "race-pos", 1).await;

    let mut tx = pool.begin().await.unwrap();
    let mut v2 = version("race-v2", "race-item", "race-pos");
    v2.metadata.version_number = 2u64.try_into().unwrap();
    insert_exercise_version(&mut tx, &v2).await.unwrap();

    let app_clone = app.clone();
    let guest_secret = guest.secret.clone();
    let start_task = tokio::spawn(async move {
        let creds = chess2gm_api::storage::GuestCredentials {
            principal_id: String::new(),
            secret: guest_secret,
        };
        post_run_json(
            &app_clone,
            &creds,
            &start_run_body("race-start", "race-pos", "race-v1", "PRACTICE"),
        )
        .await
    });

    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    assert!(!start_task.is_finished());
    tx.commit().await.unwrap();

    let (status, body) = start_task.await.unwrap();
    assert_eq!(status, axum::http::StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "ITEM_VERSION_NOT_CURRENT");
    drop(conn);
    drop(app);
    drop_database(pool, "concurrent_current_version").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn populated_upgrade_adds_current_exercise_versions_and_guard() {
    let pool = database("populated_current_version_upgrade").await;
    let mut previous = Migrator::new(std::path::Path::new("migrations"))
        .await
        .unwrap();
    previous
        .migrations
        .to_mut()
        .retain(|migration| migration.version <= 26);
    previous.run(&pool).await.unwrap();

    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('up-owner','ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"purpose\":\"REVIEW_FIXTURE\"}') ON CONFLICT DO NOTHING")
        .bind("c".repeat(64))
        .execute(&pool)
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,source,rights_tag)
         VALUES('up-item','TRAINING',$1,($1::jsonb)->>'rightsTag')",
    )
    .bind(sqlx::types::Json(
        &item("up-item", None, ExercisePool::Training).source,
    ))
    .execute(&pool)
    .await
    .unwrap();
    insert_position(&mut conn, &position("up-pos", None))
        .await
        .unwrap();
    insert_validated_item_version(&pool, "up-v1", "up-item", "up-pos", 1).await;
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('up-active-v1','up-owner','up-pos','up-v1','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let mut v2 = version("up-v2", "up-item", "up-pos");
    v2.metadata.version_number = 2u64.try_into().unwrap();
    insert_exercise_version(&mut conn, &v2).await.unwrap();

    migrate(&pool).await.unwrap();

    let current = chess2gm_api::storage::exercises::current_version(&mut conn, "up-item")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(current.exercise_version_id, "up-v2");

    let repo = chess2gm_api::storage::Repository::new(pool.clone(), 4, 20, 100).unwrap();
    repo.accept_submission(
        "up-owner",
        "up-v1-sub",
        "up-v1-sub-key",
        &"c".repeat(64),
        &validated_run_fixtures_tree("up-active-v1", "up-pos"),
    )
    .await
    .unwrap();

    let err = sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('up-new-v1','up-owner','up-pos','up-v1','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(is_check_violation(StorageError::Database(err)));

    let counted_v2_err = sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('up-counted-v2','up-owner','up-pos','up-v2','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(is_check_violation(StorageError::Database(counted_v2_err)));

    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('up-uncounted-v2','up-owner','up-pos','up-v2','STANDARD','MIXED','FIRST_EXPOSURE','LESSON_ATTEMPT','STAGED',false)",
    )
    .execute(&pool)
    .await
    .unwrap();
    drop(conn);
    drop_database(pool, "populated_current_version_upgrade").await;
}
