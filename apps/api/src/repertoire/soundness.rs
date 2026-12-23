use std::time::Duration;

use chess2gm_contracts::{
    ReplayRequest,
    views::{RecallSoundness, RecallSoundnessStatus},
};
use chess2gm_domain::replay;
use tokio::time::timeout;

use crate::{
    playout::opponent::{PlayOutEvaluator, PlayOutPositionEval},
    repertoire::RepertoireConfig,
};

fn side_cp(eval: PlayOutPositionEval, white_perspective: bool) -> Option<i32> {
    let sign = if white_perspective { 1 } else { -1 };
    if let Some(m) = eval.mate_white {
        let signed = m.saturating_mul(sign);
        return Some(if signed >= 0 { 10_000 } else { -10_000 });
    }
    eval.centipawns_white.map(|cp| cp.saturating_mul(sign))
}

/// Evaluates whether an off-repertoire recall move is objectively sound (`T-030-04`).
/// Engine absence, failure, or timeout degrades safely to `NOT_ASSESSED`.
pub async fn assess_off_repertoire_move(
    evaluator: Option<&dyn PlayOutEvaluator>,
    root_fen: &str,
    move_uci: &str,
    cfg: &RepertoireConfig,
    manifest_sha256: Option<&str>,
) -> RecallSoundness {
    let not_assessed = || RecallSoundness {
        evaluated_move_uci: move_uci.to_owned(),
        assessment: RecallSoundnessStatus::NotAssessed,
        cp_loss: None,
        manifest_sha256: manifest_sha256.map(str::to_owned),
    };

    let Some(eval) = evaluator else {
        return not_assessed();
    };
    let Ok(played) = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: vec![move_uci.to_owned()],
    }) else {
        return not_assessed();
    };
    if played.first_illegal_ply.is_some() || played.legal_fens.len() != 2 {
        return not_assessed();
    }
    let after_fen = &played.legal_fens[1];
    let player_is_white = root_fen.split_whitespace().nth(1) != Some("b");
    let wait = Duration::from_millis(cfg.soundness_timeout_ms);

    let (before_res, after_res) = tokio::join!(
        timeout(wait, eval.evaluate_position(root_fen, cfg.soundness_depth)),
        timeout(wait, eval.evaluate_position(after_fen, cfg.soundness_depth)),
    );

    let (Ok(Ok(before)), Ok(Ok(after))) = (before_res, after_res) else {
        return not_assessed();
    };
    let (Some(cp_before), Some(cp_after)) = (
        side_cp(before, player_is_white),
        side_cp(after, player_is_white),
    ) else {
        return not_assessed();
    };

    let cp_loss = cp_before.saturating_sub(cp_after).max(0);
    let assessment = if cp_loss <= cfg.soundness_max_loss_cp {
        RecallSoundnessStatus::Sound
    } else {
        RecallSoundnessStatus::Unsound
    };

    RecallSoundness {
        evaluated_move_uci: move_uci.to_owned(),
        assessment,
        cp_loss: Some(cp_loss),
        manifest_sha256: manifest_sha256.map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use std::{future::Future, pin::Pin};

    use super::*;
    use crate::storage::StorageError;

    struct StubEval;
    impl PlayOutEvaluator for StubEval {
        fn evaluate_position<'a>(
            &'a self,
            fen: &'a str,
            _depth: u32,
        ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>>
        {
            let cp = if fen.contains("rnbqkbnr/pppppppp/8/8/4P3") {
                20 // e4
            } else if fen.contains("rnbqkbnr/pppppppp/8/8/7P") {
                -180 // h4 loses ~210 cp vs +30
            } else {
                30
            };
            Box::pin(async move {
                Ok(PlayOutPositionEval {
                    centipawns_white: Some(cp),
                    mate_white: None,
                })
            })
        }
    }

    struct SlowEval;
    impl PlayOutEvaluator for SlowEval {
        fn evaluate_position<'a>(
            &'a self,
            _fen: &'a str,
            _depth: u32,
        ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>>
        {
            Box::pin(async {
                tokio::time::sleep(Duration::from_millis(200)).await;
                Ok(PlayOutPositionEval {
                    centipawns_white: Some(0),
                    mate_white: None,
                })
            })
        }
    }

    #[tokio::test]
    async fn soundness_classifies_sound_unsound_and_timeout() {
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let cfg = RepertoireConfig {
            soundness_timeout_ms: 50,
            ..Default::default()
        };

        let sound = assess_off_repertoire_move(Some(&StubEval), start, "e2e4", &cfg, None).await;
        assert_eq!(sound.assessment, RecallSoundnessStatus::Sound);
        assert_eq!(sound.cp_loss, Some(10));

        let unsound = assess_off_repertoire_move(Some(&StubEval), start, "h2h4", &cfg, None).await;
        assert_eq!(unsound.assessment, RecallSoundnessStatus::Unsound);
        assert_eq!(unsound.cp_loss, Some(210));

        let timed = assess_off_repertoire_move(Some(&SlowEval), start, "d2d4", &cfg, None).await;
        assert_eq!(timed.assessment, RecallSoundnessStatus::NotAssessed);
        assert_eq!(timed.cp_loss, None);
    }
}
