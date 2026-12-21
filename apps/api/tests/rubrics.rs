use chess2gm_api::grading::rubric::parse_rubric;
use serde_json::Value;

#[test]
fn authored_rubric_matches_the_executable_specification_corpus() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/rubrics/cases.json")).unwrap();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let root_fen = case["rootFen"].as_str().unwrap();
        let expected = case["valid"].as_bool().unwrap();
        assert_eq!(
            parse_rubric(&case["rubric"], root_fen).is_ok(),
            expected,
            "{id}"
        );
    }
}
