use chess2gm_api::storage::{Repository, StorageError, migrate};
use chess2gm_contracts::{PositionHistory, canonical::snapshot_bytes, training::TrainingSnapshot};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

#[path = "support/planning.rs"]
mod planning;

fn snapshot(run: &str) -> Value {
    let examples: Value =
        serde_json::from_str(include_str!("../../../docs/specification/examples.json")).unwrap();
    let mut tree = examples
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "EX-02")
        .unwrap()["payload"]
        .clone();
    tree.as_object_mut().unwrap().remove("priorFens");
    tree["schemaVersion"] = json!("2.0.0");
    tree["runId"] = json!(run);
    tree["positionId"] = json!("position");
    tree["history"] = json!({"startFen":tree["rootFen"],"moves":[],"completeness":"PARTIAL"});
    tree
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn submission_legality_is_derived_and_inactive_principals_cannot_replay() {
    let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();
    let manifest = "b".repeat(64);
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(&manifest)
        .execute(&pool)
        .await
        .unwrap();
    let fixtures: Vec<Value> = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let fixture = fixtures
        .into_iter()
        .find(|case| case["id"] == "submitted")
        .unwrap();
    let template: Value = serde_json::from_str(fixture["input"].as_str().unwrap()).unwrap();
    for (suffix, ep, mode, movement) in [
        ("old", "e3", "STANDARD", "e7e5"),
        ("new", "-", "STRICT_OTB", "b6b5"),
    ] {
        let guest = repo.create_guest(30).await.unwrap();
        let position_id = format!("legality-position-{suffix}");
        let run_id = format!("legality-run-{suffix}");
        let submission_id = format!("legality-submission-{suffix}");
        let root_fen = format!("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq {ep} 0 1");
        let history =
            json!({"startFen":template["rootFen"],"moves":["e2e4"],"completeness":"COMPLETE"});
        sqlx::query("INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status) VALUES($1,$2,$3,'{}','SYNTHETIC')")
            .bind(&position_id).bind(&root_fen).bind(&history).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin) VALUES($1,$2,$3,$4::c2gm.mode,'MIXED','FIRST_EXPOSURE')")
            .bind(&run_id).bind(&guest.principal_id).bind(&position_id).bind(mode).execute(&pool).await.unwrap();

        let mut snapshot = template.clone();
        snapshot["mode"] = json!(mode);
        snapshot["runId"] = json!(&run_id);
        snapshot["positionId"] = json!(&position_id);
        snapshot["rootFen"] = json!(&root_fen);
        snapshot["history"] = history.clone();
        snapshot["nodes"]["root"]["mode"] = json!(mode);
        snapshot["nodes"]["root"]["strictFen"] = json!(&root_fen);
        snapshot["nodes"]["n1"]["mode"] = json!(mode);
        snapshot["nodes"]["n1"]["move"] = json!(movement);
        snapshot["nodes"]["n1"]["strictFen"] = json!(&root_fen);
        let input = snapshot.to_string();
        let send = || {
            repo.accept_submission(
                &guest.principal_id,
                &submission_id,
                "accept-legality",
                &manifest,
                &input,
            )
        };
        let (first, second) = tokio::join!(send(), send());
        let first = first.unwrap();
        let second = second.unwrap();
        assert_ne!(first.duplicate, second.duplicate);
        assert_eq!(first.job_id, second.job_id);
        let (recorded, canonical, digest, facts, rules): (Value, Vec<u8>, String, Value, String) = sqlx::query_as(
            "SELECT s.snapshot,s.canonical_bytes,s.snapshot_sha256::text,l.facts,l.rules_version
             FROM c2gm.submissions s JOIN c2gm.submission_legality l USING(submission_id) WHERE submission_id=$1",
        ).bind(&submission_id).fetch_one(&pool).await.unwrap();
        let expected = snapshot_bytes(&input).unwrap();
        assert_eq!((recorded, canonical, digest), expected);
        let tree: TrainingSnapshot = serde_json::from_value(snapshot.clone()).unwrap();
        let history: PositionHistory = serde_json::from_value(history).unwrap();
        assert_eq!(
            facts,
            serde_json::to_value(
                chess2gm_domain::derive_legality(&root_fen, &history, &tree.nodes).unwrap()
            )
            .unwrap()
        );
        assert_eq!(rules, "cozy-chess/0.3.4+c2gm-legality/1");
        assert_eq!(facts["root"]["strictFen"], snapshot["rootFen"]);
        let reserved: Vec<String> =
            sqlx::query_scalar("SELECT kind FROM c2gm.work_units WHERE job_id=$1")
                .bind(&first.job_id)
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(reserved, ["COVERAGE_PLAN"]);
        planning::populate_fixture_plan(&pool, &first.job_id).await;
        let dispatched: Vec<String> = sqlx::query_scalar("SELECT input->'descriptor'->>'nodeId' FROM c2gm.work_units WHERE job_id=$1 AND kind='ENTERED_NODE' ORDER BY 1")
            .bind(&first.job_id).fetch_all(&pool).await.unwrap();
        if mode == "STANDARD" {
            assert_eq!(
                facts["n1"]["strictFen"],
                "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
            );
            assert_eq!(dispatched, ["n1", "root"]);
        } else {
            assert_eq!(facts["n1"]["corruption"], "GHOST_ORIGIN");
            assert_eq!(dispatched, ["root"]);
        }
        assert!(
            sqlx::query("UPDATE c2gm.submission_legality SET facts='{}' WHERE submission_id=$1")
                .bind(&submission_id)
                .execute(&pool)
                .await
                .is_err()
        );
        snapshot["legacyFixture"] = json!(true);
        assert!(matches!(
            repo.accept_submission(
                &guest.principal_id,
                &submission_id,
                "accept-legality",
                &manifest,
                &snapshot.to_string()
            )
            .await,
            Err(StorageError::Conflict)
        ));

        let deactivate = if suffix == "old" {
            "UPDATE c2gm.principals SET expires_at=clock_timestamp()-interval '1 second' WHERE principal_id=$1"
        } else {
            "INSERT INTO c2gm.erasure_tombstones(principal_id,generation) VALUES($1,1)"
        };
        sqlx::query(deactivate)
            .bind(&guest.principal_id)
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(send().await, Err(StorageError::NotFound)));
    }
    pool.close().await;
}
async fn claim(pool: &PgPool, worker: &str) -> (String, i64) {
    let row = sqlx::query("SELECT job_id::text,lease_token FROM c2gm.claim_job($1,60)")
        .bind(worker)
        .fetch_one(pool)
        .await
        .unwrap();
    (row.get("job_id"), row.get("lease_token"))
}
async fn complete_work(pool: &PgPool, job: &str, worker: &str, token: i64) {
    let plan_sha = planning::populate_fixture_plan(pool, job).await;
    let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1,$2,$3,$4)")
        .bind(job)
        .bind(worker)
        .bind(token)
        .bind(plan_sha)
        .fetch_one(pool)
        .await
        .unwrap();
    assert!(sealed);
    let rows=sqlx::query("SELECT u.work_unit_id::text,u.kind,u.coverage_key::text,j.submission_id::text,j.input_sha256::text,j.manifest_sha256::text FROM c2gm.work_units u JOIN c2gm.audit_jobs j USING(job_id) WHERE job_id=$1").bind(job).fetch_all(pool).await.unwrap();
    for row in rows {
        let mut payload = json!({"schemaVersion":"2.0.0","jobId":job,"submissionId":row.get::<String,_>("submission_id"),"workUnitId":row.get::<String,_>("work_unit_id"),
          "coverageKey":row.get::<String,_>("coverage_key"),"inputSha256":row.get::<String,_>("input_sha256"),"evaluatorManifestSha256":row.get::<String,_>("manifest_sha256"),
          "leaseToken":token,"status":"COMPLETE","terminal":null,"error":null,"score":{"kind":"CP","cp":0,"perspective":"WHITE","bound":"EXACT"},"achieved":{"nodes":1,"depth":1,"elapsedMs":1},"fixture":true});
        if !matches!(
            row.get::<&str, _>("kind"),
            "ENTERED_NODE" | "REQUIRED_REPLY"
        ) {
            payload["score"] = Value::Null;
            payload["assessment"] = json!({"source":"INJECTED_STORAGE_FIXTURE_NOT_ENGINE_TRUTH"});
        }
        let accepted: bool = sqlx::query_scalar("SELECT c2gm.record_work($1,$2,$3,'COMPLETE',$4)")
            .bind(row.get::<String, _>("work_unit_id"))
            .bind(worker)
            .bind(token)
            .bind(payload)
            .fetch_one(pool)
            .await
            .unwrap();
        assert!(accepted);
    }
}
async fn finish(
    pool: &PgPool,
    job: &str,
    worker: &str,
    token: i64,
    audit: &str,
    faults: Value,
    supersedes: Option<&str>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT c2gm.finish_audit($1,$2,$3,$4,'COMPLETE',$5,NULL,$6,$7)")
        .bind(job)
        .bind(worker)
        .bind(token)
        .bind(audit)
        .bind(faults)
        .bind(json!({"source":"INJECTED_STORAGE_FIXTURE_NOT_ENGINE_TRUTH"}))
        .bind(supersedes)
        .fetch_one(pool)
        .await
}
#[tokio::test]
#[ignore = "Requires an isolated PostgreSQL 18.6 database; npm run test:postgres creates it"]
async fn storage_preserves_ownership_attempts_and_fenced_durable_work() {
    let pool =
        PgPool::connect(&std::env::var("DATABASE_URL").expect("isolated DATABASE_URL required"))
            .await
            .unwrap();
    migrate(&pool).await.unwrap();
    migrate(&pool).await.unwrap();
    let manifest = "a".repeat(64);
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind,expires_at) VALUES('owner-a','GUEST',clock_timestamp()+interval '1 day'),('owner-b','GUEST',clock_timestamp()+interval '1 day')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"purpose\":\"INJECTED_INTEGRATION_FIXTURE\"}')").bind(&manifest).execute(&pool).await.unwrap();
    let tree = snapshot("run-a");
    sqlx::query("INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status) VALUES('position',$1,$2,'{\"source\":\"synthetic\"}','SYNTHETIC')").bind(tree["rootFen"].as_str().unwrap()).bind(&tree["history"]).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin) VALUES('run-a','owner-a','position','STANDARD','MIXED','FIRST_EXPOSURE'),('run-b','owner-b','position','STANDARD','MIXED','FIRST_EXPOSURE')").execute(&pool).await.unwrap();
    let repo = Repository::new(pool.clone(), 8, 20, 100).unwrap();
    let input = tree.to_string();
    let guest = repo.create_guest(30).await.unwrap();
    assert_eq!(
        repo.authenticate_guest(&guest.secret).await.unwrap(),
        Some(guest.principal_id.clone())
    );
    assert!(repo.authenticate_guest("wrong").await.unwrap().is_none());
    assert!(!format!("{guest:?}").contains(&guest.secret));
    sqlx::query("UPDATE c2gm.credentials SET revoked_at=clock_timestamp() WHERE principal_id=$1")
        .bind(&guest.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        repo.authenticate_guest(&guest.secret)
            .await
            .unwrap()
            .is_none()
    );
    let mut draft = tree.clone();
    draft["lifecycle"] = json!("DRAFT");
    let saved = repo
        .save_draft("owner-a", "draft-a", 0, &draft.to_string())
        .await
        .unwrap();
    assert_eq!(saved.revision, 1);
    let draft_input = draft.to_string();
    let (edit1, edit2) = tokio::join!(
        repo.save_draft("owner-a", "draft-a", 1, &draft_input),
        repo.save_draft("owner-a", "draft-a", 1, &draft_input)
    );
    assert_ne!(edit1.unwrap().forked, edit2.unwrap().forked);
    assert!(
        repo.save_draft("owner-b", "draft-a", 2, &draft_input)
            .await
            .is_err()
    );
    let (a, b) = tokio::join!(
        repo.accept_submission("owner-a", "s1", "commit1", &manifest, &input),
        repo.accept_submission("owner-a", "s1", "commit1", &manifest, &input)
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_ne!(a.duplicate, b.duplicate);
    assert_eq!(a.job_id, b.job_id);
    assert_eq!(a.attempt_index, 1);
    assert!(
        repo.receipt_evidence("owner-a", "run-a")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(repo.progress("owner-b", &a.job_id).await.unwrap(), None);
    assert!(matches!(
        repo.accept_submission("owner-b", "foreign", "foreign", &manifest, &input)
            .await,
        Err(StorageError::NotFound)
    ));
    let mut changed = tree.clone();
    changed["elapsedMs"] = json!(1);
    assert!(matches!(
        repo.accept_submission("owner-a", "s1", "commit1", &manifest, &changed.to_string())
            .await,
        Err(StorageError::Conflict)
    ));
    let retry = repo
        .accept_submission("owner-a", "s2", "commit2", &manifest, &input)
        .await
        .unwrap();
    assert_eq!(retry.attempt_index, 2);
    assert!(
        sqlx::query("UPDATE c2gm.runs SET mode='GUIDED' WHERE run_id='run-a'")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE c2gm.submissions SET snapshot='{}' WHERE submission_id='s1'")
            .execute(&pool)
            .await
            .is_err()
    );
    let (job, token) = claim(&pool, "worker-a").await;
    assert_eq!(job, a.job_id);
    // A COMPLETE audit cannot be invented before required units are assessed.
    assert!(
        finish(&pool, &job, "worker-a", token, "premature", json!([]), None)
            .await
            .is_err()
    );
    sqlx::query("UPDATE c2gm.audit_jobs SET lease_until=clock_timestamp()-interval '1 second' WHERE job_id=$1").bind(&job).execute(&pool).await.unwrap();
    let (reclaimed, new_token) = claim(&pool, "worker-b").await;
    assert_eq!(reclaimed, job);
    assert_eq!(new_token, token + 1);
    assert!(
        !finish(&pool, &job, "worker-a", token, "stale", json!([]), None)
            .await
            .unwrap()
    );
    complete_work(&pool, &job, "worker-b", new_token).await;
    let faults =
        json!([{"faultId":"f1","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"}]);
    assert!(
        finish(
            &pool,
            &job,
            "worker-b",
            new_token,
            "a1",
            faults.clone(),
            None
        )
        .await
        .unwrap()
    );
    let baseline: String = sqlx::query_scalar(
        "SELECT audit_id::text FROM c2gm.audit_baselines WHERE submission_id='s1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(baseline, "a1");
    let (second, t2) = claim(&pool, "worker-b").await;
    assert_eq!(second, retry.job_id);
    complete_work(&pool, &second, "worker-b", t2).await;
    assert!(
        finish(&pool, &second, "worker-b", t2, "a2", json!([]), None)
            .await
            .unwrap()
    );
    // Reprocessing appends a new audit and cannot move the pinned original baseline.
    sqlx::query("INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,kind) SELECT 'reprocess','s1',manifest_sha256,snapshot_sha256,'REPROCESS' FROM c2gm.submissions WHERE submission_id='s1'").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required) SELECT gen_random_uuid()::text,'reprocess',coverage_key,kind,input,required FROM c2gm.work_units WHERE job_id=$1").bind(&job).execute(&pool).await.unwrap();
    let (reprocess, t3) = claim(&pool, "worker-b").await;
    assert_eq!(reprocess, "reprocess");
    complete_work(&pool, &reprocess, "worker-b", t3).await;
    assert!(
        finish(
            &pool,
            &reprocess,
            "worker-b",
            t3,
            "a3",
            json!([]),
            Some("a1")
        )
        .await
        .unwrap()
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>(
            "SELECT audit_id::text FROM c2gm.audit_baselines WHERE submission_id='s1'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        "a1"
    );
    assert!(sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,initial_audit_id,final_submission_id,outcome,verification_kind,final_audit_id) VALUES('run-a','s1','a3','s1','INITIAL_SUCCESS','SUBMISSION','a3')").execute(&pool).await.is_err());
    sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,initial_audit_id,final_submission_id,outcome,verification_kind,final_audit_id) VALUES('run-a','s1','a1','s2','UNASSISTED_CORRECTION','SUBMISSION','a2')").execute(&pool).await.unwrap();
    assert!(
        repo.receipt_evidence("owner-a", "run-a")
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        repo.receipt_evidence("owner-b", "run-a")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        sqlx::query_scalar::<_, Value>("SELECT faults FROM c2gm.audits WHERE audit_id='a1'")
            .fetch_one(&pool)
            .await
            .unwrap(),
        faults
    );
    // Network replay after resolution still returns the original transport result.
    assert!(
        repo.accept_submission("owner-a", "s1", "commit1", &manifest, &input)
            .await
            .unwrap()
            .duplicate
    );
    let btree = snapshot("run-b").to_string();
    let other = repo
        .accept_submission("owner-b", "b1", "bcommit", &manifest, &btree)
        .await
        .unwrap();
    assert!(
        !sqlx::query_scalar::<_, bool>("SELECT c2gm.cancel_job($1,'owner-a')")
            .bind(&other.job_id)
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.cancel_job($1,'owner-b')")
            .bind(&other.job_id)
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    assert!(
        !finish(&pool, &other.job_id, "worker-b", 1, "late", json!([]), None)
            .await
            .unwrap()
    );
    // Explicit assisted practice can succeed on the first cognitive attempt.
    sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin) VALUES('run-assisted','owner-b','position','STANDARD','ASSISTED_EVAL_BAR','FIRST_EXPOSURE'),('run-sparring','owner-b','position','STANDARD','MIXED','FIRST_EXPOSURE')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier) VALUES('bar','run-assisted',NULL,'bar-command','EVAL_BAR')").execute(&pool).await.unwrap();
    let mut assisted = snapshot("run-assisted");
    assisted["drill"] = json!("ASSISTED_EVAL_BAR");
    let accepted = repo
        .accept_submission(
            "owner-b",
            "assisted-s1",
            "assisted-key",
            &manifest,
            &assisted.to_string(),
        )
        .await
        .unwrap();
    let (assisted_job, at) = claim(&pool, "worker-c").await;
    assert_eq!(assisted_job, accepted.job_id);
    complete_work(&pool, &assisted_job, "worker-c", at).await;
    assert!(
        finish(
            &pool,
            &assisted_job,
            "worker-c",
            at,
            "assisted-a1",
            json!([]),
            None
        )
        .await
        .unwrap()
    );
    assert!(sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,initial_audit_id,final_submission_id,outcome,verification_kind,final_audit_id) VALUES('run-assisted','assisted-s1','assisted-a1','assisted-s1','INITIAL_SUCCESS','SUBMISSION','assisted-a1')").execute(&pool).await.is_err());
    sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,initial_audit_id,final_submission_id,outcome,verification_kind,final_audit_id) VALUES('run-assisted','assisted-s1','assisted-a1','assisted-s1','INITIAL_ASSISTED_SUCCESS','SUBMISSION','assisted-a1')").execute(&pool).await.unwrap();
    let sparring = snapshot("run-sparring");
    let accepted = repo
        .accept_submission(
            "owner-b",
            "sparring-s1",
            "sparring-key",
            &manifest,
            &sparring.to_string(),
        )
        .await
        .unwrap();
    let (sparring_job, st) = claim(&pool, "worker-c").await;
    assert_eq!(sparring_job, accepted.job_id);
    complete_work(&pool, &sparring_job, "worker-c", st).await;
    let two_faults = json!([{"faultId":"f1","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"},{"faultId":"f2","code":"CORRECT_CALCULATION_FAULTY_LEAF_EVAL","nodeId":"n1"}]);
    assert!(
        finish(
            &pool,
            &sparring_job,
            "worker-c",
            st,
            "sparring-a1",
            two_faults.clone(),
            None
        )
        .await
        .unwrap()
    );
    sqlx::query("INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier) VALUES('pinpoint','run-sparring','sparring-s1','pinpoint-command','PINPOINT')").execute(&pool).await.unwrap();
    for n in 1..=2 {
        let challenge = format!("challenge-{n}");
        let attempt = format!("challenge-attempt-{n}");
        sqlx::query("INSERT INTO c2gm.challenges(challenge_id,run_id,source_audit_id,fault_ids,legal_ancestor_fen) VALUES($1,'run-sparring','sparring-a1',$2,$3)").bind(&challenge).bind(json!([format!("f{n}")])).bind(sparring["rootFen"].as_str().unwrap()).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.challenge_attempts(attempt_id,challenge_id,moves) VALUES($1,$2,'[\"e2e4\"]')").bind(&attempt).bind(&challenge).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO c2gm.challenge_verifications(verification_id,challenge_id,accepted_attempt_id,manifest_sha256,remaining_fault_ids,evidence) VALUES($1,$2,$3,$4,'[]','{\"source\":\"INJECTED_STORAGE_FIXTURE\"}')").bind(format!("verification-{n}")).bind(&challenge).bind(&attempt).bind(&manifest).execute(&pool).await.unwrap();
    }
    assert!(sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,initial_audit_id,final_submission_id,outcome,verification_kind,challenge_ids) VALUES('run-sparring','sparring-s1','sparring-a1','sparring-s1','ASSISTED_CORRECTION','CHALLENGES','[\"challenge-1\"]')").execute(&pool).await.is_err());
    sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,initial_audit_id,final_submission_id,outcome,verification_kind,challenge_ids) VALUES('run-sparring','sparring-s1','sparring-a1','sparring-s1','ASSISTED_CORRECTION','CHALLENGES','[\"challenge-1\",\"challenge-2\"]')").execute(&pool).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, Value>(
            "SELECT faults FROM c2gm.audits WHERE audit_id='sparring-a1'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        two_faults
    );
    // A timed block has its own durable release barrier, even after a run ends.
    sqlx::query("INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms) VALUES('block','owner-b',60000)").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin,block_id) VALUES('run-timed','owner-b','position','STANDARD','TIMED_MIXED_BLOCK','FIRST_EXPOSURE','block')").execute(&pool).await.unwrap();
    let mut timed = snapshot("run-timed");
    timed["drill"] = json!("TIMED_MIXED_BLOCK");
    repo.accept_submission(
        "owner-b",
        "timed-s1",
        "timed-key",
        &manifest,
        &timed.to_string(),
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,final_submission_id,outcome,verification_kind) VALUES('run-timed','timed-s1','timed-s1','GIVEN_UP','GIVE_UP')").execute(&pool).await.unwrap();
    assert!(
        repo.receipt_evidence("owner-b", "run-timed")
            .await
            .unwrap()
            .is_none()
    );
    assert!(sqlx::query("INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier) VALUES('block-leak','run-timed','timed-s1','blocked','PINPOINT')").execute(&pool).await.is_err());
    sqlx::query(
        "UPDATE c2gm.training_blocks SET closed_at=clock_timestamp() WHERE block_id='block'",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(
        repo.receipt_evidence("owner-b", "run-timed")
            .await
            .unwrap()
            .is_some()
    );
    // Erasure markers invalidate old credentials and prevent offline resurrection.
    let erased = repo.create_guest(30).await.unwrap();
    sqlx::query("INSERT INTO c2gm.erasure_tombstones(principal_id,generation) VALUES($1,1)")
        .bind(&erased.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        repo.authenticate_guest(&erased.secret)
            .await
            .unwrap()
            .is_none()
    );
    pool.close().await;
}
