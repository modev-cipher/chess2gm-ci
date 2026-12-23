use chess2gm_contracts::{
    evidence::{AuditFault, FaultCode},
    outcome::{FaultFamilyOutcome, FaultFamilyStatus, OutcomeLevel},
    training::{SequenceActor, SequenceMark, SnapshotResponse, TrainingSnapshot},
};

use crate::{
    grading::key::{KeyGradeError, KeyResult, KeyTruthDocument},
    storage::immediate::{ImmediateExercise, KeyGrader},
};

pub struct PlayOutGrader {
    pub not_assessed: bool,
    pub stop_reason: Option<String>,
}

impl KeyGrader for PlayOutGrader {
    fn grader_version(&self) -> &'static str {
        "playout-1"
    }

    fn grade_snapshot(
        &self,
        exercise: &ImmediateExercise,
        snapshot: &TrainingSnapshot,
    ) -> Result<KeyResult, KeyGradeError> {
        let accepted_moves = serde_json::from_value::<KeyTruthDocument>(exercise.truth.clone())
            .map(|d| d.accepted_moves())
            .unwrap_or_default();
        let explanation = self
            .stop_reason
            .as_deref()
            .map(|r| format!("Play-out ended ({r})."))
            .unwrap_or_else(|| "Play-out completed.".to_owned());

        let Some(SnapshotResponse::MoveSequence { marks }) = &snapshot.response else {
            return Err(KeyGradeError::TypeMismatch);
        };

        if self.not_assessed || !exercise.verified {
            return Ok(KeyResult {
                decision: OutcomeLevel::NotAssessed,
                justification: None,
                faults: Vec::new(),
                fault_families: vec![FaultFamilyOutcome {
                    family: "DECISION".into(),
                    status: FaultFamilyStatus::NotAssessed,
                }],
                explanation_key: exercise.exercise_version_id.clone(),
                explanation,
                accepted_moves,
                key_reply: None,
                correct_answer: None,
            });
        }

        let has_player_moves = marks.iter().any(|m| m.by == SequenceActor::Player);
        let any_changed = marks
            .iter()
            .any(|m| m.by == SequenceActor::Player && m.mark == Some(SequenceMark::Changed));
        let all_kept =
            has_player_moves && !any_changed && self.stop_reason.as_deref() != Some("LEFT");

        let (decision, faults, status) = if all_kept {
            (OutcomeLevel::Full, Vec::new(), FaultFamilyStatus::Absent)
        } else {
            let fault_node = marks
                .iter()
                .find(|m| m.by == SequenceActor::Player && m.mark == Some(SequenceMark::Changed))
                .map(|m| m.node_id.clone())
                .unwrap_or_else(|| "root".to_owned());
            (
                OutcomeLevel::NotYet,
                vec![AuditFault {
                    fault_id: "playout-band-changed".into(),
                    code: FaultCode::DecisionNotFull,
                    node_id: fault_node,
                }],
                FaultFamilyStatus::Present,
            )
        };

        Ok(KeyResult {
            decision,
            justification: None,
            faults,
            fault_families: vec![FaultFamilyOutcome {
                family: "DECISION".into(),
                status,
            }],
            explanation_key: exercise.exercise_version_id.clone(),
            explanation,
            accepted_moves,
            key_reply: None,
            correct_answer: None,
        })
    }
}
