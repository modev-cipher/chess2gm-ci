use cozy_chess::{Board, Square, util, get_between_rays, get_line_rays};
use serde_json::json;
use std::{hint::black_box, time::Instant};

fn perft(b: &Board, depth: u8) -> u64 {
    if depth == 0 { return 1; }
    let mut n = 0;
    b.generate_moves(|moves| {
        if depth == 1 { n += moves.len() as u64; }
        else { for m in moves { let mut c = b.clone(); c.play_unchecked(m); n += perft(&c, depth-1); } }
        false
    }); n
}
fn measure(mut f: impl FnMut(), repeats: usize) -> serde_json::Value {
    for _ in 0..100 { f(); }
    let mut samples = Vec::with_capacity(repeats);
    for _ in 0..repeats { let t = Instant::now(); f(); samples.push(t.elapsed().as_nanos() as u64); }
    samples.sort_unstable();
    json!({"samples":repeats,"p50_ns":samples[repeats/2],"p95_ns":samples[repeats*95/100],"max_ns":samples[repeats-1],"scope":"warm native operation including timer overhead"})
}
fn main() {
    let start = Board::default();
    let kiwi: Board = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1".parse().unwrap();
    let mut counts = Vec::new();
    for (name, board, depth, expected) in [("start", &start, 5, 4865609), ("kiwipete", &kiwi, 4, 4085603)] {
        let t = Instant::now(); let n = perft(black_box(board),depth); let elapsed=t.elapsed().as_secs_f64(); assert_eq!(n,expected);
        counts.push(json!({"position":name,"depth":depth,"nodes":n,"seconds":elapsed,"nodes_per_second":n as f64 / elapsed}));
    }
    let p: Board = "4r1k1/8/8/8/8/8/4R3/4K3 w - - 0 1".parse().unwrap();
    assert!(p.pinned().has(Square::E2)); assert!(p.checkers().is_empty());
    assert!(get_between_rays(Square::E1,Square::E8).has(Square::E2));
    assert!(get_line_rays(Square::A1,Square::H8).has(Square::D4));
    let c: Board = "4r1k1/8/8/8/8/8/8/4K3 w - - 0 1".parse().unwrap();
    assert!(c.checkers().has(Square::E8));
    let san=util::parse_san_move(&kiwi,"O-O").unwrap();
    assert_eq!(util::display_uci_move(&kiwi,san).to_string(),"e1g1");
    assert_eq!(util::display_san_move(&kiwi,san).to_string(),"O-O");
    let mut clock=start.clone(); clock.set_halfmove_clock(99); assert_eq!(start.hash(),clock.hash());
    let click = measure(|| {
        let mut b=black_box(kiwi.clone());
        let m=util::parse_uci_move(&b,black_box("e1g1")).unwrap(); assert!(b.is_legal(m)); b.play(m);
        let mut n=0; b.generate_moves(|m| {n+=m.len(); false});
        black_box((n,b.pinned(),b.checkers(),b.hash()));
    }, 10000);
    let pgn="[Event \"Research\"]\n\n1. e4 $1 {[%clk 0:05:00] text} e5 2. Nf3 (2. f4 exf4 (2... Nc6)) Nc6 *\n";
    let g=esca::pgn::read_str(pgn).next().unwrap().unwrap();
    assert_eq!(g.mainline().len(),4); assert_eq!(g.mainline()[2].variations[0][0].san,"f4");
    assert_eq!(g.mainline()[2].variations[0][1].variations[0][0].san,"Nc6");
    assert_eq!(g.mainline()[0].nags,vec![1]);
    assert!(g.mainline()[0].comment_after.contains("[%clk"));
    let two=format!("{pgn}\n{pgn}"); assert_eq!(esca::pgn::read_str(&two).count(),2);
    let setup="[SetUp \"1\"]\n[FEN \"7k/P7/8/8/8/8/8/7K w - - 0 1\"]\n\n1. a8=Q+ *\n";
    let sg=esca::pgn::read_str(setup).next().unwrap().unwrap(); assert_eq!(sg.mainline()[0].san,"a8=Q+");
    for invalid in ["1. e5 *", "1. e4 (1. d4 *", "1. e4 {missing"] { assert!(esca::pgn::read_str(invalid).next().unwrap().is_err()); }
    let pgn_time=measure(|| { black_box(esca::pgn::read_str(black_box(pgn)).next().unwrap().unwrap()); },1000);
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"RESEARCH_ONLY native release; no WASM, mobile, engine or production benchmark", "cozy_version":"0.3.4", "esca_version":"0.4.0", "perft":counts,"click_operation":click,"parser_short_game":pgn_time,"assertions":"pins/checkers/rays/castling SAN-UCI/hash-clock distinction; nested PGN/NAG/comment/multi-game/SetUp promotion; 3 malformed cases"})).unwrap());
}
