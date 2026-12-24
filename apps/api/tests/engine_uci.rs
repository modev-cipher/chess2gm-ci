use chess2gm_api::engine::{
    manifest::VerifiedEngine,
    score::prepare_score,
    uci::{RawScoreKind, RawSearchStatus, UciError, UciPool},
};
use chess2gm_contracts::{
    Terminal,
    worker::{WorkerRequestV2, WorkerStatus},
};
use chess2gm_domain::{
    ReplayRequest, apply_move, has_single_legal_move, legal_moves, position_key, replay,
};
use serde_json::{Value, json};
use std::{collections::HashSet, num::NonZeroU32, path::PathBuf, time::Duration};
use tokio::{sync::watch, time};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

const CHECK_1_1_FENS: [(&str, &str); 20] = [
    ("opening-start", START),
    (
        "opening-ruy-lopez",
        "r1bqkbnr/1ppp1ppp/p1n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 4",
    ),
    (
        "sicilian-najdorf",
        "rnbqkb1r/1p3ppp/p2p1n2/4p3/3NP3/2N1B3/PPP2PPP/R2QKB1R w KQkq - 0 7",
    ),
    (
        "sicilian-dragon",
        "r1bq1rk1/pp2ppbp/2np1np1/8/3NP3/2N1BP2/PPPQ2PP/R3KB1R w KQ - 3 9",
    ),
    (
        "kings-indian-classical",
        "r1bq1rk1/ppp1npbp/3p2p1/3Pp3/2P1P3/2N2N2/PP2BPPP/R1BQ1RK1 b - - 2 8",
    ),
    (
        "kings-indian-samisch",
        "rnbq1rk1/ppp1ppbp/3p1np1/8/2PPP3/2N2P2/PP4PP/R1BQKBNR b KQ - 0 5",
    ),
    (
        "sharp-middlegame-fried-liver",
        "r1bqkb1r/ppp2Npp/2n5/3np3/2B5/8/PPPP1PPP/RNBQK2R b KQkq - 0 6",
    ),
    (
        "sharp-middlegame-legal-trap",
        "r2qkbnr/ppp2ppp/2np4/4N3/2B1P1b1/2N5/PPPP1PPP/R1BQK2R b KQkq - 0 5",
    ),
    (
        "quiet-positional-qgd",
        "r2q1rk1/pp1nbppp/2p1pn2/3p4/2PP4/2N2NP1/PP2PPBP/R1BQ1RK1 w - - 0 9",
    ),
    (
        "quiet-positional-caro-kann",
        "rn1qkbnr/pp2pppp/2p5/5b2/3PN3/8/PPP2PPP/R1BQKBNR w KQkq - 1 5",
    ),
    (
        "quiet-positional-english",
        "r2q1rk1/pp2ppbp/2np1np1/2p5/2P1P3/2NP2P1/PP3PBP/R1BQ1RK1 b - - 0 9",
    ),
    (
        "endgame-zugzwang-trebuchet",
        "8/8/8/2k1p3/2P1K3/8/8/8 w - - 0 1",
    ),
    (
        "endgame-zugzwang-opposition",
        "8/8/1p1k4/1Pp5/2P5/4K3/8/8 w - - 0 1",
    ),
    ("mate-in-2", "7k/8/5K2/8/8/8/8/6R1 w - - 0 1"),
    ("mate-in-3", "2b3k1/5p1p/5Bp1/8/8/8/1Q4PP/6K1 w - - 0 1"),
    (
        "single-legal-move-evasion",
        "6k1/5R2/6K1/8/8/8/8/8 b - - 0 1",
    ),
    (
        "promotion-tactic-saavedra",
        "8/8/1KP5/3r4/8/8/8/k7 w - - 0 1",
    ),
    ("rook-endgame-lucena", "4K3/4P3/8/8/8/2k5/r7/3R4 w - - 0 1"),
    (
        "opposite-colored-bishops",
        "8/2k2p2/1p3b2/pP6/P3B3/4K3/5P2/8 w - - 0 1",
    ),
    (
        "rook-endgame-philidor",
        "8/4k3/2r5/4p3/8/4K3/4P3/R7 b - - 0 1",
    ),
];

fn forced_mate_within(fen: &str, plies: u8) -> bool {
    if plies == 0 {
        return false;
    }
    let Ok(moves) = legal_moves(fen) else {
        return false;
    };
    for mv in moves {
        let Ok(next) = apply_move(fen, &mv) else {
            continue;
        };
        if next.terminal == Terminal::Checkmate {
            return true;
        }
        if next.terminal != Terminal::None || plies <= 2 {
            continue;
        }
        let Ok(replies) = legal_moves(&next.fen) else {
            continue;
        };
        if !replies.is_empty()
            && replies.iter().all(|reply| {
                apply_move(&next.fen, reply)
                    .is_ok_and(|after| forced_mate_within(&after.fen, plies - 2))
            })
        {
            return true;
        }
    }
    false
}

fn verified() -> VerifiedEngine {
    let path = std::env::var_os("CHESS2GM_ENGINE_PATH")
        .expect("CHESS2GM_ENGINE_PATH must name the approved Stockfish executable");
    VerifiedEngine::open(&PathBuf::from(path)).unwrap()
}

fn request(engine: &VerifiedEngine, fen: &str, history: &[&str], path: &[&str]) -> WorkerRequestV2 {
    let replay = |moves: Vec<String>| {
        replay(&ReplayRequest {
            root_fen: fen.into(),
            moves,
        })
        .unwrap()
        .last_legal_fen
    };
    let root = replay(history.iter().map(|&movement| movement.into()).collect());
    let target = replay(
        history
            .iter()
            .chain(path)
            .map(|&movement| movement.into())
            .collect(),
    );
    let payload: Value = json!({
        "schemaVersion":"2.0.0", "jobId":"uci-fixture","workUnitId":"uci-node","submissionId":"fixture",
        "coverageKey":"node", "inputSha256":"a".repeat(64),"workInputSha256":"b".repeat(64),
        "evaluatorManifestSha256":engine.manifest_sha256(),"leaseToken":1,
        "history":{"startFen":fen,"moves":history,"completeness":"COMPLETE"},
        "rootFen":root,"movesFromRoot":path,"fen":target,"budget":engine.descriptor()["budget"],
    });
    serde_json::from_value(payload).unwrap()
}

#[tokio::test]
#[ignore = "Requires approved Stockfish and NNUE; see README.md"]
async fn real_stockfish_finds_a_mate_in_two() {
    let engine = verified();
    let request = request(&engine, "7k/8/Q4K2/8/8/8/8/8 w - - 0 1", &[], &[]);
    let pool = UciPool::new(engine, NonZeroU32::MIN).unwrap();
    let (_hold, stop) = watch::channel(false);
    let result = pool.search(&request, stop).await.unwrap();
    assert_eq!(result.status, RawSearchStatus::Finished);
    assert!(matches!(
        result.best_move.as_deref(),
        Some("a6a7" | "a6b7" | "f6g6")
    ));
    let score = result.progress.score.unwrap();
    assert_eq!(score.kind, RawScoreKind::Mate);
    assert_eq!(score.value, 2);
    pool.shutdown().await;
}

#[tokio::test]
#[ignore = "Requires approved Stockfish and NNUE; see README.md"]
async fn real_stockfish_searches_a_quiet_position_with_history() {
    let engine = verified();
    let request = request(&engine, START, &["e2e4", "e7e5"], &["g1f3", "b8c6"]);
    let pool = UciPool::new(engine, NonZeroU32::MIN).unwrap();
    let (_hold, stop) = watch::channel(false);
    let result = pool.search(&request, stop.clone()).await.unwrap();
    assert_eq!(result.status, RawSearchStatus::Finished);
    assert!(result.best_move.is_some());
    assert_eq!(
        result.progress.score.unwrap().kind,
        RawScoreKind::Centipawns
    );
    assert!(result.progress.depth.is_some_and(|depth| depth > 0));
    assert!(result.progress.nodes.is_some_and(|nodes| nodes > 0));
    pool.shutdown().await;
    assert_eq!(
        pool.search(&request, stop).await.unwrap_err(),
        UciError::PoolClosed
    );
}

#[tokio::test]
#[ignore = "Requires approved Stockfish and NNUE; see README.md"]
async fn real_stockfish_cancellation_retires_the_child_and_can_search_again() {
    let engine = verified();
    let request = request(&engine, START, &[], &[]);
    let pool = UciPool::new(engine, NonZeroU32::MIN).unwrap();
    let (_warm_hold, warm_stop) = watch::channel(false);
    assert_eq!(
        pool.search(&request, warm_stop).await.unwrap().status,
        RawSearchStatus::Finished
    );

    let (cancel, stop) = watch::channel(false);
    let (interrupted, ()) = tokio::join!(pool.search(&request, stop), async {
        time::sleep(Duration::from_millis(10)).await;
        cancel.send_replace(true);
    });
    let interrupted = interrupted.unwrap();
    assert_eq!(interrupted.status, RawSearchStatus::Partial);
    assert_eq!(interrupted.best_move, None);
    let (_retry_hold, retry_stop) = watch::channel(false);
    assert_eq!(
        pool.search(&request, retry_stop).await.unwrap().status,
        RawSearchStatus::Finished
    );
    pool.shutdown().await;
}

#[test]
fn check_1_1_stress_fens_are_all_legal_and_distinct() {
    assert_eq!(CHECK_1_1_FENS.len(), 20);
    let mut seen_keys = HashSet::new();
    let mut seen_labels = HashSet::new();

    for (label, fen) in CHECK_1_1_FENS {
        assert!(seen_labels.insert(label), "duplicate FEN label: {label}");
        let replayed = replay(&ReplayRequest {
            root_fen: fen.into(),
            moves: Vec::new(),
        })
        .unwrap_or_else(|err| panic!("illegal FEN for {label} ({fen}): {err:?}"));
        assert!(
            replayed.first_illegal_ply.is_none(),
            "FEN for {label} reported illegal ply: {fen}"
        );
        assert_eq!(
            replayed.terminal,
            Terminal::None,
            "FEN for {label} must be non-terminal: {fen}"
        );
        let key = position_key(fen)
            .unwrap_or_else(|err| panic!("position_key failed for {label} ({fen}): {err:?}"));
        assert!(
            seen_keys.insert(key),
            "duplicate position key for {label}: {fen}"
        );

        match label {
            "single-legal-move-evasion" => {
                assert!(
                    has_single_legal_move(fen).unwrap(),
                    "expected single legal move for {label}: {fen}"
                );
            }
            "mate-in-2" => {
                assert!(
                    !forced_mate_within(fen, 1),
                    "expected mate-in-2 (not mate-in-1) for {fen}"
                );
                assert!(forced_mate_within(fen, 3), "expected mate-in-2 for {fen}");
            }
            "mate-in-3" => {
                assert!(
                    !forced_mate_within(fen, 3),
                    "expected mate-in-3 (not <= mate-in-2) for {fen}"
                );
                assert!(forced_mate_within(fen, 5), "expected mate-in-3 for {fen}");
            }
            _ => {}
        }
    }
}

#[tokio::test]
#[ignore = "Requires approved Stockfish and NNUE; see README.md"]
async fn real_stockfish_node_budget_completes_across_20_varied_fens() {
    let engine = verified();
    let requests: Vec<_> = CHECK_1_1_FENS
        .iter()
        .map(|&(label, fen)| {
            let req = request(&engine, fen, &[], &[]);
            assert_eq!(
                req.budget.nodes.get(),
                100_000,
                "expected engine.lock.json node budget of 100_000"
            );
            assert_eq!(
                req.budget.time_ms.get(),
                5_000,
                "expected engine.lock.json safety timeout of 5_000 ms"
            );
            (label, fen, req)
        })
        .collect();

    let pool = UciPool::configured(engine).unwrap();
    let (_hold, stop) = watch::channel(false);
    let mut failures = Vec::new();

    for (label, fen, req) in requests {
        let prepared = prepare_score(&req).unwrap();
        let raw = pool.search(&req, stop.clone()).await.unwrap();
        let raw_status = raw.status;
        let best_move = raw.best_move.clone();
        let progress = raw.progress;
        let evidence = prepared.finish(Some(raw)).unwrap();

        if evidence.result.status != WorkerStatus::Complete {
            failures.push(format!(
                "label={label} fen=\"{fen}\" status={:?} raw_status={raw_status:?} best_move={best_move:?} nodes={:?} depth={:?} elapsed_ms={:?} score={:?}",
                evidence.result.status,
                progress.nodes,
                progress.depth,
                progress.elapsed_ms,
                evidence.result.score,
            ));
        }
    }

    pool.shutdown().await;
    assert!(
        failures.is_empty(),
        "Check 1.1 node-budget completion failed for {}/{} FENs:\n{}",
        failures.len(),
        CHECK_1_1_FENS.len(),
        failures.join("\n")
    );
}
