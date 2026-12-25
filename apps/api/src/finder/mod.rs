use std::time::Duration;

use chess2gm_contracts::exercise::{AnswerKind, ExerciseDepth, ExerciseSkill, TruthSourceType};
use chess2gm_domain::{board_occupied_pieces, san_line};
use serde::{Deserialize, Serialize};

use crate::{
    grading::{
        item_file::{ItemDefinitionFile, ItemRightsTag},
        key::{AcceptLevel, KeyTruthDocument, PreparedLineStep, SoundMoveMember},
        verify::TranscriptAnalysis,
    },
    identity::sha256_hex,
    storage::exercises::ItemAccess,
};

pub mod build;
pub mod classify;

pub const SCAN_MIN_PLY: usize = 10;
pub const SCAN_MIN_LEGAL_MOVES: usize = 2;
pub const SCAN_DEPTH: u32 = 14;
pub const SCAN_MULTI_PV: usize = 6;
pub const BUILD_DEPTH: u32 = 18;
pub const SOUND_SCREEN_DEPTH: u32 = 18;
pub const SOUND_BUILD_DEPTH: u32 = 22;
pub const JUDGE_DEPTH_1: u32 = 22;
pub const JUDGE_DEPTH_2: u32 = 26;
pub const SEARCH_TIMEOUT: Duration = Duration::from_secs(300);

pub const MAX_EXERCISES_PER_GAME: usize = 4;
pub const MIN_PLY_APART: usize = 8;
pub const DEFAULT_JOBS: usize = 4;
pub const ITEM_ID_PREFIX: &str = "c2gm-x-";

pub const GREEDY_MIN_EXCHANGE_GAIN: i32 = 3;
pub const GREEDY_MIN_TEMPTING_WP: f64 = 0.80;

pub const POISONED_MIN_W1: f64 = 0.40;
pub const POISONED_MIN_GAP: f64 = 0.12;

pub const SAC_SOUND_MIN_W1: f64 = 0.55;
pub const SAC_SOUND_MIN_GAP: f64 = 0.12;
pub const SAC_SOUND_MIN_OFFERED: i32 = 2;

pub const CONVERT_MIN_W1: f64 = 0.80;
pub const CONVERT_MIN_GAP: f64 = 0.12;
pub const CONVERT_MAX_W2: f64 = 0.80;
pub const CONVERT_MAX_CAPTURE_GAIN: i32 = 3;
pub const CONVERT_MIN_PREV_W: f64 = 0.75;

pub const DEFEND_MIN_W1: f64 = 0.35;
pub const DEFEND_MAX_W1: f64 = 0.62;
pub const DEFEND_MAX_W2: f64 = 0.28;
pub const DEFEND_MIN_PIECES_EXCLUSIVE: usize = 7;
pub const DEFEND_MIN_LEGAL_MOVES: usize = 6;
pub const DEFEND_MAX_CAPTURE_GAIN: i32 = 3;

pub const WIN_MIN_W1: f64 = 0.72;
pub const WIN_MIN_GAP: f64 = 0.20;
pub const WIN_MIN_UNANSWERED_GAIN: i32 = 2;

pub const QUIET_MIN_W1: f64 = 0.30;
pub const QUIET_MAX_W1: f64 = 0.70;
pub const QUIET_MIN_PIECES: usize = 12;
pub const QUIET_MIN_MOVE_NUMBER: u32 = 13;
pub const QUIET_MIN_LINE6_GAP: f64 = 0.05;
pub const QUIET_MIN_W1_W2_GAP: f64 = 0.01;
pub const QUIET_CLOSE_DELTA: f64 = 0.02;
pub const QUIET_MAX_CLOSE_MOVES: usize = 4;

pub const SAC_REFUTED_MIN_OFFERED: i32 = 2;
pub const SAC_REFUTED_MAX_OFFERED: i32 = 3;
pub const SAC_REFUTED_MAX_ACCEPTED: usize = 4;
pub const SAC_REFUTED_MAX_KING_DIST: u8 = 2;
pub const SAC_REFUTED_SCAN_MIN_LOSS: f64 = 0.15;
pub const SAC_REFUTED_SCAN_MAX_LOSS: f64 = 0.45;
pub const SAC_REFUTED_JUDGE_MIN_LOSS: f64 = 0.12;

pub const OBVIOUS_DEPTH: u32 = 2;
pub const OBVIOUS_MIN_GAP: f64 = 0.10;
pub const SCREEN_THREAT_MARGIN: f64 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CandidateKind {
    Greedy,
    SacrificeSound,
    SacrificeRefuted,
    Convert,
    PoisonedCapture,
    Defend,
    Quiet,
    Win,
}

impl CandidateKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Greedy => "GREEDY",
            Self::SacrificeSound => "SACRIFICE_SOUND",
            Self::SacrificeRefuted => "SACRIFICE_REFUTED",
            Self::Convert => "CONVERT",
            Self::PoisonedCapture => "POISONED_CAPTURE",
            Self::Defend => "DEFEND",
            Self::Quiet => "QUIET",
            Self::Win => "WIN",
        }
    }

    pub const fn priority(self) -> u8 {
        match self {
            Self::Greedy => 0,
            Self::SacrificeSound => 1,
            Self::Convert => 2,
            Self::PoisonedCapture => 3,
            Self::Defend => 4,
            Self::Win => 5,
            Self::Quiet => 6,
            Self::SacrificeRefuted => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExerciseKind {
    Greedy,
    SacrificeSound,
    SacrificeRefuted,
    Convert,
    Defend,
    Quiet,
    OneLook,
    Calculate,
}

impl ExerciseKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Greedy => "GREEDY",
            Self::SacrificeSound => "SACRIFICE_SOUND",
            Self::SacrificeRefuted => "SACRIFICE_REFUTED",
            Self::Convert => "CONVERT",
            Self::Defend => "DEFEND",
            Self::Quiet => "QUIET",
            Self::OneLook => "ONE_LOOK",
            Self::Calculate => "CALCULATE",
        }
    }

    pub const fn theme(self) -> &'static str {
        match self {
            Self::Greedy => "greed-check",
            Self::SacrificeSound => "sacrifice-sound",
            Self::SacrificeRefuted => "sacrifice-refuted",
            Self::Convert => "keep-the-win",
            Self::Defend => "hold-the-position",
            Self::OneLook => "one-look",
            Self::Calculate => "calculation-line",
            Self::Quiet => "quiet-move",
        }
    }

    pub const fn skill(self) -> ExerciseSkill {
        match self {
            Self::Greedy | Self::OneLook => ExerciseSkill::Tactics,
            Self::Quiet => ExerciseSkill::Positional,
            Self::SacrificeSound
            | Self::SacrificeRefuted
            | Self::Convert
            | Self::Defend
            | Self::Calculate => ExerciseSkill::Calculation,
        }
    }

    pub const fn skill_dir(self) -> &'static str {
        match self.skill() {
            ExerciseSkill::Tactics => "tactics",
            ExerciseSkill::Positional => "positional",
            ExerciseSkill::Calculation => "calculation",
            ExerciseSkill::Strategy => "strategy",
            ExerciseSkill::Endgame => "endgame",
            ExerciseSkill::Opening => "opening",
        }
    }

    pub const fn truth_source_type(self) -> TruthSourceType {
        match self {
            Self::Quiet | Self::SacrificeRefuted => TruthSourceType::SoundMoves,
            Self::Greedy
            | Self::SacrificeSound
            | Self::Convert
            | Self::Defend
            | Self::OneLook
            | Self::Calculate => TruthSourceType::PreparedLine,
        }
    }

    pub const fn answer_kind(self) -> AnswerKind {
        match self.truth_source_type() {
            TruthSourceType::SoundMoves => AnswerKind::OnePly,
            _ => AnswerKind::MoveSequence,
        }
    }

    pub const fn is_strict_sound(self) -> bool {
        matches!(self, Self::Quiet | Self::SacrificeRefuted)
    }

    pub const fn depth_tier(self, band: u8) -> ExerciseDepth {
        match self {
            Self::OneLook if band == 1 => ExerciseDepth::Fluency,
            Self::Quiet | Self::Calculate | Self::SacrificeSound if band >= 4 => {
                ExerciseDepth::DeepAnalysis
            }
            _ => ExerciseDepth::Decision,
        }
    }

    pub const fn from_candidate(kind: CandidateKind) -> Self {
        match kind {
            CandidateKind::Greedy | CandidateKind::PoisonedCapture => Self::Greedy,
            CandidateKind::SacrificeSound => Self::SacrificeSound,
            CandidateKind::SacrificeRefuted => Self::SacrificeRefuted,
            CandidateKind::Convert => Self::Convert,
            CandidateKind::Defend => Self::Defend,
            CandidateKind::Quiet => Self::Quiet,
            CandidateKind::Win => Self::OneLook,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub kind: CandidateKind,
    pub root_fen: String,
    pub ply: usize,
    pub w1: f64,
    pub w1_minus_w2: f64,
    pub sac_move: Option<String>,
}

impl CandidateKind {
    pub const fn must_not_be_obvious(self) -> bool {
        matches!(self, Self::Convert | Self::PoisonedCapture | Self::Defend)
    }
}

#[derive(Debug, Clone)]
pub struct ScanPosition {
    pub root_fen: String,
    pub ply: usize,
    pub prev_move_uci: Option<String>,
    pub prev_move_was_capture: bool,
    pub prev_player_wp: Option<f64>,
    pub analysis: TranscriptAnalysis,
}

#[derive(Debug, Clone)]
pub struct OutputConfig {
    pub source_id: String,
    pub access: ItemAccess,
    pub rights_tag: ItemRightsTag,
    pub locator: String,
    pub reference: Option<String>,
    pub manifest_sha256: String,
}

#[derive(Debug, Clone)]
pub struct BuiltExercise {
    pub kind: ExerciseKind,
    pub candidate_kind: CandidateKind,
    pub position_key: String,
    pub item: ItemDefinitionFile,
    pub truth_doc: KeyTruthDocument,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropOutcome {
    pub kind: &'static str,
    pub reason: String,
    pub cancelled: bool,
}

impl DropOutcome {
    pub fn new(kind: &'static str, reason: impl Into<String>) -> Self {
        Self {
            kind,
            reason: reason.into(),
            cancelled: false,
        }
    }

    pub fn cancelled(kind: &'static str) -> Self {
        Self {
            kind,
            reason: "CANCELLED".to_owned(),
            cancelled: true,
        }
    }
}

pub fn item_id_for_position_key(position_key: &str) -> String {
    let digest = sha256_hex(position_key);
    format!("{ITEM_ID_PREFIX}{}", &digest[..16])
}

pub fn is_recapture(prev_move_uci: Option<&str>, prev_was_capture: bool, uci: &str) -> bool {
    if !prev_was_capture {
        return false;
    }
    let Some(prev) = prev_move_uci else {
        return false;
    };
    matches!((prev.get(2..4), uci.get(2..4)), (Some(p), Some(c)) if p == c)
}

pub fn piece_value_by_name(name: &str) -> i32 {
    match name {
        "pawn" => 1,
        "knight" | "bishop" => 3,
        "rook" => 5,
        "queen" => 9,
        _ => 0,
    }
}

pub fn side_to_move_is_white(fen: &str) -> Option<bool> {
    match fen.split_whitespace().nth(1)? {
        "w" => Some(true),
        "b" => Some(false),
        _ => None,
    }
}

pub fn material_balance(fen: &str, white_perspective: bool) -> Result<i32, &'static str> {
    let placement = fen.split_whitespace().next().ok_or("INVALID_ROOT_FEN")?;
    let mut score = 0i32;
    for ch in placement.chars() {
        let val = match ch.to_ascii_lowercase() {
            'p' => 1,
            'n' | 'b' => 3,
            'r' => 5,
            'q' => 9,
            'k' => 0,
            '/' | '1'..='8' => continue,
            _ => return Err("INVALID_ROOT_FEN"),
        };
        if ch.is_ascii_uppercase() {
            score += val;
        } else {
            score -= val;
        }
    }
    Ok(if white_perspective { score } else { -score })
}

pub fn piece_count(fen: &str) -> Result<usize, &'static str> {
    board_occupied_pieces(fen)
        .map(|pieces| pieces.len())
        .map_err(|_| "INVALID_ROOT_FEN")
}

pub fn enemy_king_square(fen: &str) -> Option<(u8, u8)> {
    let mut fields = fen.split_whitespace();
    let placement = fields.next()?;
    let target = match fields.next()? {
        "w" => 'k',
        "b" => 'K',
        _ => return None,
    };
    let mut rank = 7i32;
    let mut file = 0i32;
    for ch in placement.chars() {
        match ch {
            '/' => {
                rank -= 1;
                file = 0;
            }
            '1'..='8' => {
                file += i32::from(ch as u8 - b'0');
            }
            c if c == target => {
                if (0..8).contains(&file) && (0..8).contains(&rank) {
                    return Some((file as u8, rank as u8));
                }
                return None;
            }
            _ => {
                file += 1;
            }
        }
    }
    None
}

pub fn parse_dest_square(uci: &str) -> Option<(u8, u8)> {
    let bytes = uci.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    let file = bytes[2].checked_sub(b'a')?;
    let rank = bytes[3].checked_sub(b'1')?;
    (file < 8 && rank < 8).then_some((file, rank))
}

pub fn chebyshev_distance(a: (u8, u8), b: (u8, u8)) -> u8 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

pub fn difficulty_band(
    kind: ExerciseKind,
    player_moves: usize,
    one_look_immediate: bool,
    full_sound_count: usize,
) -> u8 {
    match kind {
        ExerciseKind::OneLook => {
            if one_look_immediate {
                1
            } else {
                2
            }
        }
        ExerciseKind::Greedy => 2,
        ExerciseKind::Calculate => match player_moves {
            0..=2 => 3,
            3 => 4,
            _ => 5,
        },
        ExerciseKind::SacrificeSound => match player_moves {
            0..=2 => 3,
            3 => 4,
            _ => 5,
        },
        ExerciseKind::Defend | ExerciseKind::Convert => {
            if player_moves >= 3 {
                4
            } else {
                3
            }
        }
        ExerciseKind::SacrificeRefuted => 3,
        ExerciseKind::Quiet => {
            if full_sound_count == 1 {
                5
            } else {
                4
            }
        }
    }
}

pub fn format_line_explanation(
    root_fen: &str,
    steps: &[PreparedLineStep],
) -> Result<String, &'static str> {
    let mut fields = root_fen.split_whitespace();
    let _ = fields.next();
    let side = fields.next().ok_or("INVALID_ROOT_FEN")?;
    let mut is_white = match side {
        "w" => true,
        "b" => false,
        _ => return Err("INVALID_ROOT_FEN"),
    };
    let mut fullmove: u32 = fields
        .nth(3)
        .and_then(|s| s.parse().ok())
        .filter(|&n| n >= 1)
        .unwrap_or(1);

    let mut uci_line = Vec::new();
    for step in steps {
        let Some(first) = step.accepted.first() else {
            return Err("EMPTY_STEP");
        };
        uci_line.push(first.clone());
        if let Some(reply) = &step.reply {
            uci_line.push(reply.clone());
        }
    }
    let rendered = san_line(root_fen, &uci_line).map_err(|_| "INVALID_LINE")?;
    if rendered.first_illegal_ply.is_some() {
        return Err("ILLEGAL_LINE");
    }
    let mut parts = Vec::with_capacity(rendered.moves.len());
    for (idx, mv) in rendered.moves.iter().enumerate() {
        if is_white {
            parts.push(format!("{fullmove}. {}", mv.san));
        } else if idx == 0 {
            parts.push(format!("{fullmove}... {}", mv.san));
            fullmove += 1;
        } else {
            parts.push(mv.san.clone());
            fullmove += 1;
        }
        is_white = !is_white;
    }
    let mut text = format!("The line is {}.", parts.join(" "));
    if let Some(last) = steps.last()
        && last.accepted.len() > 1
    {
        let mut prefix = uci_line;
        prefix.pop();
        let mut extras = Vec::new();
        for alt in &last.accepted[1..] {
            let mut candidate = prefix.clone();
            candidate.push(alt.clone());
            if let Ok(alt_san) = san_line(root_fen, &candidate)
                && alt_san.first_illegal_ply.is_none()
                && let Some(m) = alt_san.moves.last()
            {
                extras.push(m.san.clone());
            }
        }
        if !extras.is_empty() {
            text.push_str(&format!(" Also accepted: {}.", extras.join(", ")));
        }
    }
    Ok(text)
}

pub fn format_sound_explanation(
    root_fen: &str,
    members: &[SoundMoveMember],
) -> Result<String, &'static str> {
    let mut full_sans = Vec::new();
    for member in members {
        if member.level != AcceptLevel::Full {
            continue;
        }
        let rendered =
            san_line(root_fen, std::slice::from_ref(&member.r#move)).map_err(|_| "INVALID_LINE")?;
        if rendered.first_illegal_ply.is_some() {
            return Err("ILLEGAL_LINE");
        }
        if let Some(mv) = rendered.moves.first() {
            full_sans.push(mv.san.clone());
        }
    }
    let Some((best, rest)) = full_sans.split_first() else {
        return Err("NO_FULL_MOVES");
    };
    if rest.is_empty() {
        Ok(format!("Best: {best}."))
    } else {
        Ok(format!("Best: {best}. Also good: {}.", rest.join(", ")))
    }
}
