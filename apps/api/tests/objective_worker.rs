use chess2gm_api::storage::{Repository, migrate};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{net::SocketAddr, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    process::Command,
    time,
};

#[tokio::test]
#[ignore = "Requires verified Stockfish and disposable PostgreSQL; see README.md"]
async fn real_stockfish_postgres_commits_legal_units_and_never_dispatches_the_illegal_branch() {
    run_stockfish_api_fixture(false).await;
}

#[tokio::test]
#[ignore = "Requires verified Stockfish and disposable PostgreSQL; see README.md"]
async fn real_stockfish_postgres_finalizes_a_verified_authored_audit() {
    run_stockfish_api_fixture(true).await;
}

async fn run_stockfish_api_fixture(authored: bool) {
    let source_database = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&source_database).await.unwrap();
    let (name, create) = if authored {
        (
            "stockfish_api_authored",
            "CREATE DATABASE stockfish_api_authored",
        )
    } else {
        (
            "stockfish_api_fixture",
            "CREATE DATABASE stockfish_api_fixture",
        )
    };
    sqlx::query(create).execute(&admin).await.unwrap();
    admin.close().await;
    let (url, _) = source_database.rsplit_once('/').unwrap();
    let database_url = format!("{url}/{name}");
    let pool = PgPool::connect(&database_url).await.unwrap();
    migrate(&pool).await.unwrap();
    let guest = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .create_guest(1)
        .await
        .unwrap();
    let snapshot = strict_snapshot(authored);
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('engine-position',$1,$2,'{}','SYNTHETIC')",
    )
    .bind(snapshot["rootFen"].as_str().unwrap())
    .bind(&snapshot["history"])
    .execute(&pool)
    .await
    .unwrap();
    if authored {
        let rubric = json!({
            "rubricId":"engine-rubric","version":"1","positionId":"engine-position",
            "trainingSide":"w","goal":"MIXED","drawClaimPolicy":"OPTIMAL_CLAIM",
            "maxBasePoints":1,
            "items":[{
                "itemId":"observed-line","points":1,"required":true,
                "alternatives":[{"moves":["e2e4","e7e5"],"verificationDigest":"a".repeat(64)}],
                "transpositionPolicy":"EXACT_HISTORY","applicability":"ASSESSED"
            }],
            "source":{"sourceId":"synthetic","rights":"SYNTHETIC","locator":"engine integration fixture"},
            "assessmentScope":{
                "requiredCapabilities":["OBJECTIVE"],"requiredRuleIds":["COMMITTED_CANDIDATE_ACCEPTANCE"]
            }
        });
        sqlx::query(
            "INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,verification_sha256)
             VALUES('engine-exercise','engine-position',$1,'VALIDATED',$2)",
        ).bind(rubric).bind("b".repeat(64)).execute(&pool).await.unwrap();
    }
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,
         analysis_origin,purpose,review_policy,counts_toward_mastery)
         VALUES('engine-run',$1,'engine-position',$2,'STRICT_OTB','MIXED','FIRST_EXPOSURE',$3,$4,$5)",
    )
    .bind(&guest.principal_id)
    .bind(authored.then_some("engine-exercise"))
    .bind(authored.then_some("PRACTICE"))
    .bind(authored.then_some("STAGED"))
    .bind(authored.then_some(true))
    .execute(&pool)
    .await
    .unwrap();

    let reserve = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = reserve.local_addr().unwrap();
    drop(reserve);
    let mut api = Command::new(env!("CARGO_BIN_EXE_chess2gm-api"))
        .env("DATABASE_URL", &database_url)
        .env("CHESS2GM_BIND", address.to_string())
        .env("CHESS2GM_AUDIT_WORKERS", "1")
        .env("CHESS2GM_ENGINE_PROCESSES", "1")
        .env_remove("CHESS2GM_DEFAULT_MANIFEST_SHA256")
        .env_remove("CHESS2GM_DEV_INSECURE_COOKIE")
        .env_remove("CHESS2GM_FORCING_REPLY_MARGIN_CP")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let ready = time::timeout(Duration::from_secs(20), async {
        loop {
            if let Ok(response) = request(address, "GET /api/health/ready", "", "").await {
                break response;
            }
            time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .unwrap();
    assert!(ready.starts_with("HTTP/1.1 200"));
    assert!(
        ready
            .to_ascii_lowercase()
            .contains("x-chess2gm-audit-engine: verified")
    );

    let json = json!({
        "submissionId":"engine-attempt","idempotencyKey":"engine-command",
        "expectedPreviousSubmissionId":null,"snapshot":snapshot.to_string(),
    })
    .to_string();
    let submitted = request(
        address,
        "POST /api/runs/engine-run/submissions",
        &format!("Authorization: Bearer {}\r\n", guest.secret),
        &json,
    )
    .await
    .unwrap();
    assert!(submitted.starts_with("HTTP/1.1 202"), "{submitted}");
    let (_, body) = submitted.split_once("\r\n\r\n").unwrap();
    let body: Value = serde_json::from_str(body).unwrap();
    let job = body["jobId"].as_str().unwrap();
    let expected = if authored { "COMPLETE" } else { "PARTIAL" };
    time::timeout(Duration::from_secs(20), async {
        loop {
            let state: String =
                sqlx::query_scalar("SELECT state FROM c2gm.audit_jobs WHERE job_id=$1")
                    .bind(job)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            match state.as_str() {
                actual if actual == expected => break,
                "PARTIAL" | "FAILED" | "COMPLETE" | "CANCELLED" => {
                    let evidence: Value =
                        sqlx::query_scalar("SELECT evidence FROM c2gm.audits WHERE job_id=$1")
                            .bind(job)
                            .fetch_one(&pool)
                            .await
                            .unwrap();
                    panic!("Expected {expected}, got {state} {evidence}")
                }
                _ => time::sleep(Duration::from_millis(30)).await,
            }
        }
    })
    .await
    .unwrap();
    let progress = request(
        address,
        &format!("GET /api/jobs/{job}"),
        &format!("Authorization: Bearer {}\r\n", guest.secret),
        "",
    )
    .await
    .unwrap();
    assert!(progress.starts_with("HTTP/1.1 200"), "{progress}");
    let progress: Value = serde_json::from_str(progress.split_once("\r\n\r\n").unwrap().1).unwrap();
    for key in [
        "grade",
        "faults",
        "evidence",
        "familyResults",
        "decision",
        "justification",
    ] {
        assert!(progress.get(key).is_none(), "polling disclosed {key}");
    }
    let signalled = Command::new("kill")
        .arg("-TERM")
        .arg(api.id().unwrap().to_string())
        .status()
        .await
        .unwrap();
    assert!(signalled.success());
    assert!(
        time::timeout(Duration::from_secs(5), api.wait())
            .await
            .unwrap()
            .unwrap()
            .success()
    );

    let work: Vec<(String, String, Value)> = sqlx::query_as(
        "SELECT input->'descriptor'->>'nodeId',state,result FROM c2gm.work_units
         WHERE job_id=$1 AND kind='ENTERED_NODE' ORDER BY input->'descriptor'->>'nodeId'",
    )
    .bind(job)
    .fetch_all(&pool)
    .await
    .unwrap();
    let expected_nodes: &[&str] = if authored {
        &["n1", "n2", "root"]
    } else {
        &["n1", "root"]
    };
    assert_eq!(
        work.iter()
            .map(|(node, _, _)| node.as_str())
            .collect::<Vec<_>>(),
        expected_nodes
    );
    for (_, state, result) in work {
        assert_eq!(state, "COMPLETE");
        assert_eq!(result["score"]["kind"], "CP");
        assert_eq!(
            result["drawState"]["deadPositionAssessment"],
            "NOT_ASSESSED"
        );
    }
    let baselines: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.audit_baselines WHERE submission_id='engine-attempt'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(baselines, i64::from(authored));
    if authored {
        let (grade, faults, version): (Value, Value, String) = sqlx::query_as(
            "SELECT a.grade,a.faults,m.descriptor->>'rubricAssessmentVersion'
             FROM c2gm.audits a JOIN c2gm.evaluator_manifests m USING(manifest_sha256)
             WHERE a.job_id=$1",
        )
        .bind(job)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(grade["basePoints"], json!(1.0));
        assert_eq!(grade["coveredBranches"], json!(1));
        assert_eq!(faults, json!([]));
        assert_eq!(version, "1");
        let outcome: (String, String, bool) = sqlx::query_as(
            "SELECT o.decision,o.justification,o.audit_id=b.audit_id
             FROM c2gm.outcome_records o JOIN c2gm.audit_baselines b USING(submission_id)
             WHERE o.submission_id='engine-attempt'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(outcome, ("FULL".into(), "FULL".into(), true));
        let resolution: (String, bool) = sqlx::query_as(
            "SELECT r.outcome,r.initial_audit_id=b.audit_id AND r.final_audit_id=b.audit_id
             FROM c2gm.resolutions r JOIN c2gm.audit_baselines b ON b.submission_id=r.final_submission_id
             WHERE r.run_id='engine-run'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(resolution, ("INITIAL_SUCCESS".into(), true));
    }
}

fn strict_snapshot(authored: bool) -> Value {
    let samples: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut snapshot: Value = serde_json::from_str(samples[0]["input"].as_str().unwrap()).unwrap();
    snapshot["positionId"] = json!("engine-position");
    snapshot["runId"] = json!("engine-run");
    snapshot["mode"] = json!("STRICT_OTB");
    snapshot["nodes"]["root"]["mode"] = json!("STRICT_OTB");
    snapshot["nodes"]["n1"]["mode"] = json!("STRICT_OTB");
    let mut illegal = snapshot["nodes"]["n1"].clone();
    illegal["nodeId"] = json!("ghost");
    illegal["move"] = json!("e3e4");
    illegal["strictlyLegal"] = json!(false);
    illegal["strictFen"] = Value::Null;
    illegal["corruption"] = json!("GHOST_ORIGIN");
    illegal["firstCorruptionPly"] = json!(1);
    snapshot["nodes"]["ghost"] = illegal;
    snapshot["nodes"]["root"]["children"] = json!(["n1", "ghost"]);
    snapshot["candidateIds"] = json!(["n1", "ghost"]);
    if authored {
        let mut reply = snapshot["nodes"]["n1"].clone();
        reply["nodeId"] = json!("n2");
        reply["parentId"] = json!("n1");
        reply["ply"] = json!(2);
        reply["move"] = json!("e7e5");
        let replay = chess2gm_domain::replay(&chess2gm_contracts::ReplayRequest {
            root_fen: snapshot["rootFen"].as_str().unwrap().into(),
            moves: vec!["e2e4".into(), "e7e5".into()],
        })
        .unwrap();
        assert!(replay.first_illegal_ply.is_none());
        reply["strictFen"] = json!(replay.last_legal_fen);
        reply["enteredAtMs"] = json!(1_001);
        snapshot["nodes"]["n1"]["children"] = json!(["n2"]);
        snapshot["nodes"]["n2"] = reply;
    }
    snapshot
}

async fn request(
    address: SocketAddr,
    path: &str,
    headers: &str,
    body: &str,
) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(address).await?;
    stream.write_all(format!(
        "{path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{headers}\r\n{body}",
        body.len()
    ).as_bytes()).await?;
    let mut response = String::new();
    stream.read_to_string(&mut response).await?;
    Ok(response)
}
