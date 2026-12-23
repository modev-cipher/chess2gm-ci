use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    audit::{
        evaluator::{
            AssessmentContext, Assessor, AuthoredExercise, EvaluationContext, EvaluationFailure,
            Evaluator, FinalAssessment, PreparedExercise, RubricAssessment, UnitResult,
            WorkAssignment,
        },
        planner::RequiredReply,
        supervisor::{WorkerTiming, supervise},
    },
    router,
    storage::{Repository, migrate},
};
use chess2gm_contracts::{ReplayRequest, evidence::AuditCoverage, training::TrainingSnapshot};
use chess2gm_domain::replay;
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::{
    sync::{Barrier, watch},
    task::JoinSet,
    time,
};
use tower::ServiceExt;

const BURSTS: usize = 5;
const MANIFEST: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
const EXERCISE_DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

type BenchResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[tokio::main]
async fn main() -> BenchResult<()> {
    let url = std::env::var("CHESS2GM_ADMISSION_DATABASE_URL")?;
    if !url.ends_with("/chess2gm_admission") {
        return Err("Expected the disposable admission database".into());
    }
    let pool = PgPoolOptions::new()
        .max_connections(40)
        .min_connections(32)
        .connect(&url)
        .await?;
    let version: String = sqlx::query_scalar("SHOW server_version")
        .fetch_one(&pool)
        .await?;
    assert!(version.starts_with("18.6"));
    migrate(&pool).await?;
    sqlx::query("CREATE EXTENSION pg_stat_statements")
        .execute(&pool)
        .await?;
    let baseline = fixture_tree()?;
    seed(&pool, &baseline).await?;
    let repository = Repository::new(pool.clone(), 32, 4, 64)?.with_default_manifest(MANIFEST)?;
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repository.clone()),
        ..AppState::default()
    });
    let mut cells = Vec::new();
    for units in [10, 1_000, 16_000] {
        for clients in [1, 8, 32] {
            let start = Instant::now();
            cells.push(scenario(&pool, &repository, &app, &baseline, units, clients).await?);
            eprintln!(
                "Measured {clients} client(s), {units} units, {:.1}s",
                start.elapsed().as_secs_f64()
            );
        }
    }
    println!(
        "{}",
        json!({
            "postgresVersion":version,"burstsPerCell":BURSTS,"warmupBurstsPerCell":1,
            "apiBuild":"debug","postgresMemoryLimitMiB":768,"validationParallelism":32,
            "maxPendingGlobal":64,"fixtureWorkerCount":1,"cells":cells,
        })
    );
    Ok(())
}

async fn seed(pool: &PgPool, snapshot: &Value) -> BenchResult<()> {
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,$2)")
        .bind(MANIFEST)
        .bind(json!({"budget":{"timeMs":500,"nodes":1000,"threads":1,"hashMiB":16,"multiPv":1}}))
        .execute(pool)
        .await?;
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('bench-position',$1,$2,'{}','SYNTHETIC')",
    )
    .bind(snapshot["rootFen"].as_str().ok_or("Missing root FEN")?)
    .bind(&snapshot["history"])
    .execute(pool)
    .await?;
    sqlx::query("INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,verification_sha256)
        VALUES('bench-exercise','bench-position','{}','VALIDATED',$1)")
        .bind(EXERCISE_DIGEST).execute(pool).await?;
    Ok(())
}

async fn scenario(
    pool: &PgPool,
    repository: &Repository,
    app: &Router,
    baseline: &Value,
    units: usize,
    clients: usize,
) -> BenchResult<Value> {
    let shape = shape_tree(baseline, units)?;
    let mut latencies = Vec::with_capacity(BURSTS * clients);
    let mut representative = None;
    for burst in 0..=BURSTS {
        let mut requests = Vec::with_capacity(clients);
        for client in 0..clients {
            let run = format!("bench-{units}-{clients}-{burst}-{client}");
            let guest = repository.create_guest(1).await?;
            sqlx::query(
                "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin)
                 VALUES($1,$2,'bench-position','bench-exercise','STANDARD','MIXED','FIRST_EXPOSURE')",
            ).bind(&run).bind(guest.principal_id).execute(pool).await?;
            let mut snapshot = shape.clone();
            snapshot["runId"] = json!(run);
            let body = json!({"submissionId":format!("{run}-attempt"),"idempotencyKey":"submit",
                "expectedPreviousSubmissionId":null,"snapshot":snapshot.to_string()});
            requests.push(
                Request::post(format!("/api/runs/{run}/submissions"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                    .body(Body::from(body.to_string()))?,
            );
        }

        let barrier = Arc::new(Barrier::new(clients + 1));
        let mut commits = JoinSet::new();
        for request in requests {
            let app = app.clone();
            let barrier = barrier.clone();
            commits.spawn(async move {
                barrier.wait().await;
                let started = Instant::now();
                let response = app.oneshot(request).await?;
                let status = response.status();
                let body: Value =
                    serde_json::from_slice(&to_bytes(response.into_body(), 4_096).await?)?;
                if status != StatusCode::ACCEPTED {
                    return Err(format!("Commit returned {status}: {body}").into());
                }
                let id = body["jobId"].as_str().ok_or("Missing job ID")?.to_owned();
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>((id, millis(started.elapsed())))
            });
        }
        barrier.wait().await;
        let mut retired = Vec::new();
        while let Some(result) = commits.join_next().await {
            let (job, latency) = result??;
            if burst != 0 {
                latencies.push(latency);
            }
            if burst == BURSTS && representative.is_none() {
                representative = Some(job);
            } else {
                retired.push(job);
            }
        }
        sqlx::query("UPDATE c2gm.audit_jobs SET state='CANCELLED' WHERE job_id=ANY($1::text[])")
            .bind(retired)
            .execute(pool)
            .await?;
        if burst == 0 {
            sqlx::query("SELECT pg_stat_statements_reset()")
                .execute(pool)
                .await?;
        }
    }
    let lock = statement_stats(pool, "SELECT pg_advisory_xact_lock(%").await?;
    let admission_count = statement_stats(
        pool,
        "SELECT count(*), count(*) FILTER (WHERE s.principal_id=%",
    )
    .await?;
    assert_eq!(lock["calls"], BURSTS * clients);
    assert_eq!(admission_count["calls"], BURSTS * clients);
    sqlx::query("SELECT pg_stat_statements_reset()")
        .execute(pool)
        .await?;

    let job = representative.ok_or("Missing representative job")?;
    let (stop, shutdown) = watch::channel(false);
    let timing =
        WorkerTiming::new(300, Duration::from_millis(100)).ok_or("Invalid benchmark timing")?;
    let started = Instant::now();
    let worker = tokio::spawn(supervise(
        pool.clone(),
        1,
        timing,
        Fixture,
        Fixture,
        shutdown,
    ));
    let result = time::timeout(Duration::from_secs(180), async {
        let mut sealed_ms = None;
        loop {
            let (state, required): (String, Option<i32>) =
                sqlx::query_as("SELECT state,required_units FROM c2gm.audit_jobs WHERE job_id=$1")
                    .bind(&job)
                    .fetch_one(pool)
                    .await?;
            if let Some(required) = required {
                assert_eq!(required as usize, units);
                sealed_ms.get_or_insert_with(|| millis(started.elapsed()));
            }
            match state.as_str() {
                "COMPLETE" => {
                    break Ok::<_, sqlx::Error>(
                        sealed_ms.expect("Published jobs need a sealed plan"),
                    );
                }
                "PARTIAL" | "FAILED" | "CANCELLED" => panic!("Fixture audit ended {state}"),
                _ => time::sleep(Duration::from_millis(20)).await,
            }
        }
    })
    .await;
    let fixture_ms = millis(started.elapsed());
    stop.send_replace(true);
    worker.await?;
    let seal_ms = result??;
    let repeats = statement_stats(pool, "%count(*) FROM c2gm.work_units WHERE job_id=%").await?;
    assert_eq!(repeats["calls"], units - 1);

    latencies.sort_by(f64::total_cmp);
    Ok(json!({
        "clients":clients,"planUnits":units,"commitSamples":latencies.len(),
        "acceptanceMs":{"p50":percentile(&latencies,0.50),"p95":percentile(&latencies,0.95),
            "p99":percentile(&latencies,0.99),"max":latencies.last()},
        "admissionLockStatement":lock,"admissionCountStatement":admission_count,
        "fixtureAuditMs":fixture_ms,"fixturePlanSealMs":seal_ms,"workBoundCountStatement":repeats,
    }))
}

async fn statement_stats(pool: &PgPool, pattern: &str) -> BenchResult<Value> {
    let (calls, total, max): (i64, f64, f64) = sqlx::query_as(
        "SELECT COALESCE(sum(calls),0)::bigint,COALESCE(sum(total_exec_time),0)::float8,
                COALESCE(max(max_exec_time),0)::float8
         FROM pg_stat_statements WHERE query LIKE $1",
    )
    .bind(pattern)
    .fetch_one(pool)
    .await?;
    Ok(json!({"calls":calls,"totalMs":total,"maxMs":max}))
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn percentile(values: &[f64], fraction: f64) -> f64 {
    values[((values.len() as f64 * fraction).ceil() as usize) - 1]
}

fn fixture_tree() -> BenchResult<Value> {
    let snapshots: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))?;
    Ok(serde_json::from_str(
        snapshots[0]["input"]
            .as_str()
            .ok_or("Missing fixture snapshot")?,
    )?)
}

fn shape_tree(baseline: &Value, units: usize) -> BenchResult<Value> {
    const REPLY_FANOUT: usize = 21;
    let mut snapshot = baseline.clone();
    let root_fen = snapshot["rootFen"]
        .as_str()
        .ok_or("Missing root position")?
        .to_owned();
    let mut nodes = serde_json::Map::new();
    let mut children = Vec::new();
    for (movement, count) in [
        ("e2e4", (units - 3) / REPLY_FANOUT),
        ("d2d4", (units - 3) % REPLY_FANOUT),
    ] {
        let fen = replay(&ReplayRequest {
            root_fen: root_fen.clone(),
            moves: vec![movement.into()],
        })
        .map_err(|error| format!("Synthetic move failed: {error:?}"))?
        .last_legal_fen;
        for _ in 0..count {
            let id = format!("n{}", children.len() + 1);
            let mut node = baseline["nodes"]["n1"].clone();
            node["nodeId"] = json!(id);
            node["move"] = json!(movement);
            node["strictFen"] = json!(fen);
            nodes.insert(id.clone(), node);
            children.push(id);
        }
    }
    let mut root = baseline["nodes"]["root"].clone();
    root["children"] = json!(children);
    nodes.insert("root".into(), root);
    snapshot["nodes"] = Value::Object(nodes);
    snapshot["positionId"] = json!("bench-position");
    snapshot["candidateIds"] = json!(children);
    snapshot["committedNodeId"] = json!(children[0]);
    Ok(snapshot)
}

#[derive(Clone, Copy)]
struct Fixture;

impl Evaluator for Fixture {
    async fn evaluate(
        &self,
        unit: &WorkAssignment,
        _: EvaluationContext<'_>,
        _: watch::Receiver<bool>,
    ) -> Result<UnitResult, EvaluationFailure> {
        unit.objective_request()?;
        let payload = unit.correlate(json!({
            "status":"COMPLETE","terminal":null,"error":null,
            "achieved":{"nodes":1000,"depth":2,"elapsedMs":1},
            "score":{"kind":"CP","cp":25,"perspective":"ROOT_SIDE","bound":"EXACT"}
        }));
        serde_json::from_value(payload)
            .map(UnitResult::Objective)
            .map_err(|_| EvaluationFailure)
    }
}

impl Assessor for Fixture {
    fn prepare(
        &self,
        exercise: &AuthoredExercise,
        _: &TrainingSnapshot,
        _: &str,
    ) -> Option<PreparedExercise> {
        let required_replies = [
            "a7a6", "a7a5", "b7b6", "b7b5", "c7c6", "c7c5", "d7d6", "d7d5", "e7e6", "e7e5", "f7f6",
            "f7f5", "g7g6", "g7g5", "h7h6", "h7h5", "b8c6", "b8a6", "g8f6", "g8h6",
        ]
        .into_iter()
        .map(|movement| RequiredReply {
            movement: movement.into(),
            parent_path: vec!["e2e4".into()],
        })
        .collect();
        Some(PreparedExercise {
            rubric_sha256: exercise.verification_sha256.clone(),
            required_replies,
            required_human_policy: None,
        })
    }

    async fn assess(
        &self,
        _: AssessmentContext,
        _: watch::Receiver<bool>,
    ) -> Result<RubricAssessment, EvaluationFailure> {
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
