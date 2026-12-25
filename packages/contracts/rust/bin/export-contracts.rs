use chess2gm_contracts::archive::{ArchiveEntryView, ArchiveListView};
use chess2gm_contracts::training::{
    MoveCorruption, NodeLegality, SequenceActor, SequenceMark, SnapshotAnswer, SnapshotBand,
    SnapshotMoveMark, SnapshotResponse, TrainingHistory, TrainingNode, TrainingQuestion,
    TrainingSnapshot,
};
use chess2gm_contracts::{
    ApiVersion, AppliedMove, ApplyMoveRequest, ClassifyIllegalRequest, ClassifyIllegalResult,
    DeriveLegalityRequest, DrawState, HealthResponse, HealthService, HealthStatus,
    HistoryReplayRequest, LegalMovesRequest, LegalMovesResult, PositionHistory, ReplayRequest,
    ReplayResult, Terminal,
};
use chess2gm_contracts::{
    exercise::{
        AnswerKind, ClosedAnswerPrompt, ClosedAnswerType, ExerciseDrill, ExerciseInteraction,
        ExercisePrompt, PromptOption, ReviewPolicy,
    },
    outcome::OutcomeLevel,
    policy::{AssistancePolicyEntry, VisualAssistance},
    views::{
        BlindCheckAction, BlindCheckPrompt, BlindCheckView, ImmediateReviewView, LearnerReviewView,
        LineMoveVerdict, LinePlayedMove, LineReview, LineSolutionStep, OperationalAction,
        OperationalView, PinpointTier, PinpointView, RecallSoundness, RecallSoundnessStatus,
        ReceiptAlternative, ReceiptSlotBreakdown, ReceiptSourceGame, ReceiptView, RunContext,
        RunMoveEntry, RunMoveProgressView, RunMoveView, RunPurpose, RunStartExercise,
        RunStartPosition, RunStartView, SelfCheckAction, SelfCheckPrompt, SelfCheckView,
        SparringAction, SparringView,
    },
};
use std::{fs, path::PathBuf};
use ts_rs::{Config, TS};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Optional output root lets drift checks compare without touching committed files.
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    fs::create_dir_all(root.join("src"))?;
    let config = Config::default();
    let declarations = [
        ApiVersion::decl(&config),
        HealthService::decl(&config),
        HealthStatus::decl(&config),
        HealthResponse::decl(&config),
        Terminal::decl(&config),
        DrawState::decl(&config),
        ReplayRequest::decl(&config),
        PositionHistory::decl(&config),
        HistoryReplayRequest::decl(&config),
        ReplayResult::decl(&config),
        LegalMovesRequest::decl(&config),
        LegalMovesResult::decl(&config),
        ApplyMoveRequest::decl(&config),
        AppliedMove::decl(&config),
        ClassifyIllegalRequest::decl(&config),
        ClassifyIllegalResult::decl(&config),
        DeriveLegalityRequest::decl(&config),
        TrainingHistory::decl(&config),
        TrainingQuestion::decl(&config),
        MoveCorruption::decl(&config),
        NodeLegality::decl(&config),
        TrainingNode::decl(&config),
        SnapshotBand::decl(&config),
        SequenceActor::decl(&config),
        SequenceMark::decl(&config),
        SnapshotAnswer::decl(&config),
        SnapshotMoveMark::decl(&config),
        SnapshotResponse::decl(&config),
        TrainingSnapshot::decl(&config),
        SafeInt::decl(&config),
        EvidenceMode::decl(&config),
        EvidenceDrill::decl(&config),
        ExerciseDrill::decl(&config),
        ExerciseInteraction::decl(&config),
        AnswerKind::decl(&config),
        ReviewPolicy::decl(&config),
        ClosedAnswerType::decl(&config),
        PromptOption::decl(&config),
        ClosedAnswerPrompt::decl(&config),
        ExercisePrompt::decl(&config),
        RunPurpose::decl(&config),
        RunContext::decl(&config),
        RunStartPosition::decl(&config),
        RunStartExercise::decl(&config),
        RunStartView::decl(&config),
        OperationalAction::decl(&config),
        OperationalView::decl(&config),
        BlindCheckPrompt::decl(&config),
        BlindCheckAction::decl(&config),
        BlindCheckView::decl(&config),
        SelfCheckPrompt::decl(&config),
        SelfCheckAction::decl(&config),
        SelfCheckView::decl(&config),
        PinpointTier::decl(&config),
        PinpointView::decl(&config),
        SparringAction::decl(&config),
        SparringView::decl(&config),
        ReceiptAlternative::decl(&config),
        ReceiptSlotBreakdown::decl(&config),
        ReceiptSourceGame::decl(&config),
        RecallSoundnessStatus::decl(&config),
        RecallSoundness::decl(&config),
        ReceiptView::decl(&config),
        OutcomeLevel::decl(&config),
        LineMoveVerdict::decl(&config),
        LineSolutionStep::decl(&config),
        LinePlayedMove::decl(&config),
        LineReview::decl(&config),
        ImmediateReviewView::decl(&config),
        RunMoveEntry::decl(&config),
        RunMoveProgressView::decl(&config),
        RunMoveView::decl(&config),
        LearnerReviewView::decl(&config),
        EvidenceVersion::decl(&config),
        PolicyCoverage::decl(&config),
        PolicyMove::decl(&config),
        HumanPolicyV2::decl(&config),
        GradeV2::decl(&config),
        ScorePerspective::decl(&config),
        ScoreBound::decl(&config),
        WinningColor::decl(&config),
        ObjectiveScoreV2::decl(&config),
        FaultCode::decl(&config),
        AuditFault::decl(&config),
        AuditCoverage::decl(&config),
        AuditStatus::decl(&config),
        AuditPurpose::decl(&config),
        AuditV2::decl(&config),
        AssistanceTier::decl(&config),
        AssistanceV2::decl(&config),
        ChallengeAttemptV2::decl(&config),
        ChallengeVerificationV2::decl(&config),
        ChallengeV2::decl(&config),
        ResolutionOutcome::decl(&config),
        ResolutionVerificationV2::decl(&config),
        ResolutionV2::decl(&config),
        SubmissionV2::decl(&config),
        RunEvidenceV2::decl(&config),
        ArchiveEntryView::decl(&config),
        ArchiveListView::decl(&config),
        VisualAssistance::decl(&config),
        AssistancePolicyEntry::decl(&config),
    ];
    let source = format!(
        "// Generated by export-contracts. Do not edit.\n{}\n",
        declarations
            .iter()
            .map(|d| format!("export {d}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    fs::write(root.join("src/generated.ts"), source)?;
    let schema = schemars::schema_for!(HealthResponse);
    fs::write(
        root.join("health.schema.json"),
        format!("{}\n", serde_json::to_string_pretty(&schema)?),
    )?;
    fs::write(
        root.join("replay.schema.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&schemars::schema_for!(ReplayResult))?
        ),
    )?;
    Ok(())
}
use chess2gm_contracts::evidence::{
    AssistanceTier, AssistanceV2, AuditCoverage, AuditFault, AuditPurpose, AuditStatus, AuditV2,
    ChallengeAttemptV2, ChallengeV2, ChallengeVerificationV2, EvidenceDrill, EvidenceMode,
    EvidenceVersion, FaultCode, GradeV2, HumanPolicyV2, ObjectiveScoreV2, PolicyCoverage,
    PolicyMove, ResolutionOutcome, ResolutionV2, ResolutionVerificationV2, RunEvidenceV2, SafeInt,
    ScoreBound, ScorePerspective, SubmissionV2, WinningColor,
};
