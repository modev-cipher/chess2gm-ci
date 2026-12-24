use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

use chess2gm_contracts::{ReplayRequest, Terminal, training::SequenceMark};
use chess2gm_domain::{legal_uci_moves, replay};
use tokio::time;

use crate::{
    identity::sha256_hex,
    playout::{
        PlayOutConfig, PlayOutEngineConfig,
        opponent::{
            OpponentTurnOutcome, PlayOutBand, PlayOutEvaluator, PlayOutOpponent,
            PlayOutPositionEval, SelectedReply, TargetBand,
        },
    },
};

pub fn classify_player_band(
    eval: PlayOutPositionEval,
    player_is_white: bool,
    cfg: &PlayOutEngineConfig,
) -> PlayOutBand {
    if let Some(m) = eval.mate_white {
        let player_winning = if player_is_white { m > 0 } else { m < 0 };
        return if player_winning {
            PlayOutBand::Win
        } else {
            PlayOutBand::Loss
        };
    }
    let Some(cp_white) = eval.centipawns_white else {
        return PlayOutBand::Equal;
    };
    let p_cp = if player_is_white { cp_white } else { -cp_white };
    if p_cp >= cfg.win_cp {
        PlayOutBand::Win
    } else if p_cp >= cfg.better_cp {
        PlayOutBand::Better
    } else if p_cp >= -cfg.equal_band_cp {
        PlayOutBand::Equal
    } else if p_cp > -cfg.win_cp {
        PlayOutBand::Worse
    } else {
        PlayOutBand::Loss
    }
}

fn player_comparable_score(eval: PlayOutPositionEval, player_is_white: bool) -> i64 {
    if let Some(m) = eval.mate_white {
        let signed = if m > 0 {
            100_000_i64.saturating_sub(i64::from(m).min(500).saturating_mul(100))
        } else if m < 0 {
            (-100_000_i64).saturating_add(i64::from(m).abs().min(500).saturating_mul(100))
        } else {
            100_000
        };
        return if player_is_white { signed } else { -signed };
    }
    let cp = i64::from(eval.centipawns_white.unwrap_or(0));
    if player_is_white { cp } else { -cp }
}

pub struct UnavailablePlayOutOpponent;

impl PlayOutOpponent for UnavailablePlayOutOpponent {
    fn evaluate_and_reply<'a>(
        &'a self,
        _attempt_id: &'a str,
        _ply: i32,
        _fen_after_player: &'a str,
        _player_is_white: bool,
        _target_band: TargetBand,
        _stop_on_changed: bool,
        _cfg: &'a PlayOutConfig,
    ) -> Pin<Box<dyn Future<Output = OpponentTurnOutcome> + Send + 'a>> {
        Box::pin(async {
            OpponentTurnOutcome::NotAssessed {
                reason: "OPPONENT_UNAVAILABLE",
            }
        })
    }
}

pub struct EngineBandedOpponent {
    evaluator: Arc<dyn PlayOutEvaluator>,
}

impl EngineBandedOpponent {
    pub fn new(evaluator: Arc<dyn PlayOutEvaluator>) -> Self {
        Self { evaluator }
    }
}

impl PlayOutOpponent for EngineBandedOpponent {
    fn evaluate_and_reply<'a>(
        &'a self,
        attempt_id: &'a str,
        ply: i32,
        fen_after_player: &'a str,
        player_is_white: bool,
        target_band: TargetBand,
        stop_on_changed: bool,
        cfg: &'a PlayOutConfig,
    ) -> Pin<Box<dyn Future<Output = OpponentTurnOutcome> + Send + 'a>> {
        Box::pin(async move {
            let work = async {
                let eval_after_player = match self
                    .evaluator
                    .evaluate_position(fen_after_player, cfg.engine.depth)
                    .await
                {
                    Ok(ev) => ev,
                    Err(_) => {
                        return OpponentTurnOutcome::NotAssessed {
                            reason: "OPPONENT_UNAVAILABLE",
                        };
                    }
                };
                let player_band_after_move =
                    classify_player_band(eval_after_player, player_is_white, &cfg.engine);

                if stop_on_changed
                    && target_band.mark_for(player_band_after_move) == SequenceMark::Changed
                {
                    return OpponentTurnOutcome::Evaluated {
                        player_band_after_move,
                        reply: None,
                        engine_banded: true,
                    };
                }

                let Ok(legal) = legal_uci_moves(fen_after_player) else {
                    return OpponentTurnOutcome::NotAssessed {
                        reason: "INVALID_POSITION",
                    };
                };
                if legal.is_empty() {
                    return OpponentTurnOutcome::Evaluated {
                        player_band_after_move,
                        reply: None,
                        engine_banded: true,
                    };
                }

                struct CandidateReply {
                    uci: String,
                    resulting_fen: String,
                    player_score: i64,
                    player_band_after: PlayOutBand,
                    tie_hash: String,
                }

                let mut scored = Vec::with_capacity(legal.len());
                for mv in legal {
                    let Ok(rep) = replay(&ReplayRequest {
                        root_fen: fen_after_player.to_owned(),
                        moves: vec![mv.clone()],
                    }) else {
                        continue;
                    };
                    if rep.first_illegal_ply.is_some() {
                        continue;
                    }
                    let next_fen = rep.last_legal_fen;
                    let (band, player_score) = if rep.terminal == Terminal::Checkmate {
                        (PlayOutBand::Loss, -200_000)
                    } else if matches!(rep.terminal, Terminal::Stalemate | Terminal::Draw) {
                        (PlayOutBand::Draw, 0)
                    } else {
                        let Ok(ev) = self
                            .evaluator
                            .evaluate_position(&next_fen, cfg.engine.depth)
                            .await
                        else {
                            return OpponentTurnOutcome::NotAssessed {
                                reason: "OPPONENT_UNAVAILABLE",
                            };
                        };
                        (
                            classify_player_band(ev, player_is_white, &cfg.engine),
                            player_comparable_score(ev, player_is_white),
                        )
                    };
                    scored.push(CandidateReply {
                        tie_hash: sha256_hex(&format!("{attempt_id}:{ply}:{mv}")),
                        uci: mv,
                        resulting_fen: next_fen,
                        player_score,
                        player_band_after: band,
                    });
                }

                let Some(best_resistance) = scored.iter().map(|c| c.player_score).min() else {
                    return OpponentTurnOutcome::NotAssessed {
                        reason: "NO_CANDIDATE_REPLY",
                    };
                };

                // Opponent aims for maximum resistance within band, breaking near-ties deterministically by hash.
                scored.sort_by(|a, b| {
                    let a_near = (a.player_score - best_resistance).abs() <= 1;
                    let b_near = (b.player_score - best_resistance).abs() <= 1;
                    match (a_near, b_near) {
                        (true, false) => std::cmp::Ordering::Less,
                        (false, true) => std::cmp::Ordering::Greater,
                        (true, true) => a.tie_hash.cmp(&b.tie_hash),
                        (false, false) => a
                            .player_score
                            .cmp(&b.player_score)
                            .then_with(|| a.tie_hash.cmp(&b.tie_hash)),
                    }
                });

                let chosen = &scored[0];
                OpponentTurnOutcome::Evaluated {
                    player_band_after_move,
                    reply: Some(SelectedReply {
                        uci: chosen.uci.clone(),
                        resulting_fen: chosen.resulting_fen.clone(),
                        player_band_after: chosen.player_band_after,
                        engine_banded: true,
                        in_tablebase: false,
                    }),
                    engine_banded: true,
                }
            };

            match time::timeout(Duration::from_millis(cfg.timeout_ms), work).await {
                Ok(out) => out,
                Err(_) => OpponentTurnOutcome::NotAssessed {
                    reason: "ENGINE_TIMEOUT",
                },
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::StorageError;

    struct SlowEvaluator;

    impl PlayOutEvaluator for SlowEvaluator {
        fn evaluate_position<'a>(
            &'a self,
            _fen: &'a str,
            _depth: u32,
        ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>>
        {
            Box::pin(async {
                time::sleep(Duration::from_millis(200)).await;
                Ok(PlayOutPositionEval {
                    centipawns_white: Some(0),
                    mate_white: None,
                })
            })
        }
    }

    struct EqualTieEvaluator;

    impl PlayOutEvaluator for EqualTieEvaluator {
        fn evaluate_position<'a>(
            &'a self,
            _fen: &'a str,
            _depth: u32,
        ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>>
        {
            Box::pin(async {
                Ok(PlayOutPositionEval {
                    centipawns_white: Some(20),
                    mate_white: None,
                })
            })
        }
    }

    #[tokio::test]
    async fn engine_timeout_yields_not_assessed() {
        let opp = EngineBandedOpponent::new(Arc::new(SlowEvaluator));
        let cfg = PlayOutConfig {
            timeout_ms: 50,
            ..PlayOutConfig::default()
        };
        let out = opp
            .evaluate_and_reply(
                "att-1",
                1,
                "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1",
                true,
                TargetBand::Equal,
                true,
                &cfg,
            )
            .await;
        assert_eq!(
            out,
            OpponentTurnOutcome::NotAssessed {
                reason: "ENGINE_TIMEOUT"
            }
        );
    }

    #[tokio::test]
    async fn deterministic_hash_tiebreak_picks_stable_engine_banded_reply() {
        let opp = EngineBandedOpponent::new(Arc::new(EqualTieEvaluator));
        let cfg = PlayOutConfig::default();
        let fen = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1";
        let first = opp
            .evaluate_and_reply("att-tie", 1, fen, true, TargetBand::Equal, true, &cfg)
            .await;
        let second = opp
            .evaluate_and_reply("att-tie", 1, fen, true, TargetBand::Equal, true, &cfg)
            .await;
        assert_eq!(first, second);
        let OpponentTurnOutcome::Evaluated {
            reply: Some(rep),
            engine_banded,
            ..
        } = first
        else {
            panic!("expected reply");
        };
        assert!(engine_banded);
        assert!(rep.engine_banded);
        assert!(!rep.in_tablebase);
    }
}
