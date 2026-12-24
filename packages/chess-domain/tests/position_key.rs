use chess2gm_domain::{ReplayRequest, position_key, replay};
use serde_json::Value;

#[test]
fn position_key_matches_the_shared_cases() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("position-key-cases.json")).unwrap();
    for case in cases {
        let result = position_key(case["fen"].as_str().unwrap());
        let id = case["id"].as_str().unwrap();
        if let Some(expected) = case["key"].as_str() {
            assert_eq!(result.unwrap(), expected, "{id}");
        } else {
            assert_eq!(result.unwrap_err().code(), "INVALID_ROOT", "{id}");
        }
    }
}

#[test]
fn move_orders_that_show_the_same_board_have_one_key() {
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let play = |moves: [&str; 4]| {
        replay(&ReplayRequest {
            root_fen: start.into(),
            moves: moves.into_iter().map(str::to_owned).collect(),
        })
        .unwrap()
        .last_legal_fen
    };
    let first = play(["e2e4", "e7e5", "g1f3", "b8c6"]);
    let second = play(["g1f3", "b8c6", "e2e4", "e7e5"]);
    assert_ne!(first, second);
    assert_eq!(
        position_key(&first).unwrap(),
        position_key(&second).unwrap()
    );
}
