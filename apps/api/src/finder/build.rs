use std::{collections::BTreeMap, future::Future, time::Duration};

use chess2gm_contracts::{
    PositionHistory, ReplayRequest, Terminal,
    exercise::{
        ExerciseDrill, ExerciseInteraction, ExercisePool, ExercisePrompt, ReviewForm, ReviewPolicy,
        TruthSourceType,
    },
};
use chess2gm_domain::{
    is_in_check, legal_uci_moves, move_attributes, offered_material, position_key, replay,
};

use crate::{
    finder::{
        BUILD_DEPTH, BuiltExercise, Candidate, CandidateKind, DropOutcome, ExerciseKind,
        JUDGE_DEPTH_1, JUDGE_DEPTH_2, OBVIOUS_DEPTH, OutputConfig, SAC_REFUTED_JUDGE_MIN_LOSS,
        SAC_REFUTED_MAX_ACCEPTED, SAC_SOUND_MIN_OFFERED, SCAN_MULTI_PV, SCREEN_THREAT_MARGIN,
        SEARCH_TIMEOUT, SOUND_BUILD_DEPTH, SOUND_SCREEN_DEPTH, WIN_MIN_UNANSWERED_GAIN,
        classify::{has_few_good_moves, is_obvious_at_a_glance, offers_bigger_capture},
        difficulty_band, format_line_explanation, format_sound_explanation,
        item_id_for_position_key, material_balance, side_to_move_is_white,
    },
    grading::{
        item_file::{ItemDefinitionFile, ItemPositionSpec, ItemSourceSpec},
        key::{AcceptLevel, KeyTruthDocument, PreparedLineStep, TruthVerification},
        verify::{
            TranscriptAnalysis, VerificationVerdict, judge_verification,
            plan_verification_searches, should_skip_search,
        },
        win_chance::{
            LINE_MAX_ACCEPTED, LINE_MAX_MULTI_PV, LINE_MAX_STEPS, LINE_MAX_TEMPTING,
            LINE_REPLY_MULTI_PV, SOUND_MAX_MULTI_PV, SOUND_MAX_THREAT_GAIN, SOUND_THREAT_DEPTH,
            SoundTolerance, classify_sound, classify_step, game_over_reason, line_win_chance,
            rank_lines, threat_probe_fen,
        },
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchError {
    Timeout(String),
    Engine(String),
    Cancelled,
}

impl SearchError {
    pub const fn reason_code(&self) -> &'static str {
        match self {
            Self::Timeout(_) => "TIMEOUT",
            Self::Engine(_) => "ENGINE_ERROR",
            Self::Cancelled => "CANCELLED",
        }
    }
}

pub trait Searcher: Send {
    fn search(
        &mut self,
        root_fen: &str,
        moves: &[String],
        search_move: Option<&str>,
        depth: u32,
        multi_pv: usize,
        timeout: Duration,
    ) -> impl Future<Output = Result<TranscriptAnalysis, SearchError>> + Send;
}

type SearchCacheKey = (String, Vec<String>, Option<String>, u32, usize);

struct CachedSearcher<'a, S: Searcher> {
    inner: &'a mut S,
    cache: BTreeMap<SearchCacheKey, TranscriptAnalysis>,
}

impl<'a, S: Searcher> CachedSearcher<'a, S> {
    fn new(inner: &'a mut S) -> Self {
        Self {
            inner,
            cache: BTreeMap::new(),
        }
    }

    async fn search(
        &mut self,
        kind_label: &'static str,
        root_fen: &str,
        moves: &[String],
        search_move: Option<&str>,
        depth: u32,
        multi_pv: usize,
    ) -> Result<TranscriptAnalysis, DropOutcome> {
        let key = (
            root_fen.to_owned(),
            moves.to_vec(),
            search_move.map(str::to_owned),
            depth,
            multi_pv,
        );
        if let Some(hit) = self.cache.get(&key) {
            return Ok(hit.clone());
        }
        match self
            .inner
            .search(
                root_fen,
                moves,
                search_move,
                depth,
                multi_pv,
                SEARCH_TIMEOUT,
            )
            .await
        {
            Ok(analysis) => {
                self.cache.insert(key, analysis.clone());
                Ok(analysis)
            }
            Err(SearchError::Cancelled) => Err(DropOutcome::cancelled(kind_label)),
            Err(err) => Err(DropOutcome::new(kind_label, err.reason_code())),
        }
    }
}

struct BuiltStep {
    step: PreparedLineStep,
    analysis: TranscriptAnalysis,
    fen: String,
    legal_count: usize,
}

pub async fn build_and_judge<S: Searcher>(
    searcher: &mut S,
    candidate: &Candidate,
    output: &OutputConfig,
) -> Result<BuiltExercise, DropOutcome> {
    let mut cached = CachedSearcher::new(searcher);
    let pos_key = position_key(&candidate.root_fen)
        .map_err(|_| DropOutcome::new(candidate.kind.as_str(), "INVALID_ROOT_FEN"))?;
    let item_id = item_id_for_position_key(&pos_key);
    let (kind, truth_doc, tempting_non_members, band) = match candidate.kind {
        CandidateKind::Quiet | CandidateKind::SacrificeRefuted => {
            build_and_judge_sound(&mut cached, candidate, &item_id, &output.manifest_sha256).await?
        }
        CandidateKind::Greedy
        | CandidateKind::SacrificeSound
        | CandidateKind::Convert
        | CandidateKind::PoisonedCapture
        | CandidateKind::Defend
        | CandidateKind::Win => {
            build_and_judge_line(&mut cached, candidate, &item_id, &output.manifest_sha256).await?
        }
    };

    let explanation = truth_doc.explanation().to_owned();
    let truth_val = serde_json::to_value(&truth_doc)
        .map_err(|_| DropOutcome::new(kind.as_str(), "INVALID_TRUTH_DOC"))?;
    let item = ItemDefinitionFile {
        item_id: item_id.clone(),
        pool: ExercisePool::Training,
        access: output.access,
        skill: kind.skill(),
        theme: kind.theme().to_owned(),
        depth: kind.depth_tier(band),
        truth_source_type: kind.truth_source_type(),
        default_review_policy: ReviewPolicy::Immediate,
        interaction: ExerciseInteraction::Single,
        answer_kind: kind.answer_kind(),
        difficulty_band: band,
        review_form: ReviewForm::SameTheme,
        must_know: false,
        drill: ExerciseDrill::NextMove,
        position: ItemPositionSpec {
            position_id: format!("{item_id}-pos"),
            root_fen: candidate.root_fen.clone(),
            history: PositionHistory {
                start_fen: candidate.root_fen.clone(),
                moves: Vec::new(),
                completeness: "PARTIAL".to_owned(),
            },
        },
        prompt: ExercisePrompt {
            question: None,
            closed_answer: None,
            reasons: Vec::new(),
            free_text_reason: false,
        },
        truth: truth_val,
        explanation,
        source: ItemSourceSpec {
            source_id: output.source_id.clone(),
            rights_tag: output.rights_tag,
            locator: output.locator.clone(),
            reference: output.reference.clone(),
        },
        tempting_non_members,
        readings: None,
    };

    if let Err(code) = item.validate() {
        return Err(DropOutcome::new(kind.as_str(), code));
    }

    Ok(BuiltExercise {
        kind,
        candidate_kind: candidate.kind,
        position_key: pos_key,
        item,
        truth_doc,
    })
}

async fn build_and_judge_line<S: Searcher>(
    searcher: &mut CachedSearcher<'_, S>,
    candidate: &Candidate,
    item_id: &str,
    manifest_sha256: &str,
) -> Result<(ExerciseKind, KeyTruthDocument, Vec<String>, u8), DropOutcome> {
    let initial_label = candidate.kind.as_str();
    let root_fen = &candidate.root_fen;
    let mut prefix: Vec<String> = Vec::new();
    let mut built_steps: Vec<BuiltStep> = Vec::new();

    for step_idx in 0..LINE_MAX_STEPS {
        let replayed = replay(&ReplayRequest {
            root_fen: root_fen.clone(),
            moves: prefix.clone(),
        })
        .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?;
        if replayed.first_illegal_ply.is_some() {
            return Err(DropOutcome::new(initial_label, "ILLEGAL_MOVE"));
        }
        let cur_fen = replayed.last_legal_fen;
        let legal = legal_uci_moves(&cur_fen)
            .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?;
        if legal.is_empty() {
            break;
        }

        let analysis = searcher
            .search(
                initial_label,
                root_fen,
                &prefix,
                None,
                BUILD_DEPTH,
                legal.len().min(LINE_MAX_MULTI_PV),
            )
            .await?;
        if analysis.completed_depth < BUILD_DEPTH || analysis.lines.is_empty() {
            return Err(DropOutcome::new(initial_label, "INCOMPLETE_DEPTH"));
        }

        let cls = classify_step(&analysis.lines, false);
        let can_continue = cls.accepted.len() == 1
            && cls.ambiguous.is_empty()
            && cls.second_mates.is_empty()
            && cls.tempting.len() <= LINE_MAX_TEMPTING;

        if !can_continue {
            if step_idx == 0 {
                let reason = if !cls.second_mates.is_empty() {
                    "FIRST_STEP_SECOND_MATE"
                } else if !cls.ambiguous.is_empty() {
                    "FIRST_STEP_AMBIGUOUS"
                } else if cls.tempting.len() > LINE_MAX_TEMPTING {
                    "FIRST_STEP_TOO_MANY_TEMPTING"
                } else {
                    "FIRST_STEP_FAILED"
                };
                return Err(DropOutcome::new(initial_label, reason));
            }
            break;
        }

        let best_move = cls.accepted[0].clone();
        let mut after_player = prefix.clone();
        after_player.push(best_move.clone());

        let player_ends_game = game_over_reason(root_fen, &after_player)
            .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?
            .is_some();
        if player_ends_game || step_idx + 1 == LINE_MAX_STEPS {
            built_steps.push(BuiltStep {
                step: PreparedLineStep {
                    accepted: cls.accepted,
                    tempting: cls.tempting,
                    reply: None,
                },
                analysis,
                fen: cur_fen,
                legal_count: legal.len(),
            });
            break;
        }

        let opp_replay = replay(&ReplayRequest {
            root_fen: root_fen.clone(),
            moves: after_player.clone(),
        })
        .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?;
        if opp_replay.first_illegal_ply.is_some() {
            return Err(DropOutcome::new(initial_label, "ILLEGAL_MOVE"));
        }
        let opp_legal = legal_uci_moves(&opp_replay.last_legal_fen)
            .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?;
        if opp_legal.is_empty() {
            built_steps.push(BuiltStep {
                step: PreparedLineStep {
                    accepted: cls.accepted,
                    tempting: cls.tempting,
                    reply: None,
                },
                analysis,
                fen: cur_fen,
                legal_count: legal.len(),
            });
            break;
        }

        let opp_analysis = searcher
            .search(
                initial_label,
                root_fen,
                &after_player,
                None,
                BUILD_DEPTH,
                opp_legal.len().min(LINE_REPLY_MULTI_PV),
            )
            .await?;
        if opp_analysis.completed_depth < BUILD_DEPTH || opp_analysis.lines.is_empty() {
            return Err(DropOutcome::new(initial_label, "INCOMPLETE_DEPTH"));
        }
        let opp_ranked = rank_lines(&opp_analysis.lines);
        let opp_reply = opp_ranked[0].uci.clone();
        let mut after_reply = after_player;
        after_reply.push(opp_reply.clone());

        let reply_ends_game = game_over_reason(root_fen, &after_reply)
            .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?
            .is_some();
        if reply_ends_game {
            built_steps.push(BuiltStep {
                step: PreparedLineStep {
                    accepted: cls.accepted,
                    tempting: cls.tempting,
                    reply: None,
                },
                analysis,
                fen: cur_fen,
                legal_count: legal.len(),
            });
            break;
        }

        built_steps.push(BuiltStep {
            step: PreparedLineStep {
                accepted: cls.accepted,
                tempting: cls.tempting,
                reply: Some(opp_reply),
            },
            analysis,
            fen: cur_fen,
            legal_count: legal.len(),
        });
        prefix = after_reply;
    }

    while built_steps.len() > 1 && built_steps.last().is_some_and(|s| s.legal_count == 1) {
        built_steps.pop();
    }

    let Some(last) = built_steps.last_mut() else {
        return Err(DropOutcome::new(initial_label, "EMPTY_LINE"));
    };
    let last_cls = classify_step(&last.analysis.lines, true);
    if last_cls.accepted.is_empty()
        || last_cls.accepted.len() > LINE_MAX_ACCEPTED
        || !last_cls.ambiguous.is_empty()
        || !last_cls.second_mates.is_empty()
        || last_cls.tempting.len() > LINE_MAX_TEMPTING
    {
        return Err(DropOutcome::new(initial_label, "FINAL_STEP_INVALID"));
    }
    last.step = PreparedLineStep {
        accepted: last_cls.accepted,
        tempting: last_cls.tempting,
        reply: None,
    };

    let final_fen = built_steps.last().expect("non-empty").fen.clone();
    let final_move = built_steps.last().expect("non-empty").step.accepted[0].clone();
    let final_after = replay(&ReplayRequest {
        root_fen: final_fen.clone(),
        moves: std::slice::from_ref(&final_move).to_vec(),
    })
    .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?;
    let ended_in_mate = final_after.terminal == Terminal::Checkmate;

    let kind = if candidate.kind == CandidateKind::Win {
        let root_white = side_to_move_is_white(root_fen)
            .ok_or_else(|| DropOutcome::new(initial_label, "INVALID_ROOT_FEN"))?;
        let root_bal = material_balance(root_fen, root_white)
            .map_err(|e| DropOutcome::new(initial_label, e))?;
        let end_bal = material_balance(&final_after.last_legal_fen, root_white)
            .map_err(|e| DropOutcome::new(initial_label, e))?;
        let offered = offered_material(&final_fen, &final_move)
            .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?;
        let unanswered_gain = (end_bal - root_bal) - offered;
        let wins_material = ended_in_mate || unanswered_gain >= WIN_MIN_UNANSWERED_GAIN;
        if !wins_material {
            let first = &built_steps[0];
            let legal = legal_uci_moves(&first.fen)
                .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?;
            let best = &first.step.accepted[0];
            let in_check = is_in_check(&first.fen)
                .map_err(|_| DropOutcome::new(initial_label, "INVALID_POSITION"))?;
            if in_check || !offers_bigger_capture(&first.fen, best, &legal) {
                return Err(DropOutcome::new(initial_label, "WIN_NO_GAIN"));
            }
            let glance = searcher
                .search(initial_label, root_fen, &[], None, OBVIOUS_DEPTH, 2)
                .await?;
            if is_obvious_at_a_glance(&glance.lines, best) {
                return Err(DropOutcome::new(initial_label, "OBVIOUS_MOVE"));
            }
        }
        if !wins_material {
            ExerciseKind::Greedy
        } else if built_steps.len() == 1 {
            ExerciseKind::OneLook
        } else {
            ExerciseKind::Calculate
        }
    } else {
        let first = &built_steps[0];
        if !still_fits_kind(candidate.kind, &first.fen, &first.step.accepted[0]) {
            return Err(DropOutcome::new(initial_label, "KIND_CHANGED_WHEN_DEEPER"));
        }
        ExerciseKind::from_candidate(candidate.kind)
    };

    let kind_label = kind.as_str();
    let steps: Vec<PreparedLineStep> = built_steps.into_iter().map(|s| s.step).collect();
    let explanation =
        format_line_explanation(root_fen, &steps).map_err(|e| DropOutcome::new(kind_label, e))?;
    let truth_doc = KeyTruthDocument::PreparedLine {
        steps,
        verification: TruthVerification {
            verification_id: format!("kv-{item_id}"),
            manifest_sha256: manifest_sha256.to_owned(),
            depth: Some(JUDGE_DEPTH_2),
            margin_cp: None,
            readings: Vec::new(),
        },
        explanation,
    };
    let truth_val = serde_json::to_value(&truth_doc)
        .map_err(|_| DropOutcome::new(kind_label, "INVALID_TRUTH_DOC"))?;

    let empty_tempting = Vec::new();
    judge_at_depth(
        searcher,
        kind_label,
        root_fen,
        TruthSourceType::PreparedLine,
        &truth_val,
        &empty_tempting,
        JUDGE_DEPTH_1,
    )
    .await?;
    judge_at_depth(
        searcher,
        kind_label,
        root_fen,
        TruthSourceType::PreparedLine,
        &truth_val,
        &empty_tempting,
        JUDGE_DEPTH_2,
    )
    .await?;

    let player_moves = match &truth_doc {
        KeyTruthDocument::PreparedLine { steps, .. } => steps.len(),
        _ => unreachable!(),
    };
    let one_look_immediate = if kind == ExerciseKind::OneLook {
        let first_capture = move_attributes(root_fen, &final_move)
            .map_err(|_| DropOutcome::new(kind_label, "INVALID_POSITION"))?
            .capture;
        ended_in_mate || first_capture
    } else {
        false
    };
    let band = difficulty_band(kind, player_moves, one_look_immediate, 0);
    Ok((kind, truth_doc, empty_tempting, band))
}

fn still_fits_kind(kind: CandidateKind, fen: &str, best: &str) -> bool {
    match kind {
        CandidateKind::PoisonedCapture => {
            legal_uci_moves(fen).is_ok_and(|legal| offers_bigger_capture(fen, best, &legal))
        }
        CandidateKind::SacrificeSound => {
            offered_material(fen, best).is_ok_and(|offered| offered >= SAC_SOUND_MIN_OFFERED)
        }
        _ => true,
    }
}

async fn build_and_judge_sound<S: Searcher>(
    searcher: &mut CachedSearcher<'_, S>,
    candidate: &Candidate,
    item_id: &str,
    manifest_sha256: &str,
) -> Result<(ExerciseKind, KeyTruthDocument, Vec<String>, u8), DropOutcome> {
    let kind = ExerciseKind::from_candidate(candidate.kind);
    let kind_label = kind.as_str();
    let root_fen = &candidate.root_fen;
    let legal =
        legal_uci_moves(root_fen).map_err(|_| DropOutcome::new(kind_label, "INVALID_ROOT_FEN"))?;
    let multi_pv = legal.len().clamp(1, SOUND_MAX_MULTI_PV);

    let screen = searcher
        .search(
            kind_label,
            root_fen,
            &[],
            None,
            SOUND_SCREEN_DEPTH,
            SCAN_MULTI_PV,
        )
        .await?;
    let screen_ranked = rank_lines(&screen.lines);
    if !has_few_good_moves(&screen_ranked) {
        return Err(DropOutcome::new(kind_label, "SCREENED_OUT"));
    }
    let screen_wp = screen_ranked
        .first()
        .and_then(line_win_chance)
        .ok_or_else(|| DropOutcome::new(kind_label, "LINE_SCORE_UNAVAILABLE"))?;
    let probe_fen = threat_probe_fen(root_fen)
        .map_err(|code| DropOutcome::new(kind_label, code))?
        .ok_or_else(|| DropOutcome::new(kind_label, "IN_CHECK"))?;
    let probe = searcher
        .search(kind_label, &probe_fen, &[], None, SOUND_THREAT_DEPTH, 1)
        .await?;
    let screened_threat = rank_lines(&probe.lines).first().is_none_or(|line| {
        line.mate_in.is_some()
            || line_win_chance(line).is_none_or(|chance| {
                chance - (1.0 - screen_wp) > SOUND_MAX_THREAT_GAIN + SCREEN_THREAT_MARGIN
            })
    });
    if screened_threat {
        return Err(DropOutcome::new(kind_label, "SCREENED_THREAT"));
    }

    let root_analysis = searcher
        .search(kind_label, root_fen, &[], None, SOUND_BUILD_DEPTH, multi_pv)
        .await?;
    if root_analysis.completed_depth < SOUND_BUILD_DEPTH || root_analysis.lines.is_empty() {
        return Err(DropOutcome::new(kind_label, "INCOMPLETE_DEPTH"));
    }

    let strict = kind.is_strict_sound();
    let tolerance = SoundTolerance::for_strict(strict);
    let members = classify_sound(&root_analysis.lines, tolerance);
    let full_count = members
        .iter()
        .filter(|m| m.level == AcceptLevel::Full)
        .count();
    if full_count < tolerance.min_full {
        return Err(DropOutcome::new(kind_label, "TOO_FEW_FULL_MOVES"));
    }
    if tolerance.max_full.is_some_and(|max| full_count > max) {
        return Err(DropOutcome::new(kind_label, "TOO_MANY_FULL_MOVES"));
    }

    if kind == ExerciseKind::SacrificeRefuted && members.len() > SAC_REFUTED_MAX_ACCEPTED {
        return Err(DropOutcome::new(kind_label, "TOO_MANY_ACCEPTED_MOVES"));
    }
    let tempting_non_members = if kind == ExerciseKind::SacrificeRefuted {
        let Some(sac) = candidate.sac_move.as_ref() else {
            return Err(DropOutcome::new(kind_label, "MISSING_SACRIFICE"));
        };
        vec![sac.clone()]
    } else {
        Vec::new()
    };

    let explanation = format_sound_explanation(root_fen, &members)
        .map_err(|e| DropOutcome::new(kind_label, e))?;
    let truth_doc = KeyTruthDocument::SoundMoves {
        members,
        verification: TruthVerification {
            verification_id: format!("kv-{item_id}"),
            manifest_sha256: manifest_sha256.to_owned(),
            depth: Some(JUDGE_DEPTH_2),
            margin_cp: None,
            readings: Vec::new(),
        },
        explanation,
        strict,
    };
    let truth_val = serde_json::to_value(&truth_doc)
        .map_err(|_| DropOutcome::new(kind_label, "INVALID_TRUTH_DOC"))?;

    judge_at_depth(
        searcher,
        kind_label,
        root_fen,
        TruthSourceType::SoundMoves,
        &truth_val,
        &tempting_non_members,
        JUDGE_DEPTH_1,
    )
    .await?;
    let judge2_results = judge_at_depth(
        searcher,
        kind_label,
        root_fen,
        TruthSourceType::SoundMoves,
        &truth_val,
        &tempting_non_members,
        JUDGE_DEPTH_2,
    )
    .await?;

    if kind == ExerciseKind::SacrificeRefuted {
        let sac_move = &tempting_non_members[0];
        let judge2_root = judge2_results
            .get("")
            .ok_or_else(|| DropOutcome::new(kind_label, "MISSING_ROOT_ANALYSIS"))?;
        let best_wp = rank_lines(&judge2_root.lines)
            .first()
            .and_then(line_win_chance)
            .ok_or_else(|| DropOutcome::new(kind_label, "LINE_SCORE_UNAVAILABLE"))?;
        let sac_26 = searcher
            .search(kind_label, root_fen, &[], Some(sac_move), JUDGE_DEPTH_2, 1)
            .await?;
        if sac_26.completed_depth < JUDGE_DEPTH_2 {
            return Err(DropOutcome::new(kind_label, "INCOMPLETE_DEPTH"));
        }
        let sac_wp = sac_26
            .lines
            .iter()
            .find(|l| l.uci == *sac_move)
            .and_then(line_win_chance)
            .ok_or_else(|| DropOutcome::new(kind_label, "SACRIFICE_NOT_EVALUATED"))?;
        if best_wp - sac_wp < SAC_REFUTED_JUDGE_MIN_LOSS {
            return Err(DropOutcome::new(kind_label, "SACRIFICE_NOT_REFUTED"));
        }
    }

    let band = difficulty_band(kind, 1, false, full_count);
    Ok((kind, truth_doc, tempting_non_members, band))
}

async fn judge_at_depth<S: Searcher>(
    searcher: &mut CachedSearcher<'_, S>,
    kind_label: &'static str,
    root_fen: &str,
    truth_type: TruthSourceType,
    truth_val: &serde_json::Value,
    tempting_non_members: &[String],
    depth: u32,
) -> Result<BTreeMap<String, TranscriptAnalysis>, DropOutcome> {
    let plan = plan_verification_searches(root_fen, truth_type, truth_val, depth, 4);
    if let Some((verdict, details)) = plan.early_verdict {
        let reason = details["reason"].as_str().unwrap_or(verdict.as_str());
        return Err(DropOutcome::new(kind_label, reason));
    }
    let mut results = BTreeMap::new();
    for planned in &plan.searches {
        if should_skip_search(planned, &results) {
            continue;
        }
        let analysis = searcher
            .search(
                kind_label,
                &planned.key.root_fen,
                &planned.key.moves,
                planned.key.search_move.as_deref(),
                planned.depth,
                planned.multi_pv,
            )
            .await?;
        results.insert(planned.label.clone(), analysis);
    }
    let (verdict, details) = judge_verification(
        root_fen,
        truth_type,
        truth_val,
        tempting_non_members,
        depth,
        0,
        &results,
    );
    if verdict != VerificationVerdict::Pass {
        let reason = details["reason"].as_str().unwrap_or(verdict.as_str());
        return Err(DropOutcome::new(kind_label, reason));
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        grading::{item_file::ItemRightsTag, verify::EngineLine},
        storage::exercises::ItemAccess,
    };

    const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    fn cp_for_wp(target_wp: f64) -> i64 {
        const SLOPE: f64 = 0.00368208;
        let logit = (target_wp / (1.0 - target_wp)).ln();
        (logit / SLOPE).round() as i64
    }

    fn wp_line(uci: &str, wp: f64) -> EngineLine {
        EngineLine {
            uci: uci.to_owned(),
            centipawns: Some(cp_for_wp(wp)),
            mate_in: None,
        }
    }

    fn mate_line(uci: &str, mate_in: i32) -> EngineLine {
        EngineLine {
            uci: uci.to_owned(),
            centipawns: None,
            mate_in: Some(mate_in),
        }
    }

    type FakeKey = (String, Vec<String>, Option<String>, u32);

    struct FakeSearcher {
        responses: BTreeMap<FakeKey, Vec<EngineLine>>,
    }

    impl Searcher for FakeSearcher {
        async fn search(
            &mut self,
            root_fen: &str,
            moves: &[String],
            search_move: Option<&str>,
            depth: u32,
            multi_pv: usize,
            _timeout: Duration,
        ) -> Result<TranscriptAnalysis, SearchError> {
            let key = (
                root_fen.to_owned(),
                moves.to_vec(),
                search_move.map(str::to_owned),
                depth,
            );
            let lines =
                self.responses.get(&key).cloned().ok_or_else(|| {
                    SearchError::Engine(format!("missing fake response: {key:?}"))
                })?;
            Ok(TranscriptAnalysis {
                completed_depth: depth,
                lines: lines.into_iter().take(multi_pv).collect(),
            })
        }
    }

    fn test_output() -> OutputConfig {
        OutputConfig {
            source_id: "c2gm-test-src".to_owned(),
            access: ItemAccess::Free,
            rights_tag: ItemRightsTag::Cc0,
            locator: "unit test fixture".to_owned(),
            reference: None,
            manifest_sha256: "a".repeat(64),
        }
    }

    fn add_all_depths(
        map: &mut BTreeMap<FakeKey, Vec<EngineLine>>,
        fen: &str,
        moves: &[&str],
        search_move: Option<&str>,
        lines: Vec<EngineLine>,
    ) {
        let mv_vec: Vec<String> = moves.iter().map(|s| (*s).to_owned()).collect();
        for d in [BUILD_DEPTH, JUDGE_DEPTH_1, JUDGE_DEPTH_2] {
            map.insert(
                (
                    fen.to_owned(),
                    mv_vec.clone(),
                    search_move.map(str::to_owned),
                    d,
                ),
                lines.clone(),
            );
        }
    }

    #[test]
    fn label_must_still_fit_the_move_chosen_by_the_deeper_search() {
        let loose_knight = "6k1/pp3ppp/8/3n4/8/8/PP3PPP/3R2K1 w - - 0 20";
        let fits = |kind, best| still_fits_kind(kind, loose_knight, best);
        assert!(fits(CandidateKind::PoisonedCapture, "d1d2"));
        assert!(!fits(CandidateKind::PoisonedCapture, "d1d5"));
        assert!(!fits(CandidateKind::SacrificeSound, "d1d5"));
        assert!(fits(CandidateKind::Defend, "d1d5"));
    }

    #[tokio::test]
    async fn builds_three_player_move_line_validates_and_leaks_no_game_data() {
        let mut responses = BTreeMap::new();
        let line_fen = START_FEN;
        add_all_depths(
            &mut responses,
            line_fen,
            &[],
            None,
            vec![wp_line("e2e4", 0.72), wp_line("d2d4", 0.45)],
        );
        add_all_depths(
            &mut responses,
            line_fen,
            &["e2e4"],
            None,
            vec![wp_line("e7e5", 0.28), wp_line("c7c5", 0.20)],
        );
        add_all_depths(
            &mut responses,
            line_fen,
            &["e2e4", "e7e5"],
            None,
            vec![wp_line("g1f3", 0.72), wp_line("f1c4", 0.45)],
        );
        add_all_depths(
            &mut responses,
            line_fen,
            &["e2e4", "e7e5", "g1f3"],
            None,
            vec![wp_line("b8c6", 0.28), wp_line("d7d6", 0.20)],
        );
        add_all_depths(
            &mut responses,
            line_fen,
            &["e2e4", "e7e5", "g1f3", "b8c6"],
            None,
            vec![wp_line("f1b5", 0.72), wp_line("f1c4", 0.45)],
        );
        add_all_depths(
            &mut responses,
            line_fen,
            &["e2e4", "e7e5", "g1f3", "b8c6", "f1b5"],
            None,
            vec![wp_line("a7a6", 0.28), wp_line("g8f6", 0.20)],
        );
        // Step 4 (index 3) is ambiguous -> must stop at step 3 (Bb5) with is_last = true.
        add_all_depths(
            &mut responses,
            line_fen,
            &["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"],
            None,
            vec![wp_line("b5a4", 0.72), wp_line("b5c6", 0.70)],
        );
        let mut fake = FakeSearcher { responses };
        let cand = Candidate {
            kind: CandidateKind::Convert,
            root_fen: line_fen.to_owned(),
            ply: 12,
            w1: 0.72,
            w1_minus_w2: 0.27,
            sac_move: None,
        };
        let built = build_and_judge(&mut fake, &cand, &test_output())
            .await
            .unwrap();
        assert_eq!(built.kind, ExerciseKind::Convert);
        assert_eq!(built.item.difficulty_band, 4);
        assert!(built.item.validate().is_ok());
        match &built.truth_doc {
            KeyTruthDocument::PreparedLine { steps, .. } => {
                assert_eq!(steps.len(), 3);
                assert_eq!(steps[0].accepted, vec!["e2e4"]);
                assert_eq!(steps[0].reply.as_deref(), Some("e7e5"));
                assert_eq!(steps[1].accepted, vec!["g1f3"]);
                assert_eq!(steps[1].reply.as_deref(), Some("b8c6"));
                assert_eq!(steps[2].accepted, vec!["f1b5"]);
                assert_eq!(steps[2].reply, None);
            }
            other => panic!("expected PreparedLine, got {other:?}"),
        }
        let json = serde_json::to_string(&built.item).unwrap();
        assert!(json.contains("The line is 1. e4 e5 2. Nf3 Nc6 3. Bb5."));
        assert!(!json.contains("White"));
        assert!(!json.contains("Black"));
        assert!(!json.contains("Event"));
        assert!(!json.contains("pgn"));
    }

    #[tokio::test]
    async fn mate_end_becomes_one_look_band_one_and_second_judge_failure_drops() {
        let fen = "6k1/5ppp/8/r1Q5/8/8/5PPP/3R2K1 w - - 0 20";
        let mut responses = BTreeMap::new();
        add_all_depths(
            &mut responses,
            fen,
            &[],
            None,
            vec![
                mate_line("c5c8", 1),
                wp_line("c5a5", 0.85),
                wp_line("f2f3", 0.30),
            ],
        );
        let mut fake = FakeSearcher {
            responses: responses.clone(),
        };
        let cand = Candidate {
            kind: CandidateKind::Win,
            root_fen: fen.to_owned(),
            ply: 20,
            w1: 1.0,
            w1_minus_w2: 0.15,
            sac_move: None,
        };
        let built = build_and_judge(&mut fake, &cand, &test_output())
            .await
            .unwrap();
        assert_eq!(built.kind, ExerciseKind::OneLook);
        assert_eq!(built.item.difficulty_band, 1);
        assert!(built.item.validate().is_ok());

        // Break judge at depth 26: flip best move so second judge fails.
        responses.insert(
            (fen.to_owned(), vec![], None, JUDGE_DEPTH_2),
            vec![
                mate_line("d1d8", 1),
                wp_line("c5a5", 0.85),
                wp_line("f2f3", 0.30),
            ],
        );
        let mut failing_fake = FakeSearcher { responses };
        let err = build_and_judge(&mut failing_fake, &cand, &test_output())
            .await
            .unwrap_err();
        assert_eq!(err.reason, "BEST_MOVE_MISMATCH");
    }

    #[tokio::test]
    async fn refuted_sacrifice_kept_only_when_still_losing_at_depth_26() {
        let fen = START_FEN;
        let threat_fen = crate::grading::win_chance::threat_probe_fen(fen)
            .unwrap()
            .unwrap();
        let make_root = || {
            let mut lines = vec![
                wp_line("e2e4", 0.50),
                wp_line("d2d4", 0.49),
                wp_line("g1f3", 0.48),
                wp_line("c2c4", 0.47),
            ];
            for mv in [
                "a2a3", "a2a4", "b1a3", "b1c3", "b2b3", "b2b4", "c2c3", "d2d3", "e2e3", "f2f3",
                "f2f4", "g1h3", "g2g3", "g2g4", "h2h3", "h2h4",
            ] {
                lines.push(wp_line(mv, 0.20));
            }
            lines
        };
        let mut responses = BTreeMap::new();
        for d in [SOUND_SCREEN_DEPTH, SOUND_BUILD_DEPTH, JUDGE_DEPTH_2] {
            responses.insert((fen.to_owned(), vec![], None, d), make_root());
        }
        responses.insert(
            (
                threat_fen,
                vec![],
                None,
                crate::grading::win_chance::SOUND_THREAT_DEPTH,
            ),
            vec![wp_line("e7e5", 0.50)],
        );
        // Sacrifice f2f4 loses 0.15 (>= 0.12) at depth 26 -> kept.
        responses.insert(
            (
                fen.to_owned(),
                vec![],
                Some("f2f4".to_owned()),
                JUDGE_DEPTH_2,
            ),
            vec![wp_line("f2f4", 0.35)],
        );
        let cand = Candidate {
            kind: CandidateKind::SacrificeRefuted,
            root_fen: fen.to_owned(),
            ply: 12,
            w1: 0.50,
            w1_minus_w2: 0.01,
            sac_move: Some("f2f4".to_owned()),
        };
        let mut ok_fake = FakeSearcher {
            responses: responses.clone(),
        };
        let built = build_and_judge(&mut ok_fake, &cand, &test_output())
            .await
            .unwrap();
        assert_eq!(built.kind, ExerciseKind::SacrificeRefuted);
        assert_eq!(built.item.tempting_non_members, vec!["f2f4"]);
        assert_eq!(built.item.difficulty_band, 3);
        assert!(built.item.validate().is_ok());

        // Sacrifice f2f4 loses only 0.10 (< 0.12) at depth 26 -> dropped.
        responses.insert(
            (
                fen.to_owned(),
                vec![],
                Some("f2f4".to_owned()),
                JUDGE_DEPTH_2,
            ),
            vec![wp_line("f2f4", 0.40)],
        );
        let mut bad_fake = FakeSearcher { responses };
        let err = build_and_judge(&mut bad_fake, &cand, &test_output())
            .await
            .unwrap_err();
        assert_eq!(err.reason, "SACRIFICE_NOT_REFUTED");

        let threat_fen = threat_probe_fen(fen).unwrap().unwrap();
        bad_fake.responses.insert(
            (threat_fen, vec![], None, SOUND_THREAT_DEPTH),
            vec![wp_line("e7e5", 0.70)],
        );
        let err = build_and_judge(&mut bad_fake, &cand, &test_output())
            .await
            .unwrap_err();
        assert_eq!(err.reason, "SCREENED_THREAT");
    }
}
