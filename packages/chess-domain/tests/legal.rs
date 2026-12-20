use chess2gm_contracts::training::{MoveCorruption, NodeLegality, TrainingNode};
use chess2gm_contracts::{PositionHistory, Terminal};
use chess2gm_domain::{
    ClassifyIllegalResult, LegalMovesResult, ReplayError, apply_move, apply_move_json,
    classify_illegal, classify_illegal_json, derive_legality_json, legal_moves, legal_moves_json,
};
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn perft_one_ply_counts_match_five_standard_positions() {
    let cases = [
        (
            "startpos",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            20,
        ),
        (
            "kiwipete",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            48,
        ),
        (
            "position-3",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            14,
        ),
        (
            "position-4",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            6,
        ),
        (
            "position-5",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            44,
        ),
    ];

    for (name, fen, expected_count) in cases {
        let moves = legal_moves(fen).unwrap();
        assert_eq!(moves.len(), expected_count, "{name}");

        let json_payload = json!({ "fen": fen }).to_string();
        let parsed: LegalMovesResult =
            serde_json::from_str(&legal_moves_json(&json_payload).unwrap()).unwrap();
        assert_eq!(parsed.moves, moves, "{name} json");
    }
}

#[test]
fn promotion_en_passant_castling_and_pins_follow_canonical_rules() {
    let promo_fen = "7k/P7/8/8/8/8/8/4K3 w - - 0 1";
    let promo_moves = legal_moves(promo_fen).unwrap();
    assert!(!promo_moves.iter().any(|m| m == "a7a8"));
    for suffix in ["q", "r", "b", "n"] {
        assert!(promo_moves.iter().any(|m| m == &format!("a7a8{suffix}")));
    }
    assert!(matches!(
        apply_move(promo_fen, "a7a8"),
        Err(ReplayError::InvalidRequest)
    ));
    let promoted = apply_move(promo_fen, "a7a8q").unwrap();
    assert_eq!(promoted.pieces.get("a8").map(String::as_str), Some("wq"));
    assert!(!promoted.pieces.contains_key("a7"));
    assert_eq!(promoted.terminal, Terminal::None);

    let ep_fen = "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 2";
    assert!(legal_moves(ep_fen).unwrap().iter().any(|m| m == "e5d6"));
    let ep_applied = apply_move(ep_fen, "e5d6").unwrap();
    assert_eq!(ep_applied.pieces.get("d6").map(String::as_str), Some("wp"));
    assert!(!ep_applied.pieces.contains_key("e5"));
    assert!(!ep_applied.pieces.contains_key("d5"));
    assert_eq!(ep_applied.fen.split_whitespace().nth(4), Some("0"));

    let castle_check_fen = "k4r2/8/8/8/8/8/8/4K2R w K - 0 1";
    assert!(
        !legal_moves(castle_check_fen)
            .unwrap()
            .iter()
            .any(|m| m == "e1g1")
    );
    assert!(matches!(
        apply_move(castle_check_fen, "e1g1"),
        Err(ReplayError::InvalidRequest)
    ));

    let castle_ok_fen = "k7/8/8/8/8/8/8/4K2R w K - 0 1";
    assert!(
        legal_moves(castle_ok_fen)
            .unwrap()
            .iter()
            .any(|m| m == "e1g1")
    );
    assert!(matches!(
        apply_move(castle_ok_fen, "e1h1"),
        Err(ReplayError::InvalidRequest)
    ));
    let castled = apply_move(castle_ok_fen, "e1g1").unwrap();
    assert_eq!(castled.pieces.get("g1").map(String::as_str), Some("wk"));
    assert_eq!(castled.pieces.get("f1").map(String::as_str), Some("wr"));

    let pin_fen = "k3r3/8/8/8/8/8/4R3/4K3 w - - 0 1";
    let pin_moves = legal_moves(pin_fen).unwrap();
    assert!(pin_moves.iter().any(|m| m == "e2e3"));
    assert!(!pin_moves.iter().any(|m| m == "e2b2"));
    assert!(apply_move(pin_fen, "e2e3").is_ok());
    assert!(matches!(
        apply_move(pin_fen, "e2b2"),
        Err(ReplayError::InvalidRequest)
    ));
}

#[test]
fn invalid_roots_terminal_positions_and_limits_return_stable_codes() {
    assert_eq!(legal_moves("not a fen").unwrap_err().code(), "INVALID_ROOT");
    assert_eq!(
        apply_move("not a fen", "e2e4").unwrap_err().code(),
        "INVALID_ROOT"
    );
    assert_eq!(
        legal_moves_json(r#"{"fen":"bad fen"}"#).unwrap_err().code(),
        "INVALID_ROOT"
    );
    assert_eq!(
        apply_move_json(r#"{"fen":"bad fen","uci":"e2e4"}"#)
            .unwrap_err()
            .code(),
        "INVALID_ROOT"
    );
    assert_eq!(
        classify_illegal_json(r#"{"fen":"bad fen","uci":"e2e4"}"#)
            .unwrap_err()
            .code(),
        "INVALID_ROOT"
    );

    let dead_fen = "4k3/8/8/8/8/8/8/4K3 w - - 0 1";
    assert!(legal_moves(dead_fen).unwrap().is_empty());
    assert!(matches!(
        apply_move(dead_fen, "e1f1"),
        Err(ReplayError::InvalidRequest)
    ));

    assert_eq!(
        legal_moves_json(&" ".repeat(8193)).unwrap_err().code(),
        "INPUT_LIMIT"
    );
    assert_eq!(
        apply_move_json(r#"{"fen":"4k3/8/8/8/8/8/8/4K3 w - - 0 1","uci":"e1f1","extra":1}"#)
            .unwrap_err()
            .code(),
        "INVALID_REQUEST"
    );
}

#[test]
fn classify_illegal_covers_every_corruption_variant() {
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let cases = [
        (start, "e2e4", None),
        (start, "e3e4", Some(MoveCorruption::GhostOrigin)),
        (
            "k3r3/8/8/8/8/8/4R3/4K3 w - - 0 1",
            "e2b2",
            Some(MoveCorruption::PinBreach),
        ),
        (start, "f1c4", Some(MoveCorruption::BlockedRay)),
        (
            "k3r3/8/8/8/8/8/8/4K2R w - - 0 1",
            "h1h2",
            Some(MoveCorruption::UnresolvedCheck),
        ),
        (start, "e7e5", Some(MoveCorruption::IllegalGeometry)),
    ];

    for (fen, uci, expected) in cases {
        assert_eq!(classify_illegal(fen, uci).unwrap(), expected, "{uci}");
        let raw = classify_illegal_json(&json!({ "fen": fen, "uci": uci }).to_string()).unwrap();
        let parsed: ClassifyIllegalResult = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.corruption, expected, "{uci} json");
    }

    let history = PositionHistory {
        start_fen: start.into(),
        moves: vec![],
        completeness: "COMPLETE".into(),
    };
    let mut nodes: BTreeMap<String, TrainingNode> = BTreeMap::new();
    for (id, parent, ply, mv, children) in [
        ("root", None, 0, None, ["n1"].as_slice()),
        ("n1", Some("root"), 1, Some("e3e4"), ["n2"].as_slice()),
        ("n2", Some("n1"), 2, Some("e7e5"), [].as_slice()),
    ] {
        nodes.insert(
            id.into(),
            serde_json::from_value(json!({
                "nodeId": id,
                "parentId": parent,
                "ply": ply,
                "mode": "STRICT_OTB",
                "move": mv,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": start,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": children,
                "enteredAtMs": 0,
                "input": if ply == 0 { "ROOT" } else { "ORIGIN_TARGET_TAP" }
            }))
            .unwrap(),
        );
    }
    let derived_raw = derive_legality_json(
        &json!({
            "rootFen": start,
            "history": history,
            "nodes": nodes,
        })
        .to_string(),
    )
    .unwrap();
    let derived: BTreeMap<String, NodeLegality> = serde_json::from_str(&derived_raw).unwrap();
    assert_eq!(derived["n1"].corruption, Some(MoveCorruption::GhostOrigin));
    assert_eq!(derived["n2"].corruption, Some(MoveCorruption::Inherited));
}
