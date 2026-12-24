use chess2gm_domain::{ReplayRequest, Terminal, replay, replay_json};
use serde_json::Value;

#[test]
fn matches_canonical_chess_cases_and_never_recovers_an_illegal_branch() {
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../docs/specification/acceptance-fixtures.json"
    ))
    .unwrap();
    for case in fixtures
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["kind"] == "CHESS")
    {
        let request: ReplayRequest = serde_json::from_value(
            serde_json::json!({"rootFen":case["rootFen"],"moves":case["moves"]}),
        )
        .unwrap();
        let got = replay(&request).unwrap();
        assert_eq!(
            serde_json::to_value(got.first_illegal_ply).unwrap(),
            case["expected"]["firstIllegalPly"],
            "{}",
            case["id"]
        );
        if case["expected"]["checkmate"] == true {
            assert_eq!(got.terminal, Terminal::Checkmate);
        }
        if case["expected"]["stalemate"] == true {
            assert_eq!(got.terminal, Terminal::Stalemate);
        }
        if let Some(pieces) = case["expected"]["pieceAt"].as_object() {
            for (square, expected) in pieces {
                assert_eq!(
                    serde_json::to_value(got.pieces.get(square)).unwrap(),
                    *expected,
                    "{} {square}",
                    case["id"]
                );
            }
        }
        assert_eq!(
            got.legal_fens.len(),
            got.first_illegal_ply.unwrap_or(request.moves.len() + 1)
        );
    }
}
#[test]
fn rejects_invalid_roots_unknown_fields_and_resource_excess() {
    assert!(replay_json(r#"{"rootFen":"not a FEN","moves":[]}"#).is_err());
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    assert!(replay_json(&format!(r#"{{"rootFen":"{start}","moves":[]}}"#)).is_ok());
    assert!(
        replay_json(&format!(
            r#"{{"rootFen":"{start}","moves":[],"hint":true}}"#
        ))
        .is_err()
    );
    assert!(replay_json(&" ".repeat(8193)).is_err());
    for (input, code) in [
        ("{}", "INVALID_REQUEST"),
        (r#"{"rootFen":"x","moves":[]}"#, "INVALID_ROOT"),
        (&" ".repeat(8193), "INPUT_LIMIT"),
    ] {
        let err = replay_json(input).unwrap_err();
        assert_eq!(err.code(), code);
        assert_eq!(serde_json::to_value(&err).unwrap(), code);
    }
}
#[test]
fn accepts_only_standard_uci_castling() {
    let replay_moves = |fen: &str, moves: &[&str]| {
        replay(&ReplayRequest {
            root_fen: fen.into(),
            moves: moves.iter().map(|m| m.to_string()).collect(),
        })
        .unwrap()
    };
    let white = "4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1";
    // King-captures-rook is Chess960 UCI, not standard UCI.
    for raw in ["e1h1", "e1a1"] {
        assert_eq!(
            replay_moves(white, &[raw]).first_illegal_ply,
            Some(1),
            "{raw}"
        );
    }
    let got = replay_moves(white, &["e1c1"]);
    assert_eq!(got.first_illegal_ply, None);
    assert_eq!(got.pieces.get("c1").map(String::as_str), Some("wk"));
    assert_eq!(got.pieces.get("d1").map(String::as_str), Some("wr"));
    let black = "r3k2r/8/8/8/8/8/8/4K3 b kq - 0 1";
    assert_eq!(replay_moves(black, &["e8h8"]).first_illegal_ply, Some(1));
    let got = replay_moves(black, &["e8c8"]);
    assert_eq!(got.first_illegal_ply, None);
    assert_eq!(got.pieces.get("c8").map(String::as_str), Some("bk"));
    assert_eq!(got.pieces.get("d8").map(String::as_str), Some("br"));
}
#[test]
fn rejects_non_canonical_move_spellings() {
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    for raw in ["E2E4", " e2e4", "e2e4 "] {
        let got = replay(&ReplayRequest {
            root_fen: start.into(),
            moves: vec![raw.into()],
        })
        .unwrap();
        assert_eq!(got.first_illegal_ply, Some(1), "{raw:?}");
    }
}

#[test]
fn preserves_exact_counters_and_reports_automatic_draws() {
    let run = |fen: &str, moves: &[&str]| {
        replay(&ReplayRequest {
            root_fen: fen.into(),
            moves: moves.iter().map(|m| m.to_string()).collect(),
        })
        .unwrap()
    };
    let kings = run("4k3/8/8/8/8/8/8/4K3 w - - 0 1", &[]);
    assert_eq!(serde_json::to_value(kings.terminal).unwrap(), "DRAW");
    let counter = run("4k3/8/8/8/8/8/8/R3K3 w Q - 99 51", &["a1a2", "e8e7"]);
    assert_eq!(
        counter.last_legal_fen.split_whitespace().nth(4),
        Some("101")
    );
    let automatic = run("4k3/8/8/8/8/8/8/R3K3 w Q - 150 76", &[]);
    assert_eq!(serde_json::to_value(automatic.terminal).unwrap(), "DRAW");
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let repeated = run(
        start,
        &[
            "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1",
            "f6g8", "g1f3", "g8f6", "f3g1", "f6g8",
        ],
    );
    assert_eq!(serde_json::to_value(repeated.terminal).unwrap(), "DRAW");
}

#[test]
fn distinguishes_claimable_draws_mate_precedence_and_effective_en_passant() {
    let run = |fen: &str, moves: &[&str]| {
        replay(&ReplayRequest {
            root_fen: fen.into(),
            moves: moves.iter().map(|m| m.to_string()).collect(),
        })
        .unwrap()
    };
    let claim = run("4k3/8/8/8/8/8/8/R3K3 w Q - 100 51", &[]);
    assert_eq!(claim.terminal, Terminal::None);
    assert!(claim.draw_state.fifty_move_claim_available);
    let mate = run("7k/8/5KQ1/8/8/8/8/8 w - - 149 76", &["g6g7"]);
    assert_eq!(mate.terminal, Terminal::Checkmate);
    assert!(mate.draw_state.reason.is_none());
    let reset = run("4k3/8/8/8/8/8/7P/R3K3 w Q - 149 76", &["h2h3"]);
    assert_eq!(reset.last_legal_fen.split_whitespace().nth(4), Some("0"));
    let moves = ["e1f1", "a8b8", "f1e1", "b8a8"];
    let pinned = run("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 2", &moves);
    assert_eq!(pinned.draw_state.repetition_count, 2);
    assert_eq!(pinned.legal_fens[0].split_whitespace().nth(3), Some("-"));
    let legal = run("k7/8/8/3pP3/8/8/8/4K3 w - d6 0 2", &moves);
    assert_eq!(legal.draw_state.repetition_count, 1);
    assert_eq!(legal.legal_fens[0].split_whitespace().nth(3), Some("d6"));
}

#[test]
fn history_compares_canonical_fen_for_both_ineffective_en_passant_spellings() {
    use chess2gm_contracts::PositionHistory;
    use chess2gm_domain::{HistoryReplayRequest, ReplayError, replay_with_history};

    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let after = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq";
    let mut request = HistoryReplayRequest {
        root_fen: format!("{after} - 0 1"),
        moves: vec![],
        history: PositionHistory {
            start_fen: start.into(),
            moves: vec!["e2e4".into()],
            completeness: "COMPLETE".into(),
        },
    };
    for spelling in ["-", "e3"] {
        request.root_fen = format!("{after} {spelling} 0 1");
        assert_eq!(
            replay_with_history(&request).unwrap().last_legal_fen,
            format!("{after} - 0 1")
        );
    }
    request.root_fen = format!("{after} e3 1 1");
    assert!(matches!(
        replay_with_history(&request),
        Err(ReplayError::InvalidRoot)
    ));
    request.root_fen = format!("{after} - 0 2");
    assert!(matches!(
        replay_with_history(&request),
        Err(ReplayError::InvalidRequest)
    ));
}

#[test]
fn carries_verified_history_to_the_root_and_rejects_mismatched_history() {
    use chess2gm_contracts::PositionHistory;
    use chess2gm_domain::{HistoryReplayRequest, replay_with_history};
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let cycle: Vec<String> = ["g1f3", "g8f6", "f3g1", "f6g8"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let root = replay(&ReplayRequest {
        root_fen: start.into(),
        moves: cycle.clone(),
    })
    .unwrap()
    .last_legal_fen;
    let mut request = HistoryReplayRequest {
        root_fen: root,
        moves: cycle.clone(),
        history: PositionHistory {
            start_fen: start.into(),
            moves: cycle,
            completeness: "COMPLETE".into(),
        },
    };
    let got = replay_with_history(&request).unwrap();
    assert_eq!(got.draw_state.repetition_count, 3);
    assert!(got.draw_state.threefold_claim_available);
    assert!(got.draw_state.history_complete);
    request.root_fen = start.into();
    assert!(replay_with_history(&request).is_err());
}
#[cfg(feature = "pgn")]
#[test]
fn pgn_import_keeps_variations_and_rejects_limits() {
    let text = "1. e4 e5 2. Nf3 (2. f4 exf4) Nc6 *";
    let games = chess2gm_domain::pgn::read_games(text, 1024, 1).unwrap();
    assert_eq!(games[0].mainline()[2].variations[0][0].san, "f4");
    assert!(chess2gm_domain::pgn::read_games(text, 4, 1).is_err());
    assert!(chess2gm_domain::pgn::read_games(text, 1024, 0).is_err());
}
