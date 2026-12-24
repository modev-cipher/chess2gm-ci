use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::{
    grading::{
        admit::{AdmissionCandidate, AdmissionOutcome, admit},
        item_file::{
            ItemDefinitionFile, ItemPositionSpec, ItemRightsTag, ItemSourceSpec, ReadingsSpec,
        },
        key::{AcceptLevel, AcceptSetMember, KeyTruthDocument, TruthVerification},
        verify::{
            EngineLine, TranscriptAnalysis, VerificationEngine, VerificationVerdict,
            evaluate_truth_against_transcript, insert_verification_row,
        },
    },
    identity::random_hex,
    mining::MiningConfig,
    storage::{StorageError, exercises::ItemAccess},
};
use chess2gm_contracts::{
    PositionHistory,
    exercise::{
        AnswerKind, ExerciseDepth, ExerciseDrill, ExerciseInteraction, ExercisePool,
        ExercisePrompt, ExerciseSkill, ReviewForm, ReviewPolicy, TruthSourceType,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuitabilityClassification {
    PreparedSingle {
        best_uci: String,
    },
    AcceptSetMulti {
        moves: Vec<String>,
    },
    Inconclusive {
        reason: &'static str,
        fallback_uci: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuitabilityOutcome {
    pub exercise_version_id: String,
    pub status: &'static str,
    pub truth_source_type: &'static str,
    pub reason: Option<&'static str>,
}

fn comparable_score(line: &EngineLine) -> Option<i64> {
    if let Some(m) = line.mate_in {
        if m > 0 {
            Some(100_000_i64.saturating_sub(i64::from(m).min(500).saturating_mul(100)))
        } else if m < 0 {
            Some((-100_000_i64).saturating_add(i64::from(m).abs().min(500).saturating_mul(100)))
        } else {
            Some(100_000)
        }
    } else {
        line.centipawns
    }
}

/// Classifies multi-PV transcript suitability (`T-015-03`):
/// single clear top line -> `PreparedSingle`; multiple within margin -> `AcceptSetMulti`;
/// shallow/empty/unclear -> `Inconclusive`.
pub fn classify_suitability(
    analysis: &TranscriptAnalysis,
    fallback_uci: &str,
    cfg: &MiningConfig,
) -> SuitabilityClassification {
    let mut sorted: Vec<&EngineLine> = analysis.lines.iter().collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(comparable_score(a).unwrap_or(i64::MIN)));

    if analysis.completed_depth < cfg.verify_depth || sorted.is_empty() {
        return SuitabilityClassification::Inconclusive {
            reason: "DEPTH_NOT_REACHED",
            fallback_uci: sorted
                .first()
                .map(|l| l.uci.clone())
                .unwrap_or_else(|| fallback_uci.to_owned()),
        };
    }

    let top = sorted[0];
    let Some(top_score) = comparable_score(top) else {
        return SuitabilityClassification::Inconclusive {
            reason: "MISSING_ENGINE_SCORE",
            fallback_uci: top.uci.clone(),
        };
    };
    let Some(second) = sorted.get(1).copied() else {
        return SuitabilityClassification::PreparedSingle {
            best_uci: top.uci.clone(),
        };
    };

    let Some(second_score) = comparable_score(second) else {
        return SuitabilityClassification::Inconclusive {
            reason: "MISSING_ENGINE_SCORE",
            fallback_uci: top.uci.clone(),
        };
    };
    if top_score.saturating_sub(second_score) >= cfg.clear_margin_cp {
        return SuitabilityClassification::PreparedSingle {
            best_uci: top.uci.clone(),
        };
    }

    let mut sound_moves = Vec::new();
    for line in &sorted {
        let Some(score) = comparable_score(line) else {
            return SuitabilityClassification::Inconclusive {
                reason: "MISSING_ENGINE_SCORE",
                fallback_uci: top.uci.clone(),
            };
        };
        if top_score.saturating_sub(score) < cfg.clear_margin_cp && !sound_moves.contains(&line.uci)
        {
            sound_moves.push(line.uci.clone());
            if sound_moves.len() >= cfg.max_candidate_moves {
                break;
            }
        }
    }

    if sound_moves.len() >= 2 {
        SuitabilityClassification::AcceptSetMulti { moves: sound_moves }
    } else {
        SuitabilityClassification::Inconclusive {
            reason: "AMBIGUOUS_CONTINUATION",
            fallback_uci: top.uci.clone(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn assess_and_admit_candidate(
    tx: &mut PgConnection,
    engine: &dyn VerificationEngine,
    item_id: &str,
    position_id: &str,
    source_game_id: &str,
    ply: usize,
    game_start_fen: &str,
    root_fen: &str,
    prior_moves: &[String],
    fallback_uci: &str,
    caller_principal_id: &str,
    manifest_sha256: &str,
    cfg: &MiningConfig,
) -> Result<SuitabilityOutcome, StorageError> {
    let analysis = engine.analyze(root_fen, cfg.verify_depth, cfg.max_candidate_moves.max(2))?;
    let decision = classify_suitability(&analysis, fallback_uci, cfg);

    // Neutral prompt strictly omits game source, theme, opponent, and result (`T-015-05`).
    let neutral_prompt = ExercisePrompt {
        question: Some("Find the best continuation from this position.".to_owned()),
        closed_answer: None,
        reasons: Vec::new(),
        free_text_reason: false,
    };
    let neutral_explanation =
        "Review this moment from your game and compare candidate continuations.".to_owned();

    let base_item =
        |truth_type: TruthSourceType, truth_val: Value, readings: Option<ReadingsSpec>| {
            ItemDefinitionFile {
                item_id: item_id.to_owned(),
                pool: ExercisePool::Training,
                access: ItemAccess::Free,
                skill: ExerciseSkill::Calculation,
                theme: "personal-moment".to_owned(),
                depth: ExerciseDepth::Decision,
                truth_source_type: truth_type,
                default_review_policy: ReviewPolicy::Deferred,
                interaction: ExerciseInteraction::Single,
                answer_kind: AnswerKind::OnePly,
                difficulty_band: 3,
                review_form: ReviewForm::ExactPosition,
                must_know: false,
                drill: ExerciseDrill::NextMove,
                position: ItemPositionSpec {
                    position_id: position_id.to_owned(),
                    root_fen: root_fen.to_owned(),
                    history: PositionHistory {
                        start_fen: game_start_fen.to_owned(),
                        moves: prior_moves.to_vec(),
                        completeness: "COMPLETE".to_owned(),
                    },
                },
                prompt: neutral_prompt.clone(),
                truth: truth_val,
                explanation: neutral_explanation.clone(),
                source: ItemSourceSpec {
                    source_id: source_game_id.to_owned(),
                    rights_tag: ItemRightsTag::PlayerGame,
                    locator: format!("source_game:{source_game_id}#ply={ply}"),
                    reference: None,
                },
                tempting_non_members: Vec::new(),
                readings,
            }
        };

    match decision {
        SuitabilityClassification::PreparedSingle { best_uci } => {
            let ver_id = format!(
                "kv-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let truth_doc = KeyTruthDocument::PreparedSolution {
                r#move: best_uci,
                key_reply: None,
                verification: TruthVerification {
                    verification_id: ver_id.clone(),
                    manifest_sha256: manifest_sha256.to_owned(),
                    depth: Some(cfg.verify_depth),
                    margin_cp: Some(cfg.clear_margin_cp),
                    readings: Vec::new(),
                },
                explanation: neutral_explanation.clone(),
            };
            let truth_val = serde_json::to_value(&truth_doc)
                .map_err(|_| StorageError::Invalid("INVALID_TRUTH_DOC"))?;
            let item = base_item(TruthSourceType::PreparedSolution, truth_val, None);

            // Insert version 1 (DRAFT) so key_verifications can bind cleanly before promotion via admit.
            let draft_ev_id = format!(
                "ev-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            admit(
                &mut *tx,
                AdmissionCandidate {
                    item: &item,
                    target_version_id: &draft_ev_id,
                    caller_principal_id: Some(caller_principal_id),
                    repertoire_digest: None,
                },
            )
            .await?;

            let (verdict, details) = evaluate_truth_against_transcript(
                root_fen,
                TruthSourceType::PreparedSolution,
                &item.truth,
                &[],
                cfg.verify_depth,
                cfg.clear_margin_cp,
                &analysis,
            );
            insert_verification_row(
                &mut *tx,
                &ver_id,
                &draft_ev_id,
                manifest_sha256,
                i32::try_from(cfg.verify_depth).unwrap_or(12),
                i32::try_from(cfg.clear_margin_cp).unwrap_or(100),
                crate::grading::verify::DEFAULT_POLICY,
                &json!([]),
                verdict,
                &details,
            )
            .await?;

            if verdict == VerificationVerdict::Pass {
                let valid_ev_id = format!(
                    "ev-{}",
                    random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
                );
                let out: AdmissionOutcome = admit(
                    &mut *tx,
                    AdmissionCandidate {
                        item: &item,
                        target_version_id: &valid_ev_id,
                        caller_principal_id: Some(caller_principal_id),
                        repertoire_digest: None,
                    },
                )
                .await?;
                Ok(SuitabilityOutcome {
                    exercise_version_id: out.exercise_version_id,
                    status: out.status,
                    truth_source_type: "PREPARED_SOLUTION",
                    reason: out.reason,
                })
            } else {
                Ok(SuitabilityOutcome {
                    exercise_version_id: draft_ev_id,
                    status: "DRAFT",
                    truth_source_type: "PREPARED_SOLUTION",
                    reason: Some("VERIFICATION_NOT_PASSED"),
                })
            }
        }
        SuitabilityClassification::AcceptSetMulti { moves } => {
            let ver_id = format!(
                "kv-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let members = moves
                .into_iter()
                .map(|m| AcceptSetMember {
                    r#move: m,
                    level: AcceptLevel::Full,
                    reason_id: None,
                })
                .collect();
            let truth_doc = KeyTruthDocument::AcceptSet {
                members,
                verification: TruthVerification {
                    verification_id: ver_id,
                    manifest_sha256: manifest_sha256.to_owned(),
                    depth: Some(cfg.verify_depth),
                    margin_cp: Some(cfg.clear_margin_cp),
                    readings: Vec::new(),
                },
                explanation: neutral_explanation.clone(),
            };
            let truth_val = serde_json::to_value(&truth_doc)
                .map_err(|_| StorageError::Invalid("INVALID_TRUTH_DOC"))?;
            // AcceptSet lacks an independent human reading, so admit keeps it DRAFT (`NOT_ASSESSED`).
            let item = base_item(
                TruthSourceType::AcceptSet,
                truth_val.clone(),
                Some(ReadingsSpec {
                    author_key: truth_val,
                    independent: None,
                }),
            );
            let ev_id = format!(
                "ev-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let out = admit(
                &mut *tx,
                AdmissionCandidate {
                    item: &item,
                    target_version_id: &ev_id,
                    caller_principal_id: Some(caller_principal_id),
                    repertoire_digest: None,
                },
            )
            .await?;
            Ok(SuitabilityOutcome {
                exercise_version_id: out.exercise_version_id,
                status: out.status,
                truth_source_type: "ACCEPT_SET",
                reason: out.reason,
            })
        }
        SuitabilityClassification::Inconclusive {
            reason,
            fallback_uci,
        } => {
            let ver_id = format!(
                "kv-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let truth_doc = KeyTruthDocument::PreparedSolution {
                r#move: fallback_uci,
                key_reply: None,
                verification: TruthVerification {
                    verification_id: ver_id.clone(),
                    manifest_sha256: manifest_sha256.to_owned(),
                    depth: Some(analysis.completed_depth.max(1)),
                    margin_cp: Some(cfg.clear_margin_cp),
                    readings: Vec::new(),
                },
                explanation: neutral_explanation.clone(),
            };
            let truth_val = serde_json::to_value(&truth_doc)
                .map_err(|_| StorageError::Invalid("INVALID_TRUTH_DOC"))?;
            let item = base_item(TruthSourceType::PreparedSolution, truth_val, None);
            let ev_id = format!(
                "ev-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let out = admit(
                &mut *tx,
                AdmissionCandidate {
                    item: &item,
                    target_version_id: &ev_id,
                    caller_principal_id: Some(caller_principal_id),
                    repertoire_digest: None,
                },
            )
            .await?;
            insert_verification_row(
                &mut *tx,
                &ver_id,
                &ev_id,
                manifest_sha256,
                i32::try_from(cfg.verify_depth).unwrap_or(12),
                i32::try_from(cfg.clear_margin_cp).unwrap_or(100),
                crate::grading::verify::DEFAULT_POLICY,
                &json!([]),
                VerificationVerdict::Inconclusive,
                &json!({"reason": reason, "completedDepth": analysis.completed_depth}),
            )
            .await?;
            Ok(SuitabilityOutcome {
                exercise_version_id: out.exercise_version_id,
                status: "DRAFT",
                truth_source_type: "PREPARED_SOLUTION",
                reason: Some(reason),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_suitability_sorts_unsorted_lines_and_handles_min_mate() {
        let cfg = MiningConfig::default();
        let analysis = TranscriptAnalysis {
            completed_depth: cfg.verify_depth,
            lines: vec![
                EngineLine {
                    uci: "g1f1".into(),
                    centipawns: Some(-50),
                    mate_in: None,
                },
                EngineLine {
                    uci: "d5c7".into(),
                    centipawns: Some(950),
                    mate_in: None,
                },
                EngineLine {
                    uci: "a2a3".into(),
                    centipawns: None,
                    mate_in: Some(i32::MIN),
                },
            ],
        };
        assert_eq!(
            classify_suitability(&analysis, "e2e4", &cfg),
            SuitabilityClassification::PreparedSingle {
                best_uci: "d5c7".into()
            }
        );
    }

    #[test]
    fn classify_suitability_returns_inconclusive_when_score_missing() {
        let cfg = MiningConfig::default();
        let analysis = TranscriptAnalysis {
            completed_depth: cfg.verify_depth,
            lines: vec![
                EngineLine {
                    uci: "d5c7".into(),
                    centipawns: Some(400),
                    mate_in: None,
                },
                EngineLine {
                    uci: "g1f1".into(),
                    centipawns: None,
                    mate_in: None,
                },
            ],
        };
        assert_eq!(
            classify_suitability(&analysis, "e2e4", &cfg),
            SuitabilityClassification::Inconclusive {
                reason: "MISSING_ENGINE_SCORE",
                fallback_uci: "d5c7".into(),
            }
        );
    }
}
