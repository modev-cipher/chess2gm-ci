use crate::evidence::EvidenceMode;
#[cfg(feature = "codegen")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
#[cfg(feature = "codegen")]
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VisualAssistance {
    LearningAids,
    TransientTrace,
    RegistrationOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssistancePolicyEntry {
    pub validate_legality: bool,
    pub destination_auto: bool,
    pub legal_menu: bool,
    pub verify_checkpoint: bool,
    pub pre_commit_reminder: bool,
    pub visual_assistance: VisualAssistance,
}

pub const ASSISTANCE_POLICY_GUIDED: AssistancePolicyEntry = AssistancePolicyEntry {
    validate_legality: true,
    destination_auto: true,
    legal_menu: true,
    verify_checkpoint: true,
    pre_commit_reminder: true,
    visual_assistance: VisualAssistance::LearningAids,
};

pub const ASSISTANCE_POLICY_STANDARD: AssistancePolicyEntry = AssistancePolicyEntry {
    validate_legality: true,
    destination_auto: true,
    legal_menu: true,
    verify_checkpoint: false,
    pre_commit_reminder: true,
    visual_assistance: VisualAssistance::TransientTrace,
};

pub const ASSISTANCE_POLICY_STRICT_OTB: AssistancePolicyEntry = AssistancePolicyEntry {
    validate_legality: false,
    destination_auto: false,
    legal_menu: false,
    verify_checkpoint: false,
    pre_commit_reminder: false,
    visual_assistance: VisualAssistance::RegistrationOnly,
};

pub const fn assistance_policy(mode: EvidenceMode) -> AssistancePolicyEntry {
    match mode {
        EvidenceMode::Guided => ASSISTANCE_POLICY_GUIDED,
        EvidenceMode::Standard => ASSISTANCE_POLICY_STANDARD,
        EvidenceMode::StrictOtb => ASSISTANCE_POLICY_STRICT_OTB,
    }
}

pub fn assistance_policy_for_str(mode: &str) -> Option<AssistancePolicyEntry> {
    match mode {
        "GUIDED" => Some(ASSISTANCE_POLICY_GUIDED),
        "STANDARD" => Some(ASSISTANCE_POLICY_STANDARD),
        "STRICT_OTB" => Some(ASSISTANCE_POLICY_STRICT_OTB),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn assistance_policy_values_match_spec_for_all_modes() {
        assert_eq!(
            assistance_policy(EvidenceMode::Guided),
            AssistancePolicyEntry {
                validate_legality: true,
                destination_auto: true,
                legal_menu: true,
                verify_checkpoint: true,
                pre_commit_reminder: true,
                visual_assistance: VisualAssistance::LearningAids,
            }
        );
        assert_eq!(
            assistance_policy(EvidenceMode::Standard),
            AssistancePolicyEntry {
                validate_legality: true,
                destination_auto: true,
                legal_menu: true,
                verify_checkpoint: false,
                pre_commit_reminder: true,
                visual_assistance: VisualAssistance::TransientTrace,
            }
        );
        assert_eq!(
            assistance_policy(EvidenceMode::StrictOtb),
            AssistancePolicyEntry {
                validate_legality: false,
                destination_auto: false,
                legal_menu: false,
                verify_checkpoint: false,
                pre_commit_reminder: false,
                visual_assistance: VisualAssistance::RegistrationOnly,
            }
        );

        assert_eq!(
            assistance_policy_for_str("GUIDED"),
            Some(ASSISTANCE_POLICY_GUIDED)
        );
        assert_eq!(
            assistance_policy_for_str("STANDARD"),
            Some(ASSISTANCE_POLICY_STANDARD)
        );
        assert_eq!(
            assistance_policy_for_str("STRICT_OTB"),
            Some(ASSISTANCE_POLICY_STRICT_OTB)
        );
    }

    #[test]
    fn unknown_modes_return_none_with_no_default() {
        for bad in ["", "guided", "STRICT", "ASSISTED", "UNKNOWN"] {
            assert_eq!(assistance_policy_for_str(bad), None, "{bad}");
        }
    }

    #[test]
    fn assistance_policy_matches_shared_fixture() {
        let fixture: BTreeMap<String, AssistancePolicyEntry> =
            serde_json::from_str(include_str!("../fixtures/assistance-policy.json")).unwrap();
        assert_eq!(fixture.len(), 3);
        for (mode, expected) in fixture {
            assert_eq!(assistance_policy_for_str(&mode), Some(expected), "{mode}");
        }
    }
}
