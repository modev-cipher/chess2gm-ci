use chess2gm_contracts::ReplayRequest;
use chess2gm_domain::replay;

use crate::{games::measures::PlyPositionEval, mining::MiningConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CandidateKind {
    MissedOpportunity,
    DefensiveResource,
    QuietImprovement,
    CleanConversion,
    SuccessfulResource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateMoment {
    pub ply: usize,
    pub root_fen: String,
    pub prior_moves: Vec<String>,
    pub played_uci: String,
    pub best_uci: Option<String>,
    pub kind: CandidateKind,
    pub priority: i64,
}

fn eval_player_cp(eval: &PlyPositionEval, player_is_white: bool) -> Option<i32> {
    if let Some(m) = eval.mate_white {
        let abs_m = i64::from(m).abs().min(250).saturating_mul(100);
        let raw = if m >= 0 {
            30_000_i64.saturating_sub(abs_m)
        } else {
            (-30_000_i64).saturating_add(abs_m)
        };
        let signed =
            i32::try_from(raw.clamp(i64::from(i32::MIN + 1), i64::from(i32::MAX))).unwrap_or(0);
        return Some(if player_is_white { signed } else { -signed });
    }
    eval.centipawns_white
        .map(|cp| if player_is_white { cp } else { -cp })
}

fn is_already_lost(eval: &PlyPositionEval, player_is_white: bool, cfg: &MiningConfig) -> bool {
    if let Some(m) = eval.mate_white {
        let player_mating = if player_is_white { m > 0 } else { m < 0 };
        return !player_mating;
    }
    match eval.centipawns_white {
        Some(cp) => {
            let p_cp = if player_is_white { cp } else { -cp };
            p_cp <= cfg.lost_threshold_cp
        }
        None => false,
    }
}

/// Collects all eligible player-to-move moments before spacing/budget limits.
pub fn collect_candidate_moments(
    root_fen: &str,
    moves: &[String],
    player_is_white: bool,
    evals_by_ply: &[PlyPositionEval],
    cfg: &MiningConfig,
) -> Result<Vec<CandidateMoment>, &'static str> {
    if evals_by_ply.len() != moves.len() + 1 {
        return Err("INCOMPLETE_GAME_EVALS");
    }

    let replayed = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: moves.to_vec(),
    })
    .map_err(|_| "INVALID_GAME_REPLAY")?;
    if replayed.first_illegal_ply.is_some() || replayed.legal_fens.len() != moves.len() + 1 {
        return Err("ILLEGAL_GAME_MOVES");
    }

    let root_white = root_fen.split_whitespace().nth(1) != Some("b");
    let mut pool = Vec::<CandidateMoment>::new();

    for (ply, mv_fen) in replayed.legal_fens[..moves.len()].iter().enumerate() {
        let white_to_move = if ply % 2 == 0 {
            root_white
        } else {
            !root_white
        };
        if white_to_move != player_is_white {
            continue;
        }
        if chess2gm_domain::has_single_legal_move(mv_fen).unwrap_or(false) {
            continue;
        }
        let before_eval = &evals_by_ply[ply];
        let after_eval = &evals_by_ply[ply + 1];
        if is_already_lost(before_eval, player_is_white, cfg) {
            continue;
        }
        let (Some(before_cp), Some(after_cp)) = (
            eval_player_cp(before_eval, player_is_white),
            eval_player_cp(after_eval, player_is_white),
        ) else {
            continue;
        };

        let loss = i64::from(before_cp) - i64::from(after_cp);
        let gain = -loss;
        let played_uci = moves[ply].clone();
        let played_best = before_eval.best_uci.as_deref() == Some(played_uci.as_str());
        let is_routine_first_ply =
            ply == 0 && root_fen.starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR ");

        let classified = if loss >= i64::from(cfg.swing_threshold_cp) {
            Some((CandidateKind::MissedOpportunity, 1_000 + loss.min(2_000)))
        } else if is_routine_first_ply {
            None
        } else if (-300..=-50).contains(&before_cp) && loss <= 35 {
            Some((
                CandidateKind::DefensiveResource,
                900 + i64::from(35 - loss as i32),
            ))
        } else if before_cp >= 200 && loss <= 40 {
            Some((
                CandidateKind::CleanConversion,
                850 + i64::from(before_cp.min(500)) / 5,
            ))
        } else if played_best && before_cp.abs() < 200 && (gain >= 15 || before_cp.abs() >= 35) {
            Some((
                CandidateKind::QuietImprovement,
                800 + i64::from(200 - before_cp.abs()),
            ))
        } else if gain >= 30 && before_cp.abs() <= 450 {
            Some((CandidateKind::SuccessfulResource, 700 + gain.min(300)))
        } else {
            None
        };

        if let Some((kind, priority)) = classified {
            pool.push(CandidateMoment {
                ply,
                root_fen: mv_fen.clone(),
                prior_moves: moves[..ply].to_vec(),
                played_uci,
                best_uci: before_eval.best_uci.clone(),
                kind,
                priority,
            });
        }
    }

    Ok(pool)
}

/// Balances candidate kinds and enforces `min_gap_plies` and `max_per_game`.
pub fn pick_spaced_candidates(
    mut pool: Vec<CandidateMoment>,
    cfg: &MiningConfig,
) -> Vec<CandidateMoment> {
    let mut selected = Vec::<CandidateMoment>::new();
    let kind_order = [
        CandidateKind::DefensiveResource,
        CandidateKind::QuietImprovement,
        CandidateKind::CleanConversion,
        CandidateKind::SuccessfulResource,
        CandidateKind::MissedOpportunity,
    ];

    let gap_ok = |ply: usize, chosen: &[CandidateMoment]| -> bool {
        chosen
            .iter()
            .all(|existing| existing.ply.abs_diff(ply) >= cfg.min_gap_plies)
    };

    for target_kind in kind_order {
        if selected.len() >= cfg.max_per_game {
            break;
        }
        if let Some(best) = pool
            .iter()
            .filter(|c| c.kind == target_kind && gap_ok(c.ply, &selected))
            .max_by(|a, b| a.priority.cmp(&b.priority).then_with(|| b.ply.cmp(&a.ply)))
        {
            selected.push(best.clone());
        }
    }

    pool.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.ply.cmp(&b.ply)));
    for cand in pool {
        if selected.len() >= cfg.max_per_game {
            break;
        }
        if !selected.iter().any(|s| s.ply == cand.ply) && gap_ok(cand.ply, &selected) {
            selected.push(cand);
        }
    }

    selected.sort_by_key(|c| c.ply);
    selected
}

/// Selects diverse player-to-move training moments across quiet, defensive, conversion,
/// successful-resource, and missed-opportunity play without judged situations or adjacent plies.
pub fn select_candidates(
    root_fen: &str,
    moves: &[String],
    player_is_white: bool,
    evals_by_ply: &[PlyPositionEval],
    cfg: &MiningConfig,
) -> Result<Vec<CandidateMoment>, &'static str> {
    let pool = collect_candidate_moments(root_fen, moves, player_is_white, evals_by_ply, cfg)?;
    Ok(pick_spaced_candidates(pool, cfg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_already_lost_includes_non_blunders_and_enforces_ply_gap() {
        let root = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let moves = vec![
            "e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6", "b5a4", "g8f6", "e1g1", "f8e7", "f1e1",
            "b7b5", "a4b3", "d7d6",
        ]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();

        // White plies are 0, 2, 4, 6, 8, 10, 12.
        let mut evals = Vec::with_capacity(moves.len() + 1);
        for ply in 0..=moves.len() {
            let (cp, best) = match ply {
                0 => (20, Some("e2e4")),
                1 => (20, None),
                2 => (250, Some("g1f3")), // +250 clean conversion -> +240 after ply 2
                3 => (240, None),
                4 => (-150, Some("f1b5")), // defensive hold -> -140
                5 => (-140, None),
                6 => (60, Some("b5a4")), // best move -> +60 (quiet)
                7 => (60, None),
                8 => (-650, Some("e1g1")), // already lost -> MUST be skipped
                9 => (-900, None),
                10 => (120, Some("f1e1")), // missed opportunity -> -100
                11 => (-100, None),
                12 => (50, Some("a4b3")), // successful
                13 => (45, None),
                _ => (45, None),
            };
            evals.push(PlyPositionEval {
                ply: ply as u32,
                centipawns_white: Some(cp),
                mate_white: None,
                best_uci: best.map(str::to_owned),
            });
        }

        let cfg = MiningConfig {
            min_gap_plies: 4,
            max_per_game: 5,
            ..MiningConfig::default()
        };
        let picked = select_candidates(root, &moves, true, &evals, &cfg).unwrap();

        assert!(
            !picked.iter().any(|c| c.ply == 8),
            "lost root must be skipped"
        );
        assert!(
            picked
                .windows(2)
                .all(|w| w[0].ply.abs_diff(w[1].ply) >= cfg.min_gap_plies),
            "adjacent/close plies must respect min_gap_plies"
        );
        assert!(
            picked
                .iter()
                .any(|c| c.kind != CandidateKind::MissedOpportunity),
            "must include non-error key moments"
        );
    }

    #[test]
    fn excludes_single_legal_move_across_non_blunder_ranges_but_keeps_promotion_choices() {
        let forced_fen = "4k3/8/8/8/8/6P1/7P/r6K w - - 0 1";
        let forced_moves = vec!["h1g2".to_owned()];
        let cfg = MiningConfig::default();

        for before_cp in [-150, 250, 60] {
            let evals = vec![
                PlyPositionEval {
                    ply: 0,
                    centipawns_white: Some(before_cp),
                    mate_white: None,
                    best_uci: Some("h1g2".to_owned()),
                },
                PlyPositionEval {
                    ply: 1,
                    centipawns_white: Some(before_cp),
                    mate_white: None,
                    best_uci: None,
                },
            ];
            let pool =
                collect_candidate_moments(forced_fen, &forced_moves, true, &evals, &cfg).unwrap();
            assert!(
                pool.is_empty(),
                "1-legal-move position with before_cp={before_cp} must be excluded"
            );
        }

        let promo_fen = "8/P7/8/8/8/7p/5k1P/7K w - - 0 1";
        let promo_moves = vec!["a7a8q".to_owned()];
        let promo_evals = vec![
            PlyPositionEval {
                ply: 0,
                centipawns_white: Some(250),
                mate_white: None,
                best_uci: Some("a7a8q".to_owned()),
            },
            PlyPositionEval {
                ply: 1,
                centipawns_white: Some(250),
                mate_white: None,
                best_uci: None,
            },
        ];
        let promo_pool =
            collect_candidate_moments(promo_fen, &promo_moves, true, &promo_evals, &cfg).unwrap();
        assert_eq!(promo_pool.len(), 1);
        assert_eq!(promo_pool[0].kind, CandidateKind::CleanConversion);
        assert_eq!(promo_pool[0].played_uci, "a7a8q");
    }
}
