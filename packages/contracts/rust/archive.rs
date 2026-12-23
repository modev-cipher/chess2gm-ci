use crate::{
    evidence::{EvidenceMode, ResolutionOutcome},
    exercise::ExerciseDrill,
    training::nullable,
};
#[cfg(feature = "codegen")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
#[cfg(feature = "codegen")]
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveEntryView {
    pub run_id: String,
    pub resolved_at: String,
    pub mode: EvidenceMode,
    pub drill: ExerciseDrill,
    pub outcome: ResolutionOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveListView {
    pub items: Vec<ArchiveEntryView>,
    #[serde(deserialize_with = "nullable")]
    pub next_cursor: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_views_are_closed_and_exclude_findings() {
        let valid = serde_json::json!({
            "items": [{
                "runId": "run-1",
                "resolvedAt": "2026-12-11T09:15:10.000000Z",
                "mode": "STANDARD",
                "drill": "NEXT_MOVE",
                "outcome": "INITIAL_SUCCESS"
            }],
            "nextCursor": null
        });
        assert!(serde_json::from_value::<ArchiveListView>(valid.clone()).is_ok());

        for forbidden in [
            "fault",
            "faults",
            "grade",
            "theme",
            "position",
            "sourceGame",
        ] {
            let mut bad_entry = valid.clone();
            bad_entry["items"][0][forbidden] = serde_json::json!("leaked");
            assert!(serde_json::from_value::<ArchiveListView>(bad_entry).is_err());
        }

        let mut bad_list = valid;
        bad_list["extra"] = serde_json::json!(true);
        assert!(serde_json::from_value::<ArchiveListView>(bad_list).is_err());
    }
}
