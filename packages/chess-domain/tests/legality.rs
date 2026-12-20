use chess2gm_contracts::{
    PositionHistory,
    training::{MoveCorruption, TrainingNode, TrainingSnapshot},
};
use chess2gm_domain::{ReplayError, classify_illegal, derive_legality};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn snapshot_fixtures() -> Vec<Value> {
    serde_json::from_str(include_str!("../../contracts/fixtures/snapshots-v2.json")).unwrap()
}

#[test]
fn classifies_standard_uci_by_observable_chess_facts() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("legality-cases.json")).unwrap();
    let fixture = snapshot_fixtures()
        .into_iter()
        .find(|case| case["id"] == "submitted")
        .unwrap();
    let mut snapshot: TrainingSnapshot =
        serde_json::from_str(fixture["input"].as_str().unwrap()).unwrap();
    for case in cases {
        let fen = case["fen"].as_str().unwrap();
        let uci = case["uci"].as_str().unwrap();
        let got = classify_illegal(fen, uci).unwrap();
        assert_eq!(
            serde_json::to_value(got).unwrap(),
            case["expected"],
            "{}",
            case["id"]
        );
        snapshot.nodes.get_mut("n1").unwrap().r#move = Some(uci.into());
        let history = PositionHistory {
            start_fen: fen.into(),
            moves: vec![],
            completeness: "PARTIAL".into(),
        };
        let facts = derive_legality(fen, &history, &snapshot.nodes).unwrap();
        assert_eq!(facts["n1"].corruption, got, "{}", case["id"]);
        assert_eq!(
            facts["n1"].first_corruption_ply,
            got.map(|_| 1),
            "{}",
            case["id"]
        );
    }
    assert!(matches!(
        classify_illegal("invalid fen", "e2e4"),
        Err(ReplayError::InvalidRoot)
    ));
}

#[test]
fn derives_legality_independently_of_the_versioned_capture() {
    for case in snapshot_fixtures()
        .iter()
        .filter(|case| case["valid"] == true)
    {
        let (tree, _, _) =
            chess2gm_contracts::canonical::snapshot_bytes(case["input"].as_str().unwrap()).unwrap();
        let snapshot: TrainingSnapshot = serde_json::from_value(tree).unwrap();
        let history =
            serde_json::from_value(serde_json::to_value(snapshot.history).unwrap()).unwrap();
        let facts = derive_legality(&snapshot.root_fen, &history, &snapshot.nodes).unwrap();
        let matches_capture = snapshot.nodes.iter().all(|(id, node)| {
            serde_json::to_value(&facts[id]).unwrap()
                == json!({
                    "strictlyLegal":node.strictly_legal,"strictFen":node.strict_fen,
                    "firstCorruptionPly":node.first_corruption_ply,"corruption":node.corruption
                })
        });
        let expected = case["legalityValid"]
            .as_bool()
            .or_else(|| case["declaredFactsMatch"].as_bool())
            .unwrap_or(true);
        assert_eq!(matches_capture, expected, "{}", case["id"]);
    }
}

#[test]
fn propagates_the_first_corruption_without_affecting_another_branch() {
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let root_fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
    let history = PositionHistory {
        start_fen: start.into(),
        moves: vec!["e2e4".into()],
        completeness: "COMPLETE".into(),
    };
    let mut nodes: BTreeMap<String, TrainingNode> = BTreeMap::new();
    let layout = [
        ("root", None, 0, None, ["wrong", "reply"].as_slice()),
        (
            "wrong",
            Some("root"),
            1,
            Some("b6b5"),
            ["inherited"].as_slice(),
        ),
        ("inherited", Some("wrong"), 2, Some("g1f3"), &[]),
        ("reply", Some("root"), 1, Some("e7e5"), &[]),
    ];
    for (id, parent, ply, movement, children) in layout {
        nodes.insert(id.into(), serde_json::from_value(json!({"nodeId":id,"parentId":parent,"ply":ply,
            "mode":"STRICT_OTB","move":movement,"declaredEval":null,"strictlyLegal":true,"strictFen":root_fen,
            "firstCorruptionPly":null,"corruption":null,"children":children,"enteredAtMs":0,"input":"ORIGIN_TARGET_TAP"})).unwrap());
    }
    let facts = derive_legality(root_fen, &history, &nodes).unwrap();
    assert_eq!(facts["root"].strict_fen.as_deref(), Some(root_fen));
    assert_eq!(facts["wrong"].corruption, Some(MoveCorruption::GhostOrigin));
    assert_eq!(
        facts["inherited"].corruption,
        Some(MoveCorruption::Inherited)
    );
    for id in ["wrong", "inherited"] {
        assert!(!facts[id].strictly_legal);
        assert_eq!(facts[id].strict_fen, None);
        assert_eq!(facts[id].first_corruption_ply, Some(1));
    }
    assert!(facts["reply"].strictly_legal);
    assert_eq!(
        facts["reply"].strict_fen.as_deref(),
        Some("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2")
    );

    nodes.get_mut("root").unwrap().children.push("wrong".into());
    assert!(matches!(
        derive_legality(root_fen, &history, &nodes),
        Err(ReplayError::InvalidRequest)
    ));
    assert!(matches!(
        derive_legality("invalid fen", &history, &nodes),
        Err(ReplayError::InvalidRoot)
    ));
}
