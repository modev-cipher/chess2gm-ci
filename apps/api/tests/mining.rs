use std::collections::{BTreeMap, BTreeSet};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use chess2gm_api::{
    AppState, GuestConfig, HandoffCipher, TrustedProxies,
    billing::BillingConfig,
    erasure::{initiate_account_erasure, process_pending_erasures},
    export::{create_export_job, get_export_one_time},
    grading::verify::{EngineLine, TranscriptAnalysis, VerificationEngine},
    identity::sha256_hex,
    mining::{MiningConfig, positions::mine_game_positions},
    progression, router,
    storage::{Repository, StorageError, migrate},
};
use chess2gm_contracts::{ReplayRequest, views::ReceiptView};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgConnectOptions};
use std::str::FromStr;
use tower::ServiceExt;

const MANIFEST_1: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

async fn fresh_db() -> PgPool {
    let admin_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&admin_url).await.unwrap();
    sqlx::query("DROP DATABASE IF EXISTS mining_suite WITH (FORCE)")
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CREATE DATABASE mining_suite")
        .execute(&admin)
        .await
        .unwrap();
    let opts = PgConnectOptions::from_str(&admin_url)
        .unwrap()
        .database("mining_suite");
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    pool
}

async fn drop_db(pool: PgPool) {
    pool.close().await;
    let admin_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&admin_url).await.unwrap();
    sqlx::query("DROP DATABASE IF EXISTS mining_suite WITH (FORCE)")
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

async fn app_for(pool: &PgPool) -> axum::Router {
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let state = AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        guest: GuestConfig::default(),
        trusted_proxies: TrustedProxies::default(),
        handoff_cipher: HandoffCipher::default(),
        identity: None,
        billing: BillingConfig::default(),
        audit_engine_verified: false,
    };
    router(state)
}

struct MapTranscriptEngine {
    by_fen: BTreeMap<String, TranscriptAnalysis>,
}

impl VerificationEngine for MapTranscriptEngine {
    fn analyze(
        &self,
        root_fen: &str,
        _target_depth: u32,
        _multi_pv: usize,
    ) -> Result<TranscriptAnalysis, StorageError> {
        let key = position_key(root_fen).map_err(|_| StorageError::Invalid("BAD_FEN"))?;
        Ok(self
            .by_fen
            .get(&key)
            .cloned()
            .unwrap_or(TranscriptAnalysis {
                completed_depth: 8,
                lines: Vec::new(),
            }))
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn personal_mining_suitability_dedup_origin_reveal_and_erasure() {
    let pool = fresh_db().await;
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(MANIFEST_1)
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('mine-user-1','ACCOUNT'),('mine-user-2','ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES('acc-m1')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.account_principals(account_id,principal_id,role) VALUES('acc-m1','mine-user-1','PRIMARY')")
        .execute(&pool)
        .await
        .unwrap();
    let tok1 = format!("c2gm.guest.v1.{}", "1a".repeat(32));
    let tok2 = format!("c2gm.guest.v1.{}", "2b".repeat(32));
    sqlx::query(
        "INSERT INTO c2gm.credentials(credential_sha256,principal_id,expires_at)
         VALUES($1,'mine-user-1',clock_timestamp()+interval '1 hour'),
               ($2,'mine-user-2',clock_timestamp()+interval '1 hour')",
    )
    .bind(sha256_hex(&tok1))
    .bind(sha256_hex(&tok2))
    .execute(&pool)
    .await
    .unwrap();

    let root_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let moves: Vec<String> = vec![
        "e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6", "b5a4", "g8f6", "e1g1", "f8e7", "f1e1",
        "b7b5",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let rep = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: moves.clone(),
    })
    .unwrap();

    // Put ply 4 position into BENCHMARK pool so mining MUST skip it!
    let bench_fen = &rep.legal_fens[4];
    let bench_key = position_key(bench_fen).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key) VALUES('pos-b-coll',$1,$2,'{}','SYNTHETIC',$3)")
        .bind(bench_fen)
        .bind(json!({"startFen": root_fen, "moves": moves[..4], "completeness": "COMPLETE"}))
        .bind(&bench_key)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id,pool,source,rights_tag) VALUES('itm-b-coll','BENCHMARK','{\"sourceId\":\"bench\",\"rightsTag\":\"SYNTHETIC\",\"locator\":\"l\"}','SYNTHETIC')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(exercise_version_id,position_id,rubric,status,item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt)
         VALUES('ev-b-coll','pos-b-coll','{\"kind\":\"RUBRIC\"}','DRAFT','itm-b-coll',1,'TACTICS','fork','DECISION','RUBRIC','DEFERRED','SINGLE','TREE',2,'EXACT_POSITION',false,'MIXED','{\"question\":\"q\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}')",
    )
    .execute(&pool)
    .await
    .unwrap();

    // Seed evaluated personal game.
    let sg_id = "sg-mine-1";
    sqlx::query(
        "INSERT INTO c2gm.source_games(source_game_id,principal_id,platform,upstream_game_id,root_fen,moves,player_color,time_control,game_result,variant,content_sha256)
         VALUES($1,'mine-user-1','LICHESS','u-mine-1',$2,$3,'w','600+0','1-0','STANDARD',$4)",
    )
    .bind(sg_id)
    .bind(root_fen)
    .bind(json!(&moves))
    .bind("a".repeat(64))
    .execute(&pool)
    .await
    .unwrap();

    let cfg_ver = sha256_hex("cfg-mine-v1");
    for ply in 0..=moves.len() {
        let (cp, best) = match ply {
            0 => (20, None),
            1 => (20, None),
            2 => (120, Some("g1f3")), // MissedOpportunity: -> -100
            3 => (-100, None),
            4 => (-140, Some("f1b5")), // DefensiveResource (collides w/ benchmark -> skipped!)
            5 => (-130, None),
            6 => (240, Some("b5a4")), // CleanConversion
            7 => (235, None),
            8 => (-750, Some("e1g1")), // Already lost -> skipped
            9 => (-800, None),
            10 => (40, Some("f1e1")), // QuietImprovement
            11 => (60, None),
            _ => (60, None),
        };
        sqlx::query("INSERT INTO c2gm.game_move_evals(source_game_id,config_version,ply,eval) VALUES($1,$2,$3,$4)")
            .bind(sg_id)
            .bind(&cfg_ver)
            .bind(ply as i32)
            .bind(json!({
                "ply": ply,
                "centipawnsWhite": cp,
                "mateWhite": null,
                "bestUci": best
            }))
            .execute(&pool)
            .await
            .unwrap();
    }

    let mut transcripts = BTreeMap::new();
    // ply 2 -> single clear best move => PREPARED_SOLUTION VALIDATED
    transcripts.insert(
        position_key(&rep.legal_fens[2]).unwrap(),
        TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![
                EngineLine {
                    uci: moves[2].clone(),
                    centipawns: Some(250),
                    mate_in: None,
                },
                EngineLine {
                    uci: "a2a3".to_owned(),
                    centipawns: Some(40),
                    mate_in: None,
                },
            ],
        },
    );
    // ply 6 -> multiple close moves => ACCEPT_SET DRAFT (NOT_ASSESSED)
    transcripts.insert(
        position_key(&rep.legal_fens[6]).unwrap(),
        TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![
                EngineLine {
                    uci: moves[6].clone(),
                    centipawns: Some(240),
                    mate_in: None,
                },
                EngineLine {
                    uci: "b5c4".to_owned(),
                    centipawns: Some(220),
                    mate_in: None,
                },
            ],
        },
    );
    // ply 10 -> shallow inconclusive => PREPARED_SOLUTION DRAFT

    let engine = MapTranscriptEngine {
        by_fen: transcripts,
    };
    let mine_cfg = MiningConfig {
        max_per_game: 4,
        ..MiningConfig::default()
    };

    let first = mine_game_positions(
        &pool,
        &engine,
        "mine-user-1",
        sg_id,
        &cfg_ver,
        MANIFEST_1,
        &mine_cfg,
    )
    .await
    .unwrap();

    assert_eq!(
        first.skipped_benchmark, 1,
        "benchmark collision must be skipped"
    );
    assert_eq!(first.skipped_duplicate, 0);
    assert!(first.created.len() >= 2);
    assert!(!first.created.iter().any(|r| r.ply == 4 || r.ply == 8));

    let ply2_rec = first.created.iter().find(|r| r.ply == 2).unwrap();
    assert_eq!(ply2_rec.status, "VALIDATED");
    assert_eq!(ply2_rec.truth_source_type, "PREPARED_SOLUTION");

    let ply6_rec = first.created.iter().find(|r| r.ply == 6).unwrap();
    assert_eq!(ply6_rec.status, "DRAFT");
    assert_eq!(ply6_rec.truth_source_type, "ACCEPT_SET");

    // Re-scan is deduplicated cleanly.
    let rescan = mine_game_positions(
        &pool,
        &engine,
        "mine-user-1",
        sg_id,
        &cfg_ver,
        MANIFEST_1,
        &mine_cfg,
    )
    .await
    .unwrap();
    assert!(rescan.created.is_empty());
    assert!(rescan.skipped_duplicate >= first.created.len());

    // HTTP check: GET /api/personal returns strictly neutral headers; another principal cannot see them.
    let app = app_for(&pool).await;
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/personal")
                .header("Authorization", format!("Bearer {tok1}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let list = body["items"].as_array().unwrap();
    assert_eq!(list.len(), first.created.len());
    for entry in list {
        let obj = entry.as_object().unwrap();
        let keys: BTreeSet<&str> = obj.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            BTreeSet::from(["exerciseVersionId", "positionId", "createdAt", "attempted"])
        );
        assert_eq!(obj["attempted"], false);
    }

    let other_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/personal")
                .header("Authorization", format!("Bearer {tok2}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let other_body: Value =
        serde_json::from_slice(&other_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(other_body["items"].as_array().unwrap().is_empty());

    // Start run on ply 2 personal item -> server forces RETROSPECTIVE origin & review hides sourceGame until resolved.
    let start_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/runs")
                .header("Authorization", format!("Bearer {tok1}"))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    json!({
                        "commandKey": "cmd-mine-run-1",
                        "positionId": ply2_rec.position_id,
                        "exerciseVersionId": ply2_rec.exercise_version_id,
                        "mode": "STANDARD",
                        "drill": "NEXT_MOVE",
                        "linkedRunId": null
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(start_res.status(), StatusCode::CREATED);
    let start_json: Value =
        serde_json::from_slice(&start_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let run_id = start_json["runId"].as_str().unwrap().to_owned();
    assert!(start_json.get("sourceGame").is_none());

    let origin: String =
        sqlx::query_scalar("SELECT analysis_origin FROM c2gm.runs WHERE run_id = $1")
            .bind(&run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(origin, "RETROSPECTIVE");

    // Pre-resolution receipt is 404.
    let pre_rc = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/runs/{run_id}/receipt"))
                .header("Authorization", format!("Bearer {tok1}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pre_rc.status(), StatusCode::NOT_FOUND);

    // Resolve the run -> Receipt now exposes sourceGame { sourceGameId, ply } AND rebuild excludes RETROSPECTIVE from mastery!
    let snap = json!({
        "schemaVersion": "2.0.0",
        "treeId": "tr-m1",
        "runId": run_id,
        "positionId": ply2_rec.position_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": rep.legal_fens[2],
        "drill": "NEXT_MOVE",
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": "STANDARD",
                "move": null,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": rep.legal_fens[2],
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
                "move": moves[2],
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": rep.legal_fens[3],
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 500,
                "input": "DRAG"
            }
        },
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "elapsedMs": 500,
        "history": {
            "startFen": root_fen,
            "moves": moves[..2],
            "completeness": "COMPLETE"
        }
    });
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let accepted = repo
        .accept_submission(
            "mine-user-1",
            &run_id,
            "cmd-mine-sub-1",
            MANIFEST_1,
            &snap.to_string(),
        )
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let (job_id, token): (String, i64) =
        sqlx::query_as("SELECT job_id::text, lease_token FROM c2gm.claim_job('m-worker', 60)")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!(job_id, accepted.job_id);
    sqlx::query("UPDATE c2gm.work_units SET state='COMPLETE', result='{}'::jsonb, accepted_lease_token=$2 WHERE job_id=$1")
        .bind(&job_id)
        .bind(token)
        .execute(&mut *tx)
        .await
        .unwrap();
    let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1, 'm-worker', $2, $3)")
        .bind(&job_id)
        .bind(token)
        .bind("e".repeat(64))
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert!(sealed);
    let finished: bool = sqlx::query_scalar(
        "SELECT c2gm.finish_audit($1, 'm-worker', $2, 'aud-m1', 'COMPLETE', '[]'::jsonb, $3, $4)",
    )
    .bind(&job_id)
    .bind(token)
    .bind(json!({
        "rubricId": "mine-rubric",
        "rubricVersion": "1",
        "maxBasePoints": 2.0,
        "basePoints": 2.0,
        "bonusPoints": 0.0,
        "coveredBranches": 1,
        "totalBranches": 1
    }))
    .bind(json!({"coverage": {"required": ["main"], "assessed": ["main"]}}))
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(finished);
    sqlx::query(
        "INSERT INTO c2gm.outcome_records(submission_id,run_id,principal_id,audit_id,decision,truth_source_type,purpose,review_policy,counts_toward_mastery,exercise_version_id,settings_version_id,manifest_sha256,fault_families)
         VALUES($1,$2,'mine-user-1','aud-m1','FULL','PREPARED_SOLUTION','PRACTICE','DEFERRED',true,$3,'foundation-provisional-3',$4,'[]'::jsonb)",
    )
    .bind(&accepted.submission_id)
    .bind(&run_id)
    .bind(&ply2_rec.exercise_version_id)
    .bind(MANIFEST_1)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO c2gm.resolutions(run_id,initial_submission_id,initial_audit_id,final_submission_id,final_audit_id,outcome,verification_kind,challenge_ids) VALUES($1,$2,'aud-m1',$2,'aud-m1','INITIAL_SUCCESS','SUBMISSION','[]')")
        .bind(&run_id)
        .bind(&accepted.submission_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE c2gm.runs SET state='RESOLVED',revision=revision+1 WHERE run_id=$1")
        .bind(&run_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut ptx = pool.begin().await.unwrap();
    progression::rebuild(&mut ptx).await.unwrap();
    ptx.commit().await.unwrap();
    let mastery_rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.evidence_projection WHERE principal_id = 'mine-user-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        mastery_rows, 0,
        "RETROSPECTIVE personal run must NOT count toward mastery evidence"
    );

    let rc_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/runs/{run_id}/receipt"))
                .header("Authorization", format!("Bearer {tok1}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rc_res.status(), StatusCode::OK);
    let rc_bytes = rc_res.into_body().collect().await.unwrap().to_bytes();
    let receipt: ReceiptView = serde_json::from_slice(&rc_bytes).unwrap();
    receipt.validate().unwrap();
    let revealed = receipt
        .source_game
        .expect("sourceGame must appear post-resolution");
    assert_eq!(revealed.source_game_id, sg_id);
    assert_eq!(revealed.ply.get(), 2);

    // Export includes positionSources, erasure deletes mined items/positions/position_sources cleanly.
    let job = create_export_job(&pool, "ACCOUNT", "acc-m1", "mine-user-1")
        .await
        .unwrap();
    let downloaded = get_export_one_time(&pool, "ACCOUNT", "acc-m1", &job.export_id)
        .await
        .unwrap();
    let archive = downloaded.archive.unwrap();
    let ps_export = archive["records"]["positionSources"].as_array().unwrap();
    assert_eq!(ps_export.len(), first.created.len());

    initiate_account_erasure(&pool, "acc-m1").await.unwrap();
    while process_pending_erasures(&pool, 100).await.unwrap() > 0 {}
    let rem: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.position_sources WHERE principal_id = 'mine-user-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rem, 0);

    drop_db(pool).await;
}
