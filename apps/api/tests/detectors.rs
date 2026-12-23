use chess2gm_api::grading::{
    detectors::{Applicability, Detection, Detector, DetectorRegistry, RuleResult},
    facts::{Facts, NodeFacts, ObjectiveFact},
    rubric::RubricV2,
};
use std::{collections::BTreeMap, num::NonZeroUsize, sync::Arc, time::Duration};

#[derive(Clone, Copy)]
enum Behavior {
    Observed,
    AssistedOnlyExclusion,
    MissingEvidence,
    Panic,
    Slow,
    InvalidEvidence,
}

struct FixtureRule {
    id: &'static str,
    behavior: Behavior,
}

impl Detector for FixtureRule {
    fn id(&self) -> &'static str {
        self.id
    }
    fn family(&self) -> &'static str {
        "FIXTURE"
    }
    fn version(&self) -> &'static str {
        "1"
    }
    fn source_ids(&self) -> &'static [&'static str] {
        &["SYNTHETIC_FIXTURE"]
    }

    fn applicable(&self, _: &Facts, mode: &str, _: &str) -> Applicability {
        match self.behavior {
            Behavior::AssistedOnlyExclusion if mode != "STRICT_OTB" => {
                Applicability::NotApplicable("ASSISTED_MODE")
            }
            Behavior::MissingEvidence => Applicability::NotAssessed("MISSING_EVIDENCE"),
            _ => Applicability::Applicable,
        }
    }

    fn detect(&self, _: &Facts, _: Option<&RubricV2>) -> Result<Vec<Detection>, &'static str> {
        match self.behavior {
            Behavior::Panic => panic!("synthetic rule panic"),
            Behavior::Slow => std::thread::sleep(Duration::from_millis(150)),
            _ => {}
        }
        let node = if matches!(self.behavior, Behavior::InvalidEvidence) {
            "absent"
        } else {
            "root"
        };
        Ok(vec![Detection {
            evidence_node_ids: vec![node.into()],
            blocking_slot: Some("authored-slot".into()),
            detail: None,
        }])
    }
}

fn capture() -> Arc<Facts> {
    Arc::new(Facts {
        nodes: BTreeMap::from([(
            "root".into(),
            NodeFacts {
                mode: "STANDARD".into(),
                parent_node_id: None,
                ply: 0,
                movement: None,
                legal_fen: None,
                board_anchor: "root".into(),
                corruption: None,
                first_illegal_ply: None,
                attributes: None,
                declared_verdict: None,
                objective: ObjectiveFact::Unknown,
            },
        )]),
        committed_node_id: None,
        required_replies: Vec::new(),
        equal_history_groups: Vec::new(),
    })
}

fn fixture(entries: &[(&'static str, Behavior)], timeout: Duration) -> DetectorRegistry {
    let rules = entries
        .iter()
        .map(|&(id, behavior)| Arc::new(FixtureRule { id, behavior }) as Arc<dyn Detector>)
        .collect();
    DetectorRegistry::new(rules, NonZeroUsize::MIN, timeout).unwrap()
}

#[tokio::test]
async fn registry_keeps_modes_missing_evidence_and_blocking_slots_distinct() {
    let detectors = fixture(
        &[
            ("z-duplicate", Behavior::Observed),
            ("a-first", Behavior::Observed),
            ("b-assisted", Behavior::AssistedOnlyExclusion),
            ("c-missing", Behavior::MissingEvidence),
        ],
        Duration::from_secs(1),
    );
    let results = detectors.evaluate(capture(), "STANDARD", "MIXED").await;
    assert_eq!(
        results
            .iter()
            .map(|entry| entry.rule.id)
            .collect::<Vec<_>>(),
        ["a-first", "b-assisted", "c-missing", "z-duplicate"]
    );
    let RuleResult::Observed(first) = &results[0].result else {
        panic!("Expected observed evidence")
    };
    assert_eq!(first[0].rule_id, "a-first");
    assert_eq!(first[0].rule_version, "1");
    assert_eq!(first[0].evidence_node_ids, ["root"]);
    assert!(first[0].blocks());
    assert!(matches!(
        results[1].result,
        RuleResult::NotApplicable("ASSISTED_MODE")
    ));
    assert!(matches!(
        results[2].result,
        RuleResult::NotAssessed("MISSING_EVIDENCE")
    ));
    let RuleResult::Observed(duplicate) = &results[3].result else {
        panic!("Expected retained evidence")
    };
    assert!(!duplicate[0].blocks());
}

#[tokio::test]
async fn registry_isolates_panics_timeouts_and_invalid_evidence() {
    let detectors = fixture(
        &[
            ("a-panic", Behavior::Panic),
            ("b-invalid", Behavior::InvalidEvidence),
            ("c-later", Behavior::Observed),
        ],
        Duration::from_secs(1),
    );
    let results = detectors.evaluate(capture(), "STRICT_OTB", "MIXED").await;
    assert!(matches!(
        results[0].result,
        RuleResult::NotAssessed("DETECTOR_PANICKED")
    ));
    assert!(matches!(
        results[1].result,
        RuleResult::NotAssessed("INVALID_DETECTOR_EVIDENCE")
    ));
    assert!(matches!(results[2].result, RuleResult::Observed(_)));

    let timeout = fixture(&[("slow", Behavior::Slow)], Duration::from_millis(15));
    let results = timeout.evaluate(capture(), "STRICT_OTB", "MIXED").await;
    assert!(matches!(
        results[0].result,
        RuleResult::NotAssessed("DETECTOR_TIMEOUT")
    ));
}
