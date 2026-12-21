use chess2gm_api::{
    audit::planner::{PlanSource, plan},
    grading::{
        detectors::{DetectorRegistry, RuleResult, board_update},
        facts::{Facts, build_facts},
    },
};
use chess2gm_contracts::training::TrainingSnapshot;
use serde_json::{Value, json};
use std::{num::NonZeroUsize, sync::Arc, time::Duration};

fn capture(fixture: &Value) -> TrainingSnapshot {
    let samples: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut snapshot: TrainingSnapshot =
        serde_json::from_str(samples[0]["input"].as_str().unwrap()).unwrap();
    let fen = fixture["fen"].as_str().unwrap();
    snapshot.root_fen = fen.into();
    snapshot.history.start_fen = fen.into();
    snapshot.history.moves.clear();
    snapshot.history.completeness = "COMPLETE".into();
    snapshot.mode = "STRICT_OTB".into();
    snapshot.nodes.retain(|id, _| id == "root");
    let root = snapshot.nodes.get_mut("root").unwrap();
    root.mode = "STRICT_OTB".into();
    root.strict_fen = Some(fen.into());
    root.children.clear();

    let mut parent = "root".to_owned();
    for (index, movement) in fixture["line"].as_array().unwrap().iter().enumerate() {
        let mut node = snapshot.nodes["root"].clone();
        let id = format!("n{}", index + 1);
        node.node_id = id.clone();
        node.parent_id = Some(parent.clone());
        node.ply = index as u32 + 1;
        node.r#move = Some(movement.as_str().unwrap().into());
        node.input = "DRAG".into();
        node.children.clear();
        snapshot
            .nodes
            .get_mut(&parent)
            .unwrap()
            .children
            .push(id.clone());
        snapshot.nodes.insert(id.clone(), node);
        parent = id;
    }
    snapshot.candidate_ids = vec!["n1".into()];
    snapshot.committed_node_id = Some("n1".into());
    snapshot
}

fn facts(fixture: &Value) -> Arc<Facts> {
    facts_for(&capture(fixture))
}

fn facts_for(snapshot: &TrainingSnapshot) -> Arc<Facts> {
    let plan = plan(
        PlanSource {
            snapshot,
            snapshot_sha256: &"a".repeat(64),
            evaluator_manifest_sha256: &"b".repeat(64),
            budget: &serde_json::from_value(
                json!({"timeMs":500,"nodes":100000,"threads":1,"hashMiB":16,"multiPv":1}),
            )
            .unwrap(),
            max_work_units: 32,
        },
        None,
        None,
    )
    .unwrap();
    Arc::new(build_facts(snapshot, &plan, &[]).unwrap())
}

#[tokio::test]
async fn board_update_rules_match_the_independently_replayed_fixtures() {
    let registry = DetectorRegistry::new(
        board_update::rules(),
        NonZeroUsize::MIN,
        Duration::from_secs(1),
    )
    .unwrap();
    let packs = [
        (
            "VACATED_ORIGIN",
            include_str!("fixtures/detectors/board_update/vacated-origin.json"),
        ),
        (
            "PREVIOUS_CAPTURE",
            include_str!("fixtures/detectors/board_update/previous-capture.json"),
        ),
        (
            "RAY_OCCUPANCY_CHANGE",
            include_str!("fixtures/detectors/board_update/ray-occupancy-change.json"),
        ),
    ];
    for (rule, text) in packs {
        let fixtures: Vec<Value> = serde_json::from_str(text).unwrap();
        for fixture in fixtures {
            let facts = facts(&fixture);
            let legal = facts
                .nodes
                .values()
                .filter(|node| node.ply != 0 && node.legal_fen.is_some())
                .count();
            assert_eq!(
                legal as u64,
                fixture["legalPlies"].as_u64().unwrap(),
                "{}",
                fixture["id"]
            );
            let reports = registry.evaluate(facts, "STRICT_OTB", "MIXED").await;
            let report = reports
                .iter()
                .find(|report| report.rule.id == rule)
                .unwrap();
            let (status, evidence) = match &report.result {
                RuleResult::Observed(observations) => {
                    assert!(observations.iter().all(|item| !item.blocks()));
                    (
                        "OBSERVED",
                        json!(
                            observations
                                .iter()
                                .map(|item| &item.evidence_node_ids)
                                .collect::<Vec<_>>()
                        ),
                    )
                }
                RuleResult::NotAssessed(_) => ("NOT_ASSESSED", json!([])),
                RuleResult::NotApplicable(_) => ("NOT_APPLICABLE", json!([])),
            };
            assert_eq!(status, fixture["status"], "{}", fixture["id"]);
            assert_eq!(evidence, fixture["evidence"], "{}", fixture["id"]);
        }
    }
}

#[tokio::test]
async fn assisted_modes_suppress_board_update_observations() {
    let samples: Vec<Value> = serde_json::from_str(include_str!(
        "fixtures/detectors/board_update/vacated-origin.json"
    ))
    .unwrap();
    let facts = facts(&samples[0]);
    let registry = DetectorRegistry::new(
        board_update::rules(),
        NonZeroUsize::MIN,
        Duration::from_secs(1),
    )
    .unwrap();
    for mode in ["GUIDED", "STANDARD"] {
        let reports = registry.evaluate(facts.clone(), mode, "MIXED").await;
        assert!(
            reports
                .iter()
                .all(|report| matches!(report.result, RuleResult::NotApplicable("ASSISTED_MODE")))
        );
    }
}

#[tokio::test]
async fn unsupported_branch_prevents_the_rule_from_claiming_complete_coverage() {
    let samples: Vec<Value> = serde_json::from_str(include_str!(
        "fixtures/detectors/board_update/vacated-origin.json"
    ))
    .unwrap();
    let mut snapshot = capture(&samples[0]);
    let mut unsupported = snapshot.nodes["n1"].clone();
    unsupported.node_id = "unknown-branch".into();
    unsupported.r#move = Some("e3e4".into());
    unsupported.children.clear();
    snapshot
        .nodes
        .insert(unsupported.node_id.clone(), unsupported);
    snapshot
        .nodes
        .get_mut("root")
        .unwrap()
        .children
        .push("unknown-branch".into());
    snapshot.candidate_ids.push("unknown-branch".into());
    let registry = DetectorRegistry::new(
        board_update::rules(),
        NonZeroUsize::MIN,
        Duration::from_secs(1),
    )
    .unwrap();
    let reports = registry
        .evaluate(facts_for(&snapshot), "STRICT_OTB", "MIXED")
        .await;
    let origin = reports
        .iter()
        .find(|report| report.rule.id == "VACATED_ORIGIN")
        .unwrap();
    assert!(matches!(
        origin.result,
        RuleResult::NotAssessed("BOARD_HISTORY_UNAVAILABLE")
    ));
}
