use std::{
    collections::BTreeSet,
    fs,
    num::NonZeroU32,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use chess2gm_api::{
    audit::{
        evaluator::UnavailableAuditAdapter,
        supervisor::{WorkerTiming, supervise},
    },
    engine::{manifest::VerifiedEngine, objective::ObjectiveEvaluator, uci::UciPool},
    storage::{Repository, migrate},
};
use chess2gm_contracts::ReplayRequest;
use chess2gm_domain::replay;
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::{
    sync::{Barrier, watch},
    task::JoinSet,
    time,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const INITIAL: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const ROOTS: [[&str; 2]; 8] = [
    ["e2e4", "e7e5"],
    ["d2d4", "d7d5"],
    ["c2c4", "e7e5"],
    ["b2b3", "d7d5"],
    ["g1f3", "g8f6"],
    ["b1c3", "b8c6"],
    ["f2f4", "d7d5"],
    ["g2g3", "g7g6"],
];
const WHITE: [&str; 20] = [
    "a2a3", "a2a4", "b2b3", "b2b4", "c2c3", "c2c4", "d2d3", "d2d4", "e2e3", "e2e4", "f2f3", "f2f4",
    "g2g3", "g2g4", "h2h3", "h2h4", "b1a3", "b1c3", "g1f3", "g1h3",
];
const BLACK: [&str; 20] = [
    "a7a6", "a7a5", "b7b6", "b7b5", "c7c6", "c7c5", "d7d6", "d7d5", "e7e6", "e7e5", "f7f6", "f7f5",
    "g7g6", "g7g5", "h7h6", "h7h5", "b8a6", "b8c6", "g8f6", "g8h6",
];

#[tokio::main]
async fn main() -> Result<()> {
    let url = std::env::var("CHESS2GM_ADMISSION_DATABASE_URL")?;
    if !url.ends_with("/chess2gm_admission") {
        return Err("Expected the disposable benchmark database".into());
    }
    let path =
        PathBuf::from(std::env::var_os("CHESS2GM_ENGINE_PATH").ok_or("Missing Stockfish path")?);
    let pool = PgPoolOptions::new()
        .max_connections(12)
        .connect(&url)
        .await?;
    let version: String = sqlx::query_scalar("SHOW server_version")
        .fetch_one(&pool)
        .await?;
    assert!(version.starts_with("18.6"));
    migrate(&pool).await?;
    let repo = Repository::new(pool.clone(), 4, 4, 64)?;
    let verified = VerifiedEngine::open(&path)
        .map_err(|error| format!("Engine verification failed: {error:?}"))?;
    assert!(repo.register_engine_manifest(&verified).await?);
    let settings = verified.descriptor().clone();
    let manifest = verified.manifest_sha256().to_owned();
    let mut cells = Vec::new();
    for nodes in [10, 40, 150] {
        for count in [
            NonZeroU32::MIN,
            NonZeroU32::new(4).ok_or("Invalid engine count")?,
        ] {
            sqlx::query("TRUNCATE c2gm.objective_cache")
                .execute(&pool)
                .await?;
            let verified = VerifiedEngine::open(&path)
                .map_err(|error| format!("Engine verification failed: {error:?}"))?;
            let engine = Arc::new(UciPool::new(verified, count).map_err(|error| error.code())?);
            let (shutdown, stop) = watch::channel(false);
            let supervisor = tokio::spawn(supervise(
                pool.clone(),
                count.get() as usize,
                WorkerTiming::default(),
                ObjectiveEvaluator::new(pool.clone(), engine.clone()),
                UnavailableAuditAdapter,
                stop,
            ));
            let measured = async {
                let cold = phase(
                    &pool,
                    &repo,
                    &manifest,
                    nodes,
                    count.get(),
                    "cold",
                    &ROOTS[..4],
                )
                .await?;
                let warm = phase(
                    &pool,
                    &repo,
                    &manifest,
                    nodes,
                    count.get(),
                    "warm",
                    &ROOTS[4..],
                )
                .await?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>((cold, warm))
            }
            .await;
            shutdown.send_replace(true);
            supervisor.await?;
            engine.shutdown().await;
            let (cold, warm) = measured?;
            cells
                .push(json!({"nodes":nodes,"engineProcesses":count.get(),"cold":cold,"warm":warm}));
            eprintln!(
                "Measured {nodes} nodes with {} engine process(es)",
                count.get()
            );
        }
    }
    println!(
        "{}",
        json!({
            "postgresVersion":version,"postgresMemoryLimitMiB":768,"apiBuild":"debug",
            "simultaneousSubmissions":4,"engineManifestSha256":manifest,"engineSettings":settings,"cells":cells,
        })
    );
    Ok(())
}

async fn phase(
    pool: &PgPool,
    repo: &Repository,
    manifest: &str,
    nodes: usize,
    engines: u32,
    label: &str,
    histories: &[[&str; 2]],
) -> Result<Value> {
    let mut inputs = Vec::new();
    for (index, history) in histories.iter().enumerate() {
        let id = format!("audit-capacity-{nodes}-{engines}-{label}-{index}");
        inputs.push(seed(pool, repo, &id, history, nodes).await?);
    }
    let resource_start = resources()?;
    let (stop, signal) = watch::channel(false);
    let monitor = tokio::spawn(resource_monitor(resource_start, signal));
    let start = Instant::now();
    let barrier = Arc::new(Barrier::new(inputs.len() + 1));
    let mut jobs = JoinSet::new();
    for (principal, id, snapshot) in inputs {
        let barrier = barrier.clone();
        let manifest = manifest.to_owned();
        let repo = repo.clone();
        let pool = pool.clone();
        jobs.spawn(async move {
            barrier.wait().await;
            let accepted = repo
                .accept_submission(&principal, &id, &id, &manifest, &snapshot)
                .await?;
            let acceptance_ms = millis(start.elapsed());
            let result = observe(&pool, &accepted.job_id, nodes, start).await?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(json!({
                "acceptanceMs":acceptance_ms,"audit":result,
            }))
        });
    }
    barrier.wait().await;
    let outcomes = async {
        let mut outcomes = Vec::new();
        while let Some(result) = jobs.join_next().await {
            outcomes.push(result??);
        }
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(outcomes)
    }
    .await;
    stop.send_replace(true);
    let footprint = monitor.await??;
    let outcomes = outcomes?;
    Ok(json!({
        "wallMs":millis(start.elapsed()),
        "queueMs":percentiles(&outcomes,"queueMs"),
        "engineReportedMs":percentiles(&outcomes,"engineReportedMs"),
        "endToEndMs":percentiles(&outcomes,"endToEndMs"),
        "cpuTicks":footprint.cpu.saturating_sub(resource_start.cpu),
        "peakApiRssKiB":footprint.api_rss,
        "peakEngineRssKiB":footprint.engine_rss,
        "peakCombinedRssKiB":footprint.combined_rss,
        "jobs":outcomes,
    }))
}

async fn observe(pool: &PgPool, job: &str, nodes: usize, start: Instant) -> Result<Value> {
    let mut queue = None;
    time::timeout(Duration::from_secs(420), async {
        loop {
            let (state, age): (String, f64) = sqlx::query_as(
                "SELECT state,(extract(epoch FROM clock_timestamp()-created_at)*1000)::float8
                 FROM c2gm.audit_jobs WHERE job_id=$1",
            )
            .bind(job)
            .fetch_one(pool)
            .await?;
            match state.as_str() {
                "RUNNING" => {
                    queue.get_or_insert(age);
                }
                "PARTIAL" => break,
                "FAILED" | "COMPLETE" | "CANCELLED" => {
                    return Err(format!("Unexpected audit state {state}").into());
                }
                _ => {}
            }
            time::sleep(Duration::from_millis(30)).await;
        }
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    })
    .await??;
    let end_to_end = millis(start.elapsed());
    let (count, complete, partial, engine_time): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT count(*),count(*) FILTER (WHERE state='COMPLETE'),count(*) FILTER (WHERE state='PARTIAL'),
            COALESCE(sum((result->'achieved'->>'elapsedMs')::bigint),0)::bigint
         FROM c2gm.work_units WHERE job_id=$1 AND kind='ENTERED_NODE'",
    ).bind(job).fetch_one(pool).await?;
    assert_eq!(count as usize, nodes);
    assert_eq!(complete + partial, count);
    assert!(engine_time > 0);
    let work_wall_ms: f64 = sqlx::query_scalar(
        "SELECT (extract(epoch FROM a.created_at-j.plan_sealed_at)*1000)::float8
         FROM c2gm.audits a JOIN c2gm.audit_jobs j USING(job_id) WHERE a.job_id=$1",
    )
    .bind(job)
    .fetch_one(pool)
    .await?;
    Ok(json!({
        "queueMs":queue.ok_or("No running job sample")?,"endToEndMs":end_to_end,
        "engineReportedMs":engine_time,"workWallMs":work_wall_ms,
        "completedUnits":complete,"partialUnits":partial,
    }))
}

async fn seed(
    pool: &PgPool,
    repo: &Repository,
    key: &str,
    history: &[&str],
    nodes: usize,
) -> Result<(String, String, String)> {
    let root = reached(INITIAL, history).ok_or("Illegal benchmark setup")?;
    let history_doc = json!({"startFen":INITIAL,"moves":history,"completeness":"COMPLETE"});
    let principal = repo.create_guest(1).await?.principal_id;
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
        VALUES($1,$2,$3,'{}','SYNTHETIC')",
    )
    .bind(key)
    .bind(&root)
    .bind(&history_doc)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin)
        VALUES($1,$2,$1,'STANDARD','MIXED','FIRST_EXPOSURE')",
    )
    .bind(key)
    .bind(&principal)
    .execute(pool)
    .await?;
    Ok((
        principal,
        key.into(),
        snapshot(key, &root, history_doc, nodes)?.to_string(),
    ))
}

fn snapshot(key: &str, root: &str, history: Value, count: usize) -> Result<Value> {
    let mut nodes = serde_json::Map::new();
    let mut roots = Vec::new();
    let mut branches = Vec::new();
    for move_one in &WHITE {
        if nodes.len() + 1 >= count {
            break;
        }
        let Some(fen) = reached(root, &[*move_one]) else {
            continue;
        };
        let id = format!("n{}", nodes.len() + 1);
        nodes.insert(id.clone(), node(&id, "root", 1, move_one, &fen));
        roots.push(id.clone());
        branches.push((id, *move_one));
    }
    for (parent, move_one) in branches {
        let mut children = Vec::new();
        for reply in BLACK {
            if nodes.len() + 1 >= count {
                break;
            }
            let Some(fen) = reached(root, &[move_one, reply]) else {
                continue;
            };
            let id = format!("n{}", nodes.len() + 1);
            nodes.insert(id.clone(), node(&id, &parent, 2, reply, &fen));
            children.push(id);
        }
        nodes.get_mut(&parent).ok_or("Missing fixture parent")?["children"] = json!(children);
    }
    assert_eq!(nodes.len() + 1, count);
    let committed = roots.first().ok_or("Missing fixture candidate")?;
    nodes.insert("root".into(),json!({
        "nodeId":"root","parentId":null,"ply":0,"mode":"STANDARD","move":null,"declaredEval":null,
        "strictlyLegal":true,"strictFen":root,"firstCorruptionPly":null,"corruption":null,
        "children":roots,"enteredAtMs":0,"input":"ROOT",
    }));
    Ok(json!({
        "schemaVersion":"2.0.0","treeId":key,"runId":key,"positionId":key,"mode":"STANDARD",
        "lifecycle":"SUBMITTED","rootFen":root,"drill":"MIXED","history":history,
        "nodes":nodes,"candidateIds":roots,"committedNodeId":committed,"question":null,"elapsedMs":0,
    }))
}

fn node(id: &str, parent: &str, ply: u32, movement: &str, fen: &str) -> Value {
    json!({
        "nodeId":id,"parentId":parent,"ply":ply,"mode":"STANDARD","move":movement,"declaredEval":null,
        "strictlyLegal":true,"strictFen":fen,"firstCorruptionPly":null,"corruption":null,
        "children":[],"enteredAtMs":ply,"input":"DRAG",
    })
}

fn reached(root: &str, moves: &[&str]) -> Option<String> {
    let result = replay(&ReplayRequest {
        root_fen: root.into(),
        moves: moves.iter().map(|&movement| movement.into()).collect(),
    })
    .ok()?;
    result
        .first_illegal_ply
        .is_none()
        .then_some(result.last_legal_fen)
}

#[derive(Clone, Copy, Default)]
struct Resources {
    cpu: u64,
    api_rss: u64,
    engine_rss: u64,
    combined_rss: u64,
}

async fn resource_monitor(
    mut peak: Resources,
    mut stop: watch::Receiver<bool>,
) -> Result<Resources> {
    let mut timer = time::interval(Duration::from_millis(200));
    loop {
        let ending = tokio::select! {
            _ = timer.tick() => false,
            _ = stop.wait_for(|stop| *stop) => true,
        };
        let sample = resources()?;
        peak.cpu = sample.cpu;
        peak.api_rss = peak.api_rss.max(sample.api_rss);
        peak.engine_rss = peak.engine_rss.max(sample.engine_rss);
        peak.combined_rss = peak.combined_rss.max(sample.combined_rss);
        if ending {
            return Ok(peak);
        }
    }
}

fn resources() -> Result<Resources> {
    let (api_cpu, api_rss) = process_resources("self")?;
    let mut children = BTreeSet::new();
    for thread in fs::read_dir("/proc/self/task")? {
        let path = thread?.path().join("children");
        if let Ok(pids) = fs::read_to_string(path) {
            children.extend(pids.split_whitespace().map(str::to_owned));
        }
    }
    let nested = children
        .iter()
        .filter_map(|pid| process_resources(pid).ok())
        .fold((0, 0), |(ticks, rss), (cpu, mem)| (ticks + cpu, rss + mem));
    Ok(Resources {
        cpu: api_cpu + nested.0,
        api_rss,
        engine_rss: nested.1,
        combined_rss: api_rss + nested.1,
    })
}

fn process_resources(pid: &str) -> Result<(u64, u64)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
    let tail = stat.rsplit_once(") ").ok_or("Invalid proc stat")?.1;
    let ticks = tail
        .split_whitespace()
        .skip(11)
        .take(4)
        .try_fold(0, |sum, field| {
            field.parse::<u64>().map(|value| sum + value)
        })?;
    let status = fs::read_to_string(format!("/proc/{pid}/status"))?;
    let rss = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|line| line.split_whitespace().next())
        .ok_or("Missing VmRSS")?
        .parse()?;
    Ok((ticks, rss))
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn percentiles(outcomes: &[Value], name: &str) -> Value {
    let mut values: Vec<_> = outcomes
        .iter()
        .map(|entry| entry["audit"][name].as_f64().unwrap())
        .collect();
    values.sort_by(f64::total_cmp);
    let nearest = |quantile: f64| values[((values.len() as f64 * quantile).ceil() as usize) - 1];
    json!({"p50":nearest(0.50),"p95":nearest(0.95)})
}
