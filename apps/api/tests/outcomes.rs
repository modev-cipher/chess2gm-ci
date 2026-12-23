use std::str::FromStr;

use chess2gm_api::{
    settings,
    storage::{Repository, StorageError, migrate, outcomes::record_outcome},
};
use chess2gm_contracts::{
    exercise::{ReviewPolicy, TruthSourceType},
    outcome::{FaultFamilyOutcome, FaultFamilyStatus, OutcomeLevel, OutcomeRecord},
    views::{RunContext, RunPurpose},
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};

#[path = "support/planning.rs"]
mod planning;

const BASE_SETTINGS: &str = "foundation-provisional-3";
const MANIFEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct Fixture {
    pool: PgPool,
    job: String,
}

async fn fixture(name: &str, legacy: bool) -> Fixture {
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
    let pool = PgPool::connect_with(PgConnectOptions::from_str(&url).unwrap().database(name))
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    let fixtures: Vec<Value> = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut snapshot: Value = serde_json::from_str(fixtures[0]["input"].as_str().unwrap()).unwrap();
    snapshot["runId"] = json!("run");
    snapshot["positionId"] = json!("position");
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('owner','ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(MANIFEST)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('position',$1,$2,'{}','SYNTHETIC')",
    )
    .bind(snapshot["rootFen"].as_str().unwrap())
    .bind(&snapshot["history"])
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin,
             purpose,review_policy,counts_toward_mastery)
         VALUES('run','owner','position','STANDARD','MIXED','FIRST_EXPOSURE',$1,$2,$3)",
    )
    .bind((!legacy).then_some("PRACTICE"))
    .bind((!legacy).then_some("STAGED"))
    .bind((!legacy).then_some(false))
    .execute(&pool)
    .await
    .unwrap();
    let job = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .accept_submission(
            "owner",
            "submission",
            "command",
            MANIFEST,
            &snapshot.to_string(),
        )
        .await
        .unwrap()
        .job_id;
    Fixture { pool, job }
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

fn outcome(decision: OutcomeLevel) -> OutcomeRecord {
    OutcomeRecord {
        submission_id: "submission".into(),
        decision,
        justification: Some(OutcomeLevel::Partial),
        truth_source_type: TruthSourceType::Rubric,
        run_context: RunContext {
            purpose: RunPurpose::Practice,
            effective_review_policy: ReviewPolicy::Staged,
            counts_toward_mastery: false,
        },
        exercise_version_id: None,
        settings_version_id: BASE_SETTINGS.into(),
        evaluator_manifest_sha256: MANIFEST.into(),
        fault_families: Vec::new(),
    }
}

async fn seal_fixture(fixture: &Fixture) {
    let claimed: String =
        sqlx::query_scalar("SELECT job_id::text FROM c2gm.claim_job('fixture',30)")
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
    assert_eq!(claimed, fixture.job);
    let digest = planning::populate_fixture_plan(&fixture.pool, &fixture.job).await;
    sqlx::query(
        "UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=1 WHERE job_id=$1",
    ).bind(&fixture.job).execute(&fixture.pool).await.unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'fixture',1,$2)")
            .bind(&fixture.job)
            .bind(digest)
            .fetch_one(&fixture.pool)
            .await
            .unwrap()
    );
}

async fn finish_fixture(connection: &mut sqlx::PgConnection, job: &str) {
    let grade = json!({
        "rubricId":"fixture","rubricVersion":"1","maxBasePoints":2,"basePoints":1,
        "bonusPoints":0,"coveredBranches":1,"totalBranches":2,
    });
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT c2gm.finish_audit($1,'fixture',1,'audit','COMPLETE','[]',$2,'{}')",
        )
        .bind(job)
        .bind(grade)
        .fetch_one(connection)
        .await
        .unwrap()
    );
}

fn assert_db_error(error: StorageError, expected: &str) {
    let StorageError::Database(error) = error else {
        panic!("expected a database error")
    };
    assert_eq!(
        error
            .as_database_error()
            .and_then(|error| error.code())
            .as_deref(),
        Some(expected)
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn audit_and_two_outcomes_commit_together_and_cannot_be_rewritten() {
    let fixture = fixture("outcome_atomic", false).await;
    seal_fixture(&fixture).await;
    let mut record = outcome(OutcomeLevel::Full);
    record.fault_families = vec![
        FaultFamilyOutcome {
            family: "DECISION".into(),
            status: FaultFamilyStatus::Absent,
        },
        FaultFamilyOutcome {
            family: "REQUIRED_SLOT".into(),
            status: FaultFamilyStatus::Present,
        },
        FaultFamilyOutcome {
            family: "FORCING_REPLY".into(),
            status: FaultFamilyStatus::NotAssessed,
        },
    ];
    let mut tx = fixture.pool.begin().await.unwrap();
    let config = settings::current(&mut tx).await.unwrap();
    assert_eq!(config.settings_version_id, BASE_SETTINGS);
    assert_eq!(config.settings["justificationPartialAt"], 0.5);
    finish_fixture(&mut tx, &fixture.job).await;
    record_outcome(&mut tx, Some("audit"), &record)
        .await
        .unwrap();
    let hidden: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM c2gm.audits),(SELECT count(*) FROM c2gm.outcome_records)",
    )
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(hidden, (0, 0));
    tx.commit().await.unwrap();
    let actual: Value = sqlx::query_scalar("SELECT to_jsonb(o) FROM c2gm.outcome_records o")
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
    assert_eq!(actual["decision"], "FULL");
    assert_eq!(actual["justification"], "PARTIAL");
    assert_eq!(actual["principal_id"], "owner");
    assert_eq!(actual["exercise_version_id"], Value::Null);
    assert_eq!(actual["fault_families"], json!(record.fault_families));
    let mut connection = fixture.pool.acquire().await.unwrap();
    assert_db_error(
        record_outcome(&mut connection, Some("audit"), &record)
            .await
            .unwrap_err(),
        "23505",
    );
    let edit = sqlx::query("UPDATE c2gm.outcome_records SET decision='NOT_YET'")
        .execute(&mut *connection)
        .await
        .unwrap_err();
    assert_db_error(edit.into(), "23514");
    drop(connection);
    drop_database(fixture.pool, "outcome_atomic").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn refuses_missing_context_and_unassessed_outcome_for_a_graded_audit() {
    let legacy = fixture("outcome_legacy", true).await;
    let mut old = legacy.pool.acquire().await.unwrap();
    let record = outcome(OutcomeLevel::NotAssessed);
    assert_db_error(
        record_outcome(&mut old, None, &record).await.unwrap_err(),
        "23514",
    );
    let fixture = fixture("outcome_mismatch", false).await;
    seal_fixture(&fixture).await;
    let mut connection = fixture.pool.acquire().await.unwrap();
    finish_fixture(&mut connection, &fixture.job).await;
    assert_db_error(
        record_outcome(&mut connection, Some("audit"), &record)
            .await
            .unwrap_err(),
        "23514",
    );
    let mut mismatched = outcome(OutcomeLevel::Full);
    mismatched.run_context.counts_toward_mastery = true;
    assert_db_error(
        record_outcome(&mut connection, Some("audit"), &mismatched)
            .await
            .unwrap_err(),
        "23514",
    );
    drop(connection);
    drop(old);
    drop_database(legacy.pool, "outcome_legacy").await;
    drop_database(fixture.pool, "outcome_mismatch").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn outcome_family_validation_refuses_duplicate_unknown_and_unearned_assessment() {
    let fixture = fixture("outcome_families", false).await;
    let mut connection = fixture.pool.acquire().await.unwrap();
    let present = FaultFamilyOutcome {
        family: "DECISION".into(),
        status: FaultFamilyStatus::Present,
    };
    let mut record = outcome(OutcomeLevel::Full);
    record.fault_families = vec![present.clone(), present.clone()];
    assert!(matches!(
        record_outcome(&mut connection, None, &record).await,
        Err(StorageError::Invalid("INVALID_FAULT_FAMILIES"))
    ));
    record.decision = OutcomeLevel::NotAssessed;
    record.fault_families = vec![present];
    assert!(matches!(
        record_outcome(&mut connection, None, &record).await,
        Err(StorageError::Invalid("INVALID_FAULT_FAMILIES"))
    ));
    let malformed = json!([{"family":"DECISION","status":"UNKNOWN"}]);
    let mut wire = serde_json::to_value(&record).unwrap();
    wire["faultFamilies"] = malformed.clone();
    assert!(serde_json::from_value::<OutcomeRecord>(wire).is_err());
    let error = sqlx::query(
        "INSERT INTO c2gm.outcome_records(
            submission_id,run_id,principal_id,decision,truth_source_type,purpose,review_policy,
            counts_toward_mastery,settings_version_id,manifest_sha256,fault_families
         ) VALUES('submission','run','owner','NOT_ASSESSED','RUBRIC','PRACTICE','STAGED',false,$1,$2,$3)",
    ).bind(BASE_SETTINGS).bind(MANIFEST).bind(malformed).execute(&mut *connection).await.unwrap_err();
    assert_db_error(error.into(), "23514");
    record.fault_families = vec![FaultFamilyOutcome {
        family: "DECISION".into(),
        status: FaultFamilyStatus::NotAssessed,
    }];
    record.justification = Some(OutcomeLevel::NotAssessed);
    assert_db_error(
        record_outcome(&mut connection, None, &outcome(OutcomeLevel::Full))
            .await
            .unwrap_err(),
        "23514",
    );
    record_outcome(&mut connection, None, &record)
        .await
        .unwrap();
    drop(connection);
    drop_database(fixture.pool, "outcome_families").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn current_settings_selects_the_newest_version_and_keeps_older_values() {
    let fixture = fixture("outcome_settings", false).await;
    let mut tx = fixture.pool.begin().await.unwrap();
    let baseline = settings::current(&mut tx).await.unwrap();
    assert_eq!(baseline.settings_version_id, BASE_SETTINGS);
    let next = json!({"provisional":true,"justificationFullAt":0.95,"justificationPartialAt":0.55});
    sqlx::query(
        "INSERT INTO c2gm.settings_versions(settings_version_id,settings,created_at)
         VALUES('fixture-new',$1,clock_timestamp()+interval '1 second')",
    )
    .bind(&next)
    .execute(&mut *tx)
    .await
    .unwrap();
    let latest = settings::current(&mut tx).await.unwrap();
    assert_eq!(latest.settings_version_id, "fixture-new");
    assert_eq!(latest.settings, next);
    tx.commit().await.unwrap();
    let update =
        sqlx::query("UPDATE c2gm.settings_versions SET settings='{}' WHERE settings_version_id=$1")
            .bind(BASE_SETTINGS)
            .execute(&fixture.pool)
            .await
            .unwrap_err();
    assert_db_error(update.into(), "23514");
    let retained: Value = sqlx::query_scalar(
        "SELECT settings FROM c2gm.settings_versions WHERE settings_version_id=$1",
    )
    .bind(BASE_SETTINGS)
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(retained, baseline.settings);
    drop_database(fixture.pool, "outcome_settings").await;
}
