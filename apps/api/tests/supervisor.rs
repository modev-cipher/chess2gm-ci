use chess2gm_api::storage::{Repository, migrate};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use std::{str::FromStr, time::Duration};

const WAIT: Duration = Duration::from_secs(5);
const MANIFEST: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";

async fn database(label: &str) -> PgPool {
    let pool = empty_database(label).await;
    migrate(&pool).await.unwrap();
    pool
}

async fn empty_database(label: &str) -> PgPool {
    assert!(
        label
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    );
    let opts = PgConnectOptions::from_str(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    let admin = PgPool::connect_with(opts.clone()).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS supervisor_{label} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE supervisor_{label}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    PgPool::connect_with(opts.database(&format!("supervisor_{label}")))
        .await
        .unwrap()
}

async fn drop_database(pool: PgPool, label: &str) {
    pool.close().await;
    let opts = PgConnectOptions::from_str(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    let admin = PgPool::connect_with(opts).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS supervisor_{label} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

fn tree() -> Value {
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut snapshot: Value = serde_json::from_str(fixtures[0]["input"].as_str().unwrap()).unwrap();
    snapshot["runId"] = json!("run");
    snapshot["positionId"] = json!("position");
    snapshot
}

async fn queued(pool: &PgPool, authored: bool) -> String {
    let snapshot = tree();
    let rubric = json!({});
    queue_capture(pool, &snapshot, authored.then_some(&rubric), false).await
}

async fn queue_capture(
    pool: &PgPool,
    snapshot: &Value,
    rubric: Option<&Value>,
    outcome_context: bool,
) -> String {
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('owner','ACCOUNT')")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,$2)")
        .bind(MANIFEST)
        .bind(json!({"budget":{"timeMs":500,"nodes":1000,"threads":1,"hashMiB":16,"multiPv":1}}))
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
        VALUES('position',$1,$2,'{}','SYNTHETIC')",
    )
    .bind(snapshot["rootFen"].as_str().unwrap())
    .bind(&snapshot["history"])
    .execute(pool)
    .await
    .unwrap();
    if let Some(rubric) = rubric {
        sqlx::query("INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,verification_sha256)
            VALUES('exercise','position',$1,'VALIDATED',$2)")
            .bind(rubric).bind("e".repeat(64)).execute(pool).await.unwrap();
    }
    let run = if outcome_context {
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,
            analysis_origin,purpose,review_policy,counts_toward_mastery)
            VALUES('run','owner','position',$1,$2,$3,'FIRST_EXPOSURE','PRACTICE','STAGED',true)",
        )
    } else {
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin)
            VALUES('run','owner','position',$1,$2,$3,'FIRST_EXPOSURE')",
        )
    };
    run.bind(rubric.is_some().then_some("exercise"))
        .bind(snapshot["mode"].as_str().unwrap())
        .bind(snapshot["drill"].as_str().unwrap())
        .execute(pool)
        .await
        .unwrap();
    Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .accept_submission(
            "owner",
            "attempt",
            "command",
            MANIFEST,
            &snapshot.to_string(),
        )
        .await
        .unwrap()
        .job_id
}

async fn claim(pool: &PgPool, worker: &str, seconds: i32) -> Option<i64> {
    sqlx::query_scalar("SELECT lease_token FROM c2gm.claim_job($1,$2)")
        .bind(worker)
        .bind(seconds)
        .fetch_optional(pool)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn finish_and_learner_commit_acquire_run_first_in_both_orders() {
    for learner_first in [true, false] {
        let label = if learner_first {
            "learner_first"
        } else {
            "audit_first"
        };
        let pool = database(label).await;
        let job = queue_rubric_outcome_fixture(&pool).await;
        offer_blind_check(&pool).await;
        assert_eq!(claim(&pool, "manual", 30).await, Some(1));
        let mut learner = pool.begin().await.unwrap();
        let mut finisher = pool.begin().await.unwrap();
        let learner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *learner)
            .await
            .unwrap();
        let finish_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *finisher)
            .await
            .unwrap();
        let observer = pool.clone();
        let finish_sql =
            "SELECT c2gm.finish_audit($1,'manual',1,'finished','PARTIAL','[]',NULL,'{}')";
        if learner_first {
            let _: String = sqlx::query_scalar(
                "SELECT run_id::text FROM c2gm.runs WHERE run_id='run' FOR UPDATE",
            )
            .fetch_one(&mut *learner)
            .await
            .unwrap();
            let finish = tokio::spawn(async move {
                assert!(
                    sqlx::query_scalar::<_, bool>(finish_sql)
                        .bind(job)
                        .fetch_one(&mut *finisher)
                        .await
                        .unwrap()
                );
                on_job_ended(&mut finisher, "run").await.unwrap();
                finisher.commit().await.unwrap();
            });
            blocked_by(&observer, finish_pid, learner_pid).await;
            insert_next(learner).await;
            finish.await.unwrap();
        } else {
            assert!(
                sqlx::query_scalar::<_, bool>(finish_sql)
                    .bind(job)
                    .fetch_one(&mut *finisher)
                    .await
                    .unwrap()
            );
            on_job_ended(&mut finisher, "run").await.unwrap();
            let finish = async move {
                blocked_by(&observer, learner_pid, finish_pid).await;
                finisher.commit().await.unwrap();
            };
            tokio::join!(insert_next(learner), finish);
        }
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 2);
        assert_eq!(run_stage(&pool).await.0, "AUDITING");
        assert_eq!(resolution_outcome(&pool).await, None);
        assert_eq!(
            review_kinds(&pool).await,
            [BlindCheckOffered, BlindCheckConfirmed]
        );
        drop_database(pool, label).await;
    }
}

async fn blocked_by(pool: &PgPool, blocked: i32, blocker: i32) {
    tokio::time::timeout(WAIT, async {
        loop {
            if sqlx::query_scalar::<_, bool>("SELECT $2=ANY(pg_blocking_pids($1))")
                .bind(blocked)
                .bind(blocker)
                .fetch_one(pool)
                .await
                .unwrap()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("expected transaction to wait on the other connection");
}

async fn insert_next(mut learner: sqlx::Transaction<'_, sqlx::Postgres>) {
    sqlx::query("INSERT INTO c2gm.submissions(
                submission_id,run_id,principal_id,mode,attempt_index,initial_submission_id,previous_submission_id,
                idempotency_key,manifest_sha256,snapshot,canonical_bytes,snapshot_sha256)
                SELECT 'next',run_id,principal_id,mode,2,submission_id,submission_id,
                'next-command',manifest_sha256,snapshot,canonical_bytes,snapshot_sha256
                FROM c2gm.submissions WHERE submission_id='attempt'")
                .execute(&mut *learner).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256)
         SELECT 'next-job',submission_id,manifest_sha256,snapshot_sha256
         FROM c2gm.submissions WHERE submission_id='next'",
    )
    .execute(&mut *learner)
    .await
    .unwrap();
    insert_review_event(&mut learner, "run", Some("next"), BlindCheckConfirmed)
        .await
        .unwrap();
    classify(&mut learner, "run").await.unwrap();
    learner.commit().await.unwrap();
}

use chess2gm_api::audit::{
    evaluator::{
        AssessmentContext, Assessor, AuthoredExercise, EvaluationContext, EvaluationFailure,
        Evaluator, FinalAssessment, PreparedExercise, RubricAssessment, UnitResult, WorkAssignment,
    },
    planner::WorkKind,
    stage::{cancel_inactive_jobs, end_exhausted_jobs, on_job_ended, reconcile_ended_jobs},
    supervisor::{WorkerTiming, supervise},
};
use chess2gm_api::grading::{
    assess::RubricAssessor,
    detectors::{DetectorRegistry, board_update, candidates, forcing_reply::ForcingReply},
};
use chess2gm_api::review::controller::classify;
use chess2gm_api::storage::review::{
    ReviewEventKind::{
        self, BlindCheckConfirmed, BlindCheckOffered, HelpRequested, SelfCheckOffered,
    },
    insert_review_event, review_events,
};
use chess2gm_contracts::{evidence::AuditCoverage, training::TrainingSnapshot};
use std::{
    num::{NonZeroU32, NonZeroUsize},
    sync::Arc,
};
use tokio::{
    sync::{Semaphore, watch},
    task::JoinHandle,
};

#[derive(Clone, Copy)]
struct FixtureEvaluator;

impl Evaluator for FixtureEvaluator {
    async fn evaluate(
        &self,
        unit: &WorkAssignment,
        _: EvaluationContext<'_>,
        _: watch::Receiver<bool>,
    ) -> Result<UnitResult, EvaluationFailure> {
        fixture_result(unit)
    }
}

fn fixture_result(unit: &WorkAssignment) -> Result<UnitResult, EvaluationFailure> {
    match unit.kind {
        WorkKind::EnteredNode | WorkKind::RequiredReply => {
            unit.objective_request()?;
            let value = unit.correlate(json!({
                "status":"COMPLETE","terminal":null,"error":null,
                "achieved":{"nodes":1000,"depth":2,"elapsedMs":1},
                "score":{"kind":"CP","cp":25,"perspective":"ROOT_SIDE","bound":"EXACT"}
            }));
            Ok(UnitResult::Objective(
                serde_json::from_value(value).unwrap(),
            ))
        }
        _ => unreachable!("unexpected fixture assignment"),
    }
}

struct AssessmentFixture {
    partial_node: bool,
    partial_reply: bool,
}

impl Evaluator for AssessmentFixture {
    async fn evaluate(
        &self,
        unit: &WorkAssignment,
        _: EvaluationContext<'_>,
        _: watch::Receiver<bool>,
    ) -> Result<UnitResult, EvaluationFailure> {
        let mut result = fixture_result(unit)?;
        if let UnitResult::Objective(packet) = &mut result
            && ((self.partial_node && unit.descriptor["nodeId"] == "n2")
                || (self.partial_reply && unit.kind == WorkKind::RequiredReply))
        {
            packet.status = chess2gm_contracts::worker::WorkerStatus::Partial;
        }
        Ok(result)
    }
}

fn assessment_capture(root: &str, reply: Option<&str>) -> Value {
    let mut snapshot = tree();
    let root_fen = snapshot["rootFen"].as_str().unwrap().to_owned();
    let legal_fen = |moves: Vec<String>| {
        let result = chess2gm_domain::replay(&chess2gm_contracts::ReplayRequest {
            root_fen: root_fen.clone(),
            moves,
        })
        .unwrap();
        assert!(result.first_illegal_ply.is_none());
        json!(result.last_legal_fen)
    };
    snapshot["nodes"]["n1"]["move"] = json!(root);
    snapshot["nodes"]["n1"]["strictFen"] = legal_fen(vec![root.into()]);
    if let Some(reply) = reply {
        let mut node = snapshot["nodes"]["n1"].clone();
        node["nodeId"] = json!("n2");
        node["parentId"] = json!("n1");
        node["ply"] = json!(2);
        node["move"] = json!(reply);
        node["strictFen"] = legal_fen(vec![root.into(), reply.into()]);
        node["enteredAtMs"] = json!(1_001);
        snapshot["nodes"]["n1"]["children"] = json!(["n2"]);
        snapshot["nodes"]["n2"] = node;
    }
    snapshot
}

fn assessment_rubric() -> Value {
    json!({
        "rubricId":"authored","version":"1","positionId":"position",
        "trainingSide":"w","goal":"MIXED","drawClaimPolicy":"OPTIMAL_CLAIM",
        "maxBasePoints":1,
        "items":[{
            "itemId":"reason","points":1,"required":true,"transpositionPolicy":"EXACT_HISTORY",
            "applicability":"ASSESSED",
            "alternatives":[{"moves":["e2e4","e7e5"],"verificationDigest":"c".repeat(64)}]
        }],
        "source":{"sourceId":"fixture","rights":"SYNTHETIC","locator":"authored local fixture"},
        "assessmentScope":{
            "requiredCapabilities":["OBJECTIVE"],"requiredRuleIds":["FIRST_PLY_CANDIDATE_COUNT"]
        }
    })
}

fn published_assessor() -> RubricAssessor {
    let mut rules = board_update::rules();
    rules.extend(candidates::rules());
    rules.push(Arc::new(ForcingReply::new(NonZeroU32::new(140).unwrap())));
    let registry = DetectorRegistry::new(rules, NonZeroUsize::MIN, Duration::from_secs(1)).unwrap();
    RubricAssessor::new(Arc::new(registry), NonZeroUsize::MIN, MANIFEST).unwrap()
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn authored_audits_publish_only_complete_requirements_with_a_grade() {
    for (label, status, fault_count, decision, required_slot) in [
        ("authored_sound", "COMPLETE", 0, "ABSENT", "ABSENT"),
        (
            "authored_partial_decision",
            "COMPLETE",
            1,
            "PRESENT",
            "ABSENT",
        ),
        ("authored_missing_line", "COMPLETE", 1, "ABSENT", "PRESENT"),
        (
            "authored_missing_candidate",
            "COMPLETE",
            1,
            "ABSENT",
            "PRESENT",
        ),
        ("authored_wrong_root", "COMPLETE", 2, "PRESENT", "PRESENT"),
        (
            "authored_wrong_commit_full_proof",
            "COMPLETE",
            1,
            "PRESENT",
            "ABSENT",
        ),
        (
            "authored_unknown_node",
            "PARTIAL",
            0,
            "ABSENT",
            "NOT_ASSESSED",
        ),
        ("authored_human_required", "PARTIAL", 0, "ABSENT", "ABSENT"),
        (
            "authored_rule_unavailable",
            "PARTIAL",
            0,
            "ABSENT",
            "ABSENT",
        ),
        (
            "authored_assisted_excludes_rule",
            "PARTIAL",
            0,
            "ABSENT",
            "ABSENT",
        ),
        ("authored_unknown_reply", "PARTIAL", 0, "ABSENT", "ABSENT"),
        ("authored_missing_rubric", "PARTIAL", 0, "", ""),
        (
            "authored_no_proves_rejection",
            "COMPLETE",
            0,
            "ABSENT",
            "ABSENT",
        ),
        (
            "authored_wrong_question_option",
            "COMPLETE",
            1,
            "PRESENT",
            "ABSENT",
        ),
    ] {
        let pool = database(label).await;
        let (root, reply) = match label {
            "authored_missing_line" => ("e2e4", None),
            "authored_wrong_root" | "authored_wrong_commit_full_proof" => ("d2d4", Some("d7d5")),
            _ => ("e2e4", Some("e7e5")),
        };
        let mut snapshot = assessment_capture(root, reply);
        let mut rubric = assessment_rubric();
        match label {
            "authored_partial_decision" => rubric["partialDecisionMoves"] = json!(["e2e4"]),
            "authored_missing_candidate" => {
                rubric["items"][0]["alternatives"][0]["moves"] = json!(["d2d4", "d7d5"]);
                rubric["items"].as_array_mut().unwrap().push(json!({
                    "itemId":"optional-root","points":0,"required":false,"transpositionPolicy":"EXACT_HISTORY",
                    "applicability":"ASSESSED","alternatives":[{"moves":["e2e4"],"verificationDigest":"c".repeat(64)}]
                }));
            }
            "authored_wrong_commit_full_proof" => {
                let correct = assessment_capture("e2e4", Some("e7e5"));
                let mut alternate = correct["nodes"]["n1"].clone();
                alternate["nodeId"] = json!("alternate");
                alternate["children"] = json!(["alternate-reply"]);
                snapshot["nodes"]["alternate"] = alternate;
                let mut reply = correct["nodes"]["n2"].clone();
                reply["nodeId"] = json!("alternate-reply");
                reply["parentId"] = json!("alternate");
                snapshot["nodes"]["alternate-reply"] = reply;
                snapshot["nodes"]["root"]["children"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("alternate"));
                snapshot["candidateIds"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("alternate"));
            }
            _ => {}
        }
        let required_reason = match label {
            "authored_unknown_node" => Some("ALTERNATIVE_WORK_UNAVAILABLE"),
            "authored_human_required" => {
                rubric["assessmentScope"]["requiredCapabilities"] =
                    json!(["OBJECTIVE", "HUMAN_POLICY"]);
                Some("CAPABILITY_UNAVAILABLE")
            }
            "authored_rule_unavailable" => {
                rubric["assessmentScope"]["requiredRuleIds"] = json!(["UNKNOWN_FIXTURE_RULE"]);
                Some("REQUIRED_RULE_UNAVAILABLE")
            }
            "authored_assisted_excludes_rule" => {
                rubric["assessmentScope"]["requiredRuleIds"] = json!(["VACATED_ORIGIN"]);
                Some("REQUIRED_RULE_NOT_APPLICABLE")
            }
            "authored_unknown_reply" => {
                rubric["items"][0]["requiredDefenses"] = json!([{
                    "defenseId":"defense","points":1,
                    "alternatives":[{"moves":["e2e4","e7e5"],"verificationDigest":"d".repeat(64)}]
                }]);
                rubric["assessmentScope"]["requiredRuleIds"] = json!(["OMITTED_FORCING_REPLY"]);
                Some("REQUIRED_REPLY_SCORE_UNAVAILABLE")
            }
            "authored_missing_rubric" => Some("ASSESSMENT_UNAVAILABLE"),
            "authored_no_proves_rejection" | "authored_wrong_question_option" => {
                snapshot["drill"] = json!("QUESTION");
                snapshot["question"] = json!({
                    "option":if label == "authored_no_proves_rejection" {"NO"} else {"YES"},
                    "justificationNodeId":"n2"
                });
                rubric["goal"] = json!("QUESTION");
                rubric["question"] = json!({
                    "kind":"YES_NO","proposition":"Does the tested move win a piece?",
                    "candidate":"e2e4","expected":"NO","proofSlotIds":["reason"],
                    "replacementRequired":false
                });
                None
            }
            _ => None,
        };
        if label == "authored_sound" {
            rubric = json!({"kind":"RUBRIC","rubric":rubric});
        }
        let job = queue_capture(
            &pool,
            &snapshot,
            (label != "authored_missing_rubric").then_some(&rubric),
            true,
        )
        .await;
        let settings = WorkerTiming::new(3, Duration::from_millis(20)).unwrap();
        let (stop, signal) = watch::channel(false);
        let worker = tokio::spawn(supervise(
            pool.clone(),
            1,
            settings,
            AssessmentFixture {
                partial_node: label == "authored_unknown_node",
                partial_reply: label == "authored_unknown_reply",
            },
            published_assessor(),
            signal,
        ));
        assert_eq!(wait_state(&pool, &job, status).await.2, 1, "{label}");
        stop_worker(stop, worker).await;
        let (faults, grade, evidence, baseline): (Value, Option<Value>, Value, bool) = sqlx::query_as(
            "SELECT a.faults,a.grade,a.evidence,EXISTS(SELECT FROM c2gm.audit_baselines b WHERE b.audit_id=a.audit_id)
             FROM c2gm.audits a WHERE a.job_id=$1",
        ).bind(&job).fetch_one(&pool).await.unwrap();
        assert_eq!(faults.as_array().unwrap().len(), fault_count, "{label}");
        assert_eq!(baseline, status == "COMPLETE", "{label}");
        assert_eq!(grade.is_some(), status == "COMPLETE", "{label}");
        let families = &evidence["familyResults"];
        assert!(families.get("BOARD_UPDATE").is_none(), "{label}");
        if label == "authored_missing_rubric" {
            assert_eq!(families, &json!({}));
        } else {
            assert_eq!(families["DECISION"], decision, "{label}");
            assert_eq!(families["REQUIRED_SLOT"], required_slot, "{label}");
            let (work_status, work_grade): (String, Value) = sqlx::query_as(
                "SELECT state,result->'assessment'->'grade' FROM c2gm.work_units WHERE job_id=$1 AND kind='RUBRIC'",
            ).bind(&job).fetch_one(&pool).await.unwrap();
            assert_eq!(work_status, status, "{label}");
            assert_eq!(work_grade, grade.unwrap_or(Value::Null), "{label}");
        }
        if let Some(reason) = required_reason {
            assert!(
                evidence["notAssessed"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(reason)),
                "{label} {evidence}"
            );
        }
        if label == "authored_wrong_root" {
            assert_eq!(families["CANDIDATES"], "PRESENT");
            assert!(faults.as_array().unwrap().iter().any(|fault| {
                fault["code"] == "AUTHORED_DECISION_NOT_MET" && fault["nodeId"] == "n1"
            }));
        }
        if label == "authored_missing_line" {
            assert_eq!(families["CANDIDATES"], "ABSENT");
            assert_eq!(faults[0]["code"], "AUTHORED_REQUIRED_SLOT_UNMET");
            assert_eq!(faults[0]["nodeId"], "n1");
        }
        if label == "authored_missing_candidate" {
            assert_eq!(families["CANDIDATES"], "PRESENT");
        }
        if label == "authored_unknown_reply" {
            assert_eq!(families["FORCING_REPLY"], "NOT_ASSESSED");
        }
        let outcome = recorded_outcome(&pool).await;
        if status == "COMPLETE" {
            if fault_count == 0 {
                assert_eq!(run_stage(&pool).await.0, "RESOLVED", "{label}");
                assert_eq!(
                    resolution_outcome(&pool).await.as_deref(),
                    Some("INITIAL_SUCCESS"),
                    "{label}"
                );
            } else {
                assert_eq!(run_stage(&pool).await.0, "SELF_CHECK", "{label}");
                assert_eq!(review_kinds(&pool).await, [SelfCheckOffered], "{label}");
            }
            let (recorded_decision, justification) = match label {
                "authored_partial_decision" => ("PARTIAL", "FULL"),
                "authored_missing_line" | "authored_missing_candidate" => ("FULL", "NOT_YET"),
                "authored_wrong_root" => ("NOT_YET", "NOT_YET"),
                "authored_wrong_commit_full_proof" | "authored_wrong_question_option" => {
                    ("NOT_YET", "FULL")
                }
                _ => ("FULL", "FULL"),
            };
            let outcome = outcome.unwrap();
            assert_eq!(outcome["decision"], recorded_decision, "{label}");
            assert_eq!(outcome["justification"], justification, "{label}");
            let copied = outcome["fault_families"].as_array().unwrap();
            let recorded = families.as_object().unwrap();
            assert_eq!(copied.len(), recorded.len(), "{label}");
            for entry in copied {
                assert_eq!(
                    entry["status"],
                    families[entry["family"].as_str().unwrap()],
                    "{label}"
                );
            }
        } else {
            assert!(outcome.is_none(), "{label}");
        }
        drop_database(pool, label).await;
    }
}

async fn recorded_outcome(pool: &PgPool) -> Option<Value> {
    sqlx::query_scalar(
        "SELECT to_jsonb(o) FROM c2gm.outcome_records o WHERE submission_id='attempt'",
    )
    .fetch_optional(pool)
    .await
    .unwrap()
}

async fn finish_rubric_fixture(
    pool: &PgPool,
    job: &str,
    status: &str,
    partial: bool,
    recovery_limit: u32,
) {
    let (stop, signal) = watch::channel(false);
    let timing = WorkerTiming::new(3, Duration::from_millis(20))
        .unwrap()
        .with_recovery_limit(recovery_limit);
    let worker = tokio::spawn(supervise(
        pool.clone(),
        1,
        timing,
        AssessmentFixture {
            partial_node: partial,
            partial_reply: false,
        },
        published_assessor(),
        signal,
    ));
    assert_eq!(wait_state(pool, job, status).await.2, 1);
    stop_worker(stop, worker).await;
}

async fn queue_followup_rubric_job(pool: &PgPool, initial: &str, job: &str, kind: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,kind,max_work_units)
         SELECT $2,submission_id,manifest_sha256,input_sha256,$3,max_work_units
         FROM c2gm.audit_jobs WHERE job_id=$1",
    ).bind(initial).bind(job).bind(kind).execute(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required)
         SELECT gen_random_uuid()::text,$2,coverage_key,kind,input,required FROM c2gm.work_units
         WHERE job_id=$1 AND kind='COVERAGE_PLAN'",
    )
    .bind(initial)
    .bind(job)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
}

async fn queue_rubric_outcome_fixture(pool: &PgPool) -> String {
    queue_capture(
        pool,
        &assessment_capture("e2e4", Some("e7e5")),
        Some(&assessment_rubric()),
        true,
    )
    .await
}

async fn offer_blind_check(pool: &PgPool) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE c2gm.runs SET state='BLIND_CHECK',revision=revision+1 WHERE run_id='run'")
        .execute(&mut *tx)
        .await
        .unwrap();
    insert_review_event(&mut tx, "run", Some("attempt"), BlindCheckOffered)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn confirm_blind_check(pool: &PgPool, submission: &str) {
    let mut tx = pool.begin().await.unwrap();
    insert_review_event(&mut tx, "run", Some(submission), BlindCheckConfirmed)
        .await
        .unwrap();
    classify(&mut tx, "run").await.unwrap();
    tx.commit().await.unwrap();
}

async fn review_kinds(pool: &PgPool) -> Vec<ReviewEventKind> {
    let mut connection = pool.acquire().await.unwrap();
    review_events(&mut connection, "run")
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.kind)
        .collect()
}

async fn resolution_outcome(pool: &PgPool) -> Option<String> {
    sqlx::query_scalar("SELECT outcome FROM c2gm.resolutions WHERE run_id='run'")
        .fetch_optional(pool)
        .await
        .unwrap()
}

async fn submit_review_revision(pool: &PgPool, sound: bool, blind_revision: bool) -> String {
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use http_body_util::BodyExt;
    use sha2::{Digest, Sha256};
    use tower::ServiceExt;

    let secret = format!("c2gm.guest.v1.{}", "2b".repeat(32));
    sqlx::query("INSERT INTO c2gm.credentials(credential_sha256,principal_id,expires_at) VALUES($1,'owner',clock_timestamp()+interval '1 day')")
        .bind(format!("{:x}", Sha256::digest(secret.as_bytes())))
        .execute(pool).await.unwrap();
    let app = chess2gm_api::router(chess2gm_api::AppState {
        repository: Some(Repository::new(pool.clone(), 2, 4, 64).unwrap()),
        ..Default::default()
    });
    let snapshot = assessment_capture("e2e4", sound.then_some("e7e5"));
    let response = app
        .oneshot(
            Request::post("/api/runs/run/submissions")
                .header(header::AUTHORIZATION, format!("Bearer {secret}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "submissionId":"next", "idempotencyKey":"next-command",
                        "expectedPreviousSubmissionId":"attempt", "snapshot":snapshot.to_string(),
                        "blindRevision":blind_revision
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(status, StatusCode::ACCEPTED, "{result}");
    result["jobId"].as_str().unwrap().to_owned()
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn review_controller_classifies_the_latest_baseline_and_retains_original_correctness() {
    for (label, original_sound, late, helped, latest_sound, expected_stage, expected_outcome) in [
        (
            "review_repaired",
            false,
            false,
            false,
            true,
            "RESOLVED",
            Some("UNASSISTED_CORRECTION"),
        ),
        (
            "review_changed",
            true,
            false,
            false,
            false,
            "SELF_CHECK",
            None,
        ),
        (
            "review_late",
            true,
            true,
            false,
            true,
            "RESOLVED",
            Some("INITIAL_SUCCESS"),
        ),
        (
            "review_assisted",
            false,
            false,
            true,
            true,
            "RESOLVED",
            Some("ASSISTED_CORRECTION"),
        ),
        (
            "review_assisted_flawed",
            false,
            false,
            true,
            false,
            "SPARRING",
            None,
        ),
    ] {
        let pool = database(label).await;
        sqlx::raw_sql(
            "ALTER TABLE c2gm.submissions ALTER COLUMN created_at SET DEFAULT timestamptz '2026-11-19 08:00:00Z';
             ALTER TABLE c2gm.review_events ALTER COLUMN created_at SET DEFAULT timestamptz '2026-11-19 08:00:00Z'",
        ).execute(&pool).await.unwrap();
        let initial = queue_capture(
            &pool,
            &assessment_capture("e2e4", original_sound.then_some("e7e5")),
            Some(&assessment_rubric()),
            true,
        )
        .await;
        offer_blind_check(&pool).await;
        let blind_stage = run_stage(&pool).await;
        if late {
            assert_eq!(claim(&pool, "delayed-original", 30).await, Some(1));
        } else {
            finish_rubric_fixture(&pool, &initial, "COMPLETE", false, 2).await;
            assert_eq!(run_stage(&pool).await, blind_stage);
            assert_eq!(resolution_outcome(&pool).await, None);
            assert_eq!(review_kinds(&pool).await, [BlindCheckOffered]);
        }
        if helped {
            confirm_blind_check(&pool, "attempt").await;
            assert_eq!(run_stage(&pool).await.0, "SELF_CHECK");
            let mut tx = pool.begin().await.unwrap();
            insert_review_event(&mut tx, "run", Some("attempt"), HelpRequested)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier)
                         VALUES('clue','run','attempt','clue-command','PINPOINT')",
            )
            .execute(&mut *tx)
            .await
            .unwrap();
            classify(&mut tx, "run").await.unwrap();
            tx.commit().await.unwrap();
            assert_eq!(run_stage(&pool).await.0, "SPARRING");
        }
        let revision = submit_review_revision(&pool, latest_sound, !helped).await;
        assert_eq!(run_stage(&pool).await.0, "AUDITING");
        finish_rubric_fixture(&pool, &revision, "COMPLETE", false, 2).await;
        if late {
            assert_eq!(run_stage(&pool).await.0, "AUDITING");
            assert_eq!(resolution_outcome(&pool).await, None);
            expire_lease(&pool, &initial).await;
            finish_rubric_fixture(&pool, &initial, "COMPLETE", false, 2).await;
        }
        assert_eq!(run_stage(&pool).await.0, expected_stage, "{label}");
        assert_eq!(
            resolution_outcome(&pool).await.as_deref(),
            expected_outcome,
            "{label}"
        );
        let original: (Value, bool, bool) = sqlx::query_as(
            "SELECT a.faults,s.initial_submission_id='attempt',s.created_at=first.created_at
             FROM c2gm.audits a JOIN c2gm.audit_baselines b USING(audit_id)
             JOIN c2gm.submissions s ON s.submission_id='next'
             JOIN c2gm.submissions first ON first.submission_id=b.submission_id WHERE b.submission_id='attempt'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(original.0.as_array().unwrap().is_empty(), original_sound);
        assert!(original.1);
        assert!(original.2);
        if expected_outcome.is_some() {
            let evidence: (String, String, String, String) = sqlx::query_as(
                "SELECT r.initial_submission_id::text,r.final_submission_id::text,
                        initial.submission_id::text,latest.submission_id::text
                 FROM c2gm.resolutions r JOIN c2gm.audits initial ON initial.audit_id=r.initial_audit_id
                 JOIN c2gm.audits latest ON latest.audit_id=r.final_audit_id WHERE r.run_id='run'",
            ).fetch_one(&pool).await.unwrap();
            assert_eq!(
                evidence,
                (
                    "attempt".into(),
                    "next".into(),
                    "attempt".into(),
                    "next".into()
                )
            );
        }
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM c2gm.runs WHERE run_id='run' FOR UPDATE")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert!(!classify(&mut tx, "run").await.unwrap());
        tx.commit().await.unwrap();
        let events = review_kinds(&pool).await;
        assert_eq!(&events[..2], &[BlindCheckOffered, BlindCheckConfirmed]);
        let expected = if helped {
            &[SelfCheckOffered, HelpRequested][..]
        } else if expected_stage == "SELF_CHECK" {
            &[SelfCheckOffered][..]
        } else {
            &[]
        };
        assert_eq!(&events[2..], expected);
        assert_eq!(reconcile_ended_jobs(&pool, 64).await.unwrap(), 0);
        drop_database(pool, label).await;
    }
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn review_sweep_finds_missing_original_baseline_after_a_sound_revision() {
    let pool = database("review_missing_original").await;
    let initial = queue_rubric_outcome_fixture(&pool).await;
    offer_blind_check(&pool).await;
    exhaust(&pool, &initial).await;
    let before = run_stage(&pool).await;
    assert_eq!(end_exhausted_jobs(&pool, 64).await.unwrap(), 1);
    assert_eq!(run_stage(&pool).await, before);
    let revision = submit_review_revision(&pool, true, true).await;
    finish_rubric_fixture(&pool, &revision, "COMPLETE", false, 2).await;
    assert_eq!(run_stage(&pool).await.0, "RECOVERABLE_ERROR");
    assert_eq!(resolution_outcome(&pool).await, None);
    sqlx::query("UPDATE c2gm.runs SET state='AUDITING' WHERE run_id='run'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(reconcile_ended_jobs(&pool, 64).await.unwrap(), 1);
    assert_eq!(run_stage(&pool).await.0, "RECOVERABLE_ERROR");
    assert_eq!(reconcile_ended_jobs(&pool, 64).await.unwrap(), 0);
    drop_database(pool, "review_missing_original").await;
}

async fn give_up_rubric_fixture(pool: &PgPool) {
    use chess2gm_api::storage::resolutions::{
        ResolutionInput, ResolutionOutcome, ResolutionVerification, insert_resolution,
    };
    let mut tx = pool.begin().await.unwrap();
    insert_resolution(
        &mut tx,
        &ResolutionInput {
            run_id: "run",
            initial_submission_id: Some("attempt"),
            initial_audit_id: None,
            final_submission_id: Some("attempt"),
            outcome: ResolutionOutcome::GivenUp,
            verification: ResolutionVerification::GiveUp,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
}

async fn assert_unassessed_outcome(pool: &PgPool) -> Value {
    let outcome = recorded_outcome(pool).await.unwrap();
    assert_eq!(outcome["decision"], "NOT_ASSESSED");
    assert_eq!(outcome["justification"], "NOT_ASSESSED");
    assert_eq!(outcome["audit_id"], Value::Null);
    assert!(
        outcome["fault_families"]
            .as_array()
            .unwrap()
            .iter()
            .all(|family| family["status"] == "NOT_ASSESSED")
    );
    outcome
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn rubric_outcomes_wait_for_recovery_and_keep_the_only_authoritative_record() {
    for (label, recovered) in [
        ("outcome_recovery_success", true),
        ("outcome_recovery_limit", false),
    ] {
        let pool = database(label).await;
        let initial = queue_rubric_outcome_fixture(&pool).await;
        finish_rubric_fixture(&pool, &initial, "PARTIAL", true, 1).await;
        assert!(recorded_outcome(&pool).await.is_none());
        queue_followup_rubric_job(&pool, &initial, "recovery", "RECOVERY").await;
        finish_rubric_fixture(
            &pool,
            "recovery",
            if recovered { "COMPLETE" } else { "PARTIAL" },
            !recovered,
            1,
        )
        .await;
        if recovered {
            let outcome = recorded_outcome(&pool).await.unwrap();
            assert_eq!(outcome["decision"], "FULL");
            assert_eq!(outcome["justification"], "FULL");
            let baseline: String =
                sqlx::query_scalar("SELECT audit_id::text FROM c2gm.audit_baselines")
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            assert_eq!(outcome["audit_id"], baseline);
        } else {
            let saved = assert_unassessed_outcome(&pool).await;
            assert!(!saved["fault_families"].as_array().unwrap().is_empty());
            assert_eq!(reconcile_ended_jobs(&pool, 64).await.unwrap(), 0);
            assert_eq!(recorded_outcome(&pool).await, Some(saved));
        }
        drop_database(pool, label).await;
    }
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn rubric_outcomes_are_finalized_by_give_up_finish_and_lease_exhaustion() {
    for label in [
        "outcome_give_up_idle",
        "outcome_give_up_sound",
        "outcome_give_up_partial",
        "outcome_give_up_expired",
    ] {
        let pool = database(label).await;
        let initial = queue_rubric_outcome_fixture(&pool).await;
        if label == "outcome_give_up_idle" {
            finish_rubric_fixture(&pool, &initial, "PARTIAL", true, 2).await;
        }
        if label == "outcome_give_up_expired" {
            assert_eq!(claim(&pool, "expiry-owner", 30).await, Some(1));
        }
        assert!(recorded_outcome(&pool).await.is_none());
        give_up_rubric_fixture(&pool).await;
        if label != "outcome_give_up_idle" {
            assert!(recorded_outcome(&pool).await.is_none());
        }
        match label {
            "outcome_give_up_sound" => {
                finish_rubric_fixture(&pool, &initial, "COMPLETE", false, 2).await;
                let outcome = recorded_outcome(&pool).await.unwrap();
                assert_eq!(outcome["decision"], "FULL");
                assert_eq!(outcome["justification"], "FULL");
            }
            "outcome_give_up_partial" => {
                finish_rubric_fixture(&pool, &initial, "PARTIAL", true, 2).await;
                assert_unassessed_outcome(&pool).await;
            }
            "outcome_give_up_expired" => {
                expire_lease(&pool, &initial).await;
                assert_eq!(claim(&pool, "expiry-owner", 30).await, Some(2));
                expire_lease(&pool, &initial).await;
                assert_eq!(end_exhausted_jobs(&pool, 64).await.unwrap(), 1);
                let saved = assert_unassessed_outcome(&pool).await;
                assert_eq!(end_exhausted_jobs(&pool, 64).await.unwrap(), 0);
                assert_eq!(reconcile_ended_jobs(&pool, 64).await.unwrap(), 0);
                assert_eq!(recorded_outcome(&pool).await, Some(saved));
            }
            _ => {
                assert_unassessed_outcome(&pool).await;
            }
        }
        drop_database(pool, label).await;
    }
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn stage_sweep_catches_missing_final_outcomes_without_publishing_reprocessing() {
    let pool = database("outcome_sweep_reprocess").await;
    let initial = queue_rubric_outcome_fixture(&pool).await;
    finish_rubric_fixture(&pool, &initial, "PARTIAL", true, 2).await;
    assert!(recorded_outcome(&pool).await.is_none());
    queue_followup_rubric_job(&pool, &initial, "reprocess", "REPROCESS").await;
    finish_rubric_fixture(&pool, "reprocess", "COMPLETE", false, 2).await;
    let linked: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM c2gm.audits earlier JOIN c2gm.audits later
          ON later.supersedes_audit_id=earlier.audit_id WHERE earlier.job_id=$1 AND later.job_id='reprocess')",
    ).bind(&initial).fetch_one(&pool).await.unwrap();
    assert!(linked);
    assert!(recorded_outcome(&pool).await.is_none());
    sqlx::query(
        "INSERT INTO c2gm.resolutions(run_id,initial_submission_id,final_submission_id,outcome,verification_kind)
         VALUES('run','attempt','attempt','GIVEN_UP','GIVE_UP')",
    ).execute(&pool).await.unwrap();
    assert_eq!(reconcile_ended_jobs(&pool, 64).await.unwrap(), 1);
    let saved = assert_unassessed_outcome(&pool).await;
    assert_eq!(reconcile_ended_jobs(&pool, 64).await.unwrap(), 0);
    assert_eq!(recorded_outcome(&pool).await, Some(saved));
    drop_database(pool, "outcome_sweep_reprocess").await;
}

impl Assessor for FixtureEvaluator {
    fn prepare(
        &self,
        exercise: &AuthoredExercise,
        _: &TrainingSnapshot,
        _: &str,
    ) -> Option<PreparedExercise> {
        Some(PreparedExercise {
            rubric_sha256: exercise.verification_sha256.clone(),
            required_replies: Vec::new(),
            required_human_policy: None,
        })
    }

    async fn assess(
        &self,
        context: AssessmentContext,
        _: watch::Receiver<bool>,
    ) -> Result<RubricAssessment, EvaluationFailure> {
        if !context.covered {
            return Err(EvaluationFailure);
        }
        assert!(
            context
                .prior
                .iter()
                .any(|work| work.kind == WorkKind::EnteredNode)
        );
        Ok(RubricAssessment {
            outcome: FinalAssessment::Complete {
                faults: Vec::new(),
                grade: None,
                evidence: json!({"fixture":true}),
            },
            coverage: AuditCoverage {
                required: vec!["fixture".into()],
                assessed: vec!["fixture".into()],
            },
            rules: Vec::new(),
            limitations: Vec::new(),
        })
    }
}

struct GateEvaluator {
    admitted: std::sync::Arc<Semaphore>,
    release: std::sync::Arc<Semaphore>,
    stopped: std::sync::Arc<Semaphore>,
}

impl Evaluator for GateEvaluator {
    async fn evaluate(
        &self,
        unit: &WorkAssignment,
        _: EvaluationContext<'_>,
        mut stop: watch::Receiver<bool>,
    ) -> Result<UnitResult, EvaluationFailure> {
        self.admitted.add_permits(1);
        tokio::select! {
            biased;
            _ = stop.wait_for(|stop| *stop) => self.stopped.add_permits(1),
            permit = self.release.acquire() => permit.unwrap().forget(),
        }
        fixture_result(unit)
    }
}

#[derive(Clone)]
struct Gate {
    admitted: std::sync::Arc<Semaphore>,
    release: std::sync::Arc<Semaphore>,
    stopped: std::sync::Arc<Semaphore>,
}

impl Gate {
    fn new() -> Self {
        Self {
            admitted: std::sync::Arc::new(Semaphore::new(0)),
            release: std::sync::Arc::new(Semaphore::new(0)),
            stopped: std::sync::Arc::new(Semaphore::new(0)),
        }
    }

    fn evaluator(&self) -> GateEvaluator {
        GateEvaluator {
            admitted: self.admitted.clone(),
            release: self.release.clone(),
            stopped: self.stopped.clone(),
        }
    }
}

async fn wait_gate(gate: &Semaphore) {
    tokio::time::timeout(WAIT, gate.acquire())
        .await
        .unwrap()
        .unwrap()
        .forget();
}

fn start(
    pool: &PgPool,
    evaluator: impl Evaluator + 'static,
    lease: i32,
) -> (watch::Sender<bool>, JoinHandle<()>) {
    let (stop, signal) = watch::channel(false);
    let timing = WorkerTiming::new(lease, Duration::from_millis(20)).unwrap();
    let worker = tokio::spawn(supervise(
        pool.clone(),
        1,
        timing,
        evaluator,
        FixtureEvaluator,
        signal,
    ));
    (stop, worker)
}

async fn stop_worker(stop: watch::Sender<bool>, handle: JoinHandle<()>) {
    stop.send_replace(true);
    tokio::time::timeout(WAIT, handle).await.unwrap().unwrap();
}

async fn state(pool: &PgPool, job: &str) -> (String, i64, i64) {
    sqlx::query_as(
        "SELECT state,lease_token,(SELECT count(*) FROM c2gm.audits a WHERE a.job_id=j.job_id)
         FROM c2gm.audit_jobs j WHERE job_id=$1",
    )
    .bind(job)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn wait_state(pool: &PgPool, job: &str, expected: &str) -> (String, i64, i64) {
    tokio::time::timeout(WAIT, async {
        loop {
            let current = state(pool, job).await;
            if current.0 == expected {
                return current;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("job did not reach {expected}"))
}

async fn pending(pool: &PgPool, job: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM c2gm.work_units WHERE job_id=$1 AND state='PENDING'")
        .bind(job)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn pending_snapshot(pool: &PgPool) -> Vec<u8> {
    sqlx::query_scalar("SELECT canonical_bytes FROM c2gm.submissions WHERE submission_id='attempt'")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn completes_sealed_work_and_publishes_baseline_once() {
    let pool = database("complete").await;
    let job = queued(&pool, true).await;
    let (stop, worker) = start(&pool, FixtureEvaluator, 3);
    assert_eq!(wait_state(&pool, &job, "COMPLETE").await.2, 1);
    stop_worker(stop, worker).await;
    assert_eq!(pending(&pool, &job).await, 0);
    let (sealed, coverage, audit, fixture): (bool, i32, String, bool) = sqlx::query_as(
        "SELECT j.plan_sealed_at IS NOT NULL,j.required_units,a.status,a.evidence ? 'fixture'
         FROM c2gm.audit_jobs j JOIN c2gm.audit_baselines b USING(submission_id)
         JOIN c2gm.audits a ON a.audit_id=b.audit_id WHERE j.job_id=$1",
    )
    .bind(&job)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(sealed && fixture);
    assert!(coverage >= 3);
    assert_eq!(audit, "COMPLETE");
    let (evidence, human_units): (Value,i64) = sqlx::query_as(
        "SELECT evidence,(SELECT count(*) FROM c2gm.work_units w WHERE w.job_id=$1 AND w.kind='HUMAN_POLICY')
         FROM c2gm.audits WHERE job_id=$1",
    ).bind(&job).fetch_one(&pool).await.unwrap();
    assert_eq!(human_units, 0);
    assert_eq!(evidence["humanPolicy"], Value::Null);
    assert_eq!(
        evidence["humanPolicyUnavailableReason"],
        "CAPABILITY_UNAVAILABLE"
    );
    drop_database(pool, "complete").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn interrupted_worker_leaves_sealed_inputs_for_reclaim() {
    let pool = database("reclaim").await;
    let job = queued(&pool, true).await;
    let saved = pending_snapshot(&pool).await;
    let gate = Gate::new();
    let (stop_first, first) = start(&pool, gate.evaluator(), 1);
    wait_gate(&gate.admitted).await;
    let digest: String =
        sqlx::query_scalar("SELECT plan_sha256::text FROM c2gm.audit_jobs WHERE job_id=$1")
            .bind(&job)
            .fetch_one(&pool)
            .await
            .unwrap();
    let first_unit: String = sqlx::query_scalar("SELECT work_unit_id::text FROM c2gm.work_units WHERE job_id=$1 AND kind='COVERAGE_PLAN' AND accepted_lease_token=1")
        .bind(&job).fetch_one(&pool).await.unwrap();
    assert!(pending(&pool, &job).await > 0);
    first.abort();
    assert!(first.await.unwrap_err().is_cancelled());
    drop(stop_first);
    let (stop, worker) = start(&pool, FixtureEvaluator, 3);
    assert_eq!(
        wait_state(&pool, &job, "COMPLETE").await,
        ("COMPLETE".into(), 2, 1)
    );
    stop_worker(stop, worker).await;
    assert_eq!(saved, pending_snapshot(&pool).await);
    let durable: (String, i64) = sqlx::query_as(
        "SELECT j.plan_sha256::text,w.accepted_lease_token FROM c2gm.audit_jobs j
         JOIN c2gm.work_units w USING(job_id) WHERE j.job_id=$1 AND w.work_unit_id=$2",
    )
    .bind(&job)
    .bind(first_unit)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(durable, (digest, 1));
    drop_database(pool, "reclaim").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn cancellation_rejects_an_in_flight_result_after_a_newer_commit() {
    let pool = database("cancel").await;
    let job = queued(&pool, true).await;
    let gate = Gate::new();
    let (stop, worker) = start(&pool, gate.evaluator(), 3);
    wait_gate(&gate.admitted).await;
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.cancel_job($1,'owner')")
            .bind(&job)
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    let later = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .accept_submission(
            "owner",
            "next",
            "next-command",
            MANIFEST,
            &tree().to_string(),
        )
        .await
        .unwrap();
    gate.release.add_permits(1);
    wait_gate(&gate.admitted).await;
    assert_eq!(state(&pool, &job).await, ("CANCELLED".into(), 1, 0));
    assert_eq!(state(&pool, &later.job_id).await, ("RUNNING".into(), 1, 0));
    assert!(pending(&pool, &job).await > 0);
    stop_worker(stop, worker).await;
    drop_database(pool, "cancel").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn heartbeat_renews_and_shutdown_discards_the_late_result() {
    let pool = database("shutdown").await;
    let job = queued(&pool, true).await;
    let gate = Gate::new();
    let (stop, worker) = start(&pool, gate.evaluator(), 1);
    wait_gate(&gate.admitted).await;
    let before: String =
        sqlx::query_scalar("SELECT lease_until::text FROM c2gm.audit_jobs WHERE job_id=$1")
            .bind(&job)
            .fetch_one(&pool)
            .await
            .unwrap();
    tokio::time::timeout(WAIT, async {
        loop {
            if sqlx::query_scalar::<_, bool>(
                "SELECT lease_until>$2::timestamptz FROM c2gm.audit_jobs WHERE job_id=$1",
            )
            .bind(&job)
            .bind(&before)
            .fetch_one(&pool)
            .await
            .unwrap()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    stop_worker(stop, worker).await;
    wait_gate(&gate.stopped).await;
    assert_eq!(state(&pool, &job).await, ("RUNNING".into(), 1, 0));
    assert!(pending(&pool, &job).await > 0);
    drop_database(pool, "shutdown").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn stale_lease_cannot_persist_a_result_after_reclaim() {
    let pool = database("stale").await;
    let job = queued(&pool, true).await;
    let gate = Gate::new();
    let (stop, worker) = start(&pool, gate.evaluator(), 9);
    wait_gate(&gate.admitted).await;
    sqlx::query("UPDATE c2gm.audit_jobs SET lease_until=clock_timestamp()-interval '1 second' WHERE job_id=$1")
        .bind(&job).execute(&pool).await.unwrap();
    assert_eq!(claim(&pool, "new-worker", 30).await, Some(2));
    wait_gate(&gate.stopped).await;
    stop_worker(stop, worker).await;
    assert_eq!(state(&pool, &job).await, ("RUNNING".into(), 2, 0));
    let overwritten: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.work_units WHERE job_id=$1 AND kind<>'COVERAGE_PLAN' AND result IS NOT NULL",
    ).bind(&job).fetch_one(&pool).await.unwrap();
    assert_eq!(overwritten, 0);
    drop_database(pool, "stale").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn an_exhausted_job_ends_without_publishing() {
    let pool = database("exhausted").await;
    let job = queued(&pool, true).await;
    exhaust(&pool, &job).await;
    assert_eq!(claim(&pool, "third-worker", 30).await, None);
    assert_eq!(state(&pool, &job).await, ("RUNNING".into(), 2, 0));
    let (stop, worker) = start(&pool, FixtureEvaluator, 3);
    assert_eq!(
        wait_state(&pool, &job, "FAILED").await,
        ("FAILED".into(), 2, 0)
    );
    assert_eq!(run_stage(&pool).await.0, "RECOVERABLE_ERROR");
    stop_worker(stop, worker).await;
    drop_database(pool, "exhausted").await;
}

async fn run_stage(pool: &PgPool) -> (String, i64) {
    sqlx::query_as("SELECT state,revision FROM c2gm.runs WHERE run_id='run'")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn finishing_retries_one_rolled_back_transaction() {
    let pool = database("retry").await;
    let job = queued(&pool, true).await;
    sqlx::raw_sql(
        "CREATE SEQUENCE c2gm.finishing_attempts;
         CREATE FUNCTION c2gm.inject_deadlock() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER AS $$
         BEGIN
           IF nextval('c2gm.finishing_attempts')=1 THEN
             RAISE EXCEPTION 'injected deadlock' USING ERRCODE='40P01';
           END IF;
           RETURN NEW;
         END $$;
         CREATE TRIGGER inject_deadlock AFTER INSERT ON c2gm.audits
           FOR EACH ROW EXECUTE FUNCTION c2gm.inject_deadlock()",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (stop, worker) = start(&pool, FixtureEvaluator, 3);
    assert_eq!(
        wait_state(&pool, &job, "COMPLETE").await,
        ("COMPLETE".into(), 1, 1)
    );
    stop_worker(stop, worker).await;
    let tries: i64 = sqlx::query_scalar("SELECT last_value FROM c2gm.finishing_attempts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(tries, 2);
    drop_database(pool, "retry").await;
}

struct WrongAssignment;

impl Evaluator for WrongAssignment {
    async fn evaluate(
        &self,
        unit: &WorkAssignment,
        _: EvaluationContext<'_>,
        _: watch::Receiver<bool>,
    ) -> Result<UnitResult, EvaluationFailure> {
        match fixture_result(unit)? {
            UnitResult::Objective(mut result) => {
                result.work_input_sha256 = "0".repeat(64);
                Ok(UnitResult::Objective(result))
            }
            result => Ok(result),
        }
    }
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn malformed_response_fails_work_without_recording_a_score() {
    let pool = database("bad_result").await;
    let job = queued(&pool, true).await;
    let (stop, worker) = start(&pool, WrongAssignment, 3);
    assert_eq!(wait_state(&pool, &job, "PARTIAL").await.2, 1);
    stop_worker(stop, worker).await;
    let results: Vec<(String, Value)> = sqlx::query_as(
        "SELECT state,result FROM c2gm.work_units WHERE job_id=$1 AND kind='ENTERED_NODE'",
    )
    .bind(&job)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(!results.is_empty());
    assert!(
        results
            .iter()
            .all(|(state, result)| state == "FAILED" && result["score"].is_null())
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.audit_baselines")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    drop_database(pool, "bad_result").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn objective_results_alone_do_not_establish_a_baseline() {
    let pool = database("no_exercise").await;
    let job = queued(&pool, false).await;
    sqlx::raw_sql(
        "CREATE FUNCTION c2gm.require_stage_with_partial() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
           IF (SELECT state FROM c2gm.runs WHERE run_id='run')<>'RECOVERABLE_ERROR' THEN
             RAISE EXCEPTION 'Job ended without its stage update';
           END IF;
           RETURN NEW;
         END $$;
         CREATE CONSTRAINT TRIGGER require_stage_with_partial AFTER UPDATE ON c2gm.audit_jobs
           DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.state='PARTIAL')
           EXECUTE FUNCTION c2gm.require_stage_with_partial()",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (stop, worker) = start(&pool, FixtureEvaluator, 3);
    assert_eq!(wait_state(&pool, &job, "PARTIAL").await.2, 1);
    stop_worker(stop, worker).await;
    assert_eq!(run_stage(&pool).await.0, "RECOVERABLE_ERROR");
    let (objective_complete, baselines, faults): (i64, i64, Value) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM c2gm.work_units WHERE job_id=$1 AND kind='ENTERED_NODE' AND state='COMPLETE'),
                (SELECT count(*) FROM c2gm.audit_baselines),faults FROM c2gm.audits WHERE job_id=$1",
    ).bind(&job).fetch_one(&pool).await.unwrap();
    assert!(objective_complete > 0);
    assert_eq!(baselines, 0);
    assert_eq!(faults, json!([]));
    drop_database(pool, "no_exercise").await;
}

async fn exhaust(pool: &PgPool, job: &str) {
    for attempt in 1..=2 {
        assert_eq!(claim(pool, "crashed-worker", 30).await, Some(attempt));
        expire_lease(pool, job).await;
    }
}

async fn expire_lease(pool: &PgPool, job: &str) {
    sqlx::query("UPDATE c2gm.audit_jobs SET lease_until=clock_timestamp()-interval '1 second' WHERE job_id=$1")
        .bind(job).execute(pool).await.unwrap();
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn maintenance_cancels_unclaimable_jobs_of_an_inactive_player() {
    let pool = database("inactive_jobs").await;
    let job = queued(&pool, true).await;
    assert_eq!(cancel_inactive_jobs(&pool, 10).await.unwrap(), 0);
    sqlx::query(
        "UPDATE c2gm.principals SET expires_at=clock_timestamp() WHERE principal_id='owner'",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(claim(&pool, "worker", 30).await, None);
    assert_eq!(cancel_inactive_jobs(&pool, 10).await.unwrap(), 1);
    assert_eq!(state(&pool, &job).await, ("CANCELLED".into(), 0, 0));
    drop_database(pool, "inactive_jobs").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn exhaustion_sweep_ends_later_jobs_after_one_item_fails() {
    let pool = database("sweep_isolation").await;
    let job = queued(&pool, true).await;
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,kind)
         SELECT 'reprocess',submission_id,manifest_sha256,input_sha256,'REPROCESS'
         FROM c2gm.audit_jobs WHERE job_id=$1",
    )
    .bind(&job)
    .execute(&pool)
    .await
    .unwrap();
    exhaust(&pool, &job).await;
    exhaust(&pool, "reprocess").await;
    sqlx::raw_sql(
        "CREATE FUNCTION c2gm.refuse_initial_ending() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
           RAISE EXCEPTION 'injected item failure' USING ERRCODE='23514';
         END $$;
         CREATE TRIGGER refuse_initial_ending BEFORE UPDATE ON c2gm.audit_jobs
           FOR EACH ROW WHEN (NEW.kind='INITIAL' AND NEW.state='FAILED')
           EXECUTE FUNCTION c2gm.refuse_initial_ending()",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(end_exhausted_jobs(&pool, 10).await.is_err());
    assert_eq!(state(&pool, &job).await.0, "RUNNING");
    assert_eq!(state(&pool, "reprocess").await.0, "FAILED");
    drop_database(pool, "sweep_isolation").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn concurrent_exhaustion_passes_end_a_job_and_advance_its_run_once() {
    let pool = database("end_once").await;
    let job = queued(&pool, true).await;
    exhaust(&pool, &job).await;
    let (_, revision) = run_stage(&pool).await;
    let (a, b) = tokio::join!(end_exhausted_jobs(&pool, 10), end_exhausted_jobs(&pool, 10));
    assert_eq!(a.unwrap() + b.unwrap(), 1);
    assert_eq!(state(&pool, &job).await, ("FAILED".into(), 2, 0));
    assert_eq!(
        run_stage(&pool).await,
        ("RECOVERABLE_ERROR".into(), revision + 1)
    );
    drop_database(pool, "end_once").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn reconciles_preupgrade_exhaustion_once() {
    let pool = empty_database("exhaustion_upgrade").await;
    let all = sqlx::migrate::Migrator::new(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let prior = sqlx::migrate::Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version <= 12)
            .cloned()
            .collect(),
    );
    prior.run(&pool).await.unwrap();
    let job = queued(&pool, true).await;
    let snapshot = pending_snapshot(&pool).await;
    exhaust(&pool, &job).await;
    assert_eq!(claim(&pool, "old-release-cleanup", 30).await, None);
    let previous = run_stage(&pool).await;
    assert_eq!(previous.0, "AUDITING");
    assert_eq!(state(&pool, &job).await, ("FAILED".into(), 2, 0));

    migrate(&pool).await.unwrap();
    let (a, b) = tokio::join!(
        reconcile_ended_jobs(&pool, 10),
        reconcile_ended_jobs(&pool, 10)
    );
    assert_eq!(a.unwrap() + b.unwrap(), 1);
    assert_eq!(
        run_stage(&pool).await,
        ("RECOVERABLE_ERROR".into(), previous.1 + 1)
    );
    assert_eq!(state(&pool, &job).await, ("FAILED".into(), 2, 0));
    assert_eq!(pending_snapshot(&pool).await, snapshot);
    drop_database(pool, "exhaustion_upgrade").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn ending_an_older_job_leaves_the_latest_stage_to_its_own_job_or_sweep() {
    let pool = database("older_job").await;
    let old = queued(&pool, true).await;
    exhaust(&pool, &old).await;
    let later = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .accept_submission(
            "owner",
            "next",
            "next-command",
            MANIFEST,
            &tree().to_string(),
        )
        .await
        .unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.cancel_job($1,'owner')")
            .bind(&later.job_id)
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    let previous = run_stage(&pool).await;
    assert_eq!(end_exhausted_jobs(&pool, 10).await.unwrap(), 1);
    assert_eq!(run_stage(&pool).await, previous);
    assert_eq!(reconcile_ended_jobs(&pool, 10).await.unwrap(), 1);
    assert_eq!(
        run_stage(&pool).await,
        ("RECOVERABLE_ERROR".into(), previous.1 + 1)
    );
    drop_database(pool, "older_job").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn resolved_run_and_resolution_are_preserved_after_late_exhaustion() {
    let pool = database("resolved_job").await;
    let job = queued(&pool, true).await;
    exhaust(&pool, &job).await;
    sqlx::raw_sql(
        "INSERT INTO c2gm.resolutions(run_id,initial_submission_id,final_submission_id,outcome,verification_kind)
           VALUES('run','attempt','attempt','GIVEN_UP','GIVE_UP');
         UPDATE c2gm.runs SET state='RESOLVED',revision=revision+1 WHERE run_id='run'",
    ).execute(&pool).await.unwrap();
    let stage = run_stage(&pool).await;
    let resolution: Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM c2gm.resolutions r WHERE run_id='run'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(end_exhausted_jobs(&pool, 10).await.unwrap(), 1);
    assert_eq!(reconcile_ended_jobs(&pool, 10).await.unwrap(), 0);
    assert_eq!(state(&pool, &job).await, ("FAILED".into(), 2, 0));
    assert_eq!(run_stage(&pool).await, stage);
    let retained: Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM c2gm.resolutions r WHERE run_id='run'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(retained, resolution);
    drop_database(pool, "resolved_job").await;
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn retryable_stage_failure_retries_the_entire_job_ending() {
    let pool = database("stage_retry").await;
    let job = queued(&pool, true).await;
    exhaust(&pool, &job).await;
    sqlx::raw_sql(
        "CREATE SEQUENCE c2gm.stage_attempts;
         CREATE FUNCTION c2gm.inject_stage_deadlock() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
           IF nextval('c2gm.stage_attempts')=1 THEN
             RAISE EXCEPTION 'injected serialization failure' USING ERRCODE='40001';
           END IF;
           RETURN NEW;
         END $$;
         CREATE TRIGGER inject_stage_deadlock AFTER UPDATE ON c2gm.runs
           FOR EACH ROW WHEN (NEW.state='RECOVERABLE_ERROR')
           EXECUTE FUNCTION c2gm.inject_stage_deadlock()",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (_, revision) = run_stage(&pool).await;
    assert_eq!(end_exhausted_jobs(&pool, 10).await.unwrap(), 1);
    let tries: i64 = sqlx::query_scalar("SELECT last_value FROM c2gm.stage_attempts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(tries, 2);
    assert_eq!(state(&pool, &job).await, ("FAILED".into(), 2, 0));
    assert_eq!(
        run_stage(&pool).await,
        ("RECOVERABLE_ERROR".into(), revision + 1)
    );
    drop_database(pool, "stage_retry").await;
}

struct HumanRequiredAssessor;

impl Assessor for HumanRequiredAssessor {
    fn prepare(
        &self,
        exercise: &AuthoredExercise,
        snapshot: &TrainingSnapshot,
        manifest_sha256: &str,
    ) -> Option<PreparedExercise> {
        let mut prepared = FixtureEvaluator.prepare(exercise, snapshot, manifest_sha256)?;
        let root = tree()["rootFen"].as_str().unwrap().to_owned();
        prepared.required_human_policy = Some(chess2gm_api::audit::planner::HumanPolicyContext {
            model_sha256: "a".repeat(64),
            preprocessing_version: "fixture-1".into(),
            ordered_model_fens: vec![root],
            available_prior_plies: 0,
            ratings: serde_json::from_value(json!({
                "sourceScale":"LICHESS",
                "timeControl":"15+10",
                "selfRating":null,
                "opponentRating":1700
            }))
            .unwrap(),
        });
        Some(prepared)
    }

    async fn assess(
        &self,
        context: AssessmentContext,
        _: watch::Receiver<bool>,
    ) -> Result<RubricAssessment, EvaluationFailure> {
        assert!(!context.covered);
        Err(EvaluationFailure)
    }
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn required_human_policy_reports_its_unavailability_without_a_baseline() {
    let pool = database("required_human_policy").await;
    let job = queued(&pool, true).await;
    let (stop, signal) = watch::channel(false);
    let worker = tokio::spawn(supervise(
        pool.clone(),
        1,
        WorkerTiming::new(3, Duration::from_millis(20)).unwrap(),
        FixtureEvaluator,
        HumanRequiredAssessor,
        signal,
    ));
    assert_eq!(wait_state(&pool, &job, "PARTIAL").await.2, 1);
    stop_worker(stop, worker).await;
    let (status, packet, evidence): (String, Value, Value) = sqlx::query_as(
        "SELECT w.state,w.result,a.evidence FROM c2gm.work_units w JOIN c2gm.audits a USING(job_id)
         WHERE w.job_id=$1 AND w.kind='HUMAN_POLICY'",
    )
    .bind(&job)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status, "FAILED");
    assert_eq!(packet["workKind"], "HUMAN_POLICY");
    assert_eq!(packet["error"], "CAPABILITY_UNAVAILABLE");
    assert_eq!(packet["assessment"], Value::Null);
    assert!(packet.get("score").is_none());
    assert_eq!(evidence["humanPolicy"], Value::Null);
    assert_eq!(
        evidence["humanPolicyUnavailableReason"],
        "CAPABILITY_UNAVAILABLE"
    );
    assert!(
        evidence["limitations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "CAPABILITY_UNAVAILABLE")
    );
    let baseline: bool = sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.audit_baselines)")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!baseline);
    drop_database(pool, "required_human_policy").await;
}

async fn blocked_backend_on(pool: &PgPool, blocker: i32) -> i32 {
    tokio::time::timeout(WAIT, async {
        loop {
            let pid: Option<i32> = sqlx::query_scalar(
                "SELECT a.pid
                 FROM pg_stat_activity a
                 WHERE a.datname = current_database()
                   AND $1 = ANY(pg_blocking_pids(a.pid))
                 LIMIT 1",
            )
            .bind(blocker)
            .fetch_optional(pool)
            .await
            .unwrap();
            if let Some(pid) = pid {
                return pid;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap()
}

async fn seed_guest_credential(pool: &PgPool) -> String {
    use sha2::{Digest, Sha256};
    let secret = format!("c2gm.guest.v1.{}", "3c".repeat(32));
    sqlx::query(
        "INSERT INTO c2gm.credentials(credential_sha256,principal_id,expires_at)
         VALUES($1,'owner',clock_timestamp()+interval '1 day')",
    )
    .bind(format!("{:x}", Sha256::digest(secret.as_bytes())))
    .execute(pool)
    .await
    .unwrap();
    secret
}

async fn post_blind_check(
    app: axum::Router,
    secret: &str,
    command_key: &str,
) -> (axum::http::StatusCode, Value) {
    use axum::{
        body::Body,
        http::{Request, header},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let response = app
        .oneshot(
            Request::post("/api/runs/run/blind-check")
                .header(header::AUTHORIZATION, format!("Bearer {secret}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "commandKey": command_key,
                        "action": "CONFIRM",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    (status, body)
}

#[tokio::test]
#[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
async fn blind_check_and_audit_finish_avoid_deadlock_and_keep_erasure_and_idempotency() {
    use axum::http::StatusCode;

    let label = "blind_check_deadlock";
    let pool = database(label).await;
    let job = queue_rubric_outcome_fixture(&pool).await;
    offer_blind_check(&pool).await;
    let secret = seed_guest_credential(&pool).await;
    let token = claim(&pool, "manual", 30).await.unwrap();

    let (unit_id, coverage_key, submission_id, input_sha256, manifest_sha256): (
        String,
        String,
        String,
        String,
        String,
    ) = sqlx::query_as(
        "SELECT w.work_unit_id::text,w.coverage_key::text,j.submission_id::text,
                j.input_sha256::text,j.manifest_sha256::text
         FROM c2gm.work_units w JOIN c2gm.audit_jobs j USING(job_id)
         WHERE w.job_id=$1 AND w.kind='COVERAGE_PLAN'",
    )
    .bind(&job)
    .fetch_one(&pool)
    .await
    .unwrap();
    let unit_payload = json!({
        "jobId": job,
        "submissionId": submission_id,
        "inputSha256": input_sha256,
        "evaluatorManifestSha256": manifest_sha256,
        "workUnitId": unit_id,
        "coverageKey": coverage_key,
        "leaseToken": token,
        "workKind": "COVERAGE_PLAN",
        "status": "COMPLETE",
        "error": null,
        "assessment": {
            "coverage": {"required": ["plan"], "assessed": ["plan"]},
            "rules": [],
            "grade": null,
            "humanPolicy": null,
            "limitations": [],
        },
    });
    let recorded: bool =
        sqlx::query_scalar("SELECT c2gm.record_work($1,'manual',$2,'COMPLETE',$3)")
            .bind(&unit_id)
            .bind(token)
            .bind(&unit_payload)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(recorded);
    let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1,'manual',$2,$3)")
        .bind(&job)
        .bind(token)
        .bind("a".repeat(64))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(sealed);

    let mut finisher = pool.begin().await.unwrap();
    let finish_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *finisher)
        .await
        .unwrap();
    let grade = json!({
        "rubricId": "r1",
        "rubricVersion": "1.0.0",
        "maxBasePoints": 1.0,
        "basePoints": 1.0,
        "bonusPoints": 0.0,
        "coveredBranches": 1,
        "totalBranches": 1,
    });
    let evidence = json!({"familyResults": {"DECISION": "ABSENT"}});
    let finished: bool = sqlx::query_scalar(
        "SELECT c2gm.finish_audit($1,'manual',$2,'finished-audit','COMPLETE','[]',$3,$4)",
    )
    .bind(&job)
    .bind(token)
    .bind(&grade)
    .bind(&evidence)
    .fetch_one(&mut *finisher)
    .await
    .unwrap();
    assert!(finished);

    let app = chess2gm_api::router(chess2gm_api::AppState {
        repository: Some(Repository::new(pool.clone(), 2, 4, 64).unwrap()),
        ..Default::default()
    });
    let app_for_confirm = app.clone();
    let secret_for_confirm = secret.clone();
    let confirm = tokio::spawn(async move {
        post_blind_check(app_for_confirm, &secret_for_confirm, "confirm-key-1").await
    });

    // Wait until POST /api/runs/run/blind-check holds lock_active_principal and blocks on finisher's run row lock.
    let _http_pid = blocked_backend_on(&pool, finish_pid).await;

    // Under FOR UPDATE on principals, inserting c2gm.outcome_records takes FK FOR KEY SHARE and deadlocks (40P01).
    let ended = on_job_ended(&mut finisher, "run").await.unwrap();
    assert!(ended);
    finisher.commit().await.unwrap();

    let (status, body) = confirm.await.unwrap();
    assert_eq!(status, StatusCode::OK, "unexpected response: {body}");
    assert_eq!(body, json!({"runId": "run", "confirmed": true}));

    let outcome = recorded_outcome(&pool).await.unwrap();
    assert_eq!(outcome["decision"], "FULL");
    assert_eq!(run_stage(&pool).await.0, "RESOLVED");
    assert_eq!(
        resolution_outcome(&pool).await.as_deref(),
        Some("INITIAL_SUCCESS")
    );
    assert_eq!(
        review_kinds(&pool).await,
        [BlindCheckOffered, BlindCheckConfirmed]
    );

    let (replay_status, replay_body) = post_blind_check(app, &secret, "confirm-key-1").await;
    assert_eq!(replay_status, StatusCode::OK);
    assert_eq!(replay_body, body);
    assert_eq!(
        review_kinds(&pool).await,
        [BlindCheckOffered, BlindCheckConfirmed]
    );
    drop_database(pool, label).await;

    let erasure_label = "blind_check_erasure";
    let pool = database(erasure_label).await;
    let _ = queue_rubric_outcome_fixture(&pool).await;
    sqlx::query(
        "UPDATE c2gm.principals SET kind='GUEST', expires_at=clock_timestamp()+interval '1 day'
         WHERE principal_id='owner'",
    )
    .execute(&pool)
    .await
    .unwrap();
    offer_blind_check(&pool).await;
    let secret = seed_guest_credential(&pool).await;
    let app = chess2gm_api::router(chess2gm_api::AppState {
        repository: Some(Repository::new(pool.clone(), 2, 4, 64).unwrap()),
        ..Default::default()
    });

    let mut run_holder = pool.begin().await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *run_holder)
        .await
        .unwrap();
    let _: String =
        sqlx::query_scalar("SELECT run_id::text FROM c2gm.runs WHERE run_id='run' FOR UPDATE")
            .fetch_one(&mut *run_holder)
            .await
            .unwrap();

    let app_for_confirm = app.clone();
    let secret_for_confirm = secret.clone();
    let confirm = tokio::spawn(async move {
        post_blind_check(app_for_confirm, &secret_for_confirm, "confirm-key-erase").await
    });
    let http_pid = blocked_backend_on(&pool, holder_pid).await;

    let pool_for_erase = pool.clone();
    let erase = tokio::spawn(async move {
        chess2gm_api::erasure::initiate_guest_erasure(&pool_for_erase, "owner").await
    });
    let _erase_pid = blocked_backend_on(&pool, http_pid).await;

    run_holder.rollback().await.unwrap();
    let (status, body) = confirm.await.unwrap();
    assert_eq!(status, StatusCode::OK, "unexpected response: {body}");
    assert_eq!(erase.await.unwrap().unwrap().state, "PENDING_DELETE");

    let (post_erase_status, _) = post_blind_check(app, &secret, "confirm-key-after").await;
    // Erasure revokes the guest credential inside apply_erasure_marker, rejecting the token at auth.
    assert_eq!(post_erase_status, StatusCode::UNAUTHORIZED);
    drop_database(pool, erasure_label).await;
}
