//! Database invariant regressions; injected packets do not establish chess evaluation.
use chess2gm_api::storage::{Repository, migrate};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

#[path = "support/planning.rs"]
mod planning;

async fn fixture(pool: &PgPool, suffix: &str) -> (Repository, String, String) {
    migrate(pool).await.unwrap();
    seed(pool, suffix).await
}

async fn seed(pool: &PgPool, suffix: &str) -> (Repository, String, String) {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut tree: Value = serde_json::from_str(cases[0]["input"].as_str().unwrap()).unwrap();
    let run = format!("db-review-{suffix}");
    tree["runId"] = json!(run);
    tree["positionId"] = json!("db-review-position");
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('db-review-owner','ACCOUNT') ON CONFLICT DO NOTHING").execute(pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"source\":\"DATABASE_REVIEW_FIXTURE\"}') ON CONFLICT DO NOTHING").bind("d".repeat(64)).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status) VALUES('db-review-position',$1,$2,'{}','SYNTHETIC') ON CONFLICT DO NOTHING").bind(tree["rootFen"].as_str().unwrap()).bind(&tree["history"]).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin) VALUES($1,'db-review-owner','db-review-position','STANDARD','MIXED','FIRST_EXPOSURE')").bind(&run).execute(pool).await.unwrap();
    (
        Repository::new(pool.clone(), 4, 20, 100).unwrap(),
        run,
        tree.to_string(),
    )
}

async fn pool() -> PgPool {
    PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn completed_units_do_not_replace_the_required_plan_seal() {
    use sqlx::postgres::PgConnectOptions;
    use std::str::FromStr;

    let admin = pool().await;
    sqlx::query("CREATE DATABASE sealed_plan_fixture")
        .execute(&admin)
        .await
        .unwrap();
    let options = PgConnectOptions::from_str(&std::env::var("DATABASE_URL").unwrap())
        .unwrap()
        .database("sealed_plan_fixture");
    let pool = PgPool::connect_with(options).await.unwrap();
    let (repo, _, input) = fixture(&pool, "sealed-plan").await;
    let accepted = repo
        .accept_submission(
            "db-review-owner",
            "seal-fixture-sub",
            "seal-fixture-key",
            &"d".repeat(64),
            &input,
        )
        .await
        .unwrap();
    let (job_id, token): (String, i64) =
        sqlx::query_as("SELECT job_id::text,lease_token FROM c2gm.claim_job('seal-worker',60)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(job_id, accepted.job_id);
    sqlx::query("UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=$2 WHERE job_id=$1")
        .bind(&job_id).bind(token).execute(&pool).await.unwrap();
    let finish = |token: i64| {
        sqlx::query_scalar::<_,bool>("SELECT c2gm.finish_audit($1,'seal-worker',$2,'seal-fixture-audit','COMPLETE','[]',NULL,'{}')")
        .bind(&job_id).bind(token).fetch_one(&pool)
    };
    assert!(
        finish(token).await.is_err(),
        "Complete work needs a sealed plan"
    );
    let seal = |token: i64| {
        sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'seal-worker',$2,$3)")
            .bind(&job_id)
            .bind(token)
            .bind("e".repeat(64))
            .fetch_one(&pool)
    };
    sqlx::query("UPDATE c2gm.audit_jobs SET lease_until=clock_timestamp()-interval '1 second' WHERE job_id=$1")
        .bind(&job_id).execute(&pool).await.unwrap();
    assert!(
        !seal(token).await.unwrap(),
        "An expired lease cannot seal a plan"
    );
    let (reclaimed, new_token): (String, i64) =
        sqlx::query_as("SELECT job_id::text,lease_token FROM c2gm.claim_job('seal-worker',60)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(reclaimed, job_id);
    assert_eq!(new_token, token + 1);
    assert!(!seal(token).await.unwrap());
    sqlx::query(
        "INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required)
        VALUES('seal-pending',$1,'seal-pending','COVERAGE_PLAN','{}',true)",
    )
    .bind(&job_id)
    .execute(&pool)
    .await
    .unwrap();
    assert!(seal(new_token).await.unwrap());
    assert!(
        !seal(new_token).await.unwrap(),
        "An existing seal is immutable"
    );
    assert!(
        finish(new_token).await.is_err(),
        "A seal cannot replace pending coverage"
    );
    let (digest, required): (String, i32) = sqlx::query_as(
        "SELECT plan_sha256::text,required_units FROM c2gm.audit_jobs WHERE job_id=$1",
    )
    .bind(&job_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(digest, "e".repeat(64));
    let live_required: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.work_units WHERE job_id=$1 AND required")
            .bind(&job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(i64::from(required), live_required);
    assert!(
        sqlx::query("UPDATE c2gm.audit_jobs SET required_units=0 WHERE job_id=$1")
            .bind(&job_id)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query(
            "INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required)
        VALUES('sealed-required',$1,'sealed-required','COVERAGE_PLAN','{}',true)"
        )
        .bind(&job_id)
        .execute(&pool)
        .await
        .is_err()
    );
    sqlx::query(
        "INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required)
        VALUES('sealed-optional',$1,'sealed-optional','COVERAGE_PLAN','{}',false)",
    )
    .bind(&job_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=$1 WHERE work_unit_id='seal-pending'")
        .bind(new_token).execute(&pool).await.unwrap();
    assert!(finish(new_token).await.unwrap());
    pool.close().await;
    sqlx::query("DROP DATABASE sealed_plan_fixture")
        .execute(&admin)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn drafts_cannot_cross_run_conflicts_or_move_identity() {
    let pool = pool().await;
    let (repo, run, input) = fixture(&pool, "draft-a").await;
    let (_, other, _) = fixture(&pool, "draft-b").await;
    let mut draft: Value = serde_json::from_str(&input).unwrap();
    draft["lifecycle"] = json!("DRAFT");
    repo.save_draft("db-review-owner", "db-review-draft", 0, &draft.to_string())
        .await
        .unwrap();
    let mut bad = pool.begin().await.unwrap();
    let cross = sqlx::query("INSERT INTO c2gm.drafts(draft_id,run_id,revision,snapshot,conflict_of) VALUES('db-review-cross',$1,1,$2,'db-review-draft')").bind(&other).bind(&draft).execute(&mut *bad).await;
    bad.rollback().await.unwrap();
    assert!(cross.is_err(), "A conflict must belong to the same run");
    let mut bad = pool.begin().await.unwrap();
    let moved = sqlx::query("UPDATE c2gm.drafts SET run_id=$1 WHERE draft_id='db-review-draft'")
        .bind(other)
        .execute(&mut *bad)
        .await;
    bad.rollback().await.unwrap();
    assert!(
        moved.is_err(),
        "Draft identity must stay in its original run {run}"
    );
    pool.close().await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn completed_work_is_immutable_even_during_its_active_lease() {
    let pool = pool().await;
    let (repo, _, input) = fixture(&pool, "work").await;
    let accepted = repo
        .accept_submission(
            "db-review-owner",
            "db-review-work-sub",
            "db-review-work-key",
            &"d".repeat(64),
            &input,
        )
        .await
        .unwrap();
    let lease =
        sqlx::query("SELECT job_id::text,lease_token FROM c2gm.claim_job('db-review-worker',60)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(lease.get::<String, _>("job_id"), accepted.job_id);
    let token: i64 = lease.get("lease_token");
    planning::populate_fixture_plan(&pool, &accepted.job_id).await;
    let row = sqlx::query("SELECT u.work_unit_id::text,u.coverage_key::text,j.input_sha256::text FROM c2gm.work_units u JOIN c2gm.audit_jobs j USING(job_id) WHERE job_id=$1 AND u.kind='ENTERED_NODE' LIMIT 1").bind(&accepted.job_id).fetch_one(&pool).await.unwrap();
    let unit: String = row.get("work_unit_id");
    let packet = json!({"jobId":accepted.job_id,"submissionId":"db-review-work-sub","workUnitId":unit,"coverageKey":row.get::<String,_>("coverage_key"),"inputSha256":row.get::<String,_>("input_sha256"),"evaluatorManifestSha256":"d".repeat(64),"leaseToken":token,"status":"COMPLETE","score":{"kind":"CP","cp":0},"terminal":null,"error":null});
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT c2gm.record_work($1,'db-review-worker',$2,'COMPLETE',$3)"
        )
        .bind(&unit)
        .bind(token)
        .bind(packet)
        .fetch_one(&pool)
        .await
        .unwrap()
    );
    let mut bad = pool.begin().await.unwrap();
    let changed = sqlx::query("UPDATE c2gm.work_units SET result=jsonb_set(result,'{score,cp}','999') WHERE work_unit_id=$1").bind(&unit).execute(&mut *bad).await;
    bad.rollback().await.unwrap();
    sqlx::query("SELECT c2gm.cancel_job($1,'db-review-owner')")
        .bind(&accepted.job_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        changed.is_err(),
        "A completed result cannot be rewritten by the current lease"
    );
    pool.close().await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn queue_cleanup_skips_locked_exhausted_jobs() {
    let pool = pool().await;
    let (repo, run, input) = fixture(&pool, "queue").await;
    let accepted = repo
        .accept_submission(
            "db-review-owner",
            "db-review-queue-sub",
            "db-review-queue-key",
            &"d".repeat(64),
            &input,
        )
        .await
        .unwrap();
    for _ in 0..2 {
        let job: String =
            sqlx::query_scalar("SELECT job_id::text FROM c2gm.claim_job('db-review-worker',60)")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(job, accepted.job_id);
        sqlx::query("UPDATE c2gm.audit_jobs SET lease_until=clock_timestamp()-interval '1 second' WHERE job_id=$1").bind(&job).execute(&pool).await.unwrap();
    }
    let mut locked = pool.begin().await.unwrap();
    sqlx::query("SELECT run_id FROM c2gm.runs WHERE run_id=$1 FOR UPDATE")
        .bind(&run)
        .execute(&mut *locked)
        .await
        .unwrap();
    let mut claimant = pool.begin().await.unwrap();
    sqlx::query("SET LOCAL statement_timeout='500ms'")
        .execute(&mut *claimant)
        .await
        .unwrap();
    let claimed = sqlx::query("SELECT job_id FROM c2gm.claim_job('db-review-other-worker',60)")
        .fetch_all(&mut *claimant)
        .await;
    claimant.rollback().await.unwrap();
    let skipped = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        chess2gm_api::audit::stage::end_exhausted_jobs(&pool, 1),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(skipped, 0);
    locked.rollback().await.unwrap();
    assert_eq!(
        chess2gm_api::audit::stage::end_exhausted_jobs(&pool, 1)
            .await
            .unwrap(),
        1
    );
    assert!(
        claimed.is_ok(),
        "Exhaustion cleanup must not block another worker: {claimed:?}"
    );
    assert!(claimed.unwrap().is_empty());
    pool.close().await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn terminal_job_rechecks_coverage_after_waiting_for_its_lock() {
    let pool = pool().await;
    let (repo, _, input) = fixture(&pool, "terminal").await;
    let accepted = repo
        .accept_submission(
            "db-review-owner",
            "db-review-terminal-sub",
            "db-review-terminal-key",
            &"d".repeat(64),
            &input,
        )
        .await
        .unwrap();
    let mut closing = pool.begin().await.unwrap();
    sqlx::query("UPDATE c2gm.audit_jobs SET state='FAILED' WHERE job_id=$1")
        .bind(&accepted.job_id)
        .execute(&mut *closing)
        .await
        .unwrap();
    let planner_pool = pool.clone();
    let job = accepted.job_id;
    let planner = tokio::spawn(async move {
        let mut tx = planner_pool.begin().await.unwrap();
        sqlx::query("SET LOCAL application_name='db-review-delayed-plan'")
            .execute(&mut *tx)
            .await
            .unwrap();
        let result = sqlx::query("INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required) VALUES('db-review-delayed-unit',$1,'delayed-plan','RUBRIC','{}',true)").bind(job).execute(&mut *tx).await;
        tx.rollback().await.unwrap();
        result
    });
    let mut waiting = false;
    for _ in 0..100 {
        waiting = sqlx::query_scalar("SELECT EXISTS(SELECT FROM pg_stat_activity WHERE application_name='db-review-delayed-plan' AND wait_event_type='Lock')").fetch_one(&pool).await.unwrap();
        if waiting {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    closing.commit().await.unwrap();
    assert!(
        waiting,
        "The test must observe a real lock wait before releasing finalization"
    );
    let result = tokio::time::timeout(std::time::Duration::from_secs(3), planner)
        .await
        .unwrap()
        .unwrap();
    assert!(
        result.is_err(),
        "Coverage must not enter a job that became terminal during its lock wait"
    );
    pool.close().await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL owner: npm run test:postgres"]
async fn populated_upgrade_preserves_evidence_and_accepts_additive_columns() {
    use sqlx::{migrate::Migrator, postgres::PgConnectOptions};
    use std::str::FromStr;
    let admin = pool().await;
    // Creation must succeed before this test owns the named fixture database.
    sqlx::query("CREATE DATABASE db_review_populated_upgrade")
        .execute(&admin)
        .await
        .unwrap();
    let options = PgConnectOptions::from_str(&std::env::var("DATABASE_URL").unwrap())
        .unwrap()
        .database("db_review_populated_upgrade");
    let isolated = PgPool::connect_with(options).await.unwrap();
    let all = Migrator::new(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let prior = Migrator::with_migrations(all.iter().filter(|m| m.version <= 7).cloned().collect());
    prior.run(&isolated).await.unwrap();
    let (repo, run, input) = seed(&isolated, "upgrade").await;
    let mut draft: Value = serde_json::from_str(&input).unwrap();
    draft["lifecycle"] = json!("DRAFT");
    repo.save_draft(
        "db-review-owner",
        "db-review-upgrade-draft",
        0,
        &draft.to_string(),
    )
    .await
    .unwrap();
    let fork = repo
        .save_draft(
            "db-review-owner",
            "db-review-upgrade-draft",
            0,
            &draft.to_string(),
        )
        .await
        .unwrap();
    assert!(fork.forked);
    let submission_id = "db-review-upgrade-sub";
    let job_id = "db-review-upgrade-job";
    let idempotency_key = "db-review-upgrade-key";
    let manifest = "d".repeat(64);
    let mut legacy_snapshot: Value = serde_json::from_str(&input).unwrap();
    legacy_snapshot["legacyFixture"] = json!(true);
    let legacy_input = legacy_snapshot.to_string();
    let (snapshot, bytes, digest) =
        chess2gm_contracts::canonical::snapshot_bytes(&legacy_input).unwrap();
    let mut legacy = isolated.begin().await.unwrap();
    sqlx::query("INSERT INTO c2gm.submissions(submission_id,run_id,principal_id,mode,attempt_index,initial_submission_id,idempotency_key,manifest_sha256,snapshot,canonical_bytes,snapshot_sha256)
                 VALUES($1,$2,'db-review-owner','STANDARD',1,$1,$3,$4,$5,$6,$7)")
        .bind(submission_id).bind(&run).bind(idempotency_key).bind(&manifest).bind(&snapshot).bind(&bytes).bind(&digest)
        .execute(&mut *legacy).await.unwrap();
    sqlx::query("INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256) VALUES($1,$2,$3,$4)")
        .bind(job_id).bind(submission_id).bind(&manifest).bind(&digest).execute(&mut *legacy).await.unwrap();
    legacy.commit().await.unwrap();
    let before: (String, Vec<u8>) = sqlx::query_as(
        "SELECT snapshot_sha256::text,canonical_bytes FROM c2gm.submissions WHERE submission_id=$1",
    )
    .bind(submission_id)
    .fetch_one(&isolated)
    .await
    .unwrap();
    migrate(&isolated).await.unwrap();
    migrate(&isolated).await.unwrap();
    let after: (String, Vec<u8>) = sqlx::query_as(
        "SELECT snapshot_sha256::text,canonical_bytes FROM c2gm.submissions WHERE submission_id=$1",
    )
    .bind(submission_id)
    .fetch_one(&isolated)
    .await
    .unwrap();
    assert_eq!(before, after);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM c2gm.drafts WHERE run_id=$1")
            .bind(&run)
            .fetch_one(&isolated)
            .await
            .unwrap(),
        2
    );
    let replay = || {
        repo.accept_submission(
            "db-review-owner",
            "ignored-transport-id",
            idempotency_key,
            &manifest,
            &legacy_input,
        )
    };
    let (first, second) = tokio::join!(replay(), replay());
    for duplicate in [first.unwrap(), second.unwrap()] {
        assert!(duplicate.duplicate);
        assert_eq!(duplicate.job_id, job_id);
        assert_eq!(duplicate.submission_id, submission_id);
        assert_eq!(duplicate.attempt_index, 1);
    }
    let original_has_facts: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM c2gm.submission_legality WHERE submission_id=$1)",
    )
    .bind(submission_id)
    .fetch_one(&isolated)
    .await
    .unwrap();
    assert!(!original_has_facts);

    let legacy_unsealed: bool = sqlx::query_scalar("SELECT plan_sha256 IS NULL AND plan_sealed_at IS NULL AND required_units IS NULL AND sealed_plan_eligible IS NULL FROM c2gm.audit_jobs WHERE job_id=$1")
        .bind(job_id).fetch_one(&isolated).await.unwrap();
    assert!(legacy_unsealed);
    let (legacy_job, token): (String, i64) =
        sqlx::query_as("SELECT job_id::text,lease_token FROM c2gm.claim_job('legacy-worker',60)")
            .fetch_one(&isolated)
            .await
            .unwrap();
    assert_eq!(legacy_job, job_id);
    let legacy_sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1,'legacy-worker',$2,$3)")
        .bind(job_id)
        .bind(token)
        .bind("e".repeat(64))
        .fetch_one(&isolated)
        .await
        .unwrap();
    assert!(!legacy_sealed);
    let legacy_finished: bool = sqlx::query_scalar(
        "SELECT c2gm.finish_audit($1,'legacy-worker',$2,'legacy-partial','PARTIAL','[]',NULL,'{}')",
    )
    .bind(job_id)
    .bind(token)
    .fetch_one(&isolated)
    .await
    .unwrap();
    assert!(legacy_finished);

    let mut saved: Value = sqlx::query_scalar(
        "SELECT snapshot FROM c2gm.drafts WHERE draft_id='db-review-upgrade-draft'",
    )
    .fetch_one(&isolated)
    .await
    .unwrap();
    saved["lifecycle"] = json!("SUBMITTED");
    let accepted = repo
        .accept_submission(
            "db-review-owner",
            "upgrade-draft-submission",
            "upgrade-draft-key",
            &manifest,
            &saved.to_string(),
        )
        .await
        .unwrap();
    assert_eq!(accepted.attempt_index, 2);
    let recorded: Value =
        sqlx::query_scalar("SELECT facts FROM c2gm.submission_legality WHERE submission_id=$1")
            .bind(&accepted.submission_id)
            .fetch_one(&isolated)
            .await
            .unwrap();
    assert_eq!(recorded["root"]["strictFen"], saved["rootFen"]);
    let mut extension = isolated.begin().await.unwrap();
    sqlx::query("ALTER TABLE c2gm.submissions ADD COLUMN review_extension text")
        .execute(&mut *extension)
        .await
        .unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT review_extension IS NULL FROM c2gm.submissions WHERE submission_id=$1"
        )
        .bind(submission_id)
        .fetch_one(&mut *extension)
        .await
        .unwrap()
    );
    extension.rollback().await.unwrap();
    isolated.close().await;
    sqlx::query("DROP DATABASE db_review_populated_upgrade")
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn closed_block_cannot_reopen_or_accept_late_members() {
    let pool = pool().await;
    fixture(&pool, "block-seed").await;
    sqlx::query("INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms) VALUES('db-review-block','db-review-owner',60000)").execute(&pool).await.unwrap();
    sqlx::query("UPDATE c2gm.training_blocks SET closed_at=clock_timestamp() WHERE block_id='db-review-block'").execute(&pool).await.unwrap();
    let mut bad = pool.begin().await.unwrap();
    let reopen = sqlx::query(
        "UPDATE c2gm.training_blocks SET closed_at=NULL WHERE block_id='db-review-block'",
    )
    .execute(&mut *bad)
    .await;
    bad.rollback().await.unwrap();
    assert!(reopen.is_err());
    let mut bad = pool.begin().await.unwrap();
    let late = sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin,block_id) VALUES('db-review-late-run','db-review-owner','db-review-position','STANDARD','TIMED_MIXED_BLOCK','FIRST_EXPOSURE','db-review-block')").execute(&mut *bad).await;
    bad.rollback().await.unwrap();
    assert!(late.is_err());
    pool.close().await;
}
