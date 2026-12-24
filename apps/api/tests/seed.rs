//! Stockfish + PostgreSQL checks of curated-content seeding, 0048 verification scoping,
//! revision/withdrawal re-admission, and `items` CLI exit status.
use std::{fs, path::Path, process::Command, str::FromStr, time::Duration};

use chess2gm_api::{
    engine::manifest::VerifiedEngine,
    grading::{
        admit::{AdmissionCandidate, admit},
        item_file::{ImportOutcome, ItemDefinitionFile, import_item_file},
        seed::{SeedOptions, seed_items},
        verify::{
            EngineLine, RecordedTranscriptEngine, TranscriptAnalysis, VerificationVerdict,
            record_verification_and_run, reverify_validated_versions,
        },
    },
    storage::migrate,
};
use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};

const ITEMS: [&str; 3] = [
    "tactics/back-rank-mate/c2gm-own-0001.json",
    "tactics/knight-fork/c2gm-own-0006.json",
    "endgame/pawn-breakthrough/c2gm-own-0013.json",
];
const MANIFEST_1: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MANIFEST_2: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

async fn isolated_db(name: &str) -> PgPool {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let pool = PgPool::connect_with(PgConnectOptions::from_str(&url).unwrap().database(name))
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    pool
}

async fn drop_db(pool: PgPool, name: &str) {
    pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE {name} WITH (FORCE)")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

async fn counts(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM c2gm.exercise_versions),
                (SELECT count(*) FROM c2gm.key_verifications)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "Requires verified Stockfish and disposable PostgreSQL; see README.md"]
async fn real_stockfish_postgres_seed_admits_curated_items_once() {
    let engine =
        VerifiedEngine::open(Path::new(&std::env::var("CHESS2GM_ENGINE_PATH").unwrap())).unwrap();
    let pool = isolated_db("stockfish_seed").await;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/items");
    let mut items: Vec<ItemDefinitionFile> = ITEMS
        .iter()
        .map(|relative| {
            ItemDefinitionFile::parse_json_str(&fs::read_to_string(root.join(relative)).unwrap())
                .unwrap()
        })
        .collect();
    let options = SeedOptions {
        min_depth: 20,
        default_margin_cp: 100,
        timeout: Duration::from_secs(120),
    };

    let first = seed_items(&pool, Some(&engine), &items, &options)
        .await
        .unwrap();
    for report in &first {
        assert_eq!(report.status, "ADMITTED", "{report:?}");
        assert_eq!(report.reason.as_deref(), Some("ENGINE_ONLY"));
    }
    let after_first = counts(&pool).await;
    assert_eq!(after_first, (6, 3));

    let second = seed_items(&pool, Some(&engine), &items, &options)
        .await
        .unwrap();
    assert!(second.iter().all(|report| report.status == "CURRENT"));
    for (a, b) in first.iter().zip(&second) {
        assert_eq!(a.exercise_version_id, b.exercise_version_id);
    }
    assert_eq!(counts(&pool).await, after_first);

    items[0].explanation = "The rook mates on the back rank.".into();
    let edited = seed_items(&pool, Some(&engine), &items[..1], &options)
        .await
        .unwrap();
    assert_eq!(edited[0].status, "ADMITTED");
    assert_ne!(edited[0].exercise_version_id, first[0].exercise_version_id);
    assert_eq!(counts(&pool).await, (8, 4));
    let earlier: String = sqlx::query_scalar(
        "SELECT status FROM c2gm.exercise_versions WHERE exercise_version_id = $1",
    )
    .bind(first[0].exercise_version_id.as_deref().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(earlier, "VALIDATED", "earlier versions stay immutable");

    drop_db(pool, "stockfish_seed").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn seed_refuses_staged_key_truth_items_before_import() {
    let pool = isolated_db("seed_staged_guard").await;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/items");
    let mut item =
        ItemDefinitionFile::parse_json_str(&fs::read_to_string(root.join(ITEMS[0])).unwrap())
            .unwrap();
    item.default_review_policy = chess2gm_contracts::exercise::ReviewPolicy::Staged;
    let options = SeedOptions {
        min_depth: 20,
        default_margin_cp: 100,
        timeout: Duration::from_secs(5),
    };
    let reports = seed_items(&pool, None, &[item], &options).await.unwrap();
    assert_eq!(reports[0].status, "NOT_ADMITTED");
    assert_eq!(
        reports[0].reason.as_deref(),
        Some("STAGED_NEEDS_AUTHORED_RUBRIC")
    );
    assert_eq!(counts(&pool).await, (0, 0));

    drop_db(pool, "seed_staged_guard").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn verification_scope_allows_inconclusive_retry_and_distinct_depth_margin() {
    let pool = isolated_db("seed_0048_scope").await;
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}')",
    )
    .bind(MANIFEST_1)
    .execute(&pool)
    .await
    .unwrap();

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/items");
    let item =
        ItemDefinitionFile::parse_json_str(&fs::read_to_string(root.join(ITEMS[0])).unwrap())
            .unwrap();
    let ImportOutcome::InsertedDraft {
        exercise_version_id,
        ..
    } = import_item_file(&pool, &item).await.unwrap()
    else {
        panic!("expected draft");
    };

    // 1. INCONCLUSIVE row at (12, 100) must NOT block a subsequent PASS retry at (12, 100).
    let inc_engine = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 8,
            lines: vec![EngineLine {
                uci: "d1d8".into(),
                centipawns: None,
                mate_in: Some(1),
            }],
        }),
    };
    let r1 = record_verification_and_run(
        &pool,
        &inc_engine,
        &item,
        &exercise_version_id,
        MANIFEST_1,
        12,
        100,
    )
    .await
    .unwrap();
    assert_eq!(r1.result, VerificationVerdict::Inconclusive);

    let pass_engine = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 20,
            lines: vec![
                EngineLine {
                    uci: "d1d8".into(),
                    centipawns: None,
                    mate_in: Some(1),
                },
                EngineLine {
                    uci: "g1f1".into(),
                    centipawns: Some(0),
                    mate_in: None,
                },
            ],
        }),
    };
    let r2 = record_verification_and_run(
        &pool,
        &pass_engine,
        &item,
        &exercise_version_id,
        MANIFEST_1,
        12,
        100,
    )
    .await
    .unwrap();
    assert_eq!(r2.result, VerificationVerdict::Pass);
    assert_ne!(r2.verification_id, r1.verification_id);

    // 2. Prior PASS at (12, 100) must NOT satisfy a stricter request at (20, 50).
    let r3 = record_verification_and_run(
        &pool,
        &pass_engine,
        &item,
        &exercise_version_id,
        MANIFEST_1,
        20,
        50,
    )
    .await
    .unwrap();
    assert_eq!(r3.result, VerificationVerdict::Pass);
    assert_ne!(r3.verification_id, r2.verification_id);

    let total_rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.key_verifications WHERE exercise_version_id = $1",
    )
    .bind(&exercise_version_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(total_rows, 3);

    drop_db(pool, "seed_0048_scope").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn seed_revision_cycle_withdrawal_and_refusal_guard_work_correctly() {
    let pool = isolated_db("seed_revision_cycle").await;
    for manifest in [MANIFEST_1, MANIFEST_2] {
        sqlx::query(
            "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}')",
        )
        .bind(manifest)
        .execute(&pool)
        .await
        .unwrap();
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/items");
    let item_a =
        ItemDefinitionFile::parse_json_str(&fs::read_to_string(root.join(ITEMS[0])).unwrap())
            .unwrap();
    let mut item_b = item_a.clone();
    item_b.explanation = "Temporary edited explanation B.".into();

    let pass_engine = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 20,
            lines: vec![
                EngineLine {
                    uci: "d1d8".into(),
                    centipawns: None,
                    mate_in: Some(1),
                },
                EngineLine {
                    uci: "g1f1".into(),
                    centipawns: Some(0),
                    mate_in: None,
                },
            ],
        }),
    };

    // Admit sha A -> v2 (VALIDATED)
    let ImportOutcome::InsertedDraft {
        exercise_version_id: a_v1,
        ..
    } = import_item_file(&pool, &item_a).await.unwrap()
    else {
        panic!("expected v1 draft");
    };
    record_verification_and_run(&pool, &pass_engine, &item_a, &a_v1, MANIFEST_1, 20, 100)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let adm_a = admit(
        &mut tx,
        AdmissionCandidate {
            item: &item_a,
            target_version_id: "c2gm-own-0001-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(adm_a.status, "VALIDATED");

    // Admit sha B -> v4 (VALIDATED)
    let ImportOutcome::InsertedDraft {
        exercise_version_id: b_v3,
        ..
    } = import_item_file(&pool, &item_b).await.unwrap()
    else {
        panic!("expected v3 draft");
    };
    record_verification_and_run(&pool, &pass_engine, &item_b, &b_v3, MANIFEST_1, 20, 100)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let adm_b = admit(
        &mut tx,
        AdmissionCandidate {
            item: &item_b,
            target_version_id: "c2gm-own-0001-v4",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(adm_b.status, "VALIDATED");

    // Revert back to sha A (A -> B -> A): seed must NOT treat this as ADMISSION_REFUSED_EARLIER.
    let options = SeedOptions {
        min_depth: 20,
        default_margin_cp: 100,
        timeout: Duration::from_secs(5),
    };
    let reverted = seed_items(&pool, None, std::slice::from_ref(&item_a), &options)
        .await
        .unwrap();
    assert_eq!(
        reverted[0].status, "IMPORTED_DRAFT",
        "reverted A -> B -> A must proceed past refusal guard: {:?}",
        reverted[0]
    );

    // Admit v6 VALIDATED, then withdraw via reverify_validated_versions (content_sha256 = NULL).
    let rev_ver = reverted[0].exercise_version_id.as_deref().unwrap();
    record_verification_and_run(&pool, &pass_engine, &item_a, rev_ver, MANIFEST_1, 20, 100)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let adm_a2 = admit(
        &mut tx,
        AdmissionCandidate {
            item: &item_a,
            target_version_id: "c2gm-own-0001-v6",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(adm_a2.status, "VALIDATED");

    let fail_engine = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 20,
            lines: vec![EngineLine {
                uci: "g1f1".into(),
                centipawns: Some(500),
                mate_in: None,
            }],
        }),
    };
    let (_, withdrawn) = reverify_validated_versions(&pool, &fail_engine, MANIFEST_2, 20, 100)
        .await
        .unwrap();
    assert_eq!(withdrawn, 1);

    // Re-importing item_a after withdrawal must proceed (not ADMISSION_REFUSED_EARLIER).
    let post_withdraw = seed_items(&pool, None, std::slice::from_ref(&item_a), &options)
        .await
        .unwrap();
    assert_eq!(post_withdraw[0].status, "IMPORTED_DRAFT");

    // Genuine consecutive same-SHA refused DRAFT (two DRAFT versions with identical content_sha256) stops.
    let mut refused_item = ItemDefinitionFile::parse_json_str(
        &fs::read_to_string(root.join("strategy/advantage-band/sample-keyed-band.json")).unwrap(),
    )
    .unwrap();
    refused_item.item_id = "c2gm-refused-check".into();
    refused_item.position.position_id = "c2gm-refused-check-pos".into();
    refused_item.readings = None;
    let ImportOutcome::InsertedDraft {
        exercise_version_id: refused_v1,
        ..
    } = import_item_file(&pool, &refused_item).await.unwrap()
    else {
        panic!("expected initial draft");
    };
    let band_pass_engine = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 20,
            lines: vec![EngineLine {
                uci: "d2d7".into(),
                centipawns: Some(900),
                mate_in: None,
            }],
        }),
    };
    record_verification_and_run(
        &pool,
        &band_pass_engine,
        &refused_item,
        &refused_v1,
        MANIFEST_1,
        20,
        100,
    )
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let refused = admit(
        &mut tx,
        AdmissionCandidate {
            item: &refused_item,
            target_version_id: "c2gm-refused-check-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(refused.status, "DRAFT");
    assert_eq!(refused.reason, Some("MISSING_INDEPENDENT_READING"));
    tx.commit().await.unwrap();

    let locked_out = seed_items(&pool, None, &[refused_item], &options)
        .await
        .unwrap();
    assert_eq!(locked_out[0].status, "NOT_ADMITTED");
    assert_eq!(
        locked_out[0].reason.as_deref(),
        Some("ADMISSION_REFUSED_EARLIER")
    );

    drop_db(pool, "seed_revision_cycle").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn items_binary_exits_nonzero_on_not_admitted_seed() {
    let pool = isolated_db("seed_cli_exit").await;
    let url = std::env::var("DATABASE_URL").unwrap();

    let tmp_dir = std::env::temp_dir().join(format!("c2gm-seed-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/items/tactics/back-rank-mate/c2gm-own-0001.json");
    let mut val: Value = serde_json::from_str(&fs::read_to_string(src).unwrap()).unwrap();
    val["defaultReviewPolicy"] = serde_json::json!("STAGED");
    fs::write(
        tmp_dir.join("staged-bad.json"),
        serde_json::to_string_pretty(&val).unwrap(),
    )
    .unwrap();

    let mut db_url = url::Url::parse(&url).unwrap();
    db_url.set_path("/seed_cli_exit");
    let output = Command::new(env!("CARGO_BIN_EXE_items"))
        .args(["seed", tmp_dir.to_str().unwrap()])
        .env("DATABASE_URL", db_url.as_str())
        .env_remove("CHESS2GM_ENGINE_PATH")
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&tmp_dir);
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["items"][0]["status"], "NOT_ADMITTED");

    drop_db(pool, "seed_cli_exit").await;
}
