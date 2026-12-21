use chess2gm_contracts::{
    canonical::{MAX_SNAPSHOT_BYTES, snapshot_bytes},
    training::TrainingSnapshot,
};
use chess2gm_domain::{ReplayError, validate_snapshot_json};
use serde_json::Value;

#[test]
fn shares_snapshot_acceptance_and_digest_vectors_with_typescript_and_wasm() {
    let corpus: Value =
        serde_json::from_str(include_str!("../../contracts/fixtures/snapshots-v2.json")).unwrap();
    for fixture in corpus.as_array().unwrap() {
        let input = fixture["input"].as_str().unwrap();
        let shape = snapshot_bytes(input)
            .ok()
            .and_then(|(value, _, _)| serde_json::from_value::<TrainingSnapshot>(value).ok())
            .is_some_and(|snapshot| snapshot.validate().is_ok());
        let valid = fixture["valid"].as_bool().unwrap();
        assert_eq!(shape, valid, "{} shape", fixture["id"]);
        let result = validate_snapshot_json(input);
        assert_eq!(
            result.is_ok(),
            fixture["legalityValid"].as_bool().unwrap_or(valid),
            "{}",
            fixture["id"]
        );
        if let Some(code) = fixture["legalityError"].as_str() {
            assert_eq!(
                result.as_ref().unwrap_err().code(),
                code,
                "{}",
                fixture["id"]
            );
        }
        if let Ok(output) = result {
            let parsed: Value = serde_json::from_str(&output).unwrap();
            assert_eq!(
                parsed["snapshotSha256"], fixture["snapshotSha256"],
                "{}",
                fixture["id"]
            );
        }
    }
}

#[test]
fn rejects_raw_and_canonical_size_overflow() {
    let corpus: Vec<Value> =
        serde_json::from_str(include_str!("../../contracts/fixtures/snapshots-v2.json")).unwrap();
    let fixture = corpus
        .iter()
        .find(|item| item["id"] == "submitted")
        .unwrap();
    let mut input = fixture["input"].as_str().unwrap().to_owned();
    input.push_str(&" ".repeat(MAX_SNAPSHOT_BYTES - input.len()));
    let result: Value = serde_json::from_str(&validate_snapshot_json(&input).unwrap()).unwrap();
    assert_eq!(result["snapshotSha256"], fixture["snapshotSha256"]);
    input.push(' ');
    assert!(matches!(
        validate_snapshot_json(&input),
        Err(ReplayError::InputLimit)
    ));
    let expanding = format!("{{\"numbers\":[{}1e15]}}", "1e15,".repeat(139_999));
    assert!(matches!(
        validate_snapshot_json(&expanding),
        Err(ReplayError::InputLimit)
    ));
}
