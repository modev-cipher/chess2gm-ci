use std::{path::Path, str::FromStr};

use chess2gm_api::storage::{
    Repository, StorageError, migrate,
    resolutions::{ResolutionInput, ResolutionOutcome, ResolutionVerification, insert_resolution},
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};

#[path = "support/planning.rs"]
mod planning;

const OWNER: &str = "resolution-owner";
const MANIFEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct Fixture {
    pool: PgPool,
    repo: Repository,
}

async fn database(name: &str) -> PgPool {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let drop_q: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(drop_q))
        .execute(&admin)
        .await
        .unwrap();
    let query: String = sqlx::query_scalar("SELECT format('CREATE DATABASE %I',$1::text)")
        .bind(name)
        .fetch_one(&admin)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(query))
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
    let drop_q: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(drop_q))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

fn capture() -> Value {
    let source: Vec<Value> = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    serde_json::from_str(source[0]["input"].as_str().unwrap()).unwrap()
}

async fn seed(pool: &PgPool) {
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES($1,'ACCOUNT')")
        .bind(OWNER)
        .execute(pool)
        .await
        .unwrap();
    let snapshot = capture();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('resolution-position',$1,$2,'{}','SYNTHETIC')",
    )
    .bind(snapshot["rootFen"].as_str().unwrap())
    .bind(&snapshot["history"])
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(MANIFEST)
        .execute(pool)
        .await
        .unwrap();
}

async fn fixture(name: &str) -> Fixture {
    let pool = database(name).await;
    migrate(&pool).await.unwrap();
    seed(&pool).await;
    Fixture {
        repo: Repository::new(pool.clone(), 2, 8, 64).unwrap(),
        pool,
    }
}

impl Fixture {
    async fn run(&self, run: &str, policy: &str, block: Option<&str>) {
        let drill = if block.is_some() {
            "TIMED_MIXED_BLOCK"
        } else {
            "MIXED"
        };
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin,
                 purpose,review_policy,counts_toward_mastery,block_id)
             VALUES($1,$2,'resolution-position','STANDARD',$3,'FIRST_EXPOSURE','PRACTICE',$4,false,$5)",
        ).bind(run).bind(OWNER).bind(drill).bind(policy).bind(block)
            .execute(&self.pool).await.unwrap();
    }

    async fn submit(&self, run: &str, submission: &str) -> String {
        self.accept(run, submission, submission).await.unwrap()
    }

    async fn accept(&self, run: &str, submission: &str, key: &str) -> Result<String, StorageError> {
        let drill: String = sqlx::query_scalar("SELECT drill FROM c2gm.runs WHERE run_id=$1")
            .bind(run)
            .fetch_one(&self.pool)
            .await
            .unwrap();
        let mut snapshot = capture();
        snapshot["runId"] = json!(run);
        snapshot["positionId"] = json!("resolution-position");
        snapshot["drill"] = json!(drill);
        self.repo
            .accept_submission(OWNER, submission, key, MANIFEST, &snapshot.to_string())
            .await
            .map(|accepted| accepted.job_id)
    }

    async fn assess(&self, job: &str, audit: &str, status: &str, flaws: bool) {
        let (claimed, token): (String, i64) = sqlx::query_as(
            "SELECT job_id::text,lease_token FROM c2gm.claim_job('fixture-worker',30)",
        )
        .fetch_one(&self.pool)
        .await
        .unwrap();
        assert_eq!(claimed, job);
        if status == "COMPLETE" {
            let digest = planning::populate_fixture_plan(&self.pool, job).await;
            sqlx::query(
                "UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=$2 WHERE job_id=$1",
            ).bind(job).bind(token).execute(&self.pool).await.unwrap();
            assert!(
                sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'fixture-worker',$2,$3)")
                    .bind(job)
                    .bind(token)
                    .bind(digest)
                    .fetch_one(&self.pool)
                    .await
                    .unwrap()
            );
        }
        let faults = if flaws {
            json!([{"faultId":"required-proof","code":"AUTHORED_REQUIRED_SLOT_UNMET","nodeId":"n1"}])
        } else {
            json!([])
        };
        assert!(
            sqlx::query_scalar::<_, bool>(
                "SELECT c2gm.finish_audit($1,'fixture-worker',$2,$3,$4,$5,NULL,$6)",
            )
            .bind(job)
            .bind(token)
            .bind(audit)
            .bind(status)
            .bind(faults)
            .bind(json!({"source":"INJECTED_RESOLUTION_FIXTURE"}))
            .fetch_one(&self.pool)
            .await
            .unwrap()
        );
    }
}

async fn resolve(
    pool: &PgPool,
    run: &str,
    outcome: &str,
    verification: &str,
    initial: (Option<&str>, Option<&str>),
    latest: (Option<&str>, Option<&str>),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO c2gm.resolutions(
             run_id,outcome,verification_kind,initial_submission_id,initial_audit_id,
             final_submission_id,final_audit_id
         ) VALUES($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(run)
    .bind(outcome)
    .bind(verification)
    .bind(initial.0)
    .bind(initial.1)
    .bind(latest.0)
    .bind(latest.1)
    .execute(pool)
    .await?;
    Ok(())
}

fn refused(result: Result<(), sqlx::Error>) {
    let error = result.unwrap_err();
    assert_eq!(
        error
            .as_database_error()
            .and_then(|error| error.code())
            .as_deref(),
        Some("23514")
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn policy_closure_requires_eligible_unassisted_flawed_baselines() {
    let fixture = fixture("resolution_closed_flaw").await;
    for (run, policy, allowed) in [
        ("one-shot", "IMMEDIATE", true),
        ("staged", "STAGED", false),
        ("helped", "DEFERRED", false),
        ("sound-latest", "IMMEDIATE", false),
    ] {
        fixture.run(run, policy, None).await;
        let original = format!("{run}-original");
        let first = format!("{run}-audit");
        let job = fixture.submit(run, &original).await;
        fixture.assess(&job, &first, "COMPLETE", true).await;
        let mut latest = original.clone();
        let mut last = first.clone();
        if run == "helped" {
            sqlx::query(
                "INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier)
                 VALUES('pinpoint',$1,$2,'help-key','PINPOINT')",
            )
            .bind(run)
            .bind(&original)
            .execute(&fixture.pool)
            .await
            .unwrap();
        }
        if run == "sound-latest" {
            latest = format!("{run}-second");
            last = format!("{run}-sound");
            let job = fixture.submit(run, &latest).await;
            fixture.assess(&job, &last, "COMPLETE", false).await;
        }
        let result = resolve(
            &fixture.pool,
            run,
            "CLOSED_WITHOUT_CORRECTION",
            "REVIEW_POLICY",
            (Some(&original), Some(&first)),
            (Some(&latest), Some(&last)),
        )
        .await;
        if allowed {
            result.unwrap();
            let row: (String,String,String) = sqlx::query_as(
                "SELECT outcome,initial_audit_id::text,final_audit_id::text FROM c2gm.resolutions WHERE run_id=$1",
            ).bind(run).fetch_one(&fixture.pool).await.unwrap();
            assert_eq!(row, ("CLOSED_WITHOUT_CORRECTION".into(), first, last));
        } else {
            refused(result);
        }
    }
    drop_database(fixture.pool, "resolution_closed_flaw").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn unassessed_policy_closure_can_reference_partial_work_or_no_final_audit() {
    let fixture = fixture("resolution_unassessed").await;
    for (run, policy, status, include_audit, allowed) in [
        ("partial", "IMMEDIATE", "PARTIAL", true, true),
        ("without-final-audit", "DEFERRED", "PARTIAL", false, true),
        ("already-assessed", "IMMEDIATE", "COMPLETE", false, false),
        ("staged-unassessed", "STAGED", "PARTIAL", false, false),
    ] {
        fixture.run(run, policy, None).await;
        let submission = format!("{run}-submission");
        let audit = format!("{run}-audit");
        let job = fixture.submit(run, &submission).await;
        fixture.assess(&job, &audit, status, false).await;
        let result = resolve(
            &fixture.pool,
            run,
            "CLOSED_NOT_ASSESSED",
            "REVIEW_POLICY",
            (
                Some(&submission),
                (status == "COMPLETE").then_some(audit.as_str()),
            ),
            (Some(&submission), include_audit.then_some(audit.as_str())),
        )
        .await;
        if allowed {
            result.unwrap();
            let final_audit: Option<String> = sqlx::query_scalar(
                "SELECT final_audit_id::text FROM c2gm.resolutions WHERE run_id=$1",
            )
            .bind(run)
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
            assert_eq!(final_audit, include_audit.then_some(audit));
        } else {
            refused(result);
        }
    }
    drop_database(fixture.pool, "resolution_unassessed").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn unassessed_closure_waits_for_live_work_from_an_active_player_and_stays_resolved() {
    let fixture = fixture("resolution_live_work").await;
    fixture.run("live", "IMMEDIATE", None).await;
    let job = fixture.submit("live", "live-submission").await;
    fixture.run("reuse", "IMMEDIATE", None).await;
    let reused = fixture
        .accept("reuse", "live-submission", "another-key")
        .await;
    assert!(matches!(reused, Err(StorageError::Conflict)), "{reused:?}");
    let closure = (Some("live-submission"), None);
    refused(
        resolve(
            &fixture.pool,
            "live",
            "CLOSED_NOT_ASSESSED",
            "REVIEW_POLICY",
            closure,
            closure,
        )
        .await,
    );
    let set_expired = |expired: bool| {
        sqlx::query(
            "UPDATE c2gm.principals SET expires_at=CASE WHEN $2 THEN clock_timestamp() END
             WHERE principal_id=$1",
        )
        .bind(OWNER)
        .bind(expired)
        .execute(&fixture.pool)
    };
    set_expired(true).await.unwrap();
    let claimed: Option<String> =
        sqlx::query_scalar("SELECT job_id::text FROM c2gm.claim_job('fixture-worker',30)")
            .fetch_optional(&fixture.pool)
            .await
            .unwrap();
    assert_eq!(claimed, None);
    set_expired(false).await.unwrap();
    fixture.assess(&job, "live-audit", "PARTIAL", false).await;
    resolve(
        &fixture.pool,
        "live",
        "CLOSED_NOT_ASSESSED",
        "REVIEW_POLICY",
        closure,
        closure,
    )
    .await
    .unwrap();
    sqlx::query("UPDATE c2gm.runs SET state='RESOLVED' WHERE run_id='live'")
        .execute(&fixture.pool)
        .await
        .unwrap();
    refused(
        sqlx::query("UPDATE c2gm.runs SET state='AUDITING' WHERE run_id='live'")
            .execute(&fixture.pool)
            .await
            .map(|_| ()),
    );
    fixture.pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::query("DROP DATABASE IF EXISTS resolution_live_work WITH (FORCE)")
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn abandoned_resolution_waits_for_a_submission_no_live_job_and_a_closed_block() {
    let fixture = fixture("resolution_expiry").await;
    fixture.run("no-attempt", "STAGED", None).await;
    refused(
        resolve(
            &fixture.pool,
            "no-attempt",
            "ABANDONED",
            "EXPIRY",
            (None, None),
            (None, None),
        )
        .await,
    );

    sqlx::query("INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms) VALUES('block',$1,60000)")
        .bind(OWNER).execute(&fixture.pool).await.unwrap();
    fixture.run("timed", "DEFERRED", Some("block")).await;
    let submission = (Some("timed-submission"), None);
    let job = fixture.submit("timed", "timed-submission").await;
    refused(
        resolve(
            &fixture.pool,
            "timed",
            "ABANDONED",
            "EXPIRY",
            submission,
            submission,
        )
        .await,
    );
    fixture
        .assess(&job, "timed-partial", "PARTIAL", false)
        .await;
    refused(
        resolve(
            &fixture.pool,
            "timed",
            "ABANDONED",
            "EXPIRY",
            submission,
            submission,
        )
        .await,
    );
    sqlx::query(
        "UPDATE c2gm.training_blocks SET closed_at=clock_timestamp() WHERE block_id='block'",
    )
    .execute(&fixture.pool)
    .await
    .unwrap();
    refused(
        resolve(
            &fixture.pool,
            "timed",
            "ABANDONED",
            "EXPIRY",
            submission,
            (Some("timed-submission"), Some("timed-partial")),
        )
        .await,
    );
    resolve(
        &fixture.pool,
        "timed",
        "ABANDONED",
        "EXPIRY",
        submission,
        submission,
    )
    .await
    .unwrap();

    fixture.run("live", "STAGED", None).await;
    let live = (Some("live-submission"), None);
    fixture.submit("live", "live-submission").await;
    refused(resolve(&fixture.pool, "live", "ABANDONED", "EXPIRY", live, live).await);
    let retained: (String, Option<String>) = sqlx::query_as(
        "SELECT outcome,initial_audit_id::text FROM c2gm.resolutions WHERE run_id='timed'",
    )
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(retained, ("ABANDONED".into(), None));
    drop_database(fixture.pool, "resolution_expiry").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn resolution_upgrade_preserves_a_precommit_give_up() {
    let pool = database("resolution_upgrade").await;
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let historical = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 21)
            .cloned()
            .collect(),
    );
    historical.run(&pool).await.unwrap();
    seed(&pool).await;
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin)
         VALUES('legacy-give-up',$1,'resolution-position','STANDARD','MIXED','FIRST_EXPOSURE')",
    )
    .bind(OWNER)
    .execute(&pool)
    .await
    .unwrap();
    resolve(
        &pool,
        "legacy-give-up",
        "GIVEN_UP",
        "GIVE_UP",
        (None, None),
        (None, None),
    )
    .await
    .unwrap();
    let stored = "SELECT to_jsonb(r) FROM c2gm.resolutions r WHERE run_id='legacy-give-up'";
    let before: Value = sqlx::query_scalar(stored).fetch_one(&pool).await.unwrap();
    migrate(&pool).await.unwrap();
    let after: Value = sqlx::query_scalar(stored).fetch_one(&pool).await.unwrap();
    assert_eq!(after, before);
    drop_database(pool, "resolution_upgrade").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn resolution_writer_commits_evidence_and_run_state_together() {
    let fixture = fixture("resolution_writer").await;
    use ResolutionOutcome::*;
    for (run, outcome, status) in [
        ("success", InitialSuccess, Some("COMPLETE")),
        ("precommit", GivenUp, None),
        ("one-shot", ClosedWithoutCorrection, Some("COMPLETE")),
        ("unassessed", ClosedNotAssessed, Some("PARTIAL")),
        ("expired", Abandoned, Some("PARTIAL")),
    ] {
        fixture.run(run, "IMMEDIATE", None).await;
        let submission = format!("{run}-submission");
        let audit = format!("{run}-audit");
        if let Some(status) = status {
            let job = fixture.submit(run, &submission).await;
            fixture
                .assess(&job, &audit, status, outcome == ClosedWithoutCorrection)
                .await;
        }
        let verification = match outcome {
            InitialSuccess => ResolutionVerification::Submission { audit_id: &audit },
            GivenUp => ResolutionVerification::GiveUp,
            ClosedWithoutCorrection | ClosedNotAssessed => ResolutionVerification::ReviewPolicy {
                audit_id: Some(&audit),
            },
            Abandoned => ResolutionVerification::Expiry,
            _ => unreachable!(),
        };
        let input = ResolutionInput {
            run_id: run,
            initial_submission_id: status.map(|_| submission.as_str()),
            initial_audit_id: (status == Some("COMPLETE")).then_some(audit.as_str()),
            final_submission_id: status.map(|_| submission.as_str()),
            outcome,
            verification,
        };
        let state_query = "SELECT state,revision FROM c2gm.runs WHERE run_id=$1";
        let before: (String, i64) = sqlx::query_as(state_query)
            .bind(run)
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
        if outcome == InitialSuccess {
            let invalid = ResolutionInput {
                verification: ResolutionVerification::Expiry,
                ..input
            };
            let mut tx = fixture.pool.begin().await.unwrap();
            assert!(matches!(
                insert_resolution(&mut tx, &invalid).await,
                Err(StorageError::Invalid("INVALID_RESOLUTION"))
            ));
            tx.rollback().await.unwrap();
            let unchanged: (String, i64) = sqlx::query_as(state_query)
                .bind(run)
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
            assert_eq!(unchanged, before);
        }
        let mut tx = fixture.pool.begin().await.unwrap();
        insert_resolution(&mut tx, &input).await.unwrap();
        let uncommitted: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=$1)")
                .bind(run)
                .fetch_one(&fixture.pool)
                .await
                .unwrap();
        assert!(!uncommitted);
        tx.commit().await.unwrap();
        let state: (String, i64) = sqlx::query_as(state_query)
            .bind(run)
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
        assert_eq!(state, ("RESOLVED".into(), before.1 + 1));
        let binding: (Option<String>, Option<String>, Option<String>) = sqlx::query_as(
            "SELECT initial_submission_id::text,initial_audit_id::text,final_submission_id::text
             FROM c2gm.resolutions WHERE run_id=$1",
        )
        .bind(run)
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
        assert_eq!(
            binding,
            (
                input.initial_submission_id.map(str::to_owned),
                input.initial_audit_id.map(str::to_owned),
                input.final_submission_id.map(str::to_owned),
            )
        );
        let mut duplicate = fixture.pool.begin().await.unwrap();
        assert!(matches!(
            insert_resolution(&mut duplicate, &input).await,
            Err(StorageError::Conflict)
        ));
        duplicate.rollback().await.unwrap();
        let unchanged: (String, i64) = sqlx::query_as(state_query)
            .bind(run)
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
        assert_eq!(unchanged, state);
    }
    drop_database(fixture.pool, "resolution_writer").await;
}

#[test]
fn one_application_function_inserts_resolutions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut directories = vec![root.clone()];
    let mut inserts = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let source = std::fs::read_to_string(&path).unwrap().to_ascii_lowercase();
                let flattened = source.split_whitespace().collect::<Vec<_>>().join(" ");
                inserts.extend(std::iter::repeat_n(
                    path.strip_prefix(&root).unwrap().to_owned(),
                    flattened.matches("insert into c2gm.resolutions").count(),
                ));
            }
        }
    }
    assert_eq!(inserts, [Path::new("storage/resolutions.rs")]);
}
