//! Tests for `T-031-01..06`: item validation, idempotent import, transcript verification,
//! single `admit()` gate, DB pool separation trigger, and manifest reverification/withdrawal.
use std::{
    fs,
    path::{Path, PathBuf},
    str::FromStr,
};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    grading::{
        admit::{AdmissionCandidate, admit},
        floor::{FloorReportOptions, build_floor_report, default_manifest_sha256},
        item_file::{ImportOutcome, ItemDefinitionFile, import_item_file},
        verify::{
            EngineLine, RecordedTranscriptEngine, TranscriptAnalysis, VerificationVerdict,
            record_verification_and_run, reverify_validated_versions,
        },
    },
    router,
    storage::{Repository, StorageError, migrate},
};
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const MANIFEST_1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const MANIFEST_2: &str = "2222222222222222222222222222222222222222222222222222222222222222";

async fn isolated_db(name: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let db_name = format!("c2gm_{name}_{}", std::process::id());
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
    admin.close().await;

    let opts = PgConnectOptions::from_str(&url).unwrap().database(&db_name);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    (pool, db_name)
}

async fn drop_db(pool: PgPool, db_name: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            collect_rs(&p, out);
        } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

/// Static search rule from `T-031-03`: ONLY `src/grading/admit.rs` may insert a `VALIDATED` exercise version.
#[test]
fn static_only_admit_inserts_validated_exercise_versions() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel == "grading/admit.rs" {
            continue;
        }
        let body = fs::read_to_string(&file).unwrap();
        let has_insert_validated = body
            .split("INSERT INTO c2gm.exercise_versions")
            .skip(1)
            .any(|stmt| {
                let end = stmt.find(';').unwrap_or(stmt.len());
                stmt[..end].contains("'VALIDATED'")
            });
        assert!(
            !has_insert_validated,
            "{rel} inserts 'VALIDATED' into c2gm.exercise_versions; only grading/admit.rs may admit validated versions"
        );
    }
}

#[test]
fn checked_in_sample_items_validate_and_invalid_items_refuse() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/items");
    let samples = [
        root.join("tactics/knight-fork/sample-knight-fork.json"),
        root.join("calculation/zwischenzug/sample-accept-set.json"),
        root.join("strategy/advantage-band/sample-keyed-band.json"),
    ];
    for p in &samples {
        let raw = fs::read_to_string(p).unwrap();
        ItemDefinitionFile::parse_json_str(&raw).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    }

    // CLEARED without reference must refuse.
    let mut cleared_bad: Value =
        serde_json::from_str(&fs::read_to_string(&samples[2]).unwrap()).unwrap();
    cleared_bad["source"]["reference"] = Value::Null;
    assert_eq!(
        ItemDefinitionFile::parse_json_str(&cleared_bad.to_string()).unwrap_err(),
        "CLEARED_REQUIRES_REFERENCE"
    );

    // Illegal UCI move in key must refuse.
    let mut illegal_mv: Value =
        serde_json::from_str(&fs::read_to_string(&samples[0]).unwrap()).unwrap();
    illegal_mv["truth"]["move"] = json!("a1h8");
    assert_eq!(
        ItemDefinitionFile::parse_json_str(&illegal_mv.to_string()).unwrap_err(),
        "ILLEGAL_KEY_MOVE"
    );

    // Reason referenced in ACCEPT_SET but missing from prompt must refuse.
    let mut missing_reason: Value =
        serde_json::from_str(&fs::read_to_string(&samples[1]).unwrap()).unwrap();
    missing_reason["truth"]["members"][0]["reasonId"] = json!("nonexistent_reason");
    assert!(ItemDefinitionFile::parse_json_str(&missing_reason.to_string()).is_err());

    // Unsupported rights tag must refuse.
    let mut bad_rights: Value =
        serde_json::from_str(&fs::read_to_string(&samples[0]).unwrap()).unwrap();
    bad_rights["source"]["rightsTag"] = json!("BOOK_SCAN");
    assert!(ItemDefinitionFile::parse_json_str(&bad_rights.to_string()).is_err());
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn item_import_verify_admit_pool_guard_and_reverify_lifecycle() {
    let (pool, db_name) = isolated_db("items_t031").await;

    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"v\":1}'::jsonb),($2,'{\"v\":2}'::jsonb)")
        .bind(MANIFEST_1)
        .bind(MANIFEST_2)
        .execute(&pool)
        .await
        .unwrap();

    let items_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/items");
    let item_kf = ItemDefinitionFile::parse_json_str(
        &fs::read_to_string(items_dir.join("tactics/knight-fork/sample-knight-fork.json")).unwrap(),
    )
    .unwrap();
    let item_as = ItemDefinitionFile::parse_json_str(
        &fs::read_to_string(items_dir.join("calculation/zwischenzug/sample-accept-set.json"))
            .unwrap(),
    )
    .unwrap();
    let item_band = ItemDefinitionFile::parse_json_str(
        &fs::read_to_string(items_dir.join("strategy/advantage-band/sample-keyed-band.json"))
            .unwrap(),
    )
    .unwrap();

    // 1. Idempotent import (`DRAFT` first, replay is no-op, edited digest inserts v2 DRAFT).
    let out1 = import_item_file(&pool, &item_kf).await.unwrap();
    let ImportOutcome::InsertedDraft {
        exercise_version_id: kf_v1,
        version_number: 1,
        ..
    } = out1
    else {
        panic!("expected v1 draft");
    };
    assert!(matches!(
        import_item_file(&pool, &item_kf).await.unwrap(),
        ImportOutcome::Unchanged { .. }
    ));

    let mut kf_edited = item_kf.clone();
    kf_edited.explanation = "Updated fork explanation.".into();
    let out2 = import_item_file(&pool, &kf_edited).await.unwrap();
    let ImportOutcome::InsertedDraft {
        exercise_version_id: kf_v2,
        version_number: 2,
        ..
    } = out2
    else {
        panic!("expected v2 draft");
    };

    // Changed pool refused!
    let mut kf_wrong_pool = item_kf.clone();
    kf_wrong_pool.pool = chess2gm_contracts::exercise::ExercisePool::Benchmark;
    assert!(matches!(
        import_item_file(&pool, &kf_wrong_pool).await,
        Err(StorageError::Invalid("ITEM_POOL_IMMUTABLE"))
    ));

    // 2. Key verification: INCONCLUSIVE when depth not reached, FAIL when 2nd move too close, PASS cleanly!
    let inconclusive_eng = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 8,
            lines: vec![EngineLine {
                uci: "d5c7".into(),
                centipawns: Some(900),
                mate_in: None,
            }],
        }),
    };
    let res_inc = record_verification_and_run(
        &pool,
        &inconclusive_eng,
        &item_kf,
        &kf_v1,
        MANIFEST_1,
        12,
        100,
    )
    .await
    .unwrap();
    assert_eq!(res_inc.result, VerificationVerdict::Inconclusive);

    let ambig_eng = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![
                EngineLine {
                    uci: "d5c7".into(),
                    centipawns: Some(500),
                    mate_in: None,
                },
                EngineLine {
                    uci: "d5f6".into(),
                    centipawns: Some(460),
                    mate_in: None,
                },
            ],
        }),
    };
    // Run on manifest_2 since (kf_v1, MANIFEST_1) already recorded INCONCLUSIVE!
    let res_ambig =
        record_verification_and_run(&pool, &ambig_eng, &item_kf, &kf_v1, MANIFEST_2, 12, 100)
            .await
            .unwrap();
    assert_eq!(res_ambig.result, VerificationVerdict::Fail);
    assert!(res_ambig.details.to_string().contains("ACCEPT_SET"));

    // Verify kf_v2 cleanly as PASS under MANIFEST_1!
    let pass_kf_eng = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![
                EngineLine {
                    uci: "d5c7".into(),
                    centipawns: Some(950),
                    mate_in: None,
                },
                EngineLine {
                    uci: "g1f1".into(),
                    centipawns: Some(-50),
                    mate_in: None,
                },
            ],
        }),
    };
    let res_pass =
        record_verification_and_run(&pool, &pass_kf_eng, &item_kf, &kf_v2, MANIFEST_1, 12, 100)
            .await
            .unwrap();
    assert_eq!(res_pass.result, VerificationVerdict::Pass);

    // 3. Admit gate (`T-031-03`):
    // - PREPARED_SOLUTION qualifies VALIDATED with ENGINE_ONLY.
    let mut tx = pool.begin().await.unwrap();
    let adm_kf = admit(
        &mut tx,
        AdmissionCandidate {
            item: &kf_edited,
            target_version_id: "kf-admitted-v3",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(adm_kf.status, "VALIDATED");
    assert_eq!(adm_kf.admission_route, Some("ENGINE_ONLY"));
    tx.commit().await.unwrap();

    // Mutating truth AFTER PASS verification without re-verifying must NOT admit VALIDATED (`latest_passing_verification_sha` guard).
    let mut kf_mutated_truth = kf_edited.clone();
    kf_mutated_truth.truth["move"] = json!("g1f1");
    let mut tx = pool.begin().await.unwrap();
    let adm_mutated = admit(
        &mut tx,
        AdmissionCandidate {
            item: &kf_mutated_truth,
            target_version_id: "kf-mutated-truth-v99",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(adm_mutated.status, "DRAFT");
    assert_eq!(adm_mutated.reason, Some("MISSING_PASSING_VERIFICATION"));
    tx.rollback().await.unwrap();

    // - ACCEPT_SET with PASS verification but NO readings stays DRAFT!
    let ImportOutcome::InsertedDraft {
        exercise_version_id: as_v1,
        ..
    } = import_item_file(&pool, &item_as).await.unwrap()
    else {
        panic!("expected as draft");
    };
    let pass_as_eng = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![
                EngineLine {
                    uci: "e2e4".into(),
                    centipawns: Some(30),
                    mate_in: None,
                },
                EngineLine {
                    uci: "d2d4".into(),
                    centipawns: Some(15),
                    mate_in: None,
                },
                EngineLine {
                    uci: "g2g4".into(),
                    centipawns: Some(-120),
                    mate_in: None,
                },
            ],
        }),
    };
    let res_as =
        record_verification_and_run(&pool, &pass_as_eng, &item_as, &as_v1, MANIFEST_1, 12, 50)
            .await
            .unwrap();
    assert_eq!(res_as.result, VerificationVerdict::Pass);

    let mut as_no_readings = item_as.clone();
    as_no_readings.readings = None;
    let mut tx = pool.begin().await.unwrap();
    let adm_as_no_r = admit(
        &mut tx,
        AdmissionCandidate {
            item: &as_no_readings,
            target_version_id: "as-no-readings-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(adm_as_no_r.status, "DRAFT");
    assert_eq!(adm_as_no_r.reason, Some("MISSING_INDEPENDENT_READING"));
    tx.commit().await.unwrap();

    // - ACCEPT_SET WITH SECOND_REVIEWER reading agreement becomes VALIDATED!
    let mut tx = pool.begin().await.unwrap();
    let adm_as_ok = admit(
        &mut tx,
        AdmissionCandidate {
            item: &item_as,
            target_version_id: "as-admitted-v3",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(adm_as_ok.status, "VALIDATED");
    assert_eq!(adm_as_ok.admission_route, Some("SECOND_REVIEWER"));
    tx.commit().await.unwrap();

    // - SELF_REKEY before min gap refuses cleanly!
    let ImportOutcome::InsertedDraft {
        exercise_version_id: band_v1,
        ..
    } = import_item_file(&pool, &item_band).await.unwrap()
    else {
        panic!("expected band draft");
    };
    let pass_band_eng = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![EngineLine {
                uci: "e2e7".into(),
                centipawns: Some(900),
                mate_in: None,
            }],
        }),
    };
    record_verification_and_run(
        &pool,
        &pass_band_eng,
        &item_band,
        &band_v1,
        MANIFEST_1,
        12,
        100,
    )
    .await
    .unwrap();
    let mut band_early = item_band.clone();
    band_early
        .readings
        .as_mut()
        .unwrap()
        .independent
        .as_mut()
        .unwrap()
        .rekey_date = Some("2026-11-03".into());
    let mut tx = pool.begin().await.unwrap();
    assert!(matches!(
        admit(
            &mut tx,
            AdmissionCandidate {
                item: &band_early,
                target_version_id: "band-early",
                caller_principal_id: None,
                repertoire_digest: None,
            }
        )
        .await,
        Err(StorageError::Invalid("EARLY_SELF_REKEY"))
    ));
    tx.rollback().await.unwrap();

    // 4. DB Pool separation guard (`T-031-04`): TRAINING position_key cannot enter BENCHMARK pool!
    let mut bench_conflict = item_kf.clone();
    bench_conflict.item_id = "bench-steal-kf".into();
    bench_conflict.pool = chess2gm_contracts::exercise::ExercisePool::Benchmark;
    bench_conflict.position.position_id = "bench-steal-kf-pos".into();
    assert!(matches!(
        import_item_file(&pool, &bench_conflict).await,
        Err(StorageError::Invalid("POOL_POSITION_CONFLICT"))
    ));

    // Also test BENCHMARK item via POST /api/runs returns 404!
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_1)
        .unwrap();
    let guest = repo.create_guest(7).await.unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        audit_engine_verified: true,
        ..AppState::default()
    });
    let mut bench_clean = item_kf.clone();
    bench_clean.item_id = "bench-only-01".into();
    bench_clean.pool = chess2gm_contracts::exercise::ExercisePool::Benchmark;
    bench_clean.position.position_id = "bench-only-01-pos".into();
    bench_clean.position.root_fen = "4k3/8/8/8/8/8/3R4/4K3 w - - 0 1".into();
    bench_clean.position.history.start_fen = bench_clean.position.root_fen.clone();
    bench_clean.truth["move"] = json!("d2d7");
    import_item_file(&pool, &bench_clean).await.unwrap();
    let st_bench_http = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/runs")
                .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "commandKey": "try-bench-item",
                        "positionId": "bench-only-01-pos",
                        "exerciseVersionId": null,
                        "mode": "STANDARD",
                        "drill": "NEXT_MOVE",
                        "linkedRunId": null
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap()
        .status();
    assert_eq!(st_bench_http, StatusCode::NOT_FOUND);

    // 5. Manifest re-verification (`T-031-06`): new manifest fails -> withdraws to DRAFT -> old validated version returns 409 ITEM_VERSION_NOT_CURRENT!
    let failing_eng = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![EngineLine {
                uci: "g1f1".into(),
                centipawns: Some(400),
                mate_in: None,
            }],
        }),
    };
    let (passed, withdrawn) = reverify_validated_versions(&pool, &failing_eng, MANIFEST_2, 12, 100)
        .await
        .unwrap();
    assert_eq!(passed, 0);
    assert_eq!(withdrawn, 2);

    // Resuming reverify is idempotent no-op!
    let (p2, w2) = reverify_validated_versions(&pool, &failing_eng, MANIFEST_2, 12, 100)
        .await
        .unwrap();
    assert_eq!((p2, w2), (0, 0));

    // Old validated version `kf-admitted-v3` now returns 409 ITEM_VERSION_NOT_CURRENT!
    let start_stale_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/runs")
                .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "commandKey": "start-withdrawn-ver",
                        "positionId": item_kf.position.position_id,
                        "exerciseVersionId": "kf-admitted-v3",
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
    assert_eq!(start_stale_resp.status(), StatusCode::CONFLICT);
    let err_bytes = start_stale_resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let err_json: Value = serde_json::from_slice(&err_bytes).unwrap();
    assert_eq!(err_json["error"]["code"], "ITEM_VERSION_NOT_CURRENT");

    drop_db(pool, &db_name).await;
}

const FLOOR_SKILLS: [&str; 6] = [
    "TACTICS",
    "CALCULATION",
    "POSITIONAL",
    "STRATEGY",
    "ENDGAME",
    "OPENING",
];

fn unique_fen(idx: usize, black: bool) -> String {
    // Distinct legal K+Q+P vs K positions (ranks 2..=6, files a..=h -> 40 non-checking positions).
    let file = (idx % 8) as u8;
    let rank_idx = (idx / 8) % 5; // ranks 2..=6
    let pawn_rank = 2 + rank_idx;
    let side = if black { "b" } else { "w" };
    let mut rows = Vec::with_capacity(8);
    for r in (1..=8).rev() {
        if r == 8 {
            rows.push("7k".to_owned());
        } else if r == 1 {
            rows.push("6QK".to_owned());
        } else if r == pawn_rank {
            let mut s = String::new();
            if file > 0 {
                s.push(char::from(b'0' + file));
            }
            s.push('P');
            let rest = 7 - file;
            if rest > 0 {
                s.push(char::from(b'0' + rest));
            }
            rows.push(s);
        } else {
            rows.push("8".to_owned());
        }
    }
    format!("{} {side} - - 0 1", rows.join("/"))
}

fn bench_fen(idx: usize, black: bool) -> String {
    // Distinct legal K+R+P vs K positions so benchmark keys never overlap training/teaching K+Q+P.
    let file = (idx % 8) as u8;
    let rank_idx = (idx / 8) % 5;
    let pawn_rank = 2 + rank_idx;
    let side = if black { "b" } else { "w" };
    let mut rows = Vec::with_capacity(8);
    for r in (1..=8).rev() {
        if r == 8 {
            rows.push("7k".to_owned());
        } else if r == 1 {
            rows.push("6RK".to_owned());
        } else if r == pawn_rank {
            let mut s = String::new();
            if file > 0 {
                s.push(char::from(b'0' + file));
            }
            s.push('P');
            let rest = 7 - file;
            if rest > 0 {
                s.push(char::from(b'0' + rest));
            }
            rows.push(s);
        } else {
            rows.push("8".to_owned());
        }
    }
    format!("{} {side} - - 0 1", rows.join("/"))
}

fn teaching_fen(idx: usize) -> String {
    // Distinct legal K+B+P vs K positions for teaching boards.
    let file = (idx % 8) as u8;
    let rank_idx = (idx / 8) % 5;
    let pawn_rank = 2 + rank_idx;
    let mut rows = Vec::with_capacity(8);
    for r in (1..=8).rev() {
        if r == 8 {
            rows.push("7k".to_owned());
        } else if r == 1 {
            rows.push("6BK".to_owned());
        } else if r == pawn_rank {
            let mut s = String::new();
            if file > 0 {
                s.push(char::from(b'0' + file));
            }
            s.push('P');
            let rest = 7 - file;
            if rest > 0 {
                s.push(char::from(b'0' + rest));
            }
            rows.push(s);
        } else {
            rows.push("8".to_owned());
        }
    }
    format!("{} w - - 0 1", rows.join("/"))
}

#[allow(clippy::too_many_arguments)]
async fn insert_floor_item(
    pool: &PgPool,
    item_id: &str,
    ev_id: &str,
    pool_name: &str,
    skill: &str,
    theme: &str,
    depth: &str,
    fen: &str,
    manifest_sha: &str,
    kv_depth: i32,
    required_depth: i32,
    version_number: i64,
    status: &str,
) {
    let pos_id = format!("pos-{item_id}");
    let pkey = position_key(fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', $4) ON CONFLICT DO NOTHING",
    )
    .bind(&pos_id)
    .bind(fen)
    .bind(json!({"startFen": fen, "moves": [], "completeness": "COMPLETE"}))
    .bind(&pkey)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, source, rights_tag)
         VALUES($1, $2, '{\"sourceId\":\"floor\"}'::jsonb, 'SYNTHETIC') ON CONFLICT DO NOTHING",
    )
    .bind(item_id)
    .bind(pool_name)
    .execute(pool)
    .await
    .unwrap();
    let truth = json!({
        "kind": "PREPARED_SOLUTION",
        "move": "g1f1",
        "keyReply": null,
        "verification": {
            "verificationId": format!("kv-{ev_id}"),
            "manifestSha256": manifest_sha,
            "depth": required_depth,
            "marginCp": 100,
            "readings": []
        },
        "explanation": "Floor fixture."
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt, admission_route
         ) VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'PREPARED_SOLUTION', 'IMMEDIATE', 'SINGLE', 'ONE_PLY', 2, 'SAME_THEME', false, 'NEXT_MOVE', '{\"question\":null,\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb, 'ENGINE_ONLY')",
    )
    .bind(ev_id)
    .bind(&pos_id)
    .bind(truth)
    .bind(status)
    .bind(manifest_sha)
    .bind(item_id)
    .bind(version_number)
    .bind(skill)
    .bind(theme)
    .bind(depth)
    .execute(pool)
    .await
    .unwrap();
    if status == "VALIDATED" && kv_depth > 0 {
        sqlx::query(
            "INSERT INTO c2gm.key_verifications(
               verification_id, exercise_version_id, manifest_sha256, depth, margin_cp, readings, result, details
             ) VALUES($1, $2, $3, $4, 100, '[]'::jsonb, 'PASS', '{}'::jsonb)",
        )
        .bind(format!("kv-{ev_id}"))
        .bind(ev_id)
        .bind(manifest_sha)
        .bind(kv_depth)
        .execute(pool)
        .await
        .unwrap();
    }
}

async fn insert_floor_lesson(
    pool: &PgPool,
    lesson_id: &str,
    skill: &str,
    theme: &str,
    board_fen: &str,
    linked_ev: Option<&str>,
) {
    let lv_id = format!("{lesson_id}-v1");
    sqlx::query(
        "INSERT INTO c2gm.lessons(lesson_id, theme, skill, title, rights_tag)
         VALUES($1, $2, $3, $4, 'SYNTHETIC')",
    )
    .bind(lesson_id)
    .bind(theme)
    .bind(skill)
    .bind(format!("Lesson {theme}"))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.lesson_versions(lesson_version_id, lesson_id, version_number, status, content, content_sha256)
         VALUES($1, $2, 1, 'PUBLISHED', '{}'::jsonb, $3)",
    )
    .bind(&lv_id)
    .bind(lesson_id)
    .bind(MANIFEST_1)
    .execute(pool)
    .await
    .unwrap();
    let board_key = position_key(board_fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.lesson_positions(lesson_version_id, ordinal, position_key, role, exercise_version_id)
         VALUES($1, 0, $2, 'TEACHING_BOARD', NULL)",
    )
    .bind(&lv_id)
    .bind(&board_key)
    .execute(pool)
    .await
    .unwrap();
    if let Some(ev_id) = linked_ev {
        let pkey: String = sqlx::query_scalar(
            "SELECT p.position_key FROM c2gm.exercise_versions ev JOIN c2gm.positions p USING(position_id) WHERE ev.exercise_version_id = $1",
        )
        .bind(ev_id)
        .fetch_one(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.lesson_positions(lesson_version_id, ordinal, position_key, role, exercise_version_id)
             VALUES($1, 1, $2, 'PRACTICE_ITEM', $3)",
        )
        .bind(&lv_id)
        .bind(&pkey)
        .bind(ev_id)
        .execute(pool)
        .await
        .unwrap();
    }
}

async fn seed_passing_floor_db(pool: &PgPool, manifest_sha: &str) {
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}'::jsonb) ON CONFLICT DO NOTHING")
        .bind(manifest_sha)
        .execute(pool)
        .await
        .unwrap();
    for form_idx in 1..=2 {
        sqlx::query("INSERT INTO c2gm.benchmark_forms(form_id, form_family, skill_mix, difficulty_band) VALUES($1, 'floor-fam', '{}'::jsonb, 2)")
            .bind(format!("bm-form-{form_idx}"))
            .execute(pool)
            .await
            .unwrap();
    }

    let mut tr_idx = 0usize;
    let mut bm_idx = 0usize;
    let mut ord = 0i32;
    for (s_idx, &skill) in FLOOR_SKILLS.iter().enumerate() {
        ord += 1;
        let theme = format!("theme-{}", skill.to_lowercase());
        let mut first_ev = String::new();
        for i in 0..6 {
            let depth = if i == 0 { "DEEP_ANALYSIS" } else { "DECISION" };
            let is_black = i >= 3; // 3W / 3B balanced
            let item_id = format!("tr-{s_idx}-{i}");
            let ev_id = format!("{item_id}-v1");
            if i == 0 {
                first_ev = ev_id.clone();
            }
            insert_floor_item(
                pool,
                &item_id,
                &ev_id,
                "TRAINING",
                skill,
                &theme,
                depth,
                &unique_fen(tr_idx, is_black),
                manifest_sha,
                20,
                12,
                1,
                "VALIDATED",
            )
            .await;
            tr_idx += 1;
        }
        insert_floor_lesson(
            pool,
            &format!("les-{s_idx}"),
            skill,
            &theme,
            &teaching_fen(s_idx),
            Some(&first_ev),
        )
        .await;
        for form_idx in 1..=2 {
            let item_id = format!("bm-{s_idx}-{form_idx}");
            let ev_id = format!("{item_id}-v1");
            insert_floor_item(
                pool,
                &item_id,
                &ev_id,
                "BENCHMARK",
                skill,
                &theme,
                "DECISION",
                &bench_fen(bm_idx, form_idx == 2),
                manifest_sha,
                20,
                12,
                1,
                "VALIDATED",
            )
            .await;
            bm_idx += 1;
            sqlx::query("INSERT INTO c2gm.benchmark_form_items(form_id, item_id, exercise_version_id, ordinal) VALUES($1, $2, $3, $4)")
                .bind(format!("bm-form-{form_idx}"))
                .bind(&item_id)
                .bind(&ev_id)
                .bind(ord)
                .execute(pool)
                .await
                .unwrap();
        }
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn floor_report_passes_complete_curriculum_and_catches_all_false_pass_bugs() {
    let manifest_sha = default_manifest_sha256().unwrap();
    let opts = FloorReportOptions {
        min_training: 6,
        min_benchmark_forms: 2,
        min_themes_per_skill: 1,
        manifest_sha256: manifest_sha.clone(),
    };

    // 1. Passing baseline + CLI exit 0.
    let (pool, db_name) = isolated_db("floor_pass").await;
    seed_passing_floor_db(&pool, &manifest_sha).await;
    let pass_rep = build_floor_report(&pool, &opts).await.unwrap();
    assert!(pass_rep.overall_pass, "{pass_rep:#?}");
    assert_eq!(pass_rep.skills.len(), 6);
    assert!(pass_rep.global_integrity.pass);

    let mut db_url = url::Url::parse(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    db_url.set_path(&format!("/{db_name}"));
    let cli_ok = std::process::Command::new(env!("CARGO_BIN_EXE_items"))
        .args(["floor-report", "--json"])
        .env("DATABASE_URL", db_url.as_str())
        .output()
        .unwrap();
    assert_eq!(cli_ok.status.code(), Some(0));
    let cli_json: Value = serde_json::from_slice(&cli_ok.stdout).unwrap();
    assert_eq!(cli_json["overallPass"], true);

    // 2. Stale manifest / low-depth verification fails Assess + CLI exits 1.
    let wrong_manifest_opts = FloorReportOptions {
        manifest_sha256: MANIFEST_2.into(),
        ..opts.clone()
    };
    let stale_manifest_rep = build_floor_report(&pool, &wrong_manifest_opts)
        .await
        .unwrap();
    assert!(!stale_manifest_rep.overall_pass);
    assert!(!stale_manifest_rep.skills[0].themes[0].assess.pass);

    // Insert a newer low-depth requirement on item tr-0-0 (kv_depth=20, required_depth=24 -> wait: update via new v2).
    let pos_id_0: String =
        sqlx::query_scalar("SELECT position_id::text FROM c2gm.exercise_versions WHERE exercise_version_id = 'tr-0-0-v1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let truth_high_depth = json!({
        "kind": "PREPARED_SOLUTION",
        "move": "g1f1",
        "keyReply": null,
        "verification": {
            "verificationId": "kv-tr-0-0-v2",
            "manifestSha256": manifest_sha,
            "depth": 24,
            "marginCp": 100,
            "readings": []
        },
        "explanation": "Higher depth required."
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt, admission_route
         ) VALUES('tr-0-0-v2', $1, $2, 'VALIDATED', $3, 'tr-0-0', 2, 'TACTICS', 'theme-tactics', 'DEEP_ANALYSIS', 'PREPARED_SOLUTION', 'IMMEDIATE', 'SINGLE', 'ONE_PLY', 2, 'SAME_THEME', false, 'NEXT_MOVE', '{\"question\":null,\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb, 'ENGINE_ONLY')",
    )
    .bind(&pos_id_0)
    .bind(truth_high_depth)
    .bind(&manifest_sha)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.key_verifications(
           verification_id, exercise_version_id, manifest_sha256, depth, margin_cp, readings, result, details
         ) VALUES('kv-tr-0-0-v2', 'tr-0-0-v2', $1, 12, 100, '[]'::jsonb, 'PASS', '{}'::jsonb)",
    )
    .bind(&manifest_sha)
    .execute(&pool)
    .await
    .unwrap();

    // Now BOTH stale lesson link (les-0 still points to tr-0-0-v1!) AND low verification depth (12 < 24) fire!
    let bumped_rep = build_floor_report(&pool, &opts).await.unwrap();
    assert!(!bumped_rep.overall_pass);
    let tactics = &bumped_rep.skills[0].themes[0];
    assert!(!tactics.teach.pass);
    assert_eq!(tactics.teach.stale_links.len(), 1);
    assert_eq!(
        tactics.teach.stale_links[0].reason,
        "STALE_EXERCISE_VERSION"
    );
    assert!(!tactics.assess.pass);
    assert_eq!(tactics.assess.failures[0].reason, "LOW_VERIFICATION_DEPTH");

    let cli_fail = std::process::Command::new(env!("CARGO_BIN_EXE_items"))
        .args(["floor-report", "--json"])
        .env("DATABASE_URL", db_url.as_str())
        .output()
        .unwrap();
    assert_eq!(cli_fail.status.code(), Some(1));

    // Reject flag-like value passed to --manifest at CLI parse time (exit 2).
    let cli_bad_manifest = std::process::Command::new(env!("CARGO_BIN_EXE_items"))
        .args(["floor-report", "--manifest", "--json"])
        .env("DATABASE_URL", db_url.as_str())
        .output()
        .unwrap();
    assert_eq!(cli_bad_manifest.status.code(), Some(2));
    drop_db(pool, &db_name).await;

    // 2b. Historic-PASS -> newer-FAIL must not mask failures on TRAINING or BENCHMARK items.
    let (pool, db_name) = isolated_db("floor_latest_kv").await;
    seed_passing_floor_db(&pool, &manifest_sha).await;
    // Insert newer FAIL rows with strictly later created_at (key_verifications is append-only).
    sqlx::query(
        "INSERT INTO c2gm.key_verifications(
           verification_id, exercise_version_id, manifest_sha256, depth, margin_cp, readings, result, details, created_at
         ) VALUES
           ('kv-tr-0-0-fail', 'tr-0-0-v1', $1, 24, 100, '[]'::jsonb, 'FAIL', '{}'::jsonb, clock_timestamp() + interval '1 minute'),
           ('kv-bm-2-1-fail', 'bm-2-1-v1', $1, 24, 100, '[]'::jsonb, 'FAIL', '{}'::jsonb, clock_timestamp() + interval '1 minute')",
    )
    .bind(&manifest_sha)
    .execute(&pool)
    .await
    .unwrap();
    let masked_rep = build_floor_report(&pool, &opts).await.unwrap();
    assert!(!masked_rep.overall_pass);
    let tactics_masked = &masked_rep.skills[0].themes[0];
    assert!(!tactics_masked.assess.pass);
    assert_eq!(
        tactics_masked.assess.failures[0].reason,
        "LATEST_VERIFICATION_FAILED"
    );
    let positional_masked = masked_rep
        .skills
        .iter()
        .find(|s| s.skill == "POSITIONAL")
        .unwrap();
    assert!(!positional_masked.themes[0].transfer.pass);
    assert_eq!(
        positional_masked.themes[0]
            .transfer
            .servable_benchmark_forms,
        1
    );
    drop_db(pool, &db_name).await;

    // 3. Missing skill (no OPENING data), zero-link lesson (CALCULATION), single benchmark form (ENDGAME),
    //    and side-to-move imbalance (STRATEGY: 5W/1B).
    let (pool, db_name) = isolated_db("floor_modes").await;
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}'::jsonb)",
    )
    .bind(&manifest_sha)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO c2gm.benchmark_forms(form_id, form_family, skill_mix, difficulty_band) VALUES('only-one', 'f', '{}'::jsonb, 2)")
        .execute(&pool)
        .await
        .unwrap();

    // Zero-link lesson on CALCULATION.
    for i in 0..6 {
        let depth = if i == 0 { "DEEP_ANALYSIS" } else { "DECISION" };
        insert_floor_item(
            &pool,
            &format!("calc-{i}"),
            &format!("calc-{i}-v1"),
            "TRAINING",
            "CALCULATION",
            "calc-theme",
            depth,
            &unique_fen(i, i >= 3),
            &manifest_sha,
            20,
            12,
            1,
            "VALIDATED",
        )
        .await;
    }
    insert_floor_lesson(
        &pool,
        "les-calc-zero",
        "CALCULATION",
        "calc-theme",
        &teaching_fen(0),
        None,
    )
    .await;

    // Side-to-move imbalance on STRATEGY (5W / 1B).
    for i in 0..6 {
        let depth = if i == 0 { "DEEP_ANALYSIS" } else { "DECISION" };
        insert_floor_item(
            &pool,
            &format!("strat-{i}"),
            &format!("strat-{i}-v1"),
            "TRAINING",
            "STRATEGY",
            "strat-theme",
            depth,
            &unique_fen(6 + i, i == 5),
            &manifest_sha,
            20,
            12,
            1,
            "VALIDATED",
        )
        .await;
    }

    // Single benchmark form on ENDGAME.
    insert_floor_item(
        &pool,
        "end-bm-1",
        "end-bm-1-v1",
        "BENCHMARK",
        "ENDGAME",
        "end-theme",
        "DECISION",
        &bench_fen(0, false),
        &manifest_sha,
        20,
        12,
        1,
        "VALIDATED",
    )
    .await;
    sqlx::query("INSERT INTO c2gm.benchmark_form_items(form_id, item_id, exercise_version_id, ordinal) VALUES('only-one', 'end-bm-1', 'end-bm-1-v1', 1)")
        .execute(&pool)
        .await
        .unwrap();

    let rep = build_floor_report(&pool, &opts).await.unwrap();
    assert!(!rep.overall_pass);

    let calc = rep
        .skills
        .iter()
        .find(|s| s.skill == "CALCULATION")
        .unwrap();
    assert!(!calc.themes[0].teach.pass);
    assert!(
        calc.themes[0]
            .failure_reasons
            .contains(&"LESSON_MISSING_BOARDS_OR_MATCHING_PRACTICE_ITEM")
    );

    let strat = rep.skills.iter().find(|s| s.skill == "STRATEGY").unwrap();
    assert!(!strat.themes[0].practise.side_balance_ok);
    assert!(
        strat.themes[0]
            .failure_reasons
            .contains(&"SIDE_TO_MOVE_IMBALANCE")
    );

    let endgame = rep.skills.iter().find(|s| s.skill == "ENDGAME").unwrap();
    assert!(!endgame.themes[0].transfer.pass);
    assert_eq!(endgame.themes[0].transfer.servable_benchmark_forms, 1);

    let opening = rep.skills.iter().find(|s| s.skill == "OPENING").unwrap();
    assert!(!opening.pass);
    assert!(opening.failure_reasons.contains(&"MISSING_SKILL_THEMES"));

    drop_db(pool, &db_name).await;
}
