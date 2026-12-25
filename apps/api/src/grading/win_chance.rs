use std::collections::{BTreeMap, BTreeSet};

use chess2gm_contracts::{ReplayRequest, Terminal};
use chess2gm_domain::{
    board_occupied_pieces, is_in_check, legal_uci_moves, move_attributes, replay,
};
use serde_json::{Value, json};

use crate::grading::{
    key::{AcceptLevel, PreparedLineStep, SoundMoveMember},
    verify::{EngineLine, TranscriptAnalysis, VerificationVerdict},
};

pub const POLICY: &str = "win-chance-1";

const WP_SLOPE: f64 = 0.00368208;
const FP_EPS: f64 = 1e-12;
pub const SLACK: f64 = 0.02;
const CP_SLACK: i64 = 30;

pub const SOUND_MIN_DEPTH: u32 = 18;
pub const SOUND_STRICT_MIN_DEPTH: u32 = 22;
pub const SOUND_THREAT_DEPTH: u32 = 14;
pub const SOUND_MAX_MULTI_PV: usize = 20;
pub const SOUND_MIN_PIECES: usize = 10;
pub const SOUND_BEST_WP_MIN: f64 = 0.30;
pub const SOUND_BEST_WP_MAX: f64 = 0.70;
pub const SOUND_FULL_MAX_LOSS: f64 = 0.05;
pub const SOUND_PARTIAL_MAX_LOSS: f64 = 0.12;
pub const SOUND_MIN_FULL: usize = 3;
pub const SOUND_MIN_UNLISTED: usize = 3;
pub const SOUND_MAX_MEMBERS: usize = 64;
pub const SOUND_TOP_QUIET_CHECK: usize = 3;
pub const SOUND_MIN_DISTINCT_PIECES: usize = 2;
pub const SOUND_MAX_THREAT_GAIN: f64 = 0.12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundTolerance {
    pub full: f64,
    pub partial: f64,
    pub slack: f64,
    pub min_full: usize,
    pub max_full: Option<usize>,
    pub min_distinct_pieces: usize,
    pub min_unlisted: usize,
    pub min_depth: u32,
}

impl SoundTolerance {
    pub const STANDARD: Self = Self {
        full: SOUND_FULL_MAX_LOSS,
        partial: SOUND_PARTIAL_MAX_LOSS,
        slack: SLACK,
        min_full: SOUND_MIN_FULL,
        max_full: None,
        min_distinct_pieces: SOUND_MIN_DISTINCT_PIECES,
        min_unlisted: SOUND_MIN_UNLISTED,
        min_depth: SOUND_MIN_DEPTH,
    };

    pub const STRICT: Self = Self {
        full: 0.02,
        partial: 0.05,
        slack: 0.01,
        min_full: 1,
        max_full: Some(4),
        min_distinct_pieces: 1,
        min_unlisted: 3,
        min_depth: SOUND_STRICT_MIN_DEPTH,
    };

    pub const fn for_strict(strict: bool) -> Self {
        if strict { Self::STRICT } else { Self::STANDARD }
    }
}

pub const LINE_MAX_MULTI_PV: usize = 8;
pub const LINE_REPLY_MULTI_PV: usize = 2;
pub const LINE_KEY_WP_MIN: f64 = 0.40;
pub const LINE_MIN_FIRST_LEGAL: usize = 2;
pub const LINE_ACCEPTED_MAX_LOSS: f64 = 0.05;
pub const LINE_ACCEPTED_MAX_CP_GAP: i64 = 150;
pub const LINE_WRONG_MIN_LOSS: f64 = 0.12;
pub const LINE_TEMPTING_MIN_WP: f64 = 0.80;
pub const LINE_MAX_ACCEPTED: usize = 4;
pub const LINE_MAX_TEMPTING: usize = 3;
pub const LINE_MAX_STEPS: usize = 8;
pub const LINE_REPLY_MAX_LOSS: f64 = 0.05;
pub const LINE_REPLY_MAX_CP_GAP: i64 = 150;
pub const LINE_MATE_DEFENCE_SLACK_MOVES: u64 = 1;

pub fn win_chance(cp: i64) -> f64 {
    1.0 / (1.0 + (-WP_SLOPE * (cp as f64)).exp())
}

pub fn line_win_chance(line: &EngineLine) -> Option<f64> {
    match (line.mate_in, line.centipawns) {
        (Some(m), _) if m > 0 => Some(1.0),
        (Some(m), _) if m < 0 => Some(0.0),
        (Some(_), _) => None,
        (None, Some(cp)) => Some(win_chance(cp)),
        (None, None) => None,
    }
}

pub fn cmp_engine_line_desc(a: &EngineLine, b: &EngineLine) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn rank_key(line: &EngineLine) -> (u8, i64) {
        match (line.mate_in, line.centipawns) {
            // Smaller positive mate is stronger; more negative mate is stronger (longer defence).
            (Some(m), _) if m > 0 => (3, -i64::from(m)),
            (None, Some(cp)) => (2, cp),
            (Some(m), _) if m < 0 => (1, -i64::from(m)),
            _ => (0, i64::MIN),
        }
    }
    let ka = rank_key(a);
    let kb = rank_key(b);
    kb.cmp(&ka).then_with(|| Ordering::Equal)
}

pub fn rank_lines(lines: &[EngineLine]) -> Vec<EngineLine> {
    let mut ranked = lines.to_vec();
    ranked.sort_by(cmp_engine_line_desc);
    ranked
}

pub fn threat_probe_fen(root_fen: &str) -> Result<Option<String>, &'static str> {
    let in_check = is_in_check(root_fen).map_err(|_| "INVALID_ROOT_FEN")?;
    if in_check {
        return Ok(None);
    }
    let fields: Vec<&str> = root_fen.split_whitespace().collect();
    if fields.len() != 6 {
        return Err("INVALID_ROOT_FEN");
    }
    let flipped = match fields[1] {
        "w" => "b",
        "b" => "w",
        _ => return Err("INVALID_ROOT_FEN"),
    };
    Ok(Some(format!(
        "{} {flipped} {} - 0 {}",
        fields[0], fields[2], fields[5]
    )))
}

pub fn game_over_reason(
    root_fen: &str,
    moves: &[String],
) -> Result<Option<&'static str>, &'static str> {
    let replayed = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: moves.to_vec(),
    })
    .map_err(|_| "INVALID_POSITION")?;
    if replayed.first_illegal_ply.is_some() {
        return Err("ILLEGAL_MOVE");
    }
    if replayed.terminal != Terminal::None {
        return Ok(Some(match replayed.terminal {
            Terminal::Checkmate => "CHECKMATE",
            Terminal::Stalemate => "STALEMATE",
            Terminal::Draw => "DRAW",
            Terminal::None => unreachable!(),
        }));
    }
    if replayed.draw_state.threefold_claim_available {
        return Ok(Some("THREEFOLD_REPETITION"));
    }
    if replayed.draw_state.fifty_move_claim_available {
        return Ok(Some("FIFTY_MOVE_RULE"));
    }
    Ok(None)
}

pub fn classify_sound(lines: &[EngineLine], tolerance: SoundTolerance) -> Vec<SoundMoveMember> {
    let ranked = rank_lines(lines);
    let Some(best_wp) = ranked.first().and_then(line_win_chance) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in &ranked {
        let Some(wp) = line_win_chance(line) else {
            continue;
        };
        let loss = best_wp - wp;
        if loss <= tolerance.full {
            out.push(SoundMoveMember {
                r#move: line.uci.clone(),
                level: AcceptLevel::Full,
            });
        } else if loss <= tolerance.partial {
            out.push(SoundMoveMember {
                r#move: line.uci.clone(),
                level: AcceptLevel::Partial,
            });
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepClassification {
    pub accepted: Vec<String>,
    pub tempting: Vec<String>,
    pub wrong: Vec<String>,
    pub second_mates: Vec<String>,
    pub ambiguous: Vec<String>,
}

pub fn classify_step(lines: &[EngineLine], is_last: bool) -> StepClassification {
    let mut out = StepClassification {
        accepted: Vec::new(),
        tempting: Vec::new(),
        wrong: Vec::new(),
        second_mates: Vec::new(),
        ambiguous: Vec::new(),
    };
    let ranked = rank_lines(lines);
    let Some(best) = ranked.first() else {
        return out;
    };
    let Some(key_wp) = line_win_chance(best) else {
        return out;
    };
    out.accepted.push(best.uci.clone());

    for line in &ranked[1..] {
        let Some(wp) = line_win_chance(line) else {
            continue;
        };
        match best.mate_in {
            Some(1) => match line.mate_in {
                Some(1) => {
                    if is_last {
                        out.accepted.push(line.uci.clone());
                    } else {
                        out.second_mates.push(line.uci.clone());
                    }
                }
                Some(mm) if mm > 1 => out.tempting.push(line.uci.clone()),
                _ if wp >= LINE_TEMPTING_MIN_WP => out.tempting.push(line.uci.clone()),
                _ => out.wrong.push(line.uci.clone()),
            },
            Some(km) if km > 1 => match line.mate_in {
                Some(mm) if mm > 0 => {
                    if is_last && mm == km {
                        out.accepted.push(line.uci.clone());
                    } else {
                        out.second_mates.push(line.uci.clone());
                    }
                }
                _ if wp >= LINE_TEMPTING_MIN_WP => out.tempting.push(line.uci.clone()),
                _ => out.wrong.push(line.uci.clone()),
            },
            _ => {
                let loss = key_wp - wp;
                let within_cp = match (best.centipawns, line.centipawns) {
                    (Some(k), Some(c)) => k.saturating_sub(c) <= LINE_ACCEPTED_MAX_CP_GAP,
                    _ => false,
                };
                if loss <= LINE_ACCEPTED_MAX_LOSS && within_cp {
                    if is_last {
                        out.accepted.push(line.uci.clone());
                    } else {
                        out.ambiguous.push(line.uci.clone());
                    }
                } else if loss < LINE_WRONG_MIN_LOSS {
                    out.ambiguous.push(line.uci.clone());
                } else if wp >= LINE_TEMPTING_MIN_WP {
                    out.tempting.push(line.uci.clone());
                } else {
                    out.wrong.push(line.uci.clone());
                }
            }
        }
    }
    out
}

pub fn check_sound(
    root_fen: &str,
    members: &[SoundMoveMember],
    target_depth: u32,
    analysis: &TranscriptAnalysis,
    threat_probe: Option<&TranscriptAnalysis>,
    tolerance: SoundTolerance,
) -> (VerificationVerdict, Value) {
    let required_depth = target_depth.max(tolerance.min_depth);
    if analysis.completed_depth < required_depth || analysis.lines.is_empty() {
        return (
            VerificationVerdict::Inconclusive,
            json!({
                "policy": POLICY,
                "reason": "DEPTH_NOT_REACHED",
                "completedDepth": analysis.completed_depth,
                "targetDepth": required_depth,
            }),
        );
    }

    let Ok(in_check) = is_in_check(root_fen) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "INVALID_ROOT_FEN"}),
        );
    };
    if in_check {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "IN_CHECK"}),
        );
    }
    let Ok(occupied) = board_occupied_pieces(root_fen) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "INVALID_ROOT_FEN"}),
        );
    };
    if occupied.len() < SOUND_MIN_PIECES {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_FEW_PIECES", "pieces": occupied.len()}),
        );
    }
    let Ok(legal_moves) = legal_uci_moves(root_fen) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "INVALID_ROOT_FEN"}),
        );
    };

    let full_count = members
        .iter()
        .filter(|member| member.level == AcceptLevel::Full)
        .count();
    let mut member_map: BTreeMap<&str, AcceptLevel> = BTreeMap::new();
    for member in members {
        if member_map
            .insert(member.r#move.as_str(), member.level)
            .is_some()
        {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "INVALID_TRUTH_DOC"}),
            );
        }
        if !legal_moves.iter().any(|mv| mv == &member.r#move) {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "ILLEGAL_MOVE", "move": member.r#move}),
            );
        }
    }
    if members.len() > SOUND_MAX_MEMBERS || full_count < tolerance.min_full {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "INVALID_TRUTH_DOC"}),
        );
    }
    if let Some(max_full) = tolerance.max_full
        && full_count > max_full
    {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_MANY_FULL_MOVES", "full": full_count, "maxFull": max_full, "legal": legal_moves.len()}),
        );
    }

    let ranked = rank_lines(&analysis.lines);
    let best = &ranked[0];
    if best.mate_in.is_some() {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "MATE_SCORE", "move": best.uci}),
        );
    }
    let Some(best_wp) = line_win_chance(best) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "LINE_SCORE_UNAVAILABLE", "move": best.uci}),
        );
    };
    if !(SOUND_BEST_WP_MIN - tolerance.slack..=SOUND_BEST_WP_MAX + tolerance.slack)
        .contains(&best_wp)
    {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "OUT_OF_BALANCE", "bestWp": best_wp}),
        );
    }

    let mut line_map: BTreeMap<&str, (&EngineLine, f64)> = BTreeMap::new();
    for line in &ranked {
        let Some(wp) = line_win_chance(line) else {
            return (
                VerificationVerdict::Inconclusive,
                json!({"policy": POLICY, "reason": "LINE_SCORE_UNAVAILABLE", "move": line.uci}),
            );
        };
        if line_map.insert(line.uci.as_str(), (line, wp)).is_some() {
            return (
                VerificationVerdict::Inconclusive,
                json!({"policy": POLICY, "reason": "DUPLICATE_ENGINE_LINE", "move": line.uci}),
            );
        }
    }

    for member in members {
        let Some(&(_, wp)) = line_map.get(member.r#move.as_str()) else {
            return (
                VerificationVerdict::Inconclusive,
                json!({"policy": POLICY, "reason": "MEMBER_NOT_EVALUATED", "move": member.r#move}),
            );
        };
        let loss = best_wp - wp;
        match member.level {
            AcceptLevel::Full => {
                if loss > tolerance.full + tolerance.slack + FP_EPS {
                    return (
                        VerificationVerdict::Fail,
                        json!({"policy": POLICY, "reason": "MEMBER_OUTSIDE_TOLERANCE", "move": member.r#move, "loss": loss}),
                    );
                }
            }
            AcceptLevel::Partial => {
                if loss > tolerance.partial + tolerance.slack + FP_EPS {
                    return (
                        VerificationVerdict::Fail,
                        json!({"policy": POLICY, "reason": "MEMBER_OUTSIDE_TOLERANCE", "move": member.r#move, "loss": loss}),
                    );
                }
                if loss < tolerance.full - tolerance.slack - FP_EPS {
                    return (
                        VerificationVerdict::Fail,
                        json!({"policy": POLICY, "reason": "PARTIAL_TOO_CLOSE_TO_BEST", "move": member.r#move, "loss": loss}),
                    );
                }
            }
        }
    }

    for line in &ranked {
        if member_map.contains_key(line.uci.as_str()) {
            continue;
        }
        let loss = best_wp - line_map[line.uci.as_str()].1;
        if loss < tolerance.partial - tolerance.slack - FP_EPS {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "UNLISTED_SOUND_MOVE", "move": line.uci, "loss": loss}),
            );
        }
    }

    let all_legal_returned = legal_moves
        .iter()
        .all(|mv| line_map.contains_key(mv.as_str()));
    let worst_loss = ranked
        .last()
        .map_or(0.0, |line| best_wp - line_map[line.uci.as_str()].1);
    if !all_legal_returned && worst_loss < tolerance.partial - tolerance.slack - FP_EPS {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_LOOSE", "worstLoss": worst_loss}),
        );
    }

    let unlisted_legal = legal_moves
        .iter()
        .filter(|mv| !member_map.contains_key(mv.as_str()))
        .count();
    if unlisted_legal < tolerance.min_unlisted {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_FEW_UNLISTED_MOVES", "unlisted": unlisted_legal}),
        );
    }
    if full_count.saturating_mul(2) > legal_moves.len() {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_MANY_FULL_MOVES", "full": full_count, "legal": legal_moves.len()}),
        );
    }

    let engine_full: Vec<&EngineLine> = ranked
        .iter()
        .filter(|line| best_wp - line_map[line.uci.as_str()].1 <= tolerance.full)
        .collect();
    for line in engine_full.iter().take(SOUND_TOP_QUIET_CHECK) {
        let Ok(attrs) = move_attributes(root_fen, &line.uci) else {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "ILLEGAL_MOVE", "move": line.uci}),
            );
        };
        if attrs.capture || attrs.check || attrs.promotion.is_some() {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "FORCING_TOP_MOVE", "move": line.uci}),
            );
        }
    }
    let distinct_pieces: BTreeSet<Option<&str>> = members
        .iter()
        .filter(|member| member.level == AcceptLevel::Full)
        .map(|member| member.r#move.get(..2))
        .collect();
    if distinct_pieces.len() < tolerance.min_distinct_pieces {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "SINGLE_PIECE_SOLUTION", "pieces": distinct_pieces.len()}),
        );
    }

    let Some(probe) = threat_probe else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "MISSING_THREAT_PROBE"}),
        );
    };
    if probe.completed_depth < SOUND_THREAT_DEPTH || probe.lines.is_empty() {
        return (
            VerificationVerdict::Inconclusive,
            json!({
                "policy": POLICY,
                "reason": "THREAT_DEPTH_NOT_REACHED",
                "completedDepth": probe.completed_depth,
                "targetDepth": SOUND_THREAT_DEPTH,
            }),
        );
    }
    let probe_ranked = rank_lines(&probe.lines);
    let probe_best = &probe_ranked[0];
    if probe_best.mate_in.is_some() {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "HIDDEN_THREAT", "threatMate": probe_best.mate_in}),
        );
    }
    let Some(probe_wp) = line_win_chance(probe_best) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "LINE_SCORE_UNAVAILABLE", "move": probe_best.uci}),
        );
    };
    let threat_gain = probe_wp - (1.0 - best_wp);
    if threat_gain > SOUND_MAX_THREAT_GAIN + tolerance.slack + FP_EPS {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "HIDDEN_THREAT", "threatGain": threat_gain}),
        );
    }

    (
        VerificationVerdict::Pass,
        json!({
            "policy": POLICY,
            "bestMove": best.uci,
            "bestWp": best_wp,
            "threatGain": threat_gain,
            "completedDepth": analysis.completed_depth,
            "threatDepth": probe.completed_depth,
        }),
    )
}

pub fn check_step(
    fen: &str,
    step: &PreparedLineStep,
    is_first: bool,
    is_last: bool,
    target_depth: u32,
    analysis: &TranscriptAnalysis,
) -> (VerificationVerdict, Value) {
    if analysis.completed_depth < target_depth || analysis.lines.is_empty() {
        return (
            VerificationVerdict::Inconclusive,
            json!({
                "policy": POLICY,
                "reason": "DEPTH_NOT_REACHED",
                "completedDepth": analysis.completed_depth,
                "targetDepth": target_depth,
            }),
        );
    }
    let Ok(legal_moves) = legal_uci_moves(fen) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "INVALID_POSITION"}),
        );
    };
    if is_first && legal_moves.len() < LINE_MIN_FIRST_LEGAL {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_FEW_LEGAL_MOVES", "legal": legal_moves.len()}),
        );
    }
    if step.accepted.len() > LINE_MAX_ACCEPTED {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_MANY_ACCEPTED_MOVES"}),
        );
    }
    if step.tempting.len() > LINE_MAX_TEMPTING {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_MANY_WINNING_MOVES"}),
        );
    }
    if is_last {
        if step.accepted.is_empty() || step.reply.is_some() {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "INVALID_TRUTH_DOC"}),
            );
        }
    } else if step.accepted.len() != 1 || step.reply.is_none() {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "INVALID_TRUTH_DOC"}),
        );
    }

    let mut accepted_set = BTreeSet::new();
    for mv in &step.accepted {
        if !accepted_set.insert(mv.as_str()) {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "INVALID_TRUTH_DOC"}),
            );
        }
        if !legal_moves.iter().any(|lm| lm == mv) {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "ILLEGAL_MOVE", "move": mv}),
            );
        }
    }
    let mut tempting_set = BTreeSet::new();
    for mv in &step.tempting {
        if accepted_set.contains(mv.as_str()) || !tempting_set.insert(mv.as_str()) {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "INVALID_TRUTH_DOC"}),
            );
        }
        if !legal_moves.iter().any(|lm| lm == mv) {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "ILLEGAL_MOVE", "move": mv}),
            );
        }
    }

    let ranked = rank_lines(&analysis.lines);
    let best = &ranked[0];
    let mut line_map: BTreeMap<&str, (&EngineLine, f64)> = BTreeMap::new();
    for line in &ranked {
        let Some(wp) = line_win_chance(line) else {
            return (
                VerificationVerdict::Inconclusive,
                json!({"policy": POLICY, "reason": "LINE_SCORE_UNAVAILABLE", "move": line.uci}),
            );
        };
        if line_map.insert(line.uci.as_str(), (line, wp)).is_some() {
            return (
                VerificationVerdict::Inconclusive,
                json!({"policy": POLICY, "reason": "DUPLICATE_ENGINE_LINE", "move": line.uci}),
            );
        }
    }

    let key = &step.accepted[0];
    if is_last {
        if !accepted_set.contains(best.uci.as_str()) {
            return (
                VerificationVerdict::Fail,
                json!({"policy": POLICY, "reason": "BEST_MOVE_MISMATCH", "engineBest": best.uci}),
            );
        }
    } else if best.uci != *key {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "BEST_MOVE_MISMATCH", "engineBest": best.uci, "authored": key}),
        );
    }

    for mv in step.accepted.iter().chain(step.tempting.iter()) {
        if !line_map.contains_key(mv.as_str()) {
            return (
                VerificationVerdict::Inconclusive,
                json!({"policy": POLICY, "reason": "MEMBER_NOT_EVALUATED", "move": mv}),
            );
        }
    }

    let key_wp = line_map[best.uci.as_str()].1;
    if key_wp < LINE_KEY_WP_MIN - SLACK - FP_EPS {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "KEY_WP_TOO_LOW", "keyWp": key_wp}),
        );
    }

    for line in &ranked {
        if line.uci == best.uci {
            continue;
        }
        let wp = line_map[line.uci.as_str()].1;
        let is_accepted = accepted_set.contains(line.uci.as_str());
        let is_tempting = tempting_set.contains(line.uci.as_str());
        if let Err(details) =
            check_step_alternative(best, key_wp, line, wp, is_last, is_accepted, is_tempting)
        {
            return (VerificationVerdict::Fail, details);
        }
    }

    let all_legal_returned = legal_moves
        .iter()
        .all(|mv| line_map.contains_key(mv.as_str()));
    let worst = ranked.last().expect("non-empty ranked");
    let worst_wp = line_map[worst.uci.as_str()].1;
    let worst_is_wrong = !accepted_set.contains(worst.uci.as_str())
        && !tempting_set.contains(worst.uci.as_str())
        && is_wrong_with_slack(best, key_wp, worst, worst_wp);
    if !all_legal_returned && !worst_is_wrong {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "TOO_MANY_WINNING_MOVES", "worstMove": worst.uci}),
        );
    }

    (
        VerificationVerdict::Pass,
        json!({
            "policy": POLICY,
            "bestMove": best.uci,
            "keyWp": key_wp,
            "completedDepth": analysis.completed_depth,
        }),
    )
}

fn check_step_alternative(
    key: &EngineLine,
    key_wp: f64,
    candidate: &EngineLine,
    wp: f64,
    is_last: bool,
    is_accepted: bool,
    is_tempting: bool,
) -> Result<(), Value> {
    let min_tempting_wp = LINE_TEMPTING_MIN_WP - SLACK - FP_EPS;
    let max_wrong_wp = LINE_TEMPTING_MIN_WP + SLACK + FP_EPS;
    let min_non_ambig_loss = LINE_WRONG_MIN_LOSS - SLACK - FP_EPS;
    let max_accepted_loss = LINE_ACCEPTED_MAX_LOSS + SLACK + FP_EPS;

    match key.mate_in {
        Some(1) => match candidate.mate_in {
            Some(1) => {
                if !is_last || !is_accepted {
                    return Err(
                        json!({"policy": POLICY, "reason": "SECOND_MATE", "move": candidate.uci}),
                    );
                }
            }
            Some(mm) if mm > 1 => {
                if !is_tempting {
                    return Err(
                        json!({"policy": POLICY, "reason": "TEMPTING_CONTRADICTED", "move": candidate.uci}),
                    );
                }
            }
            _ => {
                if is_accepted {
                    return Err(
                        json!({"policy": POLICY, "reason": "NON_MATE_ACCEPTED", "move": candidate.uci}),
                    );
                }
                if is_tempting && wp < min_tempting_wp {
                    return Err(
                        json!({"policy": POLICY, "reason": "TEMPTING_CONTRADICTED", "move": candidate.uci, "wp": wp}),
                    );
                }
                if !is_tempting && wp >= max_wrong_wp {
                    return Err(
                        json!({"policy": POLICY, "reason": "UNLISTED_TEMPTING_MOVE", "move": candidate.uci, "wp": wp}),
                    );
                }
            }
        },
        Some(km) if km > 1 => match candidate.mate_in {
            Some(mm) if mm > 0 => {
                if !(is_last && mm == km && is_accepted) {
                    return Err(
                        json!({"policy": POLICY, "reason": "SECOND_MATE", "move": candidate.uci}),
                    );
                }
            }
            _ => {
                if is_accepted {
                    return Err(
                        json!({"policy": POLICY, "reason": "NON_MATE_ACCEPTED", "move": candidate.uci}),
                    );
                }
                if is_tempting && wp < min_tempting_wp {
                    return Err(
                        json!({"policy": POLICY, "reason": "TEMPTING_CONTRADICTED", "move": candidate.uci, "wp": wp}),
                    );
                }
                if !is_tempting && wp >= max_wrong_wp {
                    return Err(
                        json!({"policy": POLICY, "reason": "UNLISTED_TEMPTING_MOVE", "move": candidate.uci, "wp": wp}),
                    );
                }
            }
        },
        _ => {
            let loss = key_wp - wp;
            let within_cp = match (key.centipawns, candidate.centipawns) {
                (Some(k), Some(c)) => k.saturating_sub(c) <= LINE_ACCEPTED_MAX_CP_GAP + CP_SLACK,
                _ => false,
            };
            if is_accepted {
                if !is_last || loss > max_accepted_loss || !within_cp {
                    return Err(
                        json!({"policy": POLICY, "reason": "ACCEPTED_OUTSIDE_TOLERANCE", "move": candidate.uci, "loss": loss}),
                    );
                }
            } else if is_tempting {
                if loss < min_non_ambig_loss {
                    return Err(
                        json!({"policy": POLICY, "reason": "AMBIGUOUS_SECOND_MOVE", "move": candidate.uci, "loss": loss}),
                    );
                }
                if wp < min_tempting_wp {
                    return Err(
                        json!({"policy": POLICY, "reason": "TEMPTING_CONTRADICTED", "move": candidate.uci, "wp": wp}),
                    );
                }
            } else if loss < min_non_ambig_loss {
                return Err(
                    json!({"policy": POLICY, "reason": "AMBIGUOUS_SECOND_MOVE", "move": candidate.uci, "loss": loss}),
                );
            } else if wp >= max_wrong_wp {
                return Err(
                    json!({"policy": POLICY, "reason": "UNLISTED_TEMPTING_MOVE", "move": candidate.uci, "wp": wp}),
                );
            }
        }
    }
    Ok(())
}

fn is_wrong_with_slack(key: &EngineLine, key_wp: f64, candidate: &EngineLine, wp: f64) -> bool {
    let max_wrong_wp = LINE_TEMPTING_MIN_WP + SLACK + FP_EPS;
    let min_non_ambig_loss = LINE_WRONG_MIN_LOSS - SLACK - FP_EPS;
    if candidate.mate_in.is_some_and(|m| m > 0) {
        return false;
    }
    if key.mate_in.is_some_and(|m| m > 0) {
        return wp < max_wrong_wp;
    }
    let loss = key_wp - wp;
    loss >= min_non_ambig_loss && wp < max_wrong_wp
}

pub fn check_reply(
    opp_fen: &str,
    reply: &str,
    target_depth: u32,
    opp_analysis: &TranscriptAnalysis,
    reply_analysis: Option<&TranscriptAnalysis>,
) -> (VerificationVerdict, Value) {
    if opp_analysis.completed_depth < target_depth || opp_analysis.lines.is_empty() {
        return (
            VerificationVerdict::Inconclusive,
            json!({
                "policy": POLICY,
                "reason": "DEPTH_NOT_REACHED",
                "completedDepth": opp_analysis.completed_depth,
                "targetDepth": target_depth,
            }),
        );
    }
    let Ok(legal_moves) = legal_uci_moves(opp_fen) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "INVALID_POSITION"}),
        );
    };
    if !legal_moves.iter().any(|mv| mv == reply) {
        return (
            VerificationVerdict::Fail,
            json!({"policy": POLICY, "reason": "ILLEGAL_REPLY", "reply": reply}),
        );
    }

    let ranked = rank_lines(&opp_analysis.lines);
    let opp_best = &ranked[0];
    let Some(best_wp) = line_win_chance(opp_best) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "LINE_SCORE_UNAVAILABLE", "move": opp_best.uci}),
        );
    };

    let reply_line = if let Some(found) = ranked.iter().find(|line| line.uci == reply) {
        found
    } else if let Some(ra) = reply_analysis {
        if ra.completed_depth < target_depth {
            return (
                VerificationVerdict::Inconclusive,
                json!({
                    "policy": POLICY,
                    "reason": "DEPTH_NOT_REACHED",
                    "completedDepth": ra.completed_depth,
                    "targetDepth": target_depth,
                }),
            );
        }
        let Some(found) = ra.lines.iter().find(|line| line.uci == reply) else {
            return (
                VerificationVerdict::Inconclusive,
                json!({"policy": POLICY, "reason": "REPLY_NOT_EVALUATED", "reply": reply}),
            );
        };
        found
    } else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "REPLY_NOT_EVALUATED", "reply": reply}),
        );
    };

    let Some(reply_wp) = line_win_chance(reply_line) else {
        return (
            VerificationVerdict::Inconclusive,
            json!({"policy": POLICY, "reason": "LINE_SCORE_UNAVAILABLE", "move": reply}),
        );
    };

    match opp_best.mate_in {
        Some(bm) if bm < 0 => {
            if let Some(rm) = reply_line.mate_in.filter(|&m| m < 0) {
                let best_len = i64::from(bm).unsigned_abs();
                let reply_len = i64::from(rm).unsigned_abs();
                if reply_len.saturating_add(LINE_MATE_DEFENCE_SLACK_MOVES) < best_len {
                    return (
                        VerificationVerdict::Fail,
                        json!({"policy": POLICY, "reason": "REPLY_TOO_SHORT_MATE", "reply": reply, "replyMate": rm, "bestMate": bm}),
                    );
                }
            }
        }
        Some(_) => {
            if !reply_line.mate_in.is_some_and(|m| m > 0) {
                return (
                    VerificationVerdict::Fail,
                    json!({"policy": POLICY, "reason": "REPLY_TOO_WEAK", "reply": reply}),
                );
            }
        }
        None => {
            if reply_line.mate_in.is_some_and(|m| m < 0) {
                return (
                    VerificationVerdict::Fail,
                    json!({"policy": POLICY, "reason": "REPLY_ALLOWS_MATE", "reply": reply, "replyMate": reply_line.mate_in}),
                );
            }
            if !reply_line.mate_in.is_some_and(|m| m > 0) {
                let loss = best_wp - reply_wp;
                let cp_gap = opp_best
                    .centipawns
                    .zip(reply_line.centipawns)
                    .map(|(b, r)| b.saturating_sub(r));
                let Some(cp_gap) = cp_gap else {
                    return (
                        VerificationVerdict::Inconclusive,
                        json!({"policy": POLICY, "reason": "LINE_SCORE_UNAVAILABLE", "move": reply}),
                    );
                };
                if loss > LINE_REPLY_MAX_LOSS + SLACK + FP_EPS
                    || cp_gap > LINE_REPLY_MAX_CP_GAP + CP_SLACK
                {
                    return (
                        VerificationVerdict::Fail,
                        json!({"policy": POLICY, "reason": "REPLY_TOO_WEAK", "reply": reply, "loss": loss, "cpGap": cp_gap}),
                    );
                }
            }
        }
    }

    (
        VerificationVerdict::Pass,
        json!({"policy": POLICY, "reply": reply, "oppBest": opp_best.uci}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const BLACK_START_FEN: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";

    fn cp_line(uci: &str, cp: i64) -> EngineLine {
        EngineLine {
            uci: uci.to_owned(),
            centipawns: Some(cp),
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

    fn analysis(depth: u32, lines: Vec<EngineLine>) -> TranscriptAnalysis {
        TranscriptAnalysis {
            completed_depth: depth,
            lines,
        }
    }

    fn full(mv: &str) -> SoundMoveMember {
        SoundMoveMember {
            r#move: mv.to_owned(),
            level: AcceptLevel::Full,
        }
    }

    fn partial(mv: &str) -> SoundMoveMember {
        SoundMoveMember {
            r#move: mv.to_owned(),
            level: AcceptLevel::Partial,
        }
    }

    fn quiet_probe() -> TranscriptAnalysis {
        analysis(14, vec![cp_line("e7e5", 50)])
    }

    #[test]
    fn sound_moves_borders_slack_and_threat_probe() {
        let members = vec![full("e2e4"), full("d2d4"), full("g1f3"), partial("c2c4")];
        let ok_analysis = analysis(
            18,
            vec![
                cp_line("e2e4", 0),
                cp_line("g1f3", -50),
                cp_line("d2d4", -76),
                cp_line("c2c4", -156),
                cp_line("b1c3", -111),
            ],
        );
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &ok_analysis,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Pass, "{d}");

        let mut drifted = ok_analysis.clone();
        drifted.lines[1] = cp_line("g1f3", -65);
        drifted.lines[2] = cp_line("d2d4", -60);
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &drifted,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Pass, "{d}");

        let mut full_too_bad = ok_analysis.clone();
        full_too_bad.lines[2] = cp_line("d2d4", -77);
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &full_too_bad,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "MEMBER_OUTSIDE_TOLERANCE");

        let mut partial_too_good = ok_analysis.clone();
        partial_too_good.lines[3] = cp_line("c2c4", -32);
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &partial_too_good,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "PARTIAL_TOO_CLOSE_TO_BEST");

        let mut partial_border_ok = ok_analysis.clone();
        partial_border_ok.lines[3] = cp_line("c2c4", -33);
        let (v, _) = check_sound(
            START_FEN,
            &members,
            18,
            &partial_border_ok,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Pass);

        let mut partial_too_bad = ok_analysis.clone();
        partial_too_bad.lines[3] = cp_line("c2c4", -157);
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &partial_too_bad,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "MEMBER_OUTSIDE_TOLERANCE");

        let mut unlisted_close = ok_analysis.clone();
        unlisted_close.lines[4] = cp_line("b1c3", -110);
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &unlisted_close,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "UNLISTED_SOUND_MOVE");

        let loose = analysis(
            18,
            vec![
                cp_line("e2e4", 0),
                cp_line("d2d4", -20),
                cp_line("g1f3", -40),
                cp_line("c2c4", -80),
            ],
        );
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &loose,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "TOO_LOOSE");

        let shifted = |best_cp: i64| {
            analysis(
                18,
                vec![
                    cp_line("e2e4", best_cp),
                    cp_line("d2d4", best_cp - 10),
                    cp_line("g1f3", best_cp - 20),
                    cp_line("c2c4", best_cp - 120),
                    cp_line("b1c3", best_cp - 300),
                ],
            )
        };
        let high_probe = analysis(14, vec![cp_line("e7e5", -230)]);
        assert_eq!(
            check_sound(
                START_FEN,
                &members,
                18,
                &shifted(256),
                Some(&high_probe),
                SoundTolerance::STANDARD,
            )
            .0,
            VerificationVerdict::Pass
        );
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &shifted(257),
            Some(&high_probe),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "OUT_OF_BALANCE");

        let low_probe = analysis(14, vec![cp_line("e7e5", 230)]);
        assert_eq!(
            check_sound(
                START_FEN,
                &members,
                18,
                &shifted(-256),
                Some(&low_probe),
                SoundTolerance::STANDARD,
            )
            .0,
            VerificationVerdict::Pass
        );
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &shifted(-257),
            Some(&low_probe),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "OUT_OF_BALANCE");

        let shallow = analysis(17, ok_analysis.lines.clone());
        let (v, d) = check_sound(
            START_FEN,
            &members,
            12,
            &shallow,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Inconclusive);
        assert_eq!(d["reason"], "DEPTH_NOT_REACHED");

        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &ok_analysis,
            Some(&analysis(14, vec![cp_line("e7e5", 157)])),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "HIDDEN_THREAT");

        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &ok_analysis,
            Some(&analysis(14, vec![mate_line("e7e5", 3)])),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "HIDDEN_THREAT");

        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &ok_analysis,
            None,
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Inconclusive);
        assert_eq!(d["reason"], "MISSING_THREAT_PROBE");

        let missing_member = analysis(
            18,
            vec![
                cp_line("e2e4", 0),
                cp_line("d2d4", -20),
                cp_line("g1f3", -30),
                cp_line("b1c3", -200),
            ],
        );
        let (v, d) = check_sound(
            START_FEN,
            &members,
            18,
            &missing_member,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Inconclusive);
        assert_eq!(d["reason"], "MEMBER_NOT_EVALUATED");

        let black_members = vec![full("e7e5"), full("c7c5"), full("g8f6")];
        let black_ok = analysis(
            18,
            vec![
                cp_line("e7e5", 0),
                cp_line("c7c5", -10),
                cp_line("g8f6", -20),
                cp_line("a7a6", -200),
            ],
        );
        let (v, d) = check_sound(
            BLACK_START_FEN,
            &black_members,
            18,
            &black_ok,
            Some(&analysis(14, vec![cp_line("d2d4", 40)])),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Pass, "{d}");
    }

    #[test]
    fn sound_moves_filters_in_check_pieces_captures_ep_promo_checks_and_one_piece() {
        let in_check_fen = "4k3/8/8/8/8/8/4r3/4K2R w - - 0 1";
        assert_eq!(threat_probe_fen(in_check_fen).unwrap(), None);
        let (v, d) = check_sound(
            in_check_fen,
            &[full("e1d1"), full("e1f1"), full("e1e2")],
            18,
            &analysis(18, vec![cp_line("e1d1", 0)]),
            None,
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "IN_CHECK");

        let sparse_fen = "4k3/8/8/8/8/8/3Q4/4K3 w - - 0 1";
        let (v, d) = check_sound(
            sparse_fen,
            &[full("d2d3"), full("d2d4"), full("d2e3")],
            18,
            &analysis(18, vec![cp_line("d2d3", 0)]),
            None,
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "TOO_FEW_PIECES");

        let ep_fen = "rnbqkbnr/ppp2ppp/4p3/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3";
        let ep_probe = threat_probe_fen(ep_fen).unwrap().unwrap();
        assert_eq!(ep_probe.split_whitespace().nth(3), Some("-"));
        let late_probe = threat_probe_fen(&START_FEN.replace(" 0 1", " 99 80"))
            .unwrap()
            .unwrap();
        assert_eq!(late_probe.split_whitespace().nth(4), Some("0"));
        let (v, d) = check_sound(
            ep_fen,
            &[full("e5d6"), full("g1f3"), full("d2d4")],
            18,
            &analysis(
                18,
                vec![
                    cp_line("e5d6", 0),
                    cp_line("g1f3", -10),
                    cp_line("d2d4", -20),
                    cp_line("a2a3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "FORCING_TOP_MOVE");

        let promo_fen = "1n2k3/P7/8/8/8/8/1PPPPPPP/RNBQKBNR w KQ - 0 1";
        let (v, d) = check_sound(
            promo_fen,
            &[full("a7a8q"), full("g1f3"), full("d2d4")],
            18,
            &analysis(
                18,
                vec![
                    cp_line("a7a8q", 0),
                    cp_line("g1f3", -10),
                    cp_line("d2d4", -20),
                    cp_line("b2b3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "FORCING_TOP_MOVE");

        let check_fen = "4k3/8/8/8/8/8/PPPP1PPP/RNBQKBNR w KQ - 0 1";
        let (v, d) = check_sound(
            check_fen,
            &[full("d1h5"), full("g1f3"), full("d2d4")],
            18,
            &analysis(
                18,
                vec![
                    cp_line("d1h5", 0),
                    cp_line("g1f3", -10),
                    cp_line("d2d4", -20),
                    cp_line("a2a3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "FORCING_TOP_MOVE");

        let (v, d) = check_sound(
            "rnbqkbnr/ppp1pppp/8/3p4/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - 0 2",
            &[full("c1f4"), full("c1e3"), full("c1d2")],
            18,
            &analysis(
                18,
                vec![
                    cp_line("c1f4", 0),
                    cp_line("c1e3", -10),
                    cp_line("c1d2", -20),
                    cp_line("a2a3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "SINGLE_PIECE_SOLUTION");

        let (v, _) = check_sound(
            "rnbqkbnr/ppp1pppp/8/3p4/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - 0 2",
            &[full("b1c3"), full("g1f3"), full("b1d2")],
            18,
            &analysis(
                18,
                vec![
                    cp_line("b1c3", 0),
                    cp_line("g1f3", -10),
                    cp_line("b1d2", -20),
                    cp_line("a2a3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Pass);

        let classified = classify_sound(
            &[
                cp_line("e2e4", 0),
                cp_line("d2d4", -54),
                cp_line("g1f3", -55),
                cp_line("c2c4", -132),
                cp_line("b1c3", -133),
            ],
            SoundTolerance::STANDARD,
        );
        assert_eq!(
            classified,
            vec![full("e2e4"), full("d2d4"), partial("g1f3"), partial("c2c4"),]
        );
    }

    #[test]
    fn sound_moves_strict_tolerance_and_depth_vs_standard() {
        let single_full = vec![full("e2e4")];
        let clear_gap = analysis(
            22,
            vec![
                cp_line("e2e4", 0),
                cp_line("d2d4", -44),
                cp_line("g1f3", -200),
            ],
        );
        let (v, d) = check_sound(
            START_FEN,
            &single_full,
            18,
            &clear_gap,
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Pass, "{d}");

        let (v, d) = check_sound(
            START_FEN,
            &single_full,
            18,
            &clear_gap,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "INVALID_TRUTH_DOC");

        let unlisted_003 = analysis(
            22,
            vec![
                cp_line("e2e4", 0),
                cp_line("d2d4", -33),
                cp_line("g1f3", -200),
            ],
        );
        let (v, d) = check_sound(
            START_FEN,
            &single_full,
            18,
            &unlisted_003,
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "UNLISTED_SOUND_MOVE");

        let (v, d) = check_sound(
            START_FEN,
            &[full("e2e4"), full("g1f3"), full("c2c4")],
            18,
            &analysis(
                22,
                vec![
                    cp_line("e2e4", 0),
                    cp_line("d2d4", -33),
                    cp_line("g1f3", -10),
                    cp_line("c2c4", -20),
                    cp_line("b1c3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "UNLISTED_SOUND_MOVE");

        let full_004 = vec![full("e2e4"), full("d2d4")];
        let (v, d) = check_sound(
            START_FEN,
            &full_004,
            18,
            &clear_gap,
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "MEMBER_OUTSIDE_TOLERANCE");

        let std_three = vec![full("e2e4"), full("d2d4"), full("g1f3")];
        let std_full_004 = analysis(
            21,
            vec![
                cp_line("e2e4", 0),
                cp_line("d2d4", -44),
                cp_line("g1f3", -10),
                cp_line("c2c4", -200),
            ],
        );
        let (v, d) = check_sound(
            START_FEN,
            &std_three,
            18,
            &std_full_004,
            Some(&quiet_probe()),
            SoundTolerance::STANDARD,
        );
        assert_eq!(v, VerificationVerdict::Pass, "{d}");

        let depth_21 = analysis(21, clear_gap.lines.clone());
        let (v, d) = check_sound(
            START_FEN,
            &single_full,
            18,
            &depth_21,
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Inconclusive);
        assert_eq!(d["reason"], "DEPTH_NOT_REACHED");
        assert_eq!(d["targetDepth"], 22);

        let five_full = vec![
            full("e2e4"),
            full("d2d4"),
            full("g1f3"),
            full("c2c4"),
            full("b1c3"),
        ];
        let (v, d) = check_sound(
            START_FEN,
            &five_full,
            22,
            &analysis(22, vec![cp_line("e2e4", 0)]),
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "TOO_MANY_FULL_MOVES");

        let (v, d) = check_sound(
            START_FEN,
            &[full("e2e4"), partial("d2d4")],
            22,
            &analysis(
                22,
                vec![
                    cp_line("e2e4", 0),
                    cp_line("d2d4", -10),
                    cp_line("g1f3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "PARTIAL_TOO_CLOSE_TO_BEST");

        let (v, d) = check_sound(
            START_FEN,
            &single_full,
            22,
            &analysis(22, vec![cp_line("e2e4", 0), cp_line("d2d4", -33)]),
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "UNLISTED_SOUND_MOVE");

        let (v, d) = check_sound(
            START_FEN,
            &[full("e2e4"), partial("d2d4")],
            22,
            &analysis(22, vec![cp_line("e2e4", 0), cp_line("d2d4", -33)]),
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "TOO_LOOSE");

        let check_fen = "4k3/8/8/8/8/8/PPPP1PPP/RNBQKBNR w KQ - 0 1";
        let (v, d) = check_sound(
            check_fen,
            &[full("d2d4")],
            22,
            &analysis(
                22,
                vec![
                    cp_line("d2d4", 0),
                    cp_line("d1h5", -33),
                    cp_line("g1f3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "UNLISTED_SOUND_MOVE");

        let (v, d) = check_sound(
            check_fen,
            &[full("d2d4"), partial("d1h5")],
            22,
            &analysis(
                22,
                vec![
                    cp_line("d2d4", 0),
                    cp_line("d1h5", -33),
                    cp_line("g1f3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Pass, "{d}");

        let (v, d) = check_sound(
            check_fen,
            &[full("d2d4"), partial("d1h5")],
            22,
            &analysis(
                22,
                vec![
                    cp_line("d2d4", 0),
                    cp_line("d1h5", -21),
                    cp_line("g1f3", -200),
                ],
            ),
            Some(&quiet_probe()),
            SoundTolerance::STRICT,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "FORCING_TOP_MOVE");

        let strict_classified = classify_sound(
            &[
                cp_line("e2e4", 0),
                cp_line("d2d4", -21),
                cp_line("g1f3", -22),
                cp_line("c2c4", -54),
                cp_line("b1c3", -55),
            ],
            SoundTolerance::STRICT,
        );
        assert_eq!(
            strict_classified,
            vec![full("e2e4"), full("d2d4"), partial("g1f3"), partial("c2c4")]
        );
    }

    #[test]
    fn prepared_line_step_borders_slack_mates_tempting_cap_and_coverage() {
        let cls = classify_step(
            &[
                cp_line("e2e4", 2000),
                cp_line("d2d4", 1500),
                cp_line("g1f3", 450),
                cp_line("c2c4", 0),
            ],
            true,
        );
        assert_eq!(cls.accepted, vec!["e2e4"]);
        assert_eq!(cls.ambiguous, vec!["d2d4"]);
        assert_eq!(cls.tempting, vec!["g1f3"]);
        assert_eq!(cls.wrong, vec!["c2c4"]);

        let mate1_fen = "4k3/1R6/8/8/8/8/6R1/4K3 w - - 0 1";
        let mate1_lines = analysis(
            18,
            vec![
                mate_line("b7b8", 1),
                mate_line("g2g8", 1),
                mate_line("b7e7", 3),
                cp_line("e1e2", 100),
            ],
        );
        let step_both = PreparedLineStep {
            accepted: vec!["b7b8".into(), "g2g8".into()],
            tempting: vec!["b7e7".into()],
            reply: None,
        };
        let (v, d) = check_step(mate1_fen, &step_both, true, true, 18, &mate1_lines);
        assert_eq!(v, VerificationVerdict::Pass, "{d}");

        let step_missing_mate1 = PreparedLineStep {
            accepted: vec!["b7b8".into()],
            tempting: vec!["b7e7".into()],
            reply: None,
        };
        let (v, d) = check_step(mate1_fen, &step_missing_mate1, true, true, 18, &mate1_lines);
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "SECOND_MATE");

        let mate2_lines = analysis(
            18,
            vec![
                mate_line("b7b8", 2),
                mate_line("g2g8", 2),
                cp_line("e1e2", 100),
            ],
        );
        let (v, _) = check_step(
            mate1_fen,
            &PreparedLineStep {
                accepted: vec!["b7b8".into(), "g2g8".into()],
                tempting: Vec::new(),
                reply: None,
            },
            true,
            true,
            18,
            &mate2_lines,
        );
        assert_eq!(v, VerificationVerdict::Pass);

        let mate2_vs_3 = analysis(
            18,
            vec![
                mate_line("b7b8", 2),
                mate_line("g2g8", 3),
                cp_line("e1e2", 100),
            ],
        );
        let (v, d) = check_step(
            mate1_fen,
            &PreparedLineStep {
                accepted: vec!["b7b8".into()],
                tempting: vec!["g2g8".into()],
                reply: None,
            },
            true,
            true,
            18,
            &mate2_vs_3,
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "SECOND_MATE");

        let tempting_step = PreparedLineStep {
            accepted: vec!["e2e4".into()],
            tempting: vec!["d2d4".into()],
            reply: None,
        };
        let (v, d) = check_step(
            START_FEN,
            &tempting_step,
            true,
            true,
            18,
            &analysis(
                18,
                vec![
                    cp_line("e2e4", 800),
                    cp_line("d2d4", 344),
                    cp_line("c2c4", 0),
                ],
            ),
        );
        assert_eq!(v, VerificationVerdict::Pass, "{d}");

        let (v, d) = check_step(
            START_FEN,
            &tempting_step,
            true,
            true,
            18,
            &analysis(
                18,
                vec![
                    cp_line("e2e4", 800),
                    cp_line("d2d4", 343),
                    cp_line("c2c4", 0),
                ],
            ),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "TEMPTING_CONTRADICTED");

        let no_tempt = PreparedLineStep {
            accepted: vec!["e2e4".into()],
            tempting: Vec::new(),
            reply: None,
        };
        let (v, d) = check_step(
            START_FEN,
            &no_tempt,
            true,
            true,
            18,
            &analysis(18, vec![cp_line("e2e4", 800), cp_line("d2d4", 411)]),
        );
        assert_eq!(v, VerificationVerdict::Pass, "{d}");

        let (v, d) = check_step(
            START_FEN,
            &no_tempt,
            true,
            true,
            18,
            &analysis(18, vec![cp_line("e2e4", 800), cp_line("d2d4", 412)]),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "UNLISTED_TEMPTING_MOVE");

        let (v, d) = check_step(
            START_FEN,
            &PreparedLineStep {
                accepted: vec!["e2e4".into()],
                tempting: vec!["d2d4".into(), "c2c4".into(), "g1f3".into(), "b1c3".into()],
                reply: None,
            },
            true,
            true,
            18,
            &analysis(18, vec![cp_line("e2e4", 800), cp_line("a2a3", 0)]),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "TOO_MANY_WINNING_MOVES");

        let (v, d) = check_step(
            START_FEN,
            &tempting_step,
            true,
            true,
            18,
            &analysis(18, vec![cp_line("e2e4", 800), cp_line("d2d4", 450)]),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "TOO_MANY_WINNING_MOVES");

        let (v, d) = check_step(
            START_FEN,
            &no_tempt,
            true,
            true,
            18,
            &analysis(18, vec![cp_line("e2e4", -133), cp_line("d2d4", -300)]),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "KEY_WP_TOO_LOW");

        let forced_fen = "4k3/8/8/8/8/6P1/7P/r6K w - - 0 1";
        let (v, d) = check_step(
            forced_fen,
            &PreparedLineStep {
                accepted: vec!["h1g2".into()],
                tempting: Vec::new(),
                reply: None,
            },
            true,
            true,
            18,
            &analysis(18, vec![cp_line("h1g2", 100)]),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "TOO_FEW_LEGAL_MOVES");
    }

    #[test]
    fn prepared_line_reply_and_game_over_checks() {
        let opp_best = analysis(18, vec![cp_line("e7e5", -800), cp_line("c7c5", -820)]);
        let queen_hang = analysis(18, vec![cp_line("a7a6", -1500)]);
        for (cp, expected) in [
            (-980, VerificationVerdict::Pass),
            (-981, VerificationVerdict::Fail),
        ] {
            let border = analysis(18, vec![cp_line("a7a6", cp)]);
            assert_eq!(
                check_reply(BLACK_START_FEN, "a7a6", 18, &opp_best, Some(&border)).0,
                expected
            );
        }
        let (v, d) = check_reply(BLACK_START_FEN, "a7a6", 18, &opp_best, Some(&queen_hang));
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "REPLY_TOO_WEAK");

        let ok_reply = analysis(18, vec![cp_line("a7a6", -940)]);
        assert_eq!(
            check_reply(BLACK_START_FEN, "a7a6", 18, &opp_best, Some(&ok_reply)).0,
            VerificationVerdict::Pass
        );

        let (v, d) = check_reply(
            BLACK_START_FEN,
            "a7a6",
            18,
            &analysis(18, vec![cp_line("e7e5", -300)]),
            Some(&analysis(18, vec![mate_line("a7a6", -2)])),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "REPLY_ALLOWS_MATE");

        let mated_opp = analysis(18, vec![mate_line("e7e5", -5)]);
        assert_eq!(
            check_reply(
                BLACK_START_FEN,
                "a7a6",
                18,
                &mated_opp,
                Some(&analysis(18, vec![mate_line("a7a6", -4)]))
            )
            .0,
            VerificationVerdict::Pass
        );
        let (v, d) = check_reply(
            BLACK_START_FEN,
            "a7a6",
            18,
            &mated_opp,
            Some(&analysis(18, vec![mate_line("a7a6", -3)])),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "REPLY_TOO_SHORT_MATE");

        let rep_moves: Vec<String> = [
            "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        assert_eq!(
            game_over_reason(START_FEN, &rep_moves).unwrap(),
            Some("THREEFOLD_REPETITION")
        );

        let fm_fen = "4k3/8/8/8/8/8/3R4/4K3 w - - 99 50";
        assert_eq!(
            game_over_reason(fm_fen, &["d2d3".into()]).unwrap(),
            Some("FIFTY_MOVE_RULE")
        );

        let mate_fen = "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3";
        assert_eq!(game_over_reason(mate_fen, &[]).unwrap(), Some("CHECKMATE"));
    }
}
