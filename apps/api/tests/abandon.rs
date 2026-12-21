//! PostgreSQL checks for abandoned run closure and sweep concurrency (`T-012-08`).
use chess2gm_api::{
    AppState, GuestConfig,
    review::abandon::close_abandoned,
    router,
    storage::{
        Repository, migrate,
        review::{ReviewEventKind, insert_review_event, review_events},
    },
};
use chess2gm_domain::position_key;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, Row, migrate::Migrator};

#[path = "support/planning.rs"]
mod planning;

const ROOT: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async fn isolated_db(name: &str) -> PgPool {
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
    let db_name = format!("c2gm_{name}_{}", std::process::id());
    let mut opts = admin
        .connect_options()
        .as_ref()
        .clone()
        .database("postgres");
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db_name}")))
        .execute(&admin)
        .await
        .unwrap();
    opts = opts.database(&db_name);
    PgPool::connect_with(opts).await.unwrap()
}

async fn drop_db(pool: PgPool, name: &str) {
    pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let db_name = format!("c2gm_{name}_{}", std::process::id());
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

fn submitted_tree(run_id: &str, position_id: &str, drill: &str) -> String {
    json!({
        "schemaVersion": "2.0.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": position_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": ROOT,
        "drill": drill,
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": "STANDARD",
                "move": null,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": ROOT,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": ["n1"],
                "enteredAtMs": 0,
                "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1",
                "parentId": "root",
                "ply": 1,
                "mode": "STANDARD",
                "move": "e2e4",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 1000,
                "input": "DRAG"
            }
        },
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "elapsedMs": 1000,
        "history": {"startFen": ROOT, "moves": [], "completeness": "COMPLETE"}
    })
    .to_string()
}

async fn finish_complete(pool: &PgPool, job_id: &str, audit_id: &str, flaws: bool) {
    let (claimed, token): (String, i64) =
        sqlx::query_as("SELECT job_id::text,lease_token FROM c2gm.claim_job('abandon-worker',30)")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(claimed, job_id);
    let digest = planning::populate_fixture_plan(pool, job_id).await;
    sqlx::query(
        "UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=$2 WHERE job_id=$1",
    )
    .bind(job_id)
    .bind(token)
    .execute(pool)
    .await
    .unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'abandon-worker',$2,$3)")
            .bind(job_id)
            .bind(token)
            .bind(digest)
            .fetch_one(pool)
            .await
            .unwrap()
    );
    let faults = if flaws {
        json!([{"faultId": "f1", "code": "AUTHORED_REQUIRED_SLOT_UNMET", "nodeId": "n1"}])
    } else {
        json!([])
    };
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT c2gm.finish_audit($1,'abandon-worker',$2,$3,'COMPLETE',$4,$5,$6)",
        )
        .bind(job_id)
        .bind(token)
        .bind(audit_id)
        .bind(faults)
        .bind(json!({
            "rubricId": "ab-rubric",
            "rubricVersion": "1",
            "maxBasePoints": 2.0,
            "basePoints": if flaws { 0.0 } else { 2.0 },
            "bonusPoints": 0.0,
            "coveredBranches": 1,
            "totalBranches": 1
        }))
        .bind(json!({"coverage": {"required": ["main"], "assessed": ["main"]}}))
        .fetch_one(pool)
        .await
        .unwrap()
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn close_abandoned_respects_idle_window_blocks_erasure_and_locks() {
    let pool = isolated_db("abandon_rules").await;
    migrate(&pool).await.unwrap();
    let manifest = "a".repeat(64);
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor)
         VALUES($1,'{\"purpose\":\"ABANDON_TEST\"}')",
    )
    .bind(&manifest)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('ab-pos',$1,$2,'{}','SYNTHETIC',$3)",
    )
    .bind(ROOT)
    .bind(json!({"startFen": ROOT, "moves": [], "completeness": "COMPLETE"}))
    .bind(position_key(ROOT).unwrap())
    .execute(&pool)
    .await
    .unwrap();

    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let owner = repo.create_guest(1).await.unwrap();
    let erased = repo.create_guest(1).await.unwrap();

    // Seed various eligible and non-eligible runs.
    for (run_id, principal_id, drill, block_id) in [
        ("ab-old-flawed", &owner.principal_id, "MIXED", None),
        ("ab-fresh", &owner.principal_id, "MIXED", None),
        ("ab-live-job", &owner.principal_id, "MIXED", None),
        ("ab-blind-help", &owner.principal_id, "MIXED", None),
        ("ab-recent-challenge", &owner.principal_id, "MIXED", None),
        ("ab-no-sub", &owner.principal_id, "MIXED", None),
        ("ab-erased", &erased.principal_id, "MIXED", None),
        (
            "ab-open-block",
            &owner.principal_id,
            "TIMED_MIXED_BLOCK",
            Some("ab-blk"),
        ),
    ] {
        if let Some(blk) = block_id {
            sqlx::query(
                "INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms)
                 VALUES($1,$2,60000)",
            )
            .bind(blk)
            .bind(principal_id)
            .execute(&pool)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO c2gm.runs(
                run_id,principal_id,position_id,mode,drill,analysis_origin,
                block_id,purpose,review_policy,counts_toward_mastery
             ) VALUES($1,$2,'ab-pos','STANDARD',$3,'FIRST_EXPOSURE',$4,'PRACTICE','STAGED',false)",
        )
        .bind(run_id)
        .bind(principal_id)
        .bind(drill)
        .bind(block_id)
        .execute(&pool)
        .await
        .unwrap();
    }

    // Submit attempts for all except ab-no-sub.
    let job_old = repo
        .accept_submission(
            &owner.principal_id,
            "ab-s-old",
            "ab-k-old",
            &manifest,
            &submitted_tree("ab-old-flawed", "ab-pos", "MIXED"),
        )
        .await
        .unwrap()
        .job_id;
    finish_complete(&pool, &job_old, "ab-a-old", true).await;
    {
        let mut tx = pool.begin().await.unwrap();
        chess2gm_api::audit::stage::on_job_ended(&mut tx, "ab-old-flawed")
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    let job_fresh = repo
        .accept_submission(
            &owner.principal_id,
            "ab-s-fresh",
            "ab-k-fresh",
            &manifest,
            &submitted_tree("ab-fresh", "ab-pos", "MIXED"),
        )
        .await
        .unwrap()
        .job_id;
    finish_complete(&pool, &job_fresh, "ab-a-fresh", true).await;

    let job_bh = repo
        .accept_submission(
            &owner.principal_id,
            "ab-s-bh",
            "ab-k-bh",
            &manifest,
            &submitted_tree("ab-blind-help", "ab-pos", "MIXED"),
        )
        .await
        .unwrap()
        .job_id;
    finish_complete(&pool, &job_bh, "ab-a-bh", true).await;
    {
        let mut tx = pool.begin().await.unwrap();
        insert_review_event(
            &mut tx,
            "ab-blind-help",
            Some("ab-s-bh"),
            ReviewEventKind::BlindCheckOffered,
        )
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier)
             VALUES('ab-h-bh','ab-blind-help','ab-s-bh','ab-hk-bh','PINPOINT')",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }

    let job_ch = repo
        .accept_submission(
            &owner.principal_id,
            "ab-s-ch",
            "ab-k-ch",
            &manifest,
            &submitted_tree("ab-recent-challenge", "ab-pos", "MIXED"),
        )
        .await
        .unwrap()
        .job_id;
    finish_complete(&pool, &job_ch, "ab-a-ch", true).await;
    sqlx::query(
        "INSERT INTO c2gm.challenges(challenge_id,run_id,source_audit_id,fault_ids,legal_ancestor_fen)
         VALUES('ab-ch-1','ab-recent-challenge','ab-a-ch','[\"f1\"]',$1)",
    )
    .bind(ROOT)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.challenge_attempts(attempt_id,challenge_id,moves)
         VALUES('ab-ca-1','ab-ch-1','[\"e2e4\"]')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let job_erased = repo
        .accept_submission(
            &erased.principal_id,
            "ab-s-er",
            "ab-k-er",
            &manifest,
            &submitted_tree("ab-erased", "ab-pos", "MIXED"),
        )
        .await
        .unwrap()
        .job_id;
    finish_complete(&pool, &job_erased, "ab-a-er", true).await;
    sqlx::query("UPDATE c2gm.principals SET erased_at=clock_timestamp() WHERE principal_id=$1")
        .bind(&erased.principal_id)
        .execute(&pool)
        .await
        .unwrap();

    let job_blk = repo
        .accept_submission(
            &owner.principal_id,
            "ab-s-blk",
            "ab-k-blk",
            &manifest,
            &submitted_tree("ab-open-block", "ab-pos", "TIMED_MIXED_BLOCK"),
        )
        .await
        .unwrap()
        .job_id;
    finish_complete(&pool, &job_blk, "ab-a-blk", true).await;

    // Submit ab-live-job after finishing earlier jobs so claim_job hits each finished job cleanly.
    let _live_job = repo
        .accept_submission(
            &owner.principal_id,
            "ab-s-live",
            "ab-k-live",
            &manifest,
            &submitted_tree("ab-live-job", "ab-pos", "MIXED"),
        )
        .await
        .unwrap();

    // Seed an outcome record for ab-old-flawed and capture exact snapshot/audit/outcome bytes.
    sqlx::query(
        "INSERT INTO c2gm.outcome_records(
            submission_id,run_id,principal_id,audit_id,decision,truth_source_type,purpose,
            review_policy,counts_toward_mastery,settings_version_id,manifest_sha256,fault_families
         ) VALUES('ab-s-old','ab-old-flawed',$1,'ab-a-old','NOT_YET','RUBRIC','PRACTICE','STAGED',false,'foundation-provisional-2',$2,'[]')",
    )
    .bind(&owner.principal_id)
    .bind(&manifest)
    .execute(&pool)
    .await
    .unwrap();

    let before_old: (Vec<u8>, Value, Value, String, String) = sqlx::query_as(
        "SELECT s.canonical_bytes, a.faults, o.fault_families, o.decision, a.audit_id::text
         FROM c2gm.submissions s
         JOIN c2gm.audits a USING(submission_id)
         JOIN c2gm.outcome_records o USING(submission_id)
         WHERE s.submission_id='ab-s-old'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    // Base server timestamp from ab-s-old created_at.
    let base_ms: i64 = sqlx::query_scalar(
        "SELECT (extract(epoch FROM created_at) * 1000)::bigint FROM c2gm.submissions WHERE submission_id='ab-s-old'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    let none_closed = close_abandoned(&pool, base_ms + 13 * 86_400_000, 100)
        .await
        .unwrap();
    assert_eq!(none_closed, 0);

    let (c1, c2) = tokio::join!(
        close_abandoned(&pool, base_ms + 15 * 86_400_000, 100),
        close_abandoned(&pool, base_ms + 15 * 86_400_000, 100),
    );
    assert_eq!(c1.unwrap() + c2.unwrap(), 4);

    // Second sweep finds nothing left to close.
    assert_eq!(
        close_abandoned(&pool, base_ms + 15 * 86_400_000, 100)
            .await
            .unwrap(),
        0
    );

    // Verify skipped runs stay unresolved: ab-live-job, ab-no-sub, ab-erased, ab-open-block.
    for skipped in ["ab-live-job", "ab-no-sub", "ab-erased", "ab-open-block"] {
        let state: String = sqlx::query_scalar("SELECT state FROM c2gm.runs WHERE run_id=$1")
            .bind(skipped)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_ne!(state, "RESOLVED", "{skipped} must not close");
    }

    // Verify ab-old-flawed and ab-blind-help closed cleanly with RUN_ABANDONED + ABANDONED + retained help/submissions/outcomes.
    for closed_run in ["ab-old-flawed", "ab-blind-help"] {
        let events = review_events(&mut pool.acquire().await.unwrap(), closed_run)
            .await
            .unwrap();
        let ab_evt = events
            .iter()
            .find(|e| e.kind == ReviewEventKind::RunAbandoned)
            .expect("RUN_ABANDONED event missing");
        assert_eq!(
            ab_evt.settings_version_id.as_deref(),
            Some("foundation-provisional-3")
        );
        let outcome: String =
            sqlx::query_scalar("SELECT outcome FROM c2gm.resolutions WHERE run_id=$1")
                .bind(closed_run)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(outcome, "ABANDONED");
    }
    let retained_help: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.help_commands WHERE run_id='ab-blind-help'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(retained_help, 1);

    let after_old: (Vec<u8>, Value, Value, String, String) = sqlx::query_as(
        "SELECT s.canonical_bytes, a.faults, o.fault_families, o.decision, a.audit_id::text
         FROM c2gm.submissions s
         JOIN c2gm.audits a USING(submission_id)
         JOIN c2gm.outcome_records o USING(submission_id)
         WHERE s.submission_id='ab-s-old'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(before_old, after_old);

    // Receipt route serves ABANDONED run afterwards!
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        guest: GuestConfig::default(),
        audit_engine_verified: true,
        ..AppState::default()
    });
    let receipt = repo
        .receipt_evidence(&owner.principal_id, "ab-old-flawed")
        .await
        .unwrap();
    assert!(receipt.is_some());
    drop(app);
    drop_db(pool, "abandon_rules").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn populated_upgrade_enables_abandon_and_activity_reset() {
    let pool = isolated_db("abandon_upgrade").await;
    let mut previous = Migrator::new(std::path::Path::new("migrations"))
        .await
        .unwrap();
    previous.migrations.to_mut().retain(|m| m.version <= 27);
    previous.run(&pool).await.unwrap();

    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('ab-up','ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('ab-up-pos',$1,'{\"startFen\":\"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\",\"moves\":[],\"completeness\":\"COMPLETE\"}','{}','SYNTHETIC')",
    )
    .bind(ROOT)
    .execute(&pool)
    .await
    .unwrap();
    let manifest = "a".repeat(64);
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(&manifest)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('ab-up-run','ab-up','ab-up-pos','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let job_id = repo
        .accept_submission(
            "ab-up",
            "ab-up-s1",
            "ab-up-k1",
            &manifest,
            &submitted_tree("ab-up-run", "ab-up-pos", "MIXED"),
        )
        .await
        .unwrap()
        .job_id;
    finish_complete(&pool, &job_id, "ab-up-a1", false).await;

    migrate(&pool).await.unwrap();

    let created_ms: i64 = sqlx::query_scalar(
        "SELECT (extract(epoch FROM created_at) * 1000)::bigint FROM c2gm.submissions WHERE submission_id='ab-up-s1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    // Check strict boundary around 14d (accounting for microsecond->ms truncation).
    assert_eq!(
        close_abandoned(&pool, created_ms + 14 * 86_400_000 - 1000, 10)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        close_abandoned(&pool, created_ms + 14 * 86_400_000 + 2000, 10)
            .await
            .unwrap(),
        1
    );

    let row = sqlx::query(
        "SELECT kind,settings_version_id::text FROM c2gm.review_events WHERE run_id='ab-up-run'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.try_get::<String, _>("kind").unwrap(), "RUN_ABANDONED");
    assert_eq!(
        row.try_get::<Option<String>, _>("settings_version_id")
            .unwrap()
            .as_deref(),
        Some("foundation-provisional-3")
    );
    drop_db(pool, "abandon_upgrade").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn later_review_activity_resets_idle_abandon_clock() {
    let pool = isolated_db("abandon_activity_reset").await;
    migrate(&pool).await.unwrap();
    let manifest = "a".repeat(64);
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(&manifest)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('ab-act-pos',$1,'{\"startFen\":\"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\",\"moves\":[],\"completeness\":\"COMPLETE\"}','{}','SYNTHETIC')",
    )
    .bind(ROOT)
    .execute(&pool)
    .await
    .unwrap();

    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let owner = repo.create_guest(1).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('ab-act-run',$1,'ab-act-pos','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let job_id = repo
        .accept_submission(
            &owner.principal_id,
            "ab-act-s1",
            "ab-act-k1",
            &manifest,
            &submitted_tree("ab-act-run", "ab-act-pos", "MIXED"),
        )
        .await
        .unwrap()
        .job_id;
    finish_complete(&pool, &job_id, "ab-act-a1", true).await;
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    {
        let mut tx = pool.begin().await.unwrap();
        insert_review_event(
            &mut tx,
            "ab-act-run",
            Some("ab-act-s1"),
            ReviewEventKind::SelfCheckOffered,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let act_event_ms: i64 = sqlx::query_scalar(
        "SELECT (extract(epoch FROM created_at) * 1000)::bigint FROM c2gm.review_events WHERE run_id='ab-act-run'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    assert_eq!(
        close_abandoned(&pool, act_event_ms + 14 * 86_400_000 - 1000, 10)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        close_abandoned(&pool, act_event_ms + 14 * 86_400_000 + 2000, 1)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        close_abandoned(&pool, act_event_ms + 14 * 86_400_000 + 2000, 1)
            .await
            .unwrap(),
        0
    );
    drop_db(pool, "abandon_activity_reset").await;
}
