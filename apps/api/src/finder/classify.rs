use chess2gm_domain::{exchange_gain, is_in_check, move_attributes, offered_material};

use crate::{
    finder::{
        CONVERT_MAX_CAPTURE_GAIN, CONVERT_MAX_W2, CONVERT_MIN_GAP, CONVERT_MIN_PREV_W,
        CONVERT_MIN_W1, Candidate, CandidateKind, DEFEND_MAX_CAPTURE_GAIN, DEFEND_MAX_W1,
        DEFEND_MAX_W2, DEFEND_MIN_LEGAL_MOVES, DEFEND_MIN_PIECES_EXCLUSIVE, DEFEND_MIN_W1,
        GREEDY_MIN_EXCHANGE_GAIN, GREEDY_MIN_TEMPTING_WP, MAX_EXERCISES_PER_GAME, MIN_PLY_APART,
        OBVIOUS_MIN_GAP, POISONED_MIN_GAP, POISONED_MIN_W1, QUIET_CLOSE_DELTA,
        QUIET_MAX_CLOSE_MOVES, QUIET_MAX_W1, QUIET_MIN_LINE6_GAP, QUIET_MIN_MOVE_NUMBER,
        QUIET_MIN_PIECES, QUIET_MIN_W1, QUIET_MIN_W1_W2_GAP, SAC_REFUTED_MAX_KING_DIST,
        SAC_REFUTED_MAX_OFFERED, SAC_REFUTED_MIN_OFFERED, SAC_REFUTED_SCAN_MAX_LOSS,
        SAC_REFUTED_SCAN_MIN_LOSS, SAC_SOUND_MIN_GAP, SAC_SOUND_MIN_OFFERED, SAC_SOUND_MIN_W1,
        SCAN_DEPTH, SCAN_MIN_LEGAL_MOVES, SCAN_MIN_PLY, SCAN_MULTI_PV, ScanPosition, WIN_MIN_GAP,
        WIN_MIN_W1, chebyshev_distance, enemy_king_square, is_recapture, parse_dest_square,
        piece_count,
    },
    grading::{
        verify::{EngineLine, TranscriptAnalysis},
        win_chance::{line_win_chance, rank_lines},
    },
};

#[derive(Debug, Clone, PartialEq)]
pub enum ScanMatch {
    Direct(Candidate),
    QuietGate {
        root_fen: String,
        ply: usize,
        w1: f64,
        w2: f64,
        sacrifice_candidates: Vec<String>,
    },
}

pub fn classify_position(pos: &ScanPosition, legal_moves: &[String]) -> Option<ScanMatch> {
    if pos.ply < SCAN_MIN_PLY || legal_moves.len() < SCAN_MIN_LEGAL_MOVES {
        return None;
    }
    if pos.analysis.completed_depth < SCAN_DEPTH || pos.analysis.lines.is_empty() {
        return None;
    }
    let ranked = rank_lines(&pos.analysis.lines);
    let best = ranked.first()?;
    let w1 = line_win_chance(best)?;
    let w2_opt = ranked.get(1).and_then(line_win_chance);
    let fen = pos.root_fen.as_str();
    let best_is_recapture = is_recapture(
        pos.prev_move_uci.as_deref(),
        pos.prev_move_was_capture,
        &best.uci,
    );
    let in_check = is_in_check(fen).ok()?;
    let pieces = piece_count(fen).ok()?;
    let best_attrs = move_attributes(fen, &best.uci).ok()?;

    let w1_minus_w2 = w2_opt.map_or(0.0, |w2| w1 - w2);
    let make_direct = |kind: CandidateKind| {
        Some(ScanMatch::Direct(Candidate {
            kind,
            root_fen: pos.root_fen.clone(),
            ply: pos.ply,
            w1,
            w1_minus_w2,
            sac_move: None,
        }))
    };

    if matches!(best.mate_in, Some(1..=4)) {
        let other_mate = ranked[1..]
            .iter()
            .any(|line| line.mate_in.is_some_and(|m| m > 0));
        if !other_mate {
            let has_greedy_capture = ranked[1..].iter().any(|line| {
                line_win_chance(line).is_some_and(|w| w >= GREEDY_MIN_TEMPTING_WP)
                    && move_attributes(fen, &line.uci).is_ok_and(|a| a.capture)
                    && exchange_gain(fen, &line.uci).is_ok_and(|g| g >= GREEDY_MIN_EXCHANGE_GAIN)
            });
            if has_greedy_capture {
                return make_direct(CandidateKind::Greedy);
            }
        }
    }

    if let Some(w2) = w2_opt {
        if w1 >= SAC_SOUND_MIN_W1
            && (w1 - w2) >= SAC_SOUND_MIN_GAP
            && !best_is_recapture
            && !in_check
            && offered_material(fen, &best.uci).is_ok_and(|m| m >= SAC_SOUND_MIN_OFFERED)
        {
            return make_direct(CandidateKind::SacrificeSound);
        }

        if w1 >= CONVERT_MIN_W1
            && w2 <= w1 - CONVERT_MIN_GAP
            && w2 <= CONVERT_MAX_W2
            && best.mate_in.is_none()
            && !best_is_recapture
            && (!best_attrs.capture
                || exchange_gain(fen, &best.uci).is_ok_and(|g| g < CONVERT_MAX_CAPTURE_GAIN))
            && pos
                .prev_player_wp
                .is_some_and(|pw| pw >= CONVERT_MIN_PREV_W)
        {
            return make_direct(CandidateKind::Convert);
        }

        if w1 >= WIN_MIN_W1 && (w1 - w2) >= WIN_MIN_GAP && !best_is_recapture {
            return make_direct(CandidateKind::Win);
        }

        if w1 >= POISONED_MIN_W1
            && (w1 - w2) >= POISONED_MIN_GAP
            && w2 < GREEDY_MIN_TEMPTING_WP
            && best.mate_in.is_none()
            && !best_is_recapture
            && !in_check
            && offers_bigger_capture(fen, &best.uci, legal_moves)
        {
            return make_direct(CandidateKind::PoisonedCapture);
        }

        if (DEFEND_MIN_W1..=DEFEND_MAX_W1).contains(&w1)
            && w2 <= DEFEND_MAX_W2
            && pieces > DEFEND_MIN_PIECES_EXCLUSIVE
            && !best_is_recapture
            && legal_moves.len() >= DEFEND_MIN_LEGAL_MOVES
            && (!best_attrs.capture
                || exchange_gain(fen, &best.uci).is_ok_and(|g| g < DEFEND_MAX_CAPTURE_GAIN))
        {
            return make_direct(CandidateKind::Defend);
        }

        if (QUIET_MIN_W1..=QUIET_MAX_W1).contains(&w1)
            && !in_check
            && pieces >= QUIET_MIN_PIECES
            && move_number(fen).is_some_and(|number| number >= QUIET_MIN_MOVE_NUMBER)
            && !best_attrs.capture
            && !best_attrs.check
            && best_attrs.promotion.is_none()
            && has_few_good_moves(&ranked)
        {
            return Some(ScanMatch::QuietGate {
                root_fen: pos.root_fen.clone(),
                ply: pos.ply,
                w1,
                w2,
                sacrifice_candidates: refuted_sacrifice_candidates(fen, legal_moves),
            });
        }
    }

    None
}

pub fn offers_bigger_capture(fen: &str, best_uci: &str, legal_moves: &[String]) -> bool {
    let capture_gain = |uci: &str| match move_attributes(fen, uci) {
        Ok(attrs) if attrs.capture || attrs.promotion.is_some() => {
            exchange_gain(fen, uci).unwrap_or(0)
        }
        _ => 0,
    };
    let best_gain = capture_gain(best_uci).max(0);
    legal_moves
        .iter()
        .any(|uci| uci != best_uci && capture_gain(uci) > best_gain)
}

fn move_number(fen: &str) -> Option<u32> {
    fen.split_whitespace().nth(5)?.parse().ok()
}

pub fn has_few_good_moves(ranked: &[EngineLine]) -> bool {
    let Some(chances) = ranked
        .iter()
        .take(SCAN_MULTI_PV)
        .map(line_win_chance)
        .collect::<Option<Vec<f64>>>()
    else {
        return false;
    };
    if chances.len() < SCAN_MULTI_PV {
        return false;
    }
    let best = chances[0];
    let close = chances
        .iter()
        .filter(|chance| best - **chance <= QUIET_CLOSE_DELTA)
        .count();
    best - chances[SCAN_MULTI_PV - 1] >= QUIET_MIN_LINE6_GAP
        && best - chances[1] >= QUIET_MIN_W1_W2_GAP
        && close <= QUIET_MAX_CLOSE_MOVES
}

pub fn is_obvious_at_a_glance(glance: &[EngineLine], best_uci: &str) -> bool {
    let ranked = rank_lines(glance);
    let Some(first) = ranked.first() else {
        return true;
    };
    if first.uci != best_uci {
        return false;
    }
    match (
        line_win_chance(first),
        ranked.get(1).and_then(line_win_chance),
    ) {
        (Some(best), Some(second)) => best - second >= OBVIOUS_MIN_GAP,
        _ => true,
    }
}

pub fn refuted_sacrifice_candidates(fen: &str, legal_moves: &[String]) -> Vec<String> {
    let Some(king_sq) = enemy_king_square(fen) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for mv in legal_moves {
        let Some(dest) = parse_dest_square(mv) else {
            continue;
        };
        if chebyshev_distance(dest, king_sq) > SAC_REFUTED_MAX_KING_DIST {
            continue;
        }
        let Ok(attrs) = move_attributes(fen, mv) else {
            continue;
        };
        if !attrs.check && !attrs.capture {
            continue;
        }
        if exchange_gain(fen, mv)
            .is_ok_and(|g| (SAC_REFUTED_MIN_OFFERED..=SAC_REFUTED_MAX_OFFERED).contains(&-g))
        {
            out.push(mv.clone());
        }
    }
    out
}

pub fn pick_refuted_sacrifice(
    w1: f64,
    searched: &[(String, TranscriptAnalysis)],
) -> Option<(String, f64)> {
    let mut best: Option<(String, f64)> = None;
    for (mv, analysis) in searched {
        if analysis.completed_depth < SCAN_DEPTH {
            continue;
        }
        let Some(line) = analysis.lines.iter().find(|l| l.uci == *mv) else {
            continue;
        };
        let Some(w_sac) = line_win_chance(line) else {
            continue;
        };
        let loss = w1 - w_sac;
        if !(SAC_REFUTED_SCAN_MIN_LOSS..=SAC_REFUTED_SCAN_MAX_LOSS).contains(&loss) {
            continue;
        }
        if best.as_ref().is_none_or(|(_, best_loss)| loss < *best_loss) {
            best = Some((mv.clone(), loss));
        }
    }
    best
}

pub fn select_candidates(mut candidates: Vec<Candidate>) -> Vec<Candidate> {
    candidates.sort_by(|a, b| {
        a.kind
            .priority()
            .cmp(&b.kind.priority())
            .then_with(|| b.w1_minus_w2.total_cmp(&a.w1_minus_w2))
            .then_with(|| a.ply.cmp(&b.ply))
    });
    let mut picked: Vec<Candidate> = Vec::new();
    for cand in candidates {
        if picked.len() >= MAX_EXERCISES_PER_GAME {
            break;
        }
        if picked
            .iter()
            .all(|existing| cand.ply.abs_diff(existing.ply) >= MIN_PLY_APART)
        {
            picked.push(cand);
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use chess2gm_domain::legal_uci_moves;

    use super::*;
    use crate::grading::verify::EngineLine;

    fn cp_for_wp(target_wp: f64) -> i64 {
        const SLOPE: f64 = 0.00368208;
        let logit = (target_wp / (1.0 - target_wp)).ln();
        (logit / SLOPE).round() as i64
    }

    fn cp_line(uci: &str, cp: i64) -> EngineLine {
        EngineLine {
            uci: uci.to_owned(),
            centipawns: Some(cp),
            mate_in: None,
        }
    }

    fn wp_line(uci: &str, wp: f64) -> EngineLine {
        cp_line(uci, cp_for_wp(wp))
    }

    fn mate_line(uci: &str, mate_in: i32) -> EngineLine {
        EngineLine {
            uci: uci.to_owned(),
            centipawns: None,
            mate_in: Some(mate_in),
        }
    }

    fn scan_pos(
        fen: &str,
        ply: usize,
        prev_move: Option<&str>,
        prev_cap: bool,
        prev_w: Option<f64>,
        lines: Vec<EngineLine>,
    ) -> ScanPosition {
        ScanPosition {
            root_fen: fen.to_owned(),
            ply,
            prev_move_uci: prev_move.map(str::to_owned),
            prev_move_was_capture: prev_cap,
            prev_player_wp: prev_w,
            analysis: TranscriptAnalysis {
                completed_depth: SCAN_DEPTH,
                lines,
            },
        }
    }

    #[test]
    fn greedy_accepts_mate_with_tempting_capture_and_refuses_second_mate_or_low_gain() {
        let fen = "6k1/5ppp/8/r1Q5/8/8/5PPP/3R2K1 w - - 0 20";
        let legal = legal_uci_moves(fen).unwrap();
        let accepted = scan_pos(
            fen,
            12,
            None,
            false,
            None,
            vec![
                mate_line("c5c8", 1),
                wp_line("c5a5", 0.85),
                wp_line("d1d8", 0.20),
            ],
        );
        assert_eq!(
            match classify_position(&accepted, &legal) {
                Some(ScanMatch::Direct(c)) => Some(c.kind),
                _ => None,
            },
            Some(CandidateKind::Greedy)
        );

        let second_mate = scan_pos(
            fen,
            12,
            None,
            false,
            None,
            vec![
                mate_line("c5c8", 1),
                mate_line("d1d8", 1),
                wp_line("c5a5", 0.85),
            ],
        );
        assert!(!matches!(
            classify_position(&second_mate, &legal),
            Some(ScanMatch::Direct(Candidate {
                kind: CandidateKind::Greedy,
                ..
            }))
        ));

        let low_tempting_w = scan_pos(
            fen,
            12,
            None,
            false,
            None,
            vec![mate_line("c5c8", 1), wp_line("c5a5", 0.78)],
        );
        assert!(!matches!(
            classify_position(&low_tempting_w, &legal),
            Some(ScanMatch::Direct(Candidate {
                kind: CandidateKind::Greedy,
                ..
            }))
        ));
    }

    #[test]
    fn refuted_sacrifice_must_offer_the_moved_piece() {
        let loose_piece_elsewhere = "1r4k1/5p2/5p2/4P3/8/8/8/1N2K3 w - - 0 20";
        let legal = legal_uci_moves(loose_piece_elsewhere).unwrap();
        assert!(refuted_sacrifice_candidates(loose_piece_elsewhere, &legal).is_empty());

        let bishop_takes_h7 = "6k1/5ppp/8/8/8/3B4/8/4K3 w - - 0 20";
        let legal = legal_uci_moves(bishop_takes_h7).unwrap();
        assert_eq!(
            refuted_sacrifice_candidates(bishop_takes_h7, &legal),
            ["d3h7"]
        );
    }

    #[test]
    fn poisoned_capture_needs_a_free_looking_piece_that_loses_the_advantage() {
        let kind_of = |fen: &str, best: &str, w1: f64, w2: f64| {
            let legal = legal_uci_moves(fen).unwrap();
            let second = if best == "d1d2" { "g1f1" } else { "d1d2" };
            let pos = scan_pos(
                fen,
                14,
                None,
                false,
                None,
                vec![wp_line(best, w1), wp_line(second, w2)],
            );
            match classify_position(&pos, &legal) {
                Some(ScanMatch::Direct(c)) => Some(c.kind),
                _ => None,
            }
        };
        let loose_knight = "6k1/pp3ppp/8/3n4/8/8/PP3PPP/3R2K1 w - - 0 20";
        let guarded_knight = "6k1/pp3ppp/4p3/3n4/8/8/PP3PPP/3R2K1 w - - 0 20";
        let poisoned = Some(CandidateKind::PoisonedCapture);
        assert_eq!(kind_of(loose_knight, "d1d2", 0.60, 0.45), poisoned);
        assert_ne!(kind_of(loose_knight, "d1d2", 0.60, 0.50), poisoned);
        assert_ne!(kind_of(loose_knight, "d1d2", 0.38, 0.20), poisoned);
        assert_ne!(kind_of(loose_knight, "d1d5", 0.60, 0.45), poisoned);
        assert_ne!(kind_of(guarded_knight, "d1d2", 0.60, 0.45), poisoned);
    }

    #[test]
    fn sacrifice_sound_accepts_and_refuses_near_limits_and_recapture() {
        // White Qf3 taking defended Nf6 (pawn g7 defends) offers 6.
        let fen = "4k3/6p1/5n2/8/8/5Q2/8/4K3 w - - 0 15";
        let legal = legal_uci_moves(fen).unwrap();
        let ok = scan_pos(
            fen,
            14,
            None,
            false,
            None,
            vec![wp_line("f3f6", 0.65), wp_line("f3e3", 0.50)],
        );
        assert!(matches!(
            classify_position(&ok, &legal),
            Some(ScanMatch::Direct(Candidate {
                kind: CandidateKind::SacrificeSound,
                ..
            }))
        ));

        // Gap < 0.12 refuses.
        let tight_gap = scan_pos(
            fen,
            14,
            None,
            false,
            None,
            vec![wp_line("f3f6", 0.65), wp_line("f3e3", 0.54)],
        );
        assert!(!matches!(
            classify_position(&tight_gap, &legal),
            Some(ScanMatch::Direct(Candidate {
                kind: CandidateKind::SacrificeSound,
                ..
            }))
        ));

        // Recapture on f6 refuses sacrifice sound.
        let recapt = scan_pos(
            fen,
            14,
            Some("g8f6"),
            true,
            None,
            vec![wp_line("f3f6", 0.65), wp_line("f3e3", 0.50)],
        );
        assert!(classify_position(&recapt, &legal).is_none());
    }

    #[test]
    fn convert_accepts_and_refuses_prev_w_and_winning_capture_and_recapture() {
        let fen = "4k3/6p1/5n2/8/8/5Q2/4P3/4K3 w - - 0 20";
        let legal = legal_uci_moves(fen).unwrap();
        // Non-capture best move with prev_w >= 0.75.
        let ok = scan_pos(
            fen,
            16,
            None,
            false,
            Some(0.76),
            vec![wp_line("f3e3", 0.85), wp_line("e2e3", 0.70)],
        );
        assert!(matches!(
            classify_position(&ok, &legal),
            Some(ScanMatch::Direct(Candidate {
                kind: CandidateKind::Convert,
                ..
            }))
        ));

        // prev_w = 0.74 fails CONVERT (falls through to no match since gap 0.15 < 0.20 WIN).
        let low_prev = scan_pos(
            fen,
            16,
            None,
            false,
            Some(0.74),
            vec![wp_line("f3e3", 0.85), wp_line("e2e3", 0.70)],
        );
        assert!(classify_position(&low_prev, &legal).is_none());

        // W2 = 0.81 fails CONVERT (W2 <= 0.80 required).
        let high_w2 = scan_pos(
            fen,
            16,
            None,
            false,
            Some(0.90),
            vec![wp_line("f3e3", 0.95), wp_line("e2e3", 0.81)],
        );
        assert!(classify_position(&high_w2, &legal).is_none());

        // Undefended knight capture (exchange_gain == 3) fails CONVERT.
        let fen_hang = "4k3/8/5n2/8/8/5Q2/4P3/4K3 w - - 0 20";
        let legal_hang = legal_uci_moves(fen_hang).unwrap();
        let big_cap = scan_pos(
            fen_hang,
            16,
            None,
            false,
            Some(0.80),
            vec![wp_line("f3f6", 0.85), wp_line("e2e3", 0.70)],
        );
        assert!(classify_position(&big_cap, &legal_hang).is_none());

        // Recapture refuses CONVERT.
        let recapt = scan_pos(
            fen,
            16,
            Some("d3e3"),
            true,
            Some(0.80),
            vec![wp_line("f3e3", 0.85), wp_line("e2e3", 0.70)],
        );
        assert!(classify_position(&recapt, &legal).is_none());
    }

    #[test]
    fn defend_accepts_and_refuses_piece_count_w2_and_recapture() {
        // 8 pieces total (> 7).
        let fen8 = "4k3/ppp5/8/8/8/8/PP6/3RK3 w - - 0 25";
        let legal8 = legal_uci_moves(fen8).unwrap();
        let ok = scan_pos(
            fen8,
            14,
            None,
            false,
            None,
            vec![wp_line("d1d2", 0.50), wp_line("a2a3", 0.27)],
        );
        assert!(matches!(
            classify_position(&ok, &legal8),
            Some(ScanMatch::Direct(Candidate {
                kind: CandidateKind::Defend,
                ..
            }))
        ));

        assert!(classify_position(&ok, &legal8[..DEFEND_MIN_LEGAL_MOVES - 1]).is_none());

        let free_rook = "4k3/ppp5/8/8/8/8/PP1r4/3RK3 w - - 0 25";
        let free_rook_legal = legal_uci_moves(free_rook).unwrap();
        let grabs_piece = scan_pos(
            free_rook,
            14,
            None,
            false,
            None,
            vec![wp_line("d1d2", 0.50), wp_line("a2a3", 0.20)],
        );
        assert!(classify_position(&grabs_piece, &free_rook_legal).is_none());

        // W2 = 0.29 fails DEFEND.
        let w2_high = scan_pos(
            fen8,
            14,
            None,
            false,
            None,
            vec![wp_line("d1d2", 0.50), wp_line("a2a3", 0.29)],
        );
        assert!(!matches!(
            classify_position(&w2_high, &legal8),
            Some(ScanMatch::Direct(Candidate {
                kind: CandidateKind::Defend,
                ..
            }))
        ));

        // 7 pieces fails DEFEND (must be > 7).
        let fen7 = "4k3/pp6/8/8/8/8/PP6/3RK3 w - - 0 25";
        let legal7 = legal_uci_moves(fen7).unwrap();
        let too_few = scan_pos(
            fen7,
            14,
            None,
            false,
            None,
            vec![wp_line("d1d2", 0.50), wp_line("a2a3", 0.20)],
        );
        assert!(classify_position(&too_few, &legal7).is_none());

        // Recapture fails DEFEND.
        let recapt = scan_pos(
            fen8,
            14,
            Some("d5d2"),
            true,
            None,
            vec![wp_line("d1d2", 0.50), wp_line("a2a3", 0.20)],
        );
        assert!(classify_position(&recapt, &legal8).is_none());
    }

    #[test]
    fn win_accepts_and_refuses_gap_and_recapture() {
        let fen = "4k3/8/8/8/8/8/4P3/3RK3 w - - 0 20";
        let legal = legal_uci_moves(fen).unwrap();
        let ok = scan_pos(
            fen,
            14,
            None,
            false,
            None,
            vec![wp_line("d1d5", 0.74), wp_line("e2e3", 0.53)],
        );
        assert!(matches!(
            classify_position(&ok, &legal),
            Some(ScanMatch::Direct(Candidate {
                kind: CandidateKind::Win,
                ..
            }))
        ));

        let tight = scan_pos(
            fen,
            14,
            None,
            false,
            None,
            vec![wp_line("d1d5", 0.74), wp_line("e2e3", 0.55)],
        );
        assert!(classify_position(&tight, &legal).is_none());

        let recapt = scan_pos(
            fen,
            14,
            Some("d8d5"),
            true,
            None,
            vec![wp_line("d1d5", 0.74), wp_line("e2e3", 0.50)],
        );
        assert!(classify_position(&recapt, &legal).is_none());
    }

    #[test]
    fn quiet_and_sacrifice_refuted_gate_and_picking() {
        // Start position has 32 pieces, not in check, quiet moves.
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 15";
        let legal = legal_uci_moves(start).unwrap();
        let ok_quiet = scan_pos(
            start,
            12,
            None,
            false,
            None,
            vec![
                wp_line("e2e4", 0.54),
                wp_line("d2d4", 0.525),
                wp_line("c2c4", 0.51),
                wp_line("g1f3", 0.50),
                wp_line("b1c3", 0.49),
                wp_line("g2g3", 0.48),
            ],
        );
        match classify_position(&ok_quiet, &legal) {
            Some(ScanMatch::QuietGate {
                sacrifice_candidates,
                ..
            }) => {
                assert!(sacrifice_candidates.is_empty());
            }
            other => panic!("expected QuietGate, got {other:?}"),
        }

        let opening = start.replace(" 0 15", " 0 12");
        let too_early = ScanPosition {
            root_fen: opening,
            ..ok_quiet.clone()
        };
        assert!(classify_position(&too_early, &legal).is_none());

        // 5 moves within 0.02 of W1 refuses QUIET.
        let too_many_close = scan_pos(
            start,
            12,
            None,
            false,
            None,
            vec![
                wp_line("e2e4", 0.54),
                wp_line("d2d4", 0.529),
                wp_line("c2c4", 0.528),
                wp_line("g1f3", 0.527),
                wp_line("b1c3", 0.526),
                wp_line("g2g3", 0.48),
            ],
        );
        assert!(classify_position(&too_many_close, &legal).is_none());

        // Position with >= 12 pieces and two king-ring sacrifices: pick least losing >= 0.15.
        let sac_fen = "r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - - 0 13";
        let sac_legal = legal_uci_moves(sac_fen).unwrap();
        let gate = scan_pos(
            sac_fen,
            12,
            None,
            false,
            None,
            vec![
                wp_line("a2a3", 0.52),
                wp_line("c1e3", 0.50),
                wp_line("h2h3", 0.49),
                wp_line("c1g5", 0.48),
                wp_line("d1e2", 0.47),
                wp_line("a2a4", 0.46),
            ],
        );
        let Some(ScanMatch::QuietGate {
            sacrifice_candidates,
            ..
        }) = classify_position(&gate, &sac_legal)
        else {
            panic!("expected QuietGate");
        };
        assert!(sacrifice_candidates.contains(&"c4f7".to_owned()));

        let picked = pick_refuted_sacrifice(
            0.52,
            &[
                (
                    "c4f7".to_owned(),
                    TranscriptAnalysis {
                        completed_depth: SCAN_DEPTH,
                        lines: vec![wp_line("c4f7", 0.35)], // loss 0.17 >= 0.15
                    },
                ),
                (
                    "f3g5".to_owned(),
                    TranscriptAnalysis {
                        completed_depth: SCAN_DEPTH,
                        lines: vec![wp_line("f3g5", 0.10)], // loss 0.42
                    },
                ),
                (
                    "d3d4".to_owned(),
                    TranscriptAnalysis {
                        completed_depth: SCAN_DEPTH,
                        lines: vec![wp_line("d3d4", 0.38)], // loss 0.14 < 0.15
                    },
                ),
            ],
        );
        assert_eq!(picked.map(|(mv, _)| mv), Some("c4f7".to_owned()));
        assert!(
            pick_refuted_sacrifice(
                0.52,
                &[(
                    "f3g5".to_owned(),
                    TranscriptAnalysis {
                        completed_depth: SCAN_DEPTH,
                        lines: vec![wp_line("f3g5", 0.05)],
                    }
                )]
            )
            .is_none()
        );
        assert!(
            pick_refuted_sacrifice(
                0.52,
                &[(
                    "c4f7".to_owned(),
                    TranscriptAnalysis {
                        completed_depth: SCAN_DEPTH,
                        lines: vec![wp_line("c4f7", 0.38)],
                    }
                )]
            )
            .is_none()
        );
    }

    #[test]
    fn a_glance_is_obvious_only_when_the_best_move_stands_out() {
        let clear = [wp_line("e2e4", 0.60), wp_line("d2d4", 0.45)];
        let close = [wp_line("e2e4", 0.60), wp_line("d2d4", 0.55)];
        assert!(is_obvious_at_a_glance(&clear, "e2e4"));
        assert!(!is_obvious_at_a_glance(&clear, "d2d4"));
        assert!(!is_obvious_at_a_glance(&close, "e2e4"));
        assert!(is_obvious_at_a_glance(&[], "e2e4"));
    }

    #[test]
    fn select_candidates_enforces_priority_gap_and_limit() {
        let mk = |kind, ply, gap| Candidate {
            kind,
            root_fen: String::new(),
            ply,
            w1: 0.8,
            w1_minus_w2: gap,
            sac_move: None,
        };
        let picked = select_candidates(vec![
            mk(CandidateKind::Win, 10, 0.50),
            mk(CandidateKind::Greedy, 12, 0.10),
            mk(CandidateKind::Defend, 16, 0.30),
            mk(CandidateKind::Convert, 22, 0.40),
            mk(CandidateKind::Quiet, 30, 0.05),
            mk(CandidateKind::SacrificeSound, 40, 0.25),
            mk(CandidateKind::SacrificeRefuted, 50, 0.90),
        ]);
        let got: Vec<(CandidateKind, usize)> = picked.iter().map(|c| (c.kind, c.ply)).collect();
        assert_eq!(
            got,
            vec![
                (CandidateKind::Greedy, 12),
                (CandidateKind::SacrificeSound, 40),
                (CandidateKind::Convert, 22),
                (CandidateKind::Quiet, 30),
            ]
        );
    }
}
