use chess2gm_domain::{san_line, san_line_json};

fn sans(fen: &str, moves: &[&str]) -> Vec<String> {
    let moves: Vec<String> = moves.iter().map(|m| (*m).to_owned()).collect();
    let line = san_line(fen, &moves).unwrap();
    assert_eq!(line.first_illegal_ply, None);
    line.moves.into_iter().map(|m| m.san).collect()
}

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[test]
fn opening_moves_and_scholars_mate() {
    assert_eq!(
        sans(
            START,
            &["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6", "h5f7"]
        ),
        ["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7#"]
    );
}

#[test]
fn castling_both_sides_and_check_suffix() {
    let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
    assert_eq!(sans(fen, &["e1g1", "e8c8"]), ["O-O", "O-O-O"]);
    assert_eq!(sans("4k3/8/8/8/8/8/8/R3K3 w Q - 0 1", &["e1c1"]), ["O-O-O"]);
    assert_eq!(sans("k7/8/8/8/8/8/8/4K2R w K - 0 1", &["e1g1"]), ["O-O"]);
    assert_eq!(sans("5k2/8/8/8/8/8/8/4K2R w K - 0 1", &["e1g1"]), ["O-O+"]);
}

#[test]
fn disambiguation_by_file_rank_and_square() {
    assert_eq!(sans("4k3/8/8/8/8/8/8/R3K2R w - - 0 1", &["a1d1"]), ["Rd1"]);
    assert_eq!(sans("4k3/8/8/8/8/8/4K3/R6R w - - 0 1", &["a1d1"]), ["Rad1"]);
    assert_eq!(sans("4k3/R7/8/8/8/8/8/R3K3 w - - 0 1", &["a1a4"]), ["R1a4"]);
    assert_eq!(
        sans("2k5/8/8/8/4Q2Q/8/8/K6Q w - - 0 1", &["h4e1"]),
        ["Qh4e1"]
    );
}

#[test]
fn en_passant_and_promotion_with_check() {
    let fen = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2";
    assert_eq!(sans(fen, &["e5d6"]), ["exd6"]);
    assert_eq!(
        sans("3k4/1P6/8/8/8/8/8/4K3 w - - 0 1", &["b7b8q"]),
        ["b8=Q+"]
    );
    assert_eq!(
        sans("2r1k3/1P6/8/8/8/8/8/4K3 w - - 0 1", &["b7c8n"]),
        ["bxc8=N"]
    );
}

#[test]
fn stops_at_first_illegal_move() {
    let line = san_line(START, &["e2e4".to_owned(), "e2e4".to_owned()]).unwrap();
    assert_eq!(line.moves.len(), 1);
    assert_eq!(line.first_illegal_ply, Some(2));
    let king_takes_rook = san_line("4k3/8/8/8/8/8/8/4K2R w K - 0 1", &["e1h1".to_owned()]).unwrap();
    assert_eq!(king_takes_rook.first_illegal_ply, Some(1));
}

#[test]
fn json_boundary_rejects_unknown_fields() {
    assert!(
        san_line_json(r#"{"fen":"8/8/8/8/8/8/8/K6k w - - 0 1","moves":[],"extra":1}"#).is_err()
    );
    let ok = san_line_json(&format!(r#"{{"fen":"{START}","moves":["g1f3"]}}"#)).unwrap();
    assert!(ok.contains("\"san\":\"Nf3\""));
}
