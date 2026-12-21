use chess2gm_contracts::worker::{WorkerRequestV2, WorkerStatus, accept_worker_result};
use chess2gm_domain::{ReplayRequest, replay};
use serde_json::{Value, json};

use super::{
    score::{ScoreError, prepare_score},
    uci::{RawSearch, RawSearchStatus, SearchProgress, apply_info},
};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const MATE: &str = "7k/8/Q4K2/8/8/8/8/8 w - - 0 1";

fn request(root: &str, moves: &[&str]) -> WorkerRequestV2 {
    let path: Vec<_> = moves.iter().map(|&movement| movement.to_owned()).collect();
    let target = replay(&ReplayRequest {
        root_fen: root.into(),
        moves: path.clone(),
    })
    .unwrap()
    .last_legal_fen;
    serde_json::from_value(json!({
        "schemaVersion":"2.0.0","jobId":"job","workUnitId":"unit","submissionId":"submit","coverageKey":"node",
        "inputSha256":"a".repeat(64),"workInputSha256":"b".repeat(64),"evaluatorManifestSha256":"c".repeat(64),
        "leaseToken":1,"history":{"startFen":root,"moves":[],"completeness":"COMPLETE"},
        "rootFen":root,"movesFromRoot":path,"fen":target,
        "budget":{"timeMs":500,"nodes":100000,"threads":1,"hashMiB":16,"multiPv":1},
    })).unwrap()
}

fn recorded(text: &str) -> RawSearch {
    let mut progress = SearchProgress::default();
    let mut best_move = None;
    for line in text.lines() {
        apply_info(line, &mut progress);
        if let Some(rest) = line.strip_prefix("bestmove ") {
            best_move = rest.split_ascii_whitespace().next().map(str::to_owned);
        }
    }
    RawSearch {
        status: RawSearchStatus::Finished,
        best_move,
        progress,
    }
}

#[test]
fn recorded_scores_keep_perspective_bounds_distances_and_completion_status() {
    type ScoreFixture = (
        &'static str,
        &'static [&'static str],
        &'static str,
        WorkerStatus,
        Value,
    );
    let fixtures: [ScoreFixture; 7] = [
        (
            START,
            &["e2e4"],
            include_str!("../../tests/fixtures/uci/quiet-black.uci"),
            WorkerStatus::Complete,
            json!({"kind":"CP","cp":25,"perspective":"ROOT_SIDE","bound":"EXACT"}),
        ),
        (
            START,
            &["e2e4"],
            include_str!("../../tests/fixtures/uci/aspiration.uci"),
            WorkerStatus::Complete,
            json!({"kind":"CP","cp":20,"perspective":"ROOT_SIDE","bound":"EXACT"}),
        ),
        (
            START,
            &["e2e4"],
            include_str!("../../tests/fixtures/uci/bound-only-lower.uci"),
            WorkerStatus::Complete,
            json!({"kind":"CP","cp":38,"perspective":"ROOT_SIDE","bound":"UPPER"}),
        ),
        (
            START,
            &["e2e4"],
            include_str!("../../tests/fixtures/uci/bound-only-upper.uci"),
            WorkerStatus::Complete,
            json!({"kind":"CP","cp":20,"perspective":"ROOT_SIDE","bound":"LOWER"}),
        ),
        (
            MATE,
            &[],
            include_str!("../../tests/fixtures/uci/mate-positive.uci"),
            WorkerStatus::Complete,
            json!({"kind":"MATE","distanceMoves":2,"distancePlies":3,"winningColor":"w","bound":"EXACT"}),
        ),
        (
            MATE,
            &["f6g6"],
            include_str!("../../tests/fixtures/uci/mate-negative.uci"),
            WorkerStatus::Complete,
            json!({"kind":"MATE","distanceMoves":1,"distancePlies":2,"winningColor":"w","bound":"EXACT"}),
        ),
        (
            "8/8/8/8/8/q4k2/7K/8 w - - 0 1",
            &["h2h1"],
            include_str!("../../tests/fixtures/uci/mate-black.uci"),
            WorkerStatus::Complete,
            json!({"kind":"MATE","distanceMoves":2,"distancePlies":3,"winningColor":"b","bound":"EXACT"}),
        ),
    ];
    for (root, path, raw, status, expected) in fixtures {
        let request = request(root, path);
        let prepared = prepare_score(&request).unwrap();
        assert!(!prepared.is_terminal());
        let raw = recorded(raw);
        let achieved = raw.progress;
        let evidence = prepared.finish(Some(raw)).unwrap();
        assert_eq!(evidence.result.status, status);
        assert_eq!(
            serde_json::to_value(evidence.result.score.as_ref()).unwrap(),
            expected
        );
        assert!(accept_worker_result(&request, &evidence.result));
        assert_eq!(
            evidence.result.achieved.depth.get(),
            u64::from(achieved.depth.unwrap())
        );
        assert_eq!(
            evidence.result.achieved.nodes.get(),
            achieved.nodes.unwrap()
        );
    }
}

#[test]
fn terminal_passes_skip_engine_search_and_claimable_draws_remain_facts() {
    let cases = [
        ("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", "CHECKMATE", None),
        ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", "STALEMATE", None),
        (
            "7k/8/8/8/8/8/R7/4K3 w - - 150 76",
            "DRAW",
            Some("SEVENTY_FIVE_MOVES"),
        ),
        (
            "7k/8/8/8/8/8/8/4K3 w - - 0 1",
            "DRAW",
            Some("DEAD_POSITION"),
        ),
    ];
    for (fen, terminal, reason) in cases {
        let request = request(fen, &[]);
        let prepared = prepare_score(&request).unwrap();
        assert!(prepared.is_terminal());
        let answer = prepared.finish(None).unwrap();
        assert_eq!(
            serde_json::to_value(answer.result.terminal).unwrap(),
            terminal
        );
        assert_eq!(answer.result.status, WorkerStatus::Terminal);
        assert!(answer.result.score.is_none());
        assert_eq!(answer.draw.reason.as_deref(), reason);
        assert!(accept_worker_result(&request, &answer.result));
    }

    let request = request("7k/8/8/8/8/2NN4/8/4K3 w - - 100 51", &[]);
    let prepared = prepare_score(&request).unwrap();
    assert!(!prepared.is_terminal());
    let evidence = prepared
        .finish(Some(recorded(include_str!(
            "../../tests/fixtures/uci/quiet-black.uci"
        ))))
        .unwrap();
    assert!(evidence.draw.fifty_move_claim_available);
    assert_eq!(evidence.draw.dead_position_assessment, "NOT_ASSESSED");
    assert!(evidence.result.terminal.is_none());
}

#[test]
fn input_mismatch_and_stop_have_distinct_outcomes() {
    let mut wrong = request(START, &["e2e4"]);
    wrong.fen = START.into();
    assert!(matches!(
        prepare_score(&wrong),
        Err(ScoreError::InputMismatch)
    ));
    let request = request(START, &["e2e4"]);
    let prepared = prepare_score(&request).unwrap();
    let mut raw = recorded(include_str!("../../tests/fixtures/uci/quiet-black.uci"));
    raw.status = RawSearchStatus::Partial;
    let answer = prepared.finish(Some(raw)).unwrap();
    assert_eq!(answer.result.status, WorkerStatus::Partial);
    assert!(answer.result.score.is_some());
    assert!(accept_worker_result(&request, &answer.result));
}

#[test]
fn older_ep_spelling_preserves_counter_checks_and_terminal_facts_override_a_score() {
    let mut path = request(START, &["e2e4"]);
    let canonical_fen = path.fen.clone();
    path.fen = canonical_fen.replace(" - 0 1", " e3 0 1");
    assert_eq!(prepare_score(&path).unwrap().fen(), canonical_fen);
    path.fen = canonical_fen.replace(" - 0 1", " - 1 1");
    assert!(matches!(
        prepare_score(&path),
        Err(ScoreError::InputMismatch)
    ));
    let checkmate = request("7k/6Q1/6K1/8/8/8/8/8 b - - 150 76", &[]);
    let result = prepare_score(&checkmate)
        .unwrap()
        .finish(Some(recorded(include_str!(
            "../../tests/fixtures/uci/quiet-black.uci"
        ))))
        .unwrap()
        .result;
    assert_eq!(result.status, WorkerStatus::Terminal);
    assert!(result.score.is_none());
    assert_eq!(result.achieved.nodes.get(), 0);
}

#[test]
fn an_exact_mate_completes_under_budget_and_other_early_stops_stay_partial() {
    let mate_request = request(MATE, &[]);
    let status = |work: &WorkerRequestV2, raw: RawSearch| {
        prepare_score(work)
            .unwrap()
            .finish(Some(raw))
            .unwrap()
            .result
            .status
    };
    let mate = recorded(include_str!("../../tests/fixtures/uci/mate-positive.uci"));
    assert!(mate.progress.nodes.unwrap() < 100_000 && mate.progress.elapsed_ms.unwrap() < 500);
    assert_eq!(status(&mate_request, mate), WorkerStatus::Complete);

    let bounded = recorded(
        "info depth 30 seldepth 4 multipv 1 score mate 2 lowerbound nodes 900 time 2 pv a6b7\nbestmove a6b7",
    );
    assert_eq!(status(&mate_request, bounded), WorkerStatus::Partial);

    let mut stopped = recorded(include_str!("../../tests/fixtures/uci/mate-positive.uci"));
    stopped.status = RawSearchStatus::Partial;
    assert_eq!(status(&mate_request, stopped), WorkerStatus::Partial);

    let early = recorded(
        "info depth 9 seldepth 12 multipv 1 score cp -30 nodes 4000 time 3 pv e7e5\nbestmove e7e5",
    );
    assert_eq!(
        status(&request(START, &["e2e4"]), early),
        WorkerStatus::Partial
    );

    let wall_clock_truncated = recorded(
        "info depth 9 seldepth 12 multipv 1 score cp -30 nodes 4000 time 5000 pv e7e5\nbestmove e7e5",
    );
    assert_eq!(
        status(&request(START, &["e2e4"]), wall_clock_truncated),
        WorkerStatus::Partial
    );

    let max_depth_exact_draw = recorded(
        "info depth 245 seldepth 4 multipv 1 score cp 0 nodes 5000 time 4 pv e7e5\nbestmove e7e5",
    );
    assert_eq!(
        status(&request(START, &["e2e4"]), max_depth_exact_draw),
        WorkerStatus::Complete
    );

    let max_depth_bounded = recorded(
        "info depth 245 seldepth 4 multipv 1 score cp 0 lowerbound nodes 5000 time 4 pv e7e5\nbestmove e7e5",
    );
    assert_eq!(
        status(&request(START, &["e2e4"]), max_depth_bounded),
        WorkerStatus::Partial
    );

    let below_max_depth_exact = recorded(
        "info depth 244 seldepth 4 multipv 1 score cp 0 nodes 5000 time 4 pv e7e5\nbestmove e7e5",
    );
    assert_eq!(
        status(&request(START, &["e2e4"]), below_max_depth_exact),
        WorkerStatus::Partial
    );
}
