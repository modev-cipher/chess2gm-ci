use chess2gm_api::audit::planner::{
    ExerciseAssessment, HumanPolicyContext, Plan, PlanError, PlanSource, PlannedUnit,
    RequiredReply, WorkKind, plan,
};
use chess2gm_api::{
    audit::evaluator::RecordedWork,
    grading::{
        detectors::{
            DetectorRegistry, ObservationDetail, RuleResult, candidates,
            forcing_reply::ForcingReply,
        },
        facts::{Facts, FactsError, ObjectiveFact, build_facts},
        rubric::{RubricV2, parse_rubric},
        score::{SlotResult, score},
    },
};
use chess2gm_contracts::{
    PositionHistory,
    evidence::GradeV2,
    training::{NodeLegality, TrainingSnapshot},
    worker::{WorkerBudget, work_input_sha256},
};
use chess2gm_domain::derive_legality;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    num::{NonZeroU32, NonZeroUsize},
    sync::Arc,
    time::Duration,
};

const SNAPSHOT_HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const EVALUATOR_HASH: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn capture() -> TrainingSnapshot {
    let corpus: Vec<Value> = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let fixture = corpus
        .iter()
        .find(|case| case["id"] == "submitted")
        .unwrap();
    serde_json::from_str(fixture["input"].as_str().unwrap()).unwrap()
}

fn budget() -> WorkerBudget {
    serde_json::from_value(
        json!({"timeMs":1000,"nodes":100000,"threads":1,"hashMiB":64,"multiPv":2}),
    )
    .unwrap()
}

fn stored_facts(snapshot: &TrainingSnapshot) -> BTreeMap<String, NodeLegality> {
    let history = PositionHistory {
        start_fen: snapshot.history.start_fen.clone(),
        moves: snapshot.history.moves.clone(),
        completeness: snapshot.history.completeness.clone(),
    };
    derive_legality(&snapshot.root_fen, &history, &snapshot.nodes).unwrap()
}

fn make_plan(
    snapshot: &TrainingSnapshot,
    exercise: Option<&ExerciseAssessment<'_>>,
    max: usize,
) -> Result<Plan, PlanError> {
    plan(
        PlanSource {
            snapshot,
            snapshot_sha256: SNAPSHOT_HASH,
            evaluator_manifest_sha256: EVALUATOR_HASH,
            budget: &budget(),
            max_work_units: max,
        },
        Some(&stored_facts(snapshot)),
        exercise,
    )
}

fn inputs(plan: &Plan, kind: WorkKind) -> Vec<Value> {
    plan.units
        .iter()
        .filter(|unit| unit.kind() == kind)
        .map(|unit| plan.unit_input(unit))
        .collect()
}

fn clear_capture(snapshot: &mut TrainingSnapshot) {
    snapshot.nodes.retain(|id, _| id == "root");
    snapshot.nodes.get_mut("root").unwrap().children.clear();
    snapshot.candidate_ids.clear();
    snapshot.committed_node_id = None;
}

fn enter_line(snapshot: &mut TrainingSnapshot, prefix: &str, moves: &[&str]) {
    let mut parent = "root".to_owned();
    for (offset, movement) in moves.iter().enumerate() {
        let mut node = snapshot.nodes["root"].clone();
        let ply = offset + 1;
        let id = format!("{prefix}{ply}");
        node.node_id = id.clone();
        node.parent_id = Some(parent.clone());
        node.ply = ply as u32;
        node.r#move = Some((*movement).into());
        node.input = "ORIGIN_TARGET_TAP".into();
        node.children.clear();
        snapshot
            .nodes
            .get_mut(&parent)
            .unwrap()
            .children
            .push(id.clone());
        snapshot.nodes.insert(id.clone(), node);
        if ply == 1 {
            snapshot.candidate_ids.push(id.clone());
            snapshot.committed_node_id.get_or_insert_with(|| id.clone());
        }
        parent = id;
    }
}

fn assert_facts(name: &str, snapshot: &TrainingSnapshot, plan: &Plan, with_result: bool) {
    let records = if with_result {
        fixture_results(plan)
    } else {
        Vec::new()
    };
    let actual = facts_projection(&build_facts(snapshot, plan, &records).unwrap());
    let golden: Value = serde_json::from_str(include_str!("fixtures/symbolic-facts.json")).unwrap();
    assert_eq!(actual, golden[name], "{name}");
}

fn fixture_results(plan: &Plan) -> Vec<RecordedWork> {
    plan.units
        .iter()
        .filter_map(|unit| {
            let input = plan.unit_input(unit);
            let descriptor = &input["descriptor"];
            let is_root = unit.kind() == WorkKind::EnteredNode && descriptor["nodeId"] == "root";
            let is_reply = unit.kind() == WorkKind::RequiredReply;
            if !is_root && !is_reply {
                return None;
            }
            Some(scored_result(
                unit,
                descriptor,
                &json!({"kind":"CP","cp":25,"perspective":"ROOT_SIDE","bound":"EXACT"}),
            ))
        })
        .collect()
}

fn scored_result(unit: &PlannedUnit, descriptor: &Value, score: &Value) -> RecordedWork {
    RecordedWork {
        coverage_key: unit.coverage_key.clone(),
        kind: unit.kind(),
        descriptor: descriptor.clone(),
        payload: json!({
            "schemaVersion":"2.0.0","jobId":"fixture-job","workUnitId":unit.coverage_key,
            "submissionId":"fixture-submission","inputSha256":SNAPSHOT_HASH,
            "workInputSha256":unit.input_sha256,"evaluatorManifestSha256":EVALUATOR_HASH,
            "leaseToken":1,"coverageKey":unit.coverage_key,"status":"COMPLETE",
            "terminal":null,"error":null,"score":score,
            "achieved":{"nodes":100000,"depth":10,"elapsedMs":120}
        }),
    }
}

#[tokio::test]
async fn forcing_replies_match_authored_work_and_objective_fixture_controls() {
    let fixtures: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/detectors/forcing-replies.json")).unwrap();
    let registry = DetectorRegistry::new(
        vec![Arc::new(ForcingReply::new(NonZeroU32::new(140).unwrap()))],
        NonZeroUsize::MIN,
        Duration::from_secs(1),
    )
    .unwrap();
    for fixture in fixtures {
        let mut snapshot = capture();
        clear_capture(&mut snapshot);
        let fen = fixture["fen"].as_str().unwrap();
        snapshot.root_fen = fen.into();
        snapshot.history.start_fen = fen.into();
        snapshot.history.moves.clear();
        snapshot.nodes.get_mut("root").unwrap().strict_fen = Some(fen.into());
        let line: Vec<_> = fixture["line"]
            .as_array()
            .unwrap()
            .iter()
            .map(|movement| movement.as_str().unwrap())
            .collect();
        enter_line(&mut snapshot, "n", &line);
        let required: Vec<_> = fixture["reply"]
            .as_str()
            .map(|movement| RequiredReply {
                parent_path: vec![line[0].into()],
                movement: movement.into(),
            })
            .into_iter()
            .collect();
        let planned = make_plan(
            &snapshot,
            Some(&ExerciseAssessment {
                rubric_sha256: SNAPSHOT_HASH,
                required_replies: &required,
                required_human_policy: None,
            }),
            8,
        )
        .unwrap();
        let records: Vec<_> = planned
            .units
            .iter()
            .filter_map(|unit| {
                let input = planned.unit_input(unit);
                let descriptor = &input["descriptor"];
                let score = match unit.kind() {
                    WorkKind::EnteredNode => &fixture["scores"][descriptor["nodeId"].as_str()?],
                    WorkKind::RequiredReply => &fixture["scores"]["reply"],
                    _ => return None,
                };
                (!score.is_null()).then(|| scored_result(unit, descriptor, score))
            })
            .collect();
        let facts = build_facts(&snapshot, &planned, &records).unwrap();
        assert_eq!(
            facts
                .nodes
                .values()
                .filter(|node| node.legal_fen.is_some())
                .count(),
            line.len() + 1,
            "{}",
            fixture["id"],
        );
        assert_eq!(
            facts.required_replies.len(),
            required.len(),
            "{}",
            fixture["id"]
        );
        let reports = registry
            .evaluate(
                Arc::new(facts),
                &snapshot.mode,
                fixture["drill"].as_str().unwrap_or("FIND_THE_WIN"),
            )
            .await;
        let actual = match &reports[0].result {
            RuleResult::Observed(items) => {
                assert!(items.iter().all(|item| !item.blocks()));
                json!(
                    items
                        .iter()
                        .map(|item| &item.evidence_node_ids)
                        .collect::<Vec<_>>()
                )
            }
            RuleResult::NotApplicable(reason) => {
                assert_eq!(fixture["drill"], "NEXT_MOVE");
                json!(reason)
            }
            RuleResult::NotAssessed(reason) => {
                assert_ne!(fixture["drill"], "NEXT_MOVE");
                json!(reason)
            }
        };
        assert_eq!(actual, fixture["expected"], "{}", fixture["id"]);
    }
}

#[tokio::test]
async fn candidate_detectors_use_only_final_tree_and_authored_first_moves() {
    let fixtures: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/detectors/candidates.json")).unwrap();
    let registry = DetectorRegistry::new(
        candidates::rules(),
        NonZeroUsize::MIN,
        Duration::from_secs(1),
    )
    .unwrap();
    for fixture in fixtures {
        let mut snapshot = capture();
        clear_capture(&mut snapshot);
        if let Some(mode) = fixture["mode"].as_str() {
            snapshot.mode = mode.into();
            snapshot.nodes.get_mut("root").unwrap().mode = mode.into();
        }
        for (index, line) in fixture["lines"].as_array().unwrap().iter().enumerate() {
            let movements: Vec<_> = line
                .as_array()
                .unwrap()
                .iter()
                .map(|movement| movement.as_str().unwrap())
                .collect();
            enter_line(&mut snapshot, &format!("line-{index}-"), &movements);
        }
        let committed = format!("line-{}-1", fixture["commit"].as_u64().unwrap_or(0));
        snapshot.committed_node_id = Some(committed.clone());
        let plan = make_plan(&snapshot, None, 16).unwrap();
        let facts = Arc::new(build_facts(&snapshot, &plan, &[]).unwrap());
        let rubric = candidate_fixture_rubric(&fixture, &snapshot);
        let reports = registry
            .evaluate_with_rubric(facts, &snapshot.mode, &snapshot.drill, rubric.map(Arc::new))
            .await;
        for report in reports {
            let (key, actual) = match (report.rule.id, report.result) {
                ("FIRST_PLY_CANDIDATE_COUNT", RuleResult::Observed(observations)) => {
                    assert_eq!(observations.len(), 1);
                    let observation = &observations[0];
                    assert!(!observation.blocks());
                    let Some(ObservationDetail::CandidateCount(count)) = observation.detail else {
                        panic!("missing candidate count");
                    };
                    let expected_ids: Vec<_> =
                        (0..count).map(|index| format!("line-{index}-1")).collect();
                    assert_eq!(observation.evidence_node_ids, expected_ids);
                    ("count", json!(count))
                }
                ("COMMITTED_CANDIDATE_ACCEPTANCE", result) => (
                    "accepted",
                    match result {
                        RuleResult::Observed(observations) => {
                            assert_eq!(observations.len(), 1);
                            assert!(!observations[0].blocks());
                            assert_eq!(observations[0].evidence_node_ids, [committed.as_str()]);
                            let Some(ObservationDetail::CommittedCandidateAccepted(accepted)) =
                                observations[0].detail
                            else {
                                panic!("missing committed membership");
                            };
                            json!(accepted)
                        }
                        RuleResult::NotAssessed(reason) => json!(reason),
                        _ => panic!("unexpected committed rule status"),
                    },
                ),
                ("REQUIRED_CANDIDATE_MISSING", result) => (
                    "missing",
                    match result {
                        RuleResult::Observed(observations) => json!(
                            observations
                                .iter()
                                .map(|observation| {
                                    assert_eq!(observation.evidence_node_ids, ["root"]);
                                    observation.blocking_slot.as_deref().unwrap()
                                })
                                .collect::<Vec<_>>()
                        ),
                        RuleResult::NotAssessed(reason) => json!(reason),
                        _ => panic!("unexpected required rule status"),
                    },
                ),
                _ => panic!("unexpected candidate rule"),
            };
            assert_eq!(actual, fixture[key], "{} {key}", fixture["id"]);
        }
    }
}

fn candidate_fixture_rubric(fixture: &Value, snapshot: &TrainingSnapshot) -> Option<RubricV2> {
    let items = fixture["items"].as_array()?;
    let items: Vec<_> = items
        .iter()
        .map(|item| {
            let alternatives: Vec<_> = item["paths"]
                .as_array()
                .unwrap()
                .iter()
                .map(|path| json!({"moves":path,"verificationDigest":SNAPSHOT_HASH}))
                .collect();
            json!({
                "itemId":item["id"], "points":1, "required":item["required"],
                "alternatives":alternatives, "transpositionPolicy":"EXACT_HISTORY",
                "applicability":item["applicability"].as_str().unwrap_or("ASSESSED")
            })
        })
        .collect();
    let bonus: Vec<_> = fixture["bonus"]
        .as_array()
        .map(|path| {
            json!({
                "itemId":"fixture-bonus","points":1,
                "alternatives":[{"moves":path,"verificationDigest":SNAPSHOT_HASH}]
            })
        })
        .into_iter()
        .collect();
    Some(
        parse_rubric(
            &json!({
                "rubricId":"candidate-rubric","version":"1","positionId":snapshot.position_id,
                "trainingSide":"w","goal":"MIXED","drawClaimPolicy":"OPTIMAL_CLAIM",
                "maxBasePoints":items.len(), "items":items, "bonusItems":bonus,
                "source":{"sourceId":"synthetic","rights":"SYNTHETIC","locator":"candidate fixture"}
            }),
            &snapshot.root_fen,
        )
        .unwrap(),
    )
}

#[test]
fn rubric_scoring_matches_shared_credit_and_coverage_cases() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/rubrics/scoring.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let authored = &fixture["rubrics"][case["rubric"].as_str().unwrap()];
        let mut snapshot = capture();
        clear_capture(&mut snapshot);
        snapshot.position_id = authored["positionId"].as_str().unwrap().into();
        if let Some(mode) = case["mode"].as_str() {
            snapshot.mode = mode.into();
            snapshot.nodes.get_mut("root").unwrap().mode = mode.into();
        }
        for (index, path) in case["paths"].as_array().unwrap().iter().enumerate() {
            let moves: Vec<_> = path
                .as_array()
                .unwrap()
                .iter()
                .map(|movement| movement.as_str().unwrap())
                .collect();
            enter_line(&mut snapshot, &format!("line-{index}-"), &moves);
        }
        let planned = make_plan(&snapshot, None, 32).unwrap();
        let unknown: Vec<_> = case["unknown"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|id| id.as_str().unwrap())
            .collect();
        let evidence: Vec<_> = planned
            .units
            .iter()
            .filter(|unit| unit.kind() == WorkKind::EnteredNode)
            .filter_map(|unit| {
                let input = planned.unit_input(unit);
                let descriptor = &input["descriptor"];
                let node = descriptor["nodeId"].as_str().unwrap();
                (!unknown.contains(&node)).then(|| {
                    scored_result(
                        unit,
                        descriptor,
                        &json!({"kind":"CP","cp":30,"perspective":"ROOT_SIDE","bound":"EXACT"}),
                    )
                })
            })
            .collect();
        let facts = build_facts(&snapshot, &planned, &evidence).unwrap();
        let rubric = parse_rubric(authored, &snapshot.root_fen).unwrap();
        let result = score(&rubric, &facts);
        if let Some(error) = case["error"].as_str() {
            assert_eq!(result.err(), Some(error), "{id}");
            continue;
        }
        let result = result.unwrap();
        let expected_grade = case["grade"].as_object().map(|case_grade| {
            let mut expected = case_grade.clone();
            expected.insert("rubricId".into(), authored["rubricId"].clone());
            expected.insert("rubricVersion".into(), authored["version"].clone());
            expected.insert("maxBasePoints".into(), authored["maxBasePoints"].clone());
            serde_json::from_value::<GradeV2>(json!(expected)).unwrap()
        });
        assert_eq!(
            serde_json::to_value(&result.grade).unwrap(),
            serde_json::to_value(expected_grade).unwrap(),
            "{id}"
        );
        let actual_slots: Vec<_> = result
            .slots
            .iter()
            .map(|slot| {
                assert!(facts.nodes.contains_key(&slot.evidence_node_id), "{id}");
                match slot.result {
                    SlotResult::Matched { full: true, .. } => "FULL",
                    SlotResult::Matched { full: false, .. } => "PARTIAL",
                    SlotResult::Unmet => "UNMET",
                    SlotResult::NotAssessed(_) => "NOT_ASSESSED",
                }
            })
            .collect();
        assert_eq!(json!(actual_slots), case["slots"], "{id}");
    }
}

fn facts_projection(facts: &Facts) -> Value {
    let known = |fact: &ObjectiveFact| matches!(fact, ObjectiveFact::Known(_));
    let nodes: BTreeMap<_,_> = facts.nodes.iter().map(|(id,node)| {
        let attributes = node.attributes.as_ref().map(|attr| json!({
            "capture":attr.capture,"check":attr.check,"promotion":attr.promotion,
        }));
        (id,json!({
            "mode":node.mode,"legalFen":node.legal_fen,"boardAnchor":node.board_anchor,
            "corruption":node.corruption,"firstIllegalPly":node.first_illegal_ply,
            "attributes":attributes,"declaredVerdict":node.declared_verdict,"objectiveKnown":known(&node.objective),
        }))
    }).collect();
    let replies: Vec<_> = facts
        .required_replies
        .iter()
        .map(|reply| {
            json!({
                "parentNodeId":reply.parent_node_id,"move":reply.movement,
                "fen":reply.fen,"objectiveKnown":known(&reply.objective),
            })
        })
        .collect();
    json!({"nodes":nodes,"replies":replies,"equalHistoryGroups":facts.equal_history_groups})
}

#[test]
fn single_line_includes_an_omitted_authored_reply_at_the_legal_node() {
    let snapshot = capture();
    let replies = [RequiredReply {
        parent_path: vec!["e2e4".into()],
        movement: "e7e5".into(),
    }];
    let exercise = ExerciseAssessment {
        rubric_sha256: SNAPSHOT_HASH,
        required_replies: &replies,
        required_human_policy: None,
    };
    let planned = make_plan(&snapshot, Some(&exercise), 5).unwrap();
    assert!(planned.can_assess);
    assert_eq!(planned.units.len(), 5);
    let replies = inputs(&planned, WorkKind::RequiredReply);
    assert_eq!(replies.len(), 1);
    let reply = &replies[0]["descriptor"];
    assert_eq!(reply["nodeId"], "n1");
    assert_eq!(reply["movesFromRoot"], json!(["e2e4", "e7e5"]));
    assert_eq!(
        reply["fen"],
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
    );
    assert_eq!(reply["rootFen"], snapshot.root_fen);
    assert_eq!(reply["history"]["moves"], json!([]));
    assert_eq!(inputs(&planned, WorkKind::Rubric).len(), 1);
    assert!(inputs(&planned, WorkKind::HumanPolicy).is_empty());
    assert_eq!(
        planned.plan_sha256,
        make_plan(&snapshot, Some(&exercise), 5)
            .unwrap()
            .plan_sha256
    );
    assert!(matches!(
        make_plan(&snapshot, Some(&exercise), 4),
        Err(PlanError::PlanBudget)
    ));
    for unit in &planned.units {
        let descriptor = planned.unit_input(unit)["descriptor"].to_string();
        assert_eq!(unit.input_sha256, work_input_sha256(&descriptor).unwrap());
    }
    assert_facts("single-line", &snapshot, &planned, true);
}

#[test]
fn branching_transpositions_preserve_distinct_paths_and_work_identity() {
    let mut snapshot = capture();
    clear_capture(&mut snapshot);
    enter_line(&mut snapshot, "a", &["g1f3", "g8f6", "b1c3", "b8c6"]);
    enter_line(&mut snapshot, "b", &["b1c3", "b8c6", "g1f3", "g8f6"]);
    let planned = make_plan(&snapshot, None, 32).unwrap();
    let entries = inputs(&planned, WorkKind::EnteredNode);
    assert_eq!(entries.len(), 9);
    let a = entries
        .iter()
        .find(|entry| entry["descriptor"]["nodeId"] == "a4")
        .unwrap();
    let b = entries
        .iter()
        .find(|entry| entry["descriptor"]["nodeId"] == "b4")
        .unwrap();
    assert_eq!(a["descriptor"]["fen"], b["descriptor"]["fen"]);
    assert_ne!(
        a["descriptor"]["movesFromRoot"],
        b["descriptor"]["movesFromRoot"]
    );
    assert_ne!(a["workInputSha256"], b["workInputSha256"]);
    assert_facts("transpositions", &snapshot, &planned, false);
}

#[test]
fn strict_ghost_origin_and_descendants_are_never_dispatched() {
    let mut snapshot = capture();
    clear_capture(&mut snapshot);
    snapshot.mode = "STRICT_OTB".into();
    snapshot.nodes.get_mut("root").unwrap().mode = snapshot.mode.clone();
    enter_line(&mut snapshot, "ghost", &["a3a4", "e7e5"]);
    enter_line(&mut snapshot, "real", &["e2e4"]);
    let planned = make_plan(&snapshot, None, 8).unwrap();
    let entries = inputs(&planned, WorkKind::EnteredNode);
    let ids: std::collections::BTreeSet<_> = entries
        .iter()
        .map(|unit| unit["descriptor"]["nodeId"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["root", "real1"].into_iter().collect());
    let mut fabricated = stored_facts(&snapshot);
    fabricated.get_mut("ghost1").unwrap().strict_fen = Some(snapshot.root_fen.clone());
    let result = plan(
        PlanSource {
            snapshot: &snapshot,
            snapshot_sha256: SNAPSHOT_HASH,
            evaluator_manifest_sha256: EVALUATOR_HASH,
            budget: &budget(),
            max_work_units: 8,
        },
        Some(&fabricated),
        None,
    );
    assert!(matches!(result, Err(PlanError::InvalidLegalityFacts)));
    assert_facts("strict-ghost", &snapshot, &planned, false);
}

#[test]
fn full_rules_history_keeps_4096_verified_plies_separate_from_the_entered_move() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/maximum-history.json")).unwrap();
    let mut snapshot = capture();
    clear_capture(&mut snapshot);
    snapshot.root_fen = fixture["rootFen"].as_str().unwrap().into();
    snapshot.nodes.get_mut("root").unwrap().strict_fen = Some(snapshot.root_fen.clone());
    snapshot.history.start_fen = fixture["startFen"].as_str().unwrap().into();
    snapshot.history.moves = serde_json::from_value(fixture["moves"].clone()).unwrap();
    assert_eq!(snapshot.history.moves.len(), 4096);
    snapshot.history.completeness = "COMPLETE".into();
    enter_line(&mut snapshot, "a", &[fixture["nextMove"].as_str().unwrap()]);
    let planned = make_plan(&snapshot, None, 3).unwrap();
    let entries = inputs(&planned, WorkKind::EnteredNode);
    let leaf = entries
        .iter()
        .find(|entry| entry["descriptor"]["nodeId"] == "a1")
        .unwrap();
    assert_eq!(leaf["descriptor"]["history"]["moves"], fixture["moves"]);
    assert_eq!(
        leaf["descriptor"]["movesFromRoot"],
        json!([fixture["nextMove"]])
    );
    assert_eq!(leaf["descriptor"]["fen"], fixture["targetFen"]);
    assert_facts("maximum-history", &snapshot, &planned, false);
}

#[test]
fn missing_exercise_stays_structural_and_human_work_requires_an_explicit_scope() {
    let snapshot = capture();
    let structural = make_plan(&snapshot, None, 3).unwrap();
    assert_eq!(structural.units.len(), 3);
    assert!(!structural.can_assess);
    assert!(inputs(&structural, WorkKind::Rubric).is_empty());
    assert!(inputs(&structural, WorkKind::HumanPolicy).is_empty());

    let model = HumanPolicyContext {model_sha256:SNAPSHOT_HASH.into(),preprocessing_version:"v1".into(),
        ordered_model_fens:vec![snapshot.root_fen.clone()],available_prior_plies:0,
        ratings:serde_json::from_value(json!({"sourceScale":"LICHESS","timeControl":null,"selfRating":1500,"opponentRating":null})).unwrap(),
    };
    let exercise = ExerciseAssessment {
        rubric_sha256: SNAPSHOT_HASH,
        required_replies: &[],
        required_human_policy: Some(&model),
    };
    let complete = make_plan(&snapshot, Some(&exercise), 5).unwrap();
    let human = inputs(&complete, WorkKind::HumanPolicy);
    assert!(complete.can_assess);
    assert_eq!(human.len(), 1);
    assert_eq!(
        human[0]["descriptor"]["inference"]["modelSha256"],
        SNAPSHOT_HASH
    );
    assert_ne!(complete.plan_sha256, structural.plan_sha256);
    assert_facts("structural", &snapshot, &structural, false);
}

#[test]
fn facts_group_equal_histories_and_keep_under_budget_results_unknown() {
    let mut snapshot = capture();
    clear_capture(&mut snapshot);
    enter_line(&mut snapshot, "a", &["e2e4"]);
    enter_line(&mut snapshot, "b", &["e2e4"]);
    let plan = make_plan(&snapshot, None, 4).unwrap();
    let mut records = fixture_results(&plan);
    records[0].payload["status"] = json!("PARTIAL");
    let result = build_facts(&snapshot, &plan, &records).unwrap();
    assert_eq!(
        result.equal_history_groups,
        [vec!["a1".to_owned(), "b1".to_owned()]]
    );
    assert!(matches!(
        result.nodes["root"].objective,
        ObjectiveFact::Unknown
    ));

    records[0].payload["workInputSha256"] = json!("0".repeat(64));
    assert!(matches!(
        build_facts(&snapshot, &plan, &records),
        Err(FactsError::ResultMismatch)
    ));
    snapshot.lifecycle = "DRAFT".into();
    assert!(matches!(
        build_facts(&snapshot, &plan, &[]),
        Err(FactsError::InvalidCapture)
    ));
}

#[test]
fn facts_distinguish_en_passant_castling_and_checking_promotion() {
    let before = [
        (
            "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "e5d6",
            true,
            false,
            None,
        ),
        (
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "e1g1",
            false,
            false,
            None,
        ),
        (
            "7k/P7/8/8/8/8/8/4K3 w - - 0 1",
            "a7a8q",
            false,
            true,
            Some('q'),
        ),
    ];
    for (fen, movement, capture_expected, check, promotion) in before {
        let mut snapshot = capture();
        clear_capture(&mut snapshot);
        snapshot.root_fen = fen.into();
        snapshot.history.start_fen = fen.into();
        snapshot.nodes.get_mut("root").unwrap().strict_fen = Some(fen.into());
        enter_line(&mut snapshot, "a", &[movement]);
        snapshot.nodes.get_mut("a1").unwrap().declared_eval = Some("UNCLEAR".into());
        let plan = make_plan(&snapshot, None, 3).unwrap();
        let facts = build_facts(&snapshot, &plan, &[]).unwrap();
        let actual = facts.nodes["a1"].attributes.as_ref().unwrap();
        assert_eq!(
            facts.nodes["a1"].declared_verdict.as_deref(),
            Some("UNCLEAR")
        );
        assert_eq!(
            (actual.capture, actual.check, actual.promotion),
            (capture_expected, check, promotion)
        );
    }
}
