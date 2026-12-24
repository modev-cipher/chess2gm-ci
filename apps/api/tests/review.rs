use chess2gm_api::{
    audit::stage::reconcile_ended_jobs,
    review::controller::classify,
    storage::{Repository, migrate},
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};
use std::{path::Path, str::FromStr};

const MANIFEST: &str = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";

async fn create_database(database: &str) -> PgPool {
    assert!(
        database
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    );
    let options = PgConnectOptions::from_str(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    let admin = PgPool::connect_with(options.clone()).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {database} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {database}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    PgPool::connect_with(options.database(database))
        .await
        .unwrap()
}

async fn drop_database(pool: PgPool, database: &str) {
    pool.close().await;
    let options = PgConnectOptions::from_str(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    let admin = PgPool::connect_with(options).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {database} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

async fn seed(pool: &PgPool, run: &str, submission: &str) {
    seed_with_policy(pool, run, submission, None).await;
}

async fn seed_with_policy(pool: &PgPool, run: &str, submission: &str, policy: Option<&str>) {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut snapshot: Value = serde_json::from_str(cases[0]["input"].as_str().unwrap()).unwrap();
    snapshot["runId"] = json!(run);
    snapshot["positionId"] = json!("review-position");
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('review-owner','ACCOUNT') ON CONFLICT DO NOTHING")
        .execute(pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}') ON CONFLICT DO NOTHING")
        .bind(MANIFEST).execute(pool).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
        VALUES('review-position',$1,$2,'{}','SYNTHETIC') ON CONFLICT DO NOTHING",
    )
    .bind(snapshot["rootFen"].as_str().unwrap())
    .bind(&snapshot["history"])
    .execute(pool)
    .await
    .unwrap();
    if let Some(policy) = policy {
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin,
                purpose,review_policy,counts_toward_mastery)
             VALUES($1,'review-owner','review-position','STANDARD','MIXED','FIRST_EXPOSURE',
                'PRACTICE',$2,false)",
        )
        .bind(run)
        .bind(policy)
        .execute(pool)
        .await
        .unwrap();
    } else {
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin)
             VALUES($1,'review-owner','review-position','STANDARD','MIXED','FIRST_EXPOSURE')",
        )
        .bind(run)
        .execute(pool)
        .await
        .unwrap();
    }
    Repository::new(pool.clone(), 2, 8, 64)
        .unwrap()
        .accept_submission(
            "review-owner",
            submission,
            submission,
            MANIFEST,
            &snapshot.to_string(),
        )
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn classification_and_sweep_leave_immediate_and_deferred_runs_to_their_policy() {
    let pool = create_database("review_policy_scope").await;
    migrate(&pool).await.unwrap();
    for policy in ["IMMEDIATE", "DEFERRED"] {
        let submission = format!("{policy}-attempt");
        seed_with_policy(&pool, policy, &submission, Some(policy)).await;
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM c2gm.runs WHERE run_id=$1 FOR UPDATE")
            .bind(policy)
            .execute(&mut *tx)
            .await
            .unwrap();
        let ended: bool = sqlx::query_scalar(
            "SELECT c2gm.cancel_job(job_id,'review-owner') FROM c2gm.audit_jobs WHERE submission_id=$1",
        )
        .bind(submission)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert!(ended);
        assert!(!classify(&mut tx, policy).await.unwrap());
        assert!(review_events(&mut tx, policy).await.unwrap().is_empty());
        tx.commit().await.unwrap();
    }
    assert_eq!(reconcile_ended_jobs(&pool, 64).await.unwrap(), 0);
    let states: Vec<(String, i64)> = sqlx::query_as("SELECT state,revision FROM c2gm.runs")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(states, vec![("AUDITING".into(), 1); 2]);
    drop_database(pool, "review_policy_scope").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn review_ledger_upgrade_preserves_attempt_one_and_supports_blind_check() {
    let pool = create_database("review_ledger_upgrade").await;
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let prior = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version <= 14)
            .cloned()
            .collect(),
    );
    prior.run(&pool).await.unwrap();
    seed(&pool, "existing-run", "attempt-one").await;
    let original: Value = sqlx::query_scalar(
        "SELECT to_jsonb(s) FROM c2gm.submissions s WHERE submission_id='attempt-one'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    migrate(&pool).await.unwrap();
    let new: Value = sqlx::query_scalar(
        "SELECT to_jsonb(s) FROM c2gm.submissions s WHERE submission_id='attempt-one'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut expected = original;
    expected["blind_revision_of"] = Value::Null;
    assert_eq!(new, expected);
    sqlx::query("UPDATE c2gm.runs SET state='BLIND_CHECK' WHERE run_id='existing-run'")
        .execute(&pool)
        .await
        .unwrap();
    let ledger_count: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.review_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ledger_count, 0);
    drop_database(pool, "review_ledger_upgrade").await;
}

use chess2gm_api::storage::{
    StorageError,
    review::{ReviewEventKind, insert_review_event, review_events},
};

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn review_events_are_immutable_scoped_and_ordered_at_equal_timestamps() {
    let pool = create_database("review_ledger_events").await;
    migrate(&pool).await.unwrap();
    seed(&pool, "review-run", "attempt-one").await;
    seed(&pool, "other-run", "other-attempt").await;
    sqlx::query(
        "ALTER TABLE c2gm.review_events ALTER COLUMN created_at SET DEFAULT timestamptz '2026-11-19 08:00:00Z'",
    ).execute(&pool).await.unwrap();
    let mut connection = pool.acquire().await.unwrap();
    let kinds = [
        ReviewEventKind::BlindCheckOffered,
        ReviewEventKind::BlindCheckConfirmed,
        ReviewEventKind::SelfCheckOffered,
        ReviewEventKind::HelpRequested,
    ];
    let mut inserted = Vec::new();
    for kind in kinds {
        let source = (kind != ReviewEventKind::HelpRequested).then_some("attempt-one");
        inserted.push(
            insert_review_event(&mut connection, "review-run", source, kind)
                .await
                .unwrap(),
        );
    }
    let events = review_events(&mut connection, "review-run").await.unwrap();
    assert_eq!(events, inserted);
    assert!(events.windows(2).all(|pair| {
        pair[0].sequence < pair[1].sequence && pair[0].created_at_ms == pair[1].created_at_ms
    }));
    assert_eq!(events[3].submission_id, None);
    assert_eq!(
        events.iter().map(|event| event.kind).collect::<Vec<_>>(),
        kinds
    );

    for kind in [
        ReviewEventKind::BlindCheckOffered,
        ReviewEventKind::BlindCheckConfirmed,
    ] {
        let error = insert_review_event(&mut connection, "review-run", Some("attempt-one"), kind)
            .await
            .unwrap_err();
        assert_storage_sqlstate(error, "23505");
    }
    let mismatch = insert_review_event(
        &mut connection,
        "review-run",
        Some("other-attempt"),
        ReviewEventKind::HelpRequested,
    )
    .await
    .unwrap_err();
    assert_storage_sqlstate(mismatch, "23503");
    let mutation =
        sqlx::query("UPDATE c2gm.review_events SET kind='HELP_REQUESTED' WHERE event_id=$1")
            .bind(&events[0].event_id)
            .execute(&mut *connection)
            .await
            .unwrap_err();
    assert_eq!(
        mutation.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    sqlx::query(
        "INSERT INTO c2gm.resolutions(run_id,initial_submission_id,final_submission_id,outcome,verification_kind)
         VALUES('review-run','attempt-one','attempt-one','GIVEN_UP','GIVE_UP')",
    ).execute(&mut *connection).await.unwrap();
    let resolved = insert_review_event(
        &mut connection,
        "review-run",
        Some("attempt-one"),
        ReviewEventKind::HelpRequested,
    )
    .await
    .unwrap_err();
    assert_storage_sqlstate(resolved, "23514");
    assert_eq!(
        review_events(&mut connection, "review-run").await.unwrap(),
        events
    );
    assert!(
        review_events(&mut connection, "other-run")
            .await
            .unwrap()
            .is_empty()
    );
    drop(connection);
    drop_database(pool, "review_ledger_events").await;
}

fn assert_storage_sqlstate(error: StorageError, expected: &str) {
    let StorageError::Database(error) = error else {
        panic!("Expected database constraint error");
    };
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some(expected)
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn only_attempt_two_can_keep_a_blind_revision_link_to_its_own_attempt_one() {
    let pool = create_database("review_blind_link").await;
    migrate(&pool).await.unwrap();
    seed(&pool, "review-run", "attempt-one").await;
    seed(&pool, "other-run", "other-attempt").await;

    let wrong_run = insert_attempt(&pool, "attempt-one", "attempt-two", "other-attempt")
        .await
        .unwrap_err();
    assert_eq!(
        wrong_run.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    insert_attempt(&pool, "attempt-one", "attempt-two", "attempt-one")
        .await
        .unwrap();
    let attempt_three = insert_attempt(&pool, "attempt-two", "attempt-three", "attempt-one")
        .await
        .unwrap_err();
    assert_eq!(
        attempt_three.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    let attempt_states: Vec<(i32, Option<String>)> = sqlx::query_as(
        "SELECT attempt_index,blind_revision_of::text
         FROM c2gm.submissions WHERE run_id='review-run' ORDER BY attempt_index",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(attempt_states, [(1, None), (2, Some("attempt-one".into()))]);
    drop_database(pool, "review_blind_link").await;
}

async fn insert_attempt(
    pool: &PgPool,
    previous: &str,
    id: &str,
    blind_revision_of: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO c2gm.submissions(
          submission_id,run_id,principal_id,mode,attempt_index,initial_submission_id,previous_submission_id,
          idempotency_key,manifest_sha256,snapshot,canonical_bytes,snapshot_sha256,blind_revision_of
         )
         SELECT $2,run_id,principal_id,mode,attempt_index+1,initial_submission_id,submission_id,
           $2,manifest_sha256,snapshot,canonical_bytes,snapshot_sha256,$3
         FROM c2gm.submissions WHERE submission_id=$1",
    ).bind(previous).bind(id).bind(blind_revision_of).execute(&mut *tx).await?;
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256)
         SELECT $1,submission_id,manifest_sha256,snapshot_sha256 FROM c2gm.submissions WHERE submission_id=$2",
    ).bind(format!("{id}-job")).bind(id).execute(&mut *tx).await?;
    tx.commit().await
}
