// Isolated research probe. Not an application or selected chess2gm dependency graph.
use serde::{Serialize, Deserialize};
use serde_json::{json, Value};
use schemars::JsonSchema;
use ts_rs::TS;
use shakmaty::{fen::Fen, uci::UciMove, Chess, Position, CastlingMode};

#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
struct GradeWire {
    base_points: u32,
    max_base_points: u32,
}
impl GradeWire {
    fn valid(&self) -> bool { self.base_points <= self.max_base_points }
}
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
struct CounterWire { total: u64 }

fn main() {
    let fixtures: Vec<Value> = serde_json::from_str(include_str!("../fixtures.json")).expect("fixture JSON");
    let mut results=Vec::new();
    for f in fixtures.iter().filter(|f|f["kind"]=="CHESS") {
        let fen=f["rootFen"].as_str().expect("rootFen");
        let mut cozy: cozy_chess::Board=fen.parse().expect("cozy legal root");
        let mut sh: Chess=fen.parse::<Fen>().expect("sh FEN").into_position(CastlingMode::Standard).expect("sh legal root");
        let mut cozy_bad=None;
        let mut sh_bad=None;
        for (idx,m) in f["moves"].as_array().expect("moves").iter().enumerate() {
            let text=m.as_str().expect("move");
            if cozy_bad.is_none() {
                match cozy_chess::util::parse_uci_move(&cozy,text) {
                    Ok(m) if cozy.is_legal(m) => cozy.play(m),
                    _ => cozy_bad=Some(idx+1),
                }
            }
            if sh_bad.is_none() {
                match text.parse::<UciMove>().ok().and_then(|u|u.to_move(&sh).ok()) {
                    Some(m) => sh.play_unchecked(m),
                    None => sh_bad=Some(idx+1),
                }
            }
        }
        assert_eq!(json!(cozy_bad),f["expected"]["firstIllegalPly"],"cozy {}",f["id"]);
        assert_eq!(json!(sh_bad),f["expected"]["firstIllegalPly"],"sh {}",f["id"]);
        if let Some(v)=f["expected"]["checkmate"].as_bool() {
            assert_eq!(sh.is_checkmate(),v);
            assert_eq!(cozy.status()==cozy_chess::GameStatus::Won,v);
        }
        if let Some(v)=f["expected"]["stalemate"].as_bool() {
            assert_eq!(sh.is_stalemate(),v);
            assert_eq!(cozy.status()==cozy_chess::GameStatus::Drawn && cozy.checkers().is_empty(),v);
        }
        if let Some(pieces)=f["expected"]["pieceAt"].as_object() {
            for (sq,want) in pieces {
                let c_sq:cozy_chess::Square=sq.parse().expect("square");
                let got=cozy.piece_on(c_sq).map(|p|format!("{}{}",if cozy.color_on(c_sq)==Some(cozy_chess::Color::White){"w"}else{"b"},p.to_string()));
                assert_eq!(json!(got),*want,"cozy occupancy {}",sq);
                let s_sq:shakmaty::Square=sq.parse().expect("square");
                let got=sh.board().piece_at(s_sq).map(|p|format!("{}{}",if p.color==shakmaty::Color::White{"w"}else{"b"},p.role.char()));
                assert_eq!(json!(got),*want,"sh occupancy {}",sq);
            }
        }
        results.push(json!({"id":f["id"],"cozy":"PASS","shakmaty":"PASS","firstIllegalPly":cozy_bad}));
    }
    let grade:GradeWire=serde_json::from_value(json!({"basePoints":4,"maxBasePoints":3})).expect("serde shape accepts over-ceiling grade");
    assert!(!grade.valid());
    assert!(serde_json::from_value::<GradeWire>(json!({"basePoints":1,"maxBasePoints":3,"hiddenSolution":"e2e4"})).is_err());
    let output=json!({
        "scope":"NATIVE_LIBRARY_AND_CONTRACT_RESEARCH_ONLY",
        "chessFixtures":results,
        "generatedGradeType":GradeWire::decl(&ts_rs::Config::default()),
        "generatedGradeSchema":schemars::schema_for!(GradeWire),
        "overCeilingGradeAcceptedBySerdeShape":true,
        "overCeilingGradeRejectedByExplicitSemanticValidation":true,
        "unknownFieldRejectedBySerde":true,
        "largeIntegerType":CounterWire::decl(&ts_rs::Config::default()),
        "largeIntegerJson":serde_json::to_string(&CounterWire{total:9_007_199_254_740_993}).expect("counter serialization"),
        "wasmBuildTested":false,"mobileBuildTested":false,"stockfishTested":false,"maiaTested":false
    });
    println!("{}",serde_json::to_string_pretty(&output).expect("output"));
}
