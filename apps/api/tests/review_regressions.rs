//! Final-review boundary checks. All chess audit outputs below are injected fixtures.
use chess2gm_api::storage::{Repository, StorageError, migrate};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

#[path = "support/planning.rs"]
mod planning;

fn tree(run: &str, draft: bool) -> Value {
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut tree: Value = serde_json::from_str(fixtures[0]["input"].as_str().unwrap()).unwrap();
    tree["runId"] = json!(run);
    tree["positionId"] = json!("review-position");
    if draft {
        tree["lifecycle"] = json!("DRAFT");
    }
    tree
}

async fn setup(pool: &PgPool, run: &str) {
    migrate(pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('review-owner','ACCOUNT') ON CONFLICT DO NOTHING").execute(pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"purpose\":\"REVIEW_FIXTURE\"}') ON CONFLICT DO NOTHING").bind("c".repeat(64)).execute(pool).await.unwrap();
    let t = tree(run, false);
    sqlx::query("INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status) VALUES('review-position',$1,$2,'{}','SYNTHETIC') ON CONFLICT DO NOTHING").bind(t["rootFen"].as_str().unwrap()).bind(&t["history"]).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin) VALUES($1,'review-owner','review-position','STANDARD','MIXED','FIRST_EXPOSURE')").bind(run).execute(pool).await.unwrap();
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn final_review_closes_draft_context_and_precommit_giveup_gaps() {
    let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    setup(&pool, "review-draft-run").await;
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let mut changed = tree("review-draft-run", true);
    changed["drill"] = json!("NEXT_MOVE");
    assert!(matches!(
        repo.save_draft("review-owner", "review-bad-draft", 0, &changed.to_string())
            .await,
        Err(StorageError::Invalid("RUN_CONTEXT_MISMATCH"))
    ));
    let t = tree("review-draft-run", true);
    assert!(matches!(
        repo.save_draft(
            "review-owner",
            "review-bad-revision",
            9_007_199_254_740_992,
            &t.to_string()
        )
        .await,
        Err(StorageError::Invalid("INVALID_DRAFT"))
    ));
    setup(&pool, "review-precommit-giveup").await;
    sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,final_submission_id,outcome,verification_kind) VALUES('review-precommit-giveup',NULL,NULL,'GIVEN_UP','GIVE_UP')").execute(&pool).await.unwrap();
    assert!(
        repo.receipt_evidence("review-owner", "review-precommit-giveup")
            .await
            .unwrap()
            .is_some()
    );
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.submissions WHERE run_id='review-precommit-giveup'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 0);
    setup(&pool, "review-long-node-ids").await;
    let mut long_tree = tree("review-long-node-ids", false);
    let long_id = "n".repeat(128);
    let mut node = long_tree["nodes"]
        .as_object_mut()
        .unwrap()
        .remove("n1")
        .unwrap();
    node["nodeId"] = json!(long_id);
    long_tree["nodes"][&long_id] = node;
    long_tree["nodes"]["root"]["children"] = json!([long_id]);
    long_tree["candidateIds"] = json!([long_id]);
    long_tree["committedNodeId"] = json!(long_id);
    let accepted = repo
        .accept_submission(
            "review-owner",
            "review-long-submission",
            "review-long-key",
            &"c".repeat(64),
            &long_tree.to_string(),
        )
        .await
        .unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.cancel_job($1,'review-owner')")
            .bind(accepted.job_id)
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    pool.close().await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn final_review_separates_assessment_work_from_objective_scores() {
    let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    setup(&pool, "review-work-run").await;
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let accepted = repo
        .accept_submission(
            "review-owner",
            "review-work-submission",
            "review-work-key",
            &"c".repeat(64),
            &tree("review-work-run", false).to_string(),
        )
        .await
        .unwrap();
    let claim =
        sqlx::query("SELECT job_id::text,lease_token FROM c2gm.claim_job('review-worker',60)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(claim.get::<String, _>("job_id"), accepted.job_id);
    let token: i64 = claim.get("lease_token");
    let plan_sha = planning::populate_fixture_plan(&pool, &accepted.job_id).await;
    let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1,'review-worker',$2,$3)")
        .bind(&accepted.job_id)
        .bind(token)
        .bind(plan_sha)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(sealed);
    let units = sqlx::query("SELECT u.work_unit_id::text,u.kind,u.coverage_key::text,j.input_sha256::text FROM c2gm.work_units u JOIN c2gm.audit_jobs j USING(job_id) WHERE job_id=$1").bind(&accepted.job_id).fetch_all(&pool).await.unwrap();
    for unit in units {
        let kind: String = unit.get("kind");
        let score = if matches!(kind.as_str(), "ENTERED_NODE" | "REQUIRED_REPLY") {
            json!({"kind":"CP","cp":0,"perspective":"WHITE","bound":"EXACT"})
        } else {
            Value::Null
        };
        let payload = json!({"schemaVersion":"2.0.0","jobId":accepted.job_id,"submissionId":"review-work-submission","workUnitId":unit.get::<String,_>("work_unit_id"),"coverageKey":unit.get::<String,_>("coverage_key"),"inputSha256":unit.get::<String,_>("input_sha256"),"evaluatorManifestSha256":"c".repeat(64),"leaseToken":token,"status":"COMPLETE","terminal":null,"error":null,"score":score,"assessment":{"source":"INJECTED_REVIEW_FIXTURE"}});
        let success: bool =
            sqlx::query_scalar("SELECT c2gm.record_work($1,'review-worker',$2,'COMPLETE',$3)")
                .bind(unit.get::<String, _>("work_unit_id"))
                .bind(token)
                .bind(&payload)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(
            success,
            "Work kind {kind} must not require a fabricated chess score"
        );
    }
    let finished: bool = sqlx::query_scalar("SELECT c2gm.finish_audit($1,'review-worker',$2,'review-original-audit','COMPLETE','[]',NULL,'{\"source\":\"INJECTED_REVIEW_FIXTURE\"}')").bind(&accepted.job_id).bind(token).fetch_one(&pool).await.unwrap();
    assert!(finished);
    sqlx::query("INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,kind) SELECT 'review-reprocess-job',submission_id,manifest_sha256,snapshot_sha256,'REPROCESS' FROM c2gm.submissions WHERE submission_id='review-work-submission'").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required) VALUES('review-reprocess-unit','review-reprocess-job','review-assessment','RUBRIC','{}',true)").execute(&pool).await.unwrap();
    let claim = sqlx::query("SELECT lease_token FROM c2gm.claim_job('review-worker',60)")
        .fetch_one(&pool)
        .await
        .unwrap();
    let token: i64 = claim.get("lease_token");
    let sealed: bool =
        sqlx::query_scalar("SELECT c2gm.seal_plan('review-reprocess-job','review-worker',$1,$2)")
            .bind(token)
            .bind("e".repeat(64))
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(sealed);
    let hash: String = sqlx::query_scalar("SELECT snapshot_sha256::text FROM c2gm.submissions WHERE submission_id='review-work-submission'").fetch_one(&pool).await.unwrap();
    let result = json!({"schemaVersion":"2.0.0","jobId":"review-reprocess-job","submissionId":"review-work-submission","workUnitId":"review-reprocess-unit","coverageKey":"review-assessment","inputSha256":hash,"evaluatorManifestSha256":"c".repeat(64),"leaseToken":token,"status":"COMPLETE","terminal":null,"error":null,"score":null,"assessment":{"source":"INJECTED_REVIEW_FIXTURE"}});
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT c2gm.record_work('review-reprocess-unit','review-worker',$1,'COMPLETE',$2)"
        )
        .bind(token)
        .bind(result)
        .fetch_one(&pool)
        .await
        .unwrap()
    );
    let self_link = sqlx::query_scalar::<_,bool>("SELECT c2gm.finish_audit('review-reprocess-job','review-worker',$1,'review-self-audit','COMPLETE','[]',NULL,'{}','review-self-audit')").bind(token).fetch_one(&pool).await;
    assert!(self_link.is_err(), "An audit cannot supersede itself");
    let finished: bool = sqlx::query_scalar::<_,bool>("SELECT c2gm.finish_audit('review-reprocess-job','review-worker',$1,'review-self-audit','COMPLETE','[]',NULL,'{}','review-original-audit')").bind(token).fetch_one(&pool).await.unwrap();
    assert!(finished);
    pool.close().await;
}
