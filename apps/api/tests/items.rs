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
        item_file::{ImportOutcome, ItemDefinitionFile, import_item_file},
        verify::{
            EngineLine, RecordedTranscriptEngine, TranscriptAnalysis, VerificationVerdict,
            record_verification_and_run, reverify_validated_versions,
        },
    },
    router,
    storage::{Repository, StorageError, migrate},
};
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
