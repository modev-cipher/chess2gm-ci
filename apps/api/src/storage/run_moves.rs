use std::collections::BTreeMap;

use chess2gm_contracts::{
    PositionHistory, ReplayRequest,
    evidence::EvidenceMode,
    exercise::{AnswerKind, ExercisePrompt, ReviewPolicy, TruthSourceType},
    outcome::OutcomeLevel,
    training::{
        MoveCorruption, SequenceActor, SequenceMark, SnapshotMoveMark, SnapshotResponse,
        TrainingHistory, TrainingNode, TrainingSnapshot,
    },
    views::{RunMoveEntry, RunMoveProgressView, RunMoveView, RunPurpose},
};
use chess2gm_domain::{classify_illegal, replay};
use serde_json::{Value, json};
use sqlx::{Postgres, Row, Transaction};

use crate::{
    billing::entitlements::enforce_daily_quota_in_tx,
    grading::{
        key::KeyTruthDocument,
        line_play::{self, LineGrader, LineTurn, LineVerdict, PlayedMove},
    },
    http::valid_identifier,
    identity::random_hex,
    review::projection::{
        build_line_immediate_review_view, line_verdict_to_contract, record_view_exposures,
    },
    storage::{
        Repository, StorageError,
        commands::{command_digest, with_entitled_receipt},
        exposures::{ExposureSource, ShownBoard, record_shown},
        immediate::{
            DefaultKeyGrader, IMMEDIATE_RUN_SELECT, ImmediateExercise, ImmediateRun,
            StoredInlineAttempt, build_and_record_immediate_view, load_immediate_run,
            resolve_single_attempt, store_inline_attempt,
        },
    },
};

pub const MAX_ELAPSED_MS: u64 = 9_007_199_254_740_991;

pub(crate) fn valid_uci(raw: &str) -> bool {
    let b = raw.as_bytes();
    (b.len() == 4 || b.len() == 5)
        && [b[0], b[2]].iter().all(|c| (b'a'..=b'h').contains(c))
        && [b[1], b[3]].iter().all(|c| (b'1'..=b'8').contains(c))
        && (b.len() == 4 || b"qrbn".contains(&b[4]))
}

pub(crate) fn validate_play_move_input(
    command_key: &str,
    sequence: u8,
    uci: &str,
    elapsed_ms: u64,
) -> Result<(), StorageError> {
    if !valid_identifier(command_key)
        || !(1..=9).contains(&sequence)
        || !valid_uci(uci)
        || elapsed_ms > MAX_ELAPSED_MS
    {
        return Err(StorageError::Invalid("INVALID_REQUEST"));
    }
    Ok(())
}

fn mode_str(mode: EvidenceMode) -> &'static str {
    match mode {
        EvidenceMode::Guided => "GUIDED",
        EvidenceMode::Standard => "STANDARD",
        EvidenceMode::StrictOtb => "STRICT_OTB",
    }
}

fn check_move_route_scope(run: &ImmediateRun) -> Result<(), StorageError> {
    let common = matches!(run.purpose, RunPurpose::Practice | RunPurpose::Review)
        && run.review_policy == ReviewPolicy::Immediate
        && run.drill == "NEXT_MOVE"
        && run.exercise.interaction == "SINGLE"
        && !run.block_open;
    if !common {
        return Err(StorageError::ConflictWith("MOVE_ROUTE_UNAVAILABLE"));
    }
    match run.exercise.truth_source_type {
        TruthSourceType::PreparedLine if run.exercise.answer_kind == AnswerKind::MoveSequence => {
            Ok(())
        }
        TruthSourceType::PreparedSolution
        | TruthSourceType::AcceptSet
        | TruthSourceType::SoundMoves => {
            let prompt = &run.exercise.prompt;
            if run.exercise.answer_kind == AnswerKind::OnePly
                && prompt.question.is_none()
                && prompt.closed_answer.is_none()
                && prompt.reasons.is_empty()
                && !prompt.free_text_reason
            {
                Ok(())
            } else {
                Err(StorageError::ConflictWith("MOVE_ROUTE_UNAVAILABLE"))
            }
        }
        _ => Err(StorageError::ConflictWith("MOVE_ROUTE_UNAVAILABLE")),
    }
}

fn parse_prepared_line_doc(run: &ImmediateRun) -> Result<KeyTruthDocument, StorageError> {
    let doc: KeyTruthDocument =
        serde_json::from_value(run.exercise.truth.clone()).map_err(|_| StorageError::Conflict)?;
    if !matches!(doc, KeyTruthDocument::PreparedLine { .. }) {
        return Err(StorageError::Conflict);
    }
    Ok(doc)
}

fn to_move_entries(rows: &[PlayedMove]) -> Vec<RunMoveEntry> {
    rows.iter()
        .map(|row| RunMoveEntry {
            sequence: row.sequence,
            uci: row.uci.clone(),
            verdict: line_verdict_to_contract(row.verdict),
            reply: row.reply.clone(),
        })
        .collect()
}

pub(crate) async fn load_line_moves(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
) -> Result<Vec<PlayedMove>, StorageError> {
    let rows = sqlx::query(
        "SELECT sequence, step, uci, verdict, reply
         FROM c2gm.line_moves
         WHERE run_id = $1
         ORDER BY sequence ASC",
    )
    .bind(run_id)
    .fetch_all(&mut **tx)
    .await?;

    rows.into_iter()
        .map(|row| {
            let sequence_raw: i16 = row.try_get("sequence")?;
            let step_raw: i16 = row.try_get("step")?;
            let verdict_raw: String = row.try_get("verdict")?;
            Ok(PlayedMove {
                sequence: u8::try_from(sequence_raw).map_err(|_| StorageError::Conflict)?,
                step: u8::try_from(step_raw).map_err(|_| StorageError::Conflict)?,
                uci: row.try_get("uci")?,
                verdict: LineVerdict::parse(&verdict_raw).ok_or(StorageError::Conflict)?,
                reply: row.try_get("reply")?,
            })
        })
        .collect()
}

async fn load_move_run_readonly(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    principal: &str,
) -> Result<ImmediateRun, StorageError> {
    let row = sqlx::query(IMMEDIATE_RUN_SELECT)
        .bind(run_id)
        .bind(principal)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(StorageError::NotFound)?;

    let resolved: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = $1)")
            .bind(run_id)
            .fetch_one(&mut **tx)
            .await?;
    if resolved {
        return Err(StorageError::RunAlreadyResolved);
    }

    let unavailable = || StorageError::ConflictWith("MOVE_ROUTE_UNAVAILABLE");
    let review_policy = match row
        .try_get::<Option<String>, _>("review_policy")?
        .as_deref()
    {
        Some("IMMEDIATE") => ReviewPolicy::Immediate,
        Some("DEFERRED") => ReviewPolicy::Deferred,
        _ => return Err(unavailable()),
    };
    let exercise_version_id = row
        .try_get::<Option<String>, _>("exercise_version_id")?
        .ok_or_else(unavailable)?;
    let interaction = row
        .try_get::<Option<String>, _>("interaction")?
        .ok_or_else(unavailable)?;
    let truth_source_str = row
        .try_get::<Option<String>, _>("truth_source_type")?
        .ok_or_else(unavailable)?;
    let truth_source_type: TruthSourceType =
        serde_json::from_value(Value::String(truth_source_str)).map_err(|_| unavailable())?;
    let answer_kind_str = row
        .try_get::<Option<String>, _>("answer_kind")?
        .ok_or_else(unavailable)?;
    let answer_kind: AnswerKind =
        serde_json::from_value(Value::String(answer_kind_str)).map_err(|_| unavailable())?;
    let prompt_val = row
        .try_get::<Option<Value>, _>("prompt")?
        .ok_or_else(unavailable)?;
    let prompt: ExercisePrompt = serde_json::from_value(prompt_val).map_err(|_| unavailable())?;
    let purpose_str = row
        .try_get::<Option<String>, _>("purpose")?
        .ok_or_else(unavailable)?;
    let purpose: RunPurpose =
        serde_json::from_value(Value::String(purpose_str)).map_err(|_| unavailable())?;
    let mode: EvidenceMode =
        serde_json::from_value(row.try_get("mode_json")?).map_err(|_| StorageError::Conflict)?;
    let history: PositionHistory = serde_json::from_value(row.try_get("history")?)
        .map_err(|_| StorageError::Invalid("INVALID_HISTORY"))?;

    let run = ImmediateRun {
        run_id: row.try_get("run_id")?,
        principal_id: row.try_get("principal_id")?,
        position_id: row.try_get("position_id")?,
        mode,
        drill: row.try_get("drill")?,
        root_fen: row.try_get("root_fen")?,
        history,
        purpose,
        review_policy,
        counts_toward_mastery: row.try_get("counts_toward_mastery")?,
        block_open: row.try_get("block_open")?,
        exercise: ImmediateExercise {
            exercise_version_id,
            version_number: row
                .try_get::<Option<i64>, _>("version_number")?
                .ok_or_else(unavailable)?,
            truth_source_type,
            answer_kind,
            interaction,
            verified: row.try_get("verified")?,
            prompt,
            truth: row.try_get("truth")?,
        },
    };
    check_move_route_scope(&run)?;
    Ok(run)
}

fn build_one_ply_snapshot(
    run: &ImmediateRun,
    uci: &str,
    elapsed_ms: u64,
    legal_fen: Option<String>,
) -> Result<String, StorageError> {
    let mode = mode_str(run.mode);
    let (strictly_legal, strict_fen, first_corruption_ply, corruption) = match legal_fen {
        Some(fen) => (true, Some(fen), None, None),
        None => {
            let reason = classify_illegal(&run.root_fen, uci)
                .map_err(|_| StorageError::Invalid("INVALID_POSITION"))?
                .unwrap_or(MoveCorruption::IllegalGeometry);
            (false, None, Some(1), Some(reason.as_str().to_owned()))
        }
    };
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "root".to_owned(),
        TrainingNode {
            node_id: "root".to_owned(),
            parent_id: None,
            ply: 0,
            mode: mode.to_owned(),
            r#move: None,
            declared_eval: None,
            strictly_legal: true,
            strict_fen: Some(run.root_fen.clone()),
            first_corruption_ply: None,
            corruption: None,
            children: vec!["n1".to_owned()],
            entered_at_ms: 0,
            input: "ROOT".to_owned(),
        },
    );
    nodes.insert(
        "n1".to_owned(),
        TrainingNode {
            node_id: "n1".to_owned(),
            parent_id: Some("root".to_owned()),
            ply: 1,
            mode: mode.to_owned(),
            r#move: Some(uci.to_owned()),
            declared_eval: None,
            strictly_legal,
            strict_fen,
            first_corruption_ply,
            corruption,
            children: Vec::new(),
            entered_at_ms: elapsed_ms,
            input: "DRAG".to_owned(),
        },
    );
    let snapshot = TrainingSnapshot {
        schema_version: "2.1.0".to_owned(),
        tree_id: format!("tree-{}", run.run_id),
        run_id: run.run_id.clone(),
        position_id: run.position_id.clone(),
        mode: mode.to_owned(),
        lifecycle: "SUBMITTED".to_owned(),
        root_fen: run.root_fen.clone(),
        drill: "NEXT_MOVE".to_owned(),
        history: TrainingHistory {
            start_fen: run.history.start_fen.clone(),
            moves: run.history.moves.clone(),
            completeness: run.history.completeness.clone(),
        },
        nodes,
        candidate_ids: vec!["n1".to_owned()],
        committed_node_id: Some("n1".to_owned()),
        question: None,
        elapsed_ms,
        response: Some(SnapshotResponse::Tree {}),
        reason_choice_id: None,
        free_text_reason: None,
    };
    serde_json::to_string(&snapshot).map_err(|_| StorageError::Invalid("INVALID_SNAPSHOT"))
}

pub(crate) async fn seal_line(
    tx: &mut Transaction<'_, Postgres>,
    run: &ImmediateRun,
    prior_rows: &[PlayedMove],
    final_move: Option<(&str, LineVerdict)>,
    decision: OutcomeLevel,
) -> Result<StoredInlineAttempt, StorageError> {
    let doc = parse_prepared_line_doc(run)?;
    let KeyTruthDocument::PreparedLine { steps, .. } = &doc else {
        return Err(StorageError::Conflict);
    };
    let state =
        line_play::state(steps, prior_rows).map_err(|err| StorageError::Invalid(err.code()))?;

    let mut chain: Vec<(String, SequenceActor, Option<SequenceMark>)> = state
        .chain
        .iter()
        .enumerate()
        .map(|(idx, mv)| {
            if idx % 2 == 0 {
                (mv.clone(), SequenceActor::Player, Some(SequenceMark::Kept))
            } else {
                (mv.clone(), SequenceActor::Opponent, None)
            }
        })
        .collect();

    if let Some((final_uci, final_verdict)) = final_move {
        let mut candidate: Vec<String> = state.chain.clone();
        candidate.push(final_uci.to_owned());
        let replayed = replay(&ReplayRequest {
            root_fen: run.root_fen.clone(),
            moves: candidate,
        })
        .map_err(|_| StorageError::Invalid("INVALID_POSITION"))?;
        if replayed.first_illegal_ply.is_none() {
            let mark = if final_verdict == LineVerdict::Right {
                SequenceMark::Kept
            } else {
                SequenceMark::Changed
            };
            chain.push((final_uci.to_owned(), SequenceActor::Player, Some(mark)));
        }
    }

    let uci_moves: Vec<String> = chain.iter().map(|(mv, _, _)| mv.clone()).collect();
    let replayed = replay(&ReplayRequest {
        root_fen: run.root_fen.clone(),
        moves: uci_moves,
    })
    .map_err(|_| StorageError::Invalid("INVALID_POSITION"))?;
    if replayed.first_illegal_ply.is_some() || replayed.legal_fens.len() != chain.len() + 1 {
        return Err(StorageError::Invalid("INVALID_POSITION"));
    }

    let mode = mode_str(run.mode);
    let mut nodes = BTreeMap::new();
    let first_child = if chain.is_empty() {
        Vec::new()
    } else {
        vec!["n1".to_owned()]
    };
    nodes.insert(
        "root".to_owned(),
        TrainingNode {
            node_id: "root".to_owned(),
            parent_id: None,
            ply: 0,
            mode: mode.to_owned(),
            r#move: None,
            declared_eval: None,
            strictly_legal: true,
            strict_fen: Some(run.root_fen.clone()),
            first_corruption_ply: None,
            corruption: None,
            children: first_child,
            entered_at_ms: 0,
            input: "ROOT".to_owned(),
        },
    );

    let mut marks = Vec::with_capacity(chain.len());
    for (idx, (uci, actor, mark)) in chain.into_iter().enumerate() {
        let node_id = format!("n{}", idx + 1);
        let parent_id = if idx == 0 {
            "root".to_owned()
        } else {
            format!("n{idx}")
        };
        let children = if idx + 1 < replayed.legal_fens.len() - 1 {
            vec![format!("n{}", idx + 2)]
        } else {
            Vec::new()
        };
        nodes.insert(
            node_id.clone(),
            TrainingNode {
                node_id: node_id.clone(),
                parent_id: Some(parent_id),
                ply: u32::try_from(idx + 1).map_err(|_| StorageError::Conflict)?,
                mode: mode.to_owned(),
                r#move: Some(uci),
                declared_eval: None,
                strictly_legal: true,
                strict_fen: Some(replayed.legal_fens[idx + 1].clone()),
                first_corruption_ply: None,
                corruption: None,
                children,
                entered_at_ms: ((idx + 1) as u64) * 100,
                input: "DRAG".to_owned(),
            },
        );
        marks.push(SnapshotMoveMark {
            node_id,
            by: actor,
            mark,
        });
    }

    let snapshot = TrainingSnapshot {
        schema_version: "2.1.0".to_owned(),
        tree_id: format!("tr-{}", run.run_id),
        run_id: run.run_id.clone(),
        position_id: run.position_id.clone(),
        mode: mode.to_owned(),
        lifecycle: "SUBMITTED".to_owned(),
        root_fen: run.root_fen.clone(),
        drill: "NEXT_MOVE".to_owned(),
        history: TrainingHistory {
            start_fen: run.history.start_fen.clone(),
            moves: run.history.moves.clone(),
            completeness: run.history.completeness.clone(),
        },
        nodes,
        candidate_ids: if marks.is_empty() {
            Vec::new()
        } else {
            vec!["n1".to_owned()]
        },
        committed_node_id: if marks.is_empty() {
            None
        } else {
            Some("n1".to_owned())
        },
        question: None,
        elapsed_ms: 0,
        response: Some(SnapshotResponse::MoveSequence { marks }),
        reason_choice_id: None,
        free_text_reason: None,
    };
    let snapshot_json =
        serde_json::to_string(&snapshot).map_err(|_| StorageError::Invalid("INVALID_SNAPSHOT"))?;
    let submission_id = format!(
        "sub-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let grader = LineGrader { decision };
    store_inline_attempt(
        tx,
        run,
        &submission_id,
        &submission_id,
        None,
        &snapshot_json,
        &grader,
    )
    .await
}

pub async fn play_move(
    repo: &Repository,
    principal: &str,
    run_id: &str,
    command_key: &str,
    sequence: u8,
    uci: &str,
    elapsed_ms: u64,
) -> Result<Value, StorageError> {
    validate_play_move_input(command_key, sequence, uci, elapsed_ms)?;
    let digest = command_digest(json!(["RUN_MOVE", run_id, sequence, uci]))?;
    with_entitled_receipt(
        repo.pool(),
        principal,
        "RUN_MOVE",
        command_key,
        &digest,
        async |tx| {
            let run = load_immediate_run(tx, run_id, principal).await?;
            check_move_route_scope(&run)?;

            let rows = load_line_moves(tx, run_id).await?;
            if usize::from(sequence) != rows.len() + 1 {
                return Err(StorageError::ConflictWith("STALE_MOVE"));
            }

            let is_line = run.exercise.truth_source_type == TruthSourceType::PreparedLine;
            let (line_doc, current_state) = if is_line {
                let doc = parse_prepared_line_doc(&run)?;
                let KeyTruthDocument::PreparedLine { steps, .. } = &doc else {
                    return Err(StorageError::Conflict);
                };
                let st = line_play::state(steps, &rows)
                    .map_err(|err| StorageError::Invalid(err.code()))?;
                (Some(doc), Some(st))
            } else {
                (None, None)
            };

            let mut replay_moves = current_state
                .as_ref()
                .map(|st| st.chain.clone())
                .unwrap_or_default();
            replay_moves.push(uci.to_owned());
            let replayed = replay(&ReplayRequest {
                root_fen: run.root_fen.clone(),
                moves: replay_moves,
            })
            .map_err(|_| StorageError::Invalid("INVALID_POSITION"))?;
            let is_illegal = replayed.first_illegal_ply.is_some();
            if is_illegal && run.mode != EvidenceMode::StrictOtb {
                return Err(StorageError::Invalid("ILLEGAL_MOVE"));
            }

            if sequence == 1 {
                enforce_daily_quota_in_tx(tx, principal, run_id).await?;
            }

            if !is_line {
                let legal_fen = (!is_illegal).then_some(replayed.last_legal_fen);
                let snapshot_json = build_one_ply_snapshot(&run, uci, elapsed_ms, legal_fen)?;
                let submission_id = format!(
                    "sub-{}",
                    random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
                );
                let stored = store_inline_attempt(
                    tx,
                    &run,
                    &submission_id,
                    command_key,
                    None,
                    &snapshot_json,
                    &DefaultKeyGrader,
                )
                .await?;
                let resolution_outcome = resolve_single_attempt(tx, &run, &stored).await?;
                let view = build_and_record_immediate_view(
                    tx,
                    principal,
                    &run,
                    stored.key_result,
                    resolution_outcome,
                    None,
                    None,
                )
                .await?;
                return serde_json::to_value(RunMoveView::Done { review: view })
                    .map_err(|_| StorageError::Conflict);
            }

            let doc = line_doc.ok_or(StorageError::Conflict)?;
            let KeyTruthDocument::PreparedLine { steps, .. } = &doc else {
                return Err(StorageError::Conflict);
            };
            let st = current_state.ok_or(StorageError::Conflict)?;
            let (verdict_opt, turn) = line_play::judge(&run.root_fen, steps, &rows, uci)
                .map_err(|err| StorageError::Invalid(err.code()))?;
            let verified = run.exercise.verified;
            if matches!(turn, LineTurn::AlreadyTried) {
                return Err(StorageError::ConflictWith("MOVE_ALREADY_TRIED"));
            }
            let verdict = verdict_opt.ok_or(StorageError::Conflict)?;
            let step_number =
                u8::try_from(st.step_index + 1).map_err(|_| StorageError::Conflict)?;
            let reply = match &turn {
                LineTurn::Continue { reply } if verified => Some(reply.clone()),
                _ => None,
            };

            sqlx::query(
                "INSERT INTO c2gm.line_moves(run_id, sequence, step, uci, verdict, reply)
                 VALUES($1, $2, $3, $4, $5, $6)",
            )
            .bind(run_id)
            .bind(i16::from(sequence))
            .bind(i16::from(step_number))
            .bind(uci)
            .bind(verdict.as_str())
            .bind(reply.as_deref())
            .execute(&mut **tx)
            .await?;

            let mut all_rows = rows.clone();
            all_rows.push(PlayedMove {
                sequence,
                step: step_number,
                uci: uci.to_owned(),
                verdict,
                reply: reply.clone(),
            });

            if !verified {
                let stored = seal_line(
                    tx,
                    &run,
                    &rows,
                    Some((uci, verdict)),
                    OutcomeLevel::NotAssessed,
                )
                .await?;
                let resolution_outcome = resolve_single_attempt(tx, &run, &stored).await?;
                let view = build_line_immediate_review_view(
                    run.run_id.clone(),
                    run.mode,
                    &doc,
                    &all_rows,
                    stored.key_result.decision,
                    stored.key_result.justification,
                    resolution_outcome,
                )?;
                let boards = view.shown_boards(&run.root_fen);
                record_view_exposures(tx, principal, &boards).await?;
                return serde_json::to_value(RunMoveView::Done { review: view })
                    .map_err(|_| StorageError::Conflict);
            }

            let view = match turn {
                LineTurn::Continue { reply } => {
                    let mut after_reply = st.chain;
                    after_reply.push(uci.to_owned());
                    after_reply.push(reply);
                    let current_fen = replay(&ReplayRequest {
                        root_fen: run.root_fen.clone(),
                        moves: after_reply,
                    })
                    .map_err(|_| StorageError::Invalid("INVALID_POSITION"))?
                    .last_legal_fen;
                    record_shown(
                        tx,
                        principal,
                        &[ShownBoard {
                            root_fen: &current_fen,
                            lines: &[],
                        }],
                        ExposureSource::PlayOut,
                    )
                    .await?;
                    RunMoveView::Continue(RunMoveProgressView {
                        run_id: run.run_id,
                        next_sequence: sequence + 1,
                        current_fen,
                        moves: to_move_entries(&all_rows),
                    })
                }
                LineTurn::TryAgain => {
                    let current_fen = replay(&ReplayRequest {
                        root_fen: run.root_fen.clone(),
                        moves: st.chain,
                    })
                    .map_err(|_| StorageError::Invalid("INVALID_POSITION"))?
                    .last_legal_fen;
                    RunMoveView::TryAgain(RunMoveProgressView {
                        run_id: run.run_id,
                        next_sequence: sequence + 1,
                        current_fen,
                        moves: to_move_entries(&all_rows),
                    })
                }
                LineTurn::Finished { decision } => {
                    let stored = seal_line(tx, &run, &rows, Some((uci, verdict)), decision).await?;
                    let resolution_outcome = resolve_single_attempt(tx, &run, &stored).await?;
                    let review = build_line_immediate_review_view(
                        run.run_id.clone(),
                        run.mode,
                        &doc,
                        &all_rows,
                        stored.key_result.decision,
                        stored.key_result.justification,
                        resolution_outcome,
                    )?;
                    let boards = review.shown_boards(&run.root_fen);
                    record_view_exposures(tx, principal, &boards).await?;
                    RunMoveView::Done { review }
                }
                LineTurn::AlreadyTried => {
                    return Err(StorageError::ConflictWith("MOVE_ALREADY_TRIED"));
                }
            };

            serde_json::to_value(view).map_err(|_| StorageError::Conflict)
        },
    )
    .await
}

pub async fn read_moves(
    repo: &Repository,
    principal: &str,
    run_id: &str,
) -> Result<Value, StorageError> {
    let mut tx = repo.pool().begin().await?;
    let run = load_move_run_readonly(&mut tx, run_id, principal).await?;
    let rows = load_line_moves(&mut tx, run_id).await?;
    let view = if rows.is_empty() {
        RunMoveView::Continue(RunMoveProgressView {
            run_id: run.run_id,
            next_sequence: 1,
            current_fen: run.root_fen,
            moves: Vec::new(),
        })
    } else {
        let doc = parse_prepared_line_doc(&run)?;
        let KeyTruthDocument::PreparedLine { steps, .. } = &doc else {
            return Err(StorageError::Conflict);
        };
        let st = line_play::state(steps, &rows).map_err(|err| StorageError::Invalid(err.code()))?;
        let current_fen = replay(&ReplayRequest {
            root_fen: run.root_fen,
            moves: st.chain,
        })
        .map_err(|_| StorageError::Invalid("INVALID_POSITION"))?
        .last_legal_fen;
        let next_sequence = u8::try_from(rows.len() + 1).map_err(|_| StorageError::Conflict)?;
        let progress = RunMoveProgressView {
            run_id: run.run_id,
            next_sequence,
            current_fen,
            moves: to_move_entries(&rows),
        };
        if rows
            .last()
            .is_some_and(|row| row.verdict == LineVerdict::Tempting)
        {
            RunMoveView::TryAgain(progress)
        } else {
            RunMoveView::Continue(progress)
        }
    };
    tx.commit().await?;
    serde_json::to_value(view).map_err(|_| StorageError::Conflict)
}
