//! Bulk import is excluded from the lightweight client feature set.
use chess2gm_contracts::game::{
    GamePlatform, GameResult, GameVariant, NormalizedGame, PlayerColor,
};
use esca::{
    CastlingOutput,
    pgn::{self, ErrorKind, Game, Headers},
};

use crate::{Terminal, canonical_move, rules::RulesBoard};
use std::io::Cursor;

const HARD_MAX_BYTES: usize = 2_097_152;
const MAX_NESTING: usize = 32;
const MAX_GAME_NODES: usize = 10_000;
const MAX_LINE_PLIES: usize = 2000;

// A lexical resource preflight, not a replacement PGN parser. Comments/headers
// cannot smuggle parentheses into the variation counter.
fn preflight(input: &str, mut output: Option<&mut Mainline>) -> Result<(), &'static str> {
    let mut depth = 0usize;
    let mut brace = false;
    let mut line = false;
    let mut header = None;
    let mut quoted = false;
    let mut escape = false;
    let bytes = input.as_bytes();
    for (index, &b) in bytes.iter().enumerate() {
        let escape_line = b == b'%' && (index == 0 || matches!(bytes[index - 1], b'\r' | b'\n'));
        let outside_annotation = !line && !brace && header.is_none() && depth == 0;
        if let Some(output) = output.as_deref_mut() {
            if (depth > 0 || (outside_annotation && b == b'(')) && !matches!(b, b'\r' | b'\n') {
                output.pgn[index] = b' ';
            }
            if outside_annotation && !escape_line && !matches!(b, b'{' | b'[' | b'(' | b';') {
                output.movetext[index] = b;
            }
        }
        if escape_line {
            line = true;
            continue;
        }
        if line {
            if b == b'\n' || b == b'\r' {
                line = false;
            }
            continue;
        }
        if brace {
            if b == b'}' {
                brace = false;
            }
            continue;
        }
        if quoted {
            if !escape && b == b'"' {
                quoted = false;
            }
            escape = !escape && b == b'\\';
            continue;
        }
        match b {
            b'"' if header.is_some() => quoted = true,
            b'[' if depth == 0 => header = Some(index),
            b']' => {
                if let (Some(start), Some(output)) = (header.take(), output.as_deref_mut())
                    && let Some((name, value)) = input[start + 1..index]
                        .trim()
                        .split_once(char::is_whitespace)
                    && name == "Variant"
                {
                    output.variant = value
                        .trim()
                        .strip_prefix('"')
                        .and_then(|value| value.strip_suffix('"'))
                        .map(str::to_owned);
                }
            }
            b'{' if header.is_none() => brace = true,
            b';' if header.is_none() => line = true,
            b'(' if header.is_none() => {
                depth += 1;
                if depth > MAX_NESTING {
                    return Err("PGN_NESTING_LIMIT");
                }
            }
            b')' if header.is_none() => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if output.is_some() && depth != 0 {
        return Err("PGN_INVALID");
    }
    Ok(())
}

pub fn game_mainline_uci(game: &Game) -> Result<(String, Vec<String>), &'static str> {
    let variant = game.headers.get("Variant").unwrap_or_default();
    if !standard_variant(variant) {
        return Err("UNSUPPORTED_VARIANT");
    }
    let has_setup =
        game.headers.get("SetUp") == Some("1") || normalized_variant(variant) == "fromposition";
    let root_fen = match game.headers.get("FEN") {
        Some(fen) if fen.len() <= 160 => fen,
        None if !has_setup => INITIAL_FEN,
        _ => return Err("INVALID_ROOT"),
    };
    let mut board = RulesBoard::new(root_fen, false).map_err(|_| "INVALID_ROOT")?;
    let mainline = game.mainline();
    let mut moves = Vec::with_capacity(mainline.len());
    for node in mainline {
        if board.status().0 != Terminal::None {
            return Err("ILLEGAL_MOVE");
        }
        let uci = node
            .mv
            .uci(CastlingOutput::KingTwoSquares)
            .to_ascii_lowercase();
        let movement = canonical_move(&board.board, &uci).ok_or("ILLEGAL_MOVE")?;
        board.play(movement).map_err(|_| "ILLEGAL_MOVE")?;
        moves.push(uci);
    }
    Ok((root_fen.to_owned(), moves))
}

pub fn read_games(
    input: &str,
    max_bytes: usize,
    max_games: usize,
) -> Result<Vec<Game>, &'static str> {
    if input.len() > max_bytes.min(HARD_MAX_BYTES) {
        return Err("PGN_INPUT_LIMIT");
    }
    if max_games == 0 {
        return Err("PGN_GAME_LIMIT");
    }
    preflight(input, None)?;
    let mut games = Vec::new();
    for game in pgn::Reader::new(Cursor::new(input.as_bytes())) {
        if games.len() >= max_games.min(50) {
            return Err("PGN_GAME_LIMIT");
        }
        let game = game.map_err(|_| "PGN_INVALID")?;
        let mut nodes = 0usize;
        let mut lines = vec![game.mainline()];
        while let Some(line) = lines.pop() {
            if line.len() > MAX_LINE_PLIES {
                return Err("PGN_PLY_LIMIT");
            }
            nodes += line.len();
            if nodes > MAX_GAME_NODES {
                return Err("PGN_NODE_LIMIT");
            }
            for node in line {
                for variation in &node.variations {
                    lines.push(variation);
                }
            }
        }
        games.push(game);
    }
    Ok(games)
}

const MAX_NORMALIZED_BYTES: usize = 256 * 1024;
const MAX_NORMALIZED_PLIES: usize = 600;
const INITIAL_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

struct Mainline {
    pgn: Vec<u8>,
    movetext: Vec<u8>,
    variant: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct NormalizeLimits {
    pub bytes: usize,
    pub plies: usize,
    pub steps: usize,
}

impl Default for NormalizeLimits {
    fn default() -> Self {
        Self {
            bytes: MAX_NORMALIZED_BYTES,
            plies: MAX_NORMALIZED_PLIES,
            steps: MAX_NORMALIZED_BYTES + 2 * MAX_NORMALIZED_PLIES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizeError {
    ByteLimit,
    PlyLimit,
    StepLimit,
    NestingLimit,
    EmptyInput,
    MultipleGames,
    InvalidPgn,
    UnsupportedVariant,
    InvalidRoot,
    IllegalMove,
    PlayerNotFound,
    AmbiguousPlayer,
}

impl NormalizeError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::ByteLimit => "PGN_INPUT_LIMIT",
            Self::PlyLimit => "PGN_PLY_LIMIT",
            Self::StepLimit => "PGN_STEP_LIMIT",
            Self::NestingLimit => "PGN_NESTING_LIMIT",
            Self::EmptyInput => "PGN_EMPTY",
            Self::MultipleGames => "PGN_GAME_LIMIT",
            Self::InvalidPgn => "PGN_INVALID",
            Self::UnsupportedVariant => "UNSUPPORTED_VARIANT",
            Self::InvalidRoot => "INVALID_ROOT",
            Self::IllegalMove => "ILLEGAL_MOVE",
            Self::PlayerNotFound => "PLAYER_NOT_FOUND",
            Self::AmbiguousPlayer => "AMBIGUOUS_PLAYER",
        }
    }
}

pub fn normalize(
    input: &str,
    player_handle: &str,
    limits: NormalizeLimits,
) -> Result<NormalizedGame, NormalizeError> {
    if input.len() > limits.bytes.min(MAX_NORMALIZED_BYTES) {
        return Err(NormalizeError::ByteLimit);
    }
    let replay_steps = limits
        .steps
        .checked_sub(input.len())
        .ok_or(NormalizeError::StepLimit)?;
    let mut mainline = Mainline {
        pgn: input.as_bytes().to_vec(),
        movetext: vec![b' '; input.len()],
        variant: None,
    };
    preflight(input, Some(&mut mainline)).map_err(|code| {
        if code == "PGN_NESTING_LIMIT" {
            NormalizeError::NestingLimit
        } else {
            NormalizeError::InvalidPgn
        }
    })?;
    if mainline
        .variant
        .as_deref()
        .is_some_and(|variant| !standard_variant(variant))
    {
        return Err(NormalizeError::UnsupportedVariant);
    }
    let words = String::from_utf8(mainline.movetext).map_err(|_| NormalizeError::InvalidPgn)?;
    let ply_limit = limits.plies.min(MAX_NORMALIZED_PLIES);
    let ply_count = words
        .split(|c: char| c.is_whitespace() || "{}()[]<>;$".contains(c))
        .filter(|word| {
            pgn::GameResult::from_text(word).is_none()
                && !word
                    .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
                    .trim_end_matches(['!', '?'])
                    .is_empty()
        })
        .take(ply_limit + 1)
        .count();
    if ply_count > ply_limit {
        return Err(NormalizeError::PlyLimit);
    }
    if ply_count > replay_steps / 2 {
        return Err(NormalizeError::StepLimit);
    }
    let mut reader = pgn::Reader::new(Cursor::new(mainline.pgn));
    let game = reader
        .next()
        .ok_or(NormalizeError::EmptyInput)?
        .map_err(|error| match error.kind {
            ErrorKind::UnknownVariant(_) => NormalizeError::UnsupportedVariant,
            ErrorKind::BadFen(_) | ErrorKind::BadSetup(_) => NormalizeError::InvalidRoot,
            ErrorKind::IllegalMove(_) | ErrorKind::AmbiguousMove(_) => NormalizeError::IllegalMove,
            _ => NormalizeError::InvalidPgn,
        })?;
    if reader.next().is_some() {
        return Err(NormalizeError::MultipleGames);
    }
    if game.moves.len() > ply_limit {
        return Err(NormalizeError::PlyLimit);
    }
    if game.moves.len() > replay_steps / 2 {
        return Err(NormalizeError::StepLimit);
    }
    normalize_game(game, player_handle)
}

fn normalize_game(game: Game, player_handle: &str) -> Result<NormalizedGame, NormalizeError> {
    let header = &game.headers;
    let variant = header.get("Variant").unwrap_or_default();
    if !standard_variant(variant) {
        return Err(NormalizeError::UnsupportedVariant);
    }
    let has_setup =
        header.get("SetUp") == Some("1") || normalized_variant(variant) == "fromposition";
    let root_fen = match header.get("FEN") {
        Some(fen) if fen.len() <= 160 => fen,
        None if !has_setup => INITIAL_FEN,
        _ => return Err(NormalizeError::InvalidRoot),
    };
    let mut board = RulesBoard::new(root_fen, false).map_err(|_| NormalizeError::InvalidRoot)?;
    let matching = |name| {
        header
            .get(name)
            .is_some_and(|tag| !tag.is_empty() && tag.eq_ignore_ascii_case(player_handle))
    };
    let player_color = match (matching("White"), matching("Black")) {
        (true, false) => PlayerColor::White,
        (false, true) => PlayerColor::Black,
        (true, true) => return Err(NormalizeError::AmbiguousPlayer),
        _ => return Err(NormalizeError::PlayerNotFound),
    };
    let (player_tag, opponent_tag) = match player_color {
        PlayerColor::White => ("WhiteElo", "BlackElo"),
        PlayerColor::Black => ("BlackElo", "WhiteElo"),
    };
    let rating = |name| {
        header
            .get(name)
            .and_then(|tag| tag.parse::<i32>().ok())
            .and_then(|rating| u32::try_from(rating).ok())
    };
    let mut moves = Vec::with_capacity(game.moves.len());
    let mut clocks = Vec::with_capacity(game.moves.len());
    for node in game.moves {
        let uci = node.mv.uci(CastlingOutput::KingTwoSquares);
        if board.status().0 != Terminal::None {
            return Err(NormalizeError::IllegalMove);
        }
        let movement = canonical_move(&board.board, &uci).ok_or(NormalizeError::IllegalMove)?;
        board
            .play(movement)
            .map_err(|_| NormalizeError::IllegalMove)?;
        moves.push(uci);
        clocks.push(clock_seconds(&node.comment_after));
    }
    if let Some(result) = header.get("Result")
        && pgn::GameResult::from_text(result) != Some(game.result)
    {
        return Err(NormalizeError::InvalidPgn);
    }
    let (platform, game_id, source_url) = source_identity(header);
    let mut normalized = NormalizedGame {
        game_id,
        platform,
        source_url,
        root_fen: root_fen.into(),
        moves,
        player_color,
        player_rating: rating(player_tag),
        opponent_rating: rating(opponent_tag),
        clocks_seconds: clocks.iter().any(Option::is_some).then_some(clocks),
        result: match game.result {
            pgn::GameResult::White => GameResult::White,
            pgn::GameResult::Black => GameResult::Black,
            pgn::GameResult::Draw => GameResult::Draw,
            pgn::GameResult::Unknown => GameResult::Unknown,
        },
        variant: GameVariant::Standard,
        time_control: header
            .get("TimeControl")
            .filter(|value| {
                !matches!(*value, "" | "-" | "?") && value.encode_utf16().count() <= 128
            })
            .map(str::to_owned),
        played_at: played_at(header),
        content_sha256: String::new(),
    };
    normalized.content_sha256 = normalized
        .content_digest()
        .map_err(|_| NormalizeError::InvalidPgn)?;
    if normalized.game_id.is_empty() {
        normalized.game_id = normalized.content_sha256.clone();
    }
    Ok(normalized)
}

fn normalized_variant(value: &str) -> String {
    value.to_ascii_lowercase().replace(['-', ' ', '_'], "")
}

fn standard_variant(variant: &str) -> bool {
    matches!(
        normalized_variant(variant).as_str(),
        "" | "chess" | "standard" | "normal" | "fromposition"
    )
}

fn clock_seconds(comment: &str) -> Option<f64> {
    let (_, tag) = comment.split_once("[%clk ")?;
    let (time, _) = tag.split_once(']')?;
    let mut parts = time.split(':');
    let hours: u32 = parts.next()?.parse().ok()?;
    let minutes: u32 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || minutes >= 60 || !(0.0..60.0).contains(&seconds) {
        return None;
    }
    Some(f64::from(hours) * 3600.0 + f64::from(minutes) * 60.0 + seconds)
}

fn source_identity(header: &Headers) -> (GamePlatform, String, Option<String>) {
    for url in [header.get("Link"), header.get("Site")]
        .into_iter()
        .flatten()
    {
        if let Some(path) = url.strip_prefix("https://lichess.org/") {
            let id = path.split(['/', '?', '#']).next().unwrap_or_default();
            if id.len() == 8 && id.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return (
                    GamePlatform::Lichess,
                    id.into(),
                    Some(format!("https://lichess.org/{id}")),
                );
            }
        }
        if let Some(path) = url
            .strip_prefix("https://www.chess.com/")
            .or_else(|| url.strip_prefix("https://chess.com/"))
        {
            let mut segments = path.split(['/', '?', '#']);
            if let (Some("game"), Some(kind @ ("live" | "daily")), Some(id)) =
                (segments.next(), segments.next(), segments.next())
                && (1..=24).contains(&id.len())
                && id.bytes().all(|b| b.is_ascii_digit())
            {
                return (
                    GamePlatform::ChessCom,
                    format!("{kind}:{id}"),
                    Some(format!("https://www.chess.com/game/{kind}/{id}")),
                );
            }
        }
    }
    (GamePlatform::Curated, String::new(), None)
}

fn played_at(header: &Headers) -> Option<String> {
    let date = header.get("UTCDate")?;
    let time = header.get("UTCTime")?;
    let mut date_fields = date.split('.');
    let year = number(date_fields.next()?, 4)?;
    let month = number(date_fields.next()?, 2)?;
    let day = number(date_fields.next()?, 2)?;
    let mut time_fields = time.split(':');
    let hour = number(time_fields.next()?, 2)?;
    let minute = number(time_fields.next()?, 2)?;
    let second = number(time_fields.next()?, 2)?;
    let days_in_month = match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return None,
    };
    if year == 0
        || !(1..=days_in_month).contains(&day)
        || hour >= 24
        || minute >= 60
        || second >= 60
        || date_fields.next().is_some()
        || time_fields.next().is_some()
    {
        return None;
    }
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

fn number(field: &str, digits: usize) -> Option<u32> {
    if field.len() != digits || !field.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    field.parse().ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepertoireMoveCandidate {
    pub side: &'static str,
    pub position_key: String,
    pub root_fen: String,
    pub move_uci: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepertoireBranchLine {
    pub root_fen: String,
    pub moves: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepertoirePgnExtract {
    pub candidates: Vec<RepertoireMoveCandidate>,
    pub branches: Vec<RepertoireBranchLine>,
}

#[derive(Debug, Clone, Copy)]
pub struct RepertoireExtractLimits {
    pub max_bytes: usize,
    pub max_games: usize,
    pub max_plies: usize,
    pub max_nodes: usize,
}

/// Extracts bounded own-side repertoire moves and variation branches from PGN text (`T-030`).
pub fn extract_repertoire_from_pgn(
    input: &str,
    target_side: &str,
    limits: RepertoireExtractLimits,
) -> Result<RepertoirePgnExtract, &'static str> {
    if !matches!(target_side, "w" | "b") {
        return Err("INVALID_REPERTOIRE_SIDE");
    }
    if input.trim().is_empty() {
        return Err("PGN_EMPTY");
    }
    let games = read_games(input, limits.max_bytes, limits.max_games)?;
    if games.is_empty() {
        return Err("PGN_EMPTY");
    }

    let mut out = RepertoirePgnExtract {
        candidates: Vec::new(),
        branches: Vec::new(),
    };
    let mut visited_nodes = 0usize;

    for game in games {
        let variant = game.headers.get("Variant").unwrap_or_default();
        if !standard_variant(variant) {
            return Err("UNSUPPORTED_VARIANT");
        }
        let has_setup =
            game.headers.get("SetUp") == Some("1") || normalized_variant(variant) == "fromposition";
        let root_fen = match game.headers.get("FEN") {
            Some(fen) if fen.len() <= 160 => fen,
            None if !has_setup => INITIAL_FEN,
            _ => return Err("INVALID_ROOT"),
        };
        let board = RulesBoard::new(root_fen, false).map_err(|_| "INVALID_ROOT")?;
        let mainline = game.mainline();
        let mut branch_moves = Vec::new();
        walk_repertoire_line(
            mainline,
            board,
            target_side,
            0,
            limits,
            &mut visited_nodes,
            &mut branch_moves,
            &mut out,
        )?;
        if !branch_moves.is_empty() {
            out.branches.push(RepertoireBranchLine {
                root_fen: root_fen.to_owned(),
                moves: branch_moves,
            });
        }
    }

    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn walk_repertoire_line(
    line: &[pgn::Node],
    mut board: RulesBoard,
    target_side: &str,
    mut ply_depth: usize,
    limits: RepertoireExtractLimits,
    visited_nodes: &mut usize,
    current_moves: &mut Vec<String>,
    out: &mut RepertoirePgnExtract,
) -> Result<(), &'static str> {
    for node in line {
        ply_depth += 1;
        if ply_depth > limits.max_plies {
            return Err("PGN_PLY_LIMIT");
        }
        *visited_nodes += 1;
        if *visited_nodes > limits.max_nodes {
            return Err("PGN_NODE_LIMIT");
        }

        let pre_fen = board.fen();
        for variation in &node.variations {
            let mut var_moves = Vec::new();
            walk_repertoire_line(
                variation,
                board.clone(),
                target_side,
                ply_depth - 1,
                limits,
                visited_nodes,
                &mut var_moves,
                out,
            )?;
            if !var_moves.is_empty() {
                out.branches.push(RepertoireBranchLine {
                    root_fen: pre_fen.clone(),
                    moves: var_moves,
                });
            }
        }

        if board.status().0 != Terminal::None {
            return Err("ILLEGAL_MOVE");
        }
        let uci = node
            .mv
            .uci(CastlingOutput::KingTwoSquares)
            .to_ascii_lowercase();
        let movement = canonical_move(&board.board, &uci).ok_or("ILLEGAL_MOVE")?;
        let side_str = if board.board.side_to_move() == cozy_chess::Color::White {
            "w"
        } else {
            "b"
        };
        if side_str == target_side {
            let pos_key = crate::position_key(&pre_fen).map_err(|_| "INVALID_ROOT")?;
            out.candidates.push(RepertoireMoveCandidate {
                side: if side_str == "w" { "w" } else { "b" },
                position_key: pos_key,
                root_fen: pre_fen,
                move_uci: uci.clone(),
            });
        }
        board.play(movement).map_err(|_| "ILLEGAL_MOVE")?;
        current_moves.push(uci);
    }
    Ok(())
}
