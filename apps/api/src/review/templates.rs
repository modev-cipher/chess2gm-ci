use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use chess2gm_domain::{board_occupied_pieces, replay};
use serde::Deserialize;

const CATALOG_JSON: &str = include_str!("templates.en.json");
const MAX_TEXT_UTF16: usize = 280;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateTier {
    BlindCheck,
    SelfCheck,
    Pinpoint,
    GeometricHint,
    Sparring,
    Receipt,
}

impl TemplateTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BlindCheck => "BLIND_CHECK",
            Self::SelfCheck => "SELF_CHECK",
            Self::Pinpoint => "PINPOINT",
            Self::GeometricHint => "GEOMETRIC_HINT",
            Self::Sparring => "SPARRING",
            Self::Receipt => "RECEIPT",
        }
    }

    pub const fn allows_moves(self) -> bool {
        matches!(self, Self::Sparring | Self::Receipt)
    }
}

#[derive(Debug, Default, Clone)]
pub struct TemplateFacts {
    pub squares: BTreeSet<String>,
    pub pieces: BTreeSet<String>,
    pub moves: BTreeSet<String>,
}

impl TemplateFacts {
    pub fn from_fen(fen: &str) -> Self {
        let mut facts = Self::default();
        if let Ok(occupied) = board_occupied_pieces(fen) {
            for (sq, piece) in occupied {
                facts.squares.insert(sq);
                facts.pieces.insert(piece.to_owned());
            }
        }
        facts
    }

    pub fn allow_square(&mut self, square: &str) {
        if valid_square(square) {
            self.squares.insert(square.to_owned());
        }
    }

    pub fn allow_move(&mut self, fen: &str, movement: &str) {
        if valid_uci(movement)
            && replay(&chess2gm_contracts::ReplayRequest {
                root_fen: fen.to_owned(),
                moves: vec![movement.to_owned()],
            })
            .is_ok_and(|res| res.first_illegal_ply.is_none())
        {
            self.moves.insert(movement.to_owned());
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct TemplateParams<'a> {
    pub piece: Option<&'a str>,
    pub square: Option<&'a str>,
    pub target_square: Option<&'a str>,
    pub movement: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
struct CatalogFile {
    tiers: BTreeMap<String, BTreeMap<String, String>>,
}

static CATALOG: LazyLock<CatalogFile> = LazyLock::new(|| {
    serde_json::from_str(CATALOG_JSON).expect("valid embedded review templates catalog")
});

pub fn render(
    key: Option<&str>,
    tier: TemplateTier,
    params: &TemplateParams<'_>,
    facts: &TemplateFacts,
) -> String {
    let Some(entries) = CATALOG.tiers.get(tier.as_str()) else {
        return "Re-examine this board.".into();
    };
    if let Some(specific) = key.and_then(|k| entries.get(k))
        && let Some(rendered) = try_interpolate(specific, tier, params, facts)
    {
        return rendered;
    }
    if let Some(default) = entries.get("DEFAULT")
        && let Some(rendered) = try_interpolate(default, tier, params, facts)
    {
        return rendered;
    }
    "Re-examine this board.".into()
}

fn try_interpolate(
    template: &str,
    tier: TemplateTier,
    params: &TemplateParams<'_>,
    facts: &TemplateFacts,
) -> Option<String> {
    let mut out = template.to_owned();
    if out.contains("{move}") {
        if !tier.allows_moves() {
            return None;
        }
        let mv = params
            .movement
            .filter(|m| valid_uci(m) && facts.moves.contains(*m))?;
        out = out.replace("{move}", mv);
    }
    if out.contains("{square}") {
        let sq = params
            .square
            .filter(|s| valid_square(s) && facts.squares.contains(*s))?;
        out = out.replace("{square}", sq);
    }
    if out.contains("{targetSquare}") {
        let sq = params
            .target_square
            .filter(|s| valid_square(s) && facts.squares.contains(*s))?;
        out = out.replace("{targetSquare}", sq);
    }
    if out.contains("{piece}") {
        let piece = params
            .piece
            .filter(|p| valid_piece(p) && facts.pieces.contains(*p))?;
        out = out.replace("{piece}", piece);
    }
    (!out.is_empty()
        && !out.contains('{')
        && !out.contains('}')
        && out.encode_utf16().count() <= MAX_TEXT_UTF16)
        .then_some(out)
}

pub fn valid_square(sq: &str) -> bool {
    let bytes = sq.as_bytes();
    bytes.len() == 2 && (b'a'..=b'h').contains(&bytes[0]) && (b'1'..=b'8').contains(&bytes[1])
}

fn valid_piece(piece: &str) -> bool {
    matches!(
        piece,
        "pawn" | "knight" | "bishop" | "rook" | "queen" | "king"
    )
}

fn valid_uci(mv: &str) -> bool {
    let bytes = mv.as_bytes();
    matches!(bytes.len(), 4 | 5)
        && valid_square(&mv[..2])
        && valid_square(&mv[2..4])
        && (bytes.len() == 4 || matches!(bytes[4], b'q' | b'r' | b'b' | b'n'))
}

#[cfg(test)]
mod tests {
    use std::{num::NonZeroU32, num::NonZeroUsize, time::Duration};

    use chess2gm_contracts::evidence::{FaultCode, ResolutionOutcome};

    use super::*;
    use crate::grading::detectors::{
        DetectorRegistry, board_update, candidates, forcing_reply::ForcingReply,
    };

    #[test]
    fn every_detector_rule_fault_and_outcome_has_templates_without_banned_terms() {
        let mut rules = board_update::rules();
        rules.extend(candidates::rules());
        rules.push(std::sync::Arc::new(ForcingReply::new(
            NonZeroU32::new(140).unwrap(),
        )));
        let registry =
            DetectorRegistry::new(rules, NonZeroUsize::MIN, Duration::from_secs(1)).unwrap();

        for entry in registry.manifest_entries() {
            let id = entry["id"].as_str().unwrap();
            for tier in [
                TemplateTier::Pinpoint,
                TemplateTier::GeometricHint,
                TemplateTier::Sparring,
            ] {
                assert!(
                    CATALOG
                        .tiers
                        .get(tier.as_str())
                        .and_then(|map| map.get(id))
                        .is_some(),
                    "missing {} template for detector rule {}",
                    tier.as_str(),
                    id
                );
            }
        }

        let all_faults = [
            FaultCode::AuthoredDecisionNotMet,
            FaultCode::AuthoredRequiredSlotUnmet,
            FaultCode::RetainedImageFault,
            FaultCode::GhostVacatedSquareConflict,
            FaultCode::GhostOccupiedSquareConflict,
            FaultCode::PhantomPinFault,
            FaultCode::UnpinnedDefenderError,
            FaultCode::VacatedFlightSquareError,
            FaultCode::IllegalImaginedMove,
            FaultCode::PrematureQuiescenceStop,
            FaultCode::OddPlyOwnMoveTermination,
            FaultCode::OptimisticStoppingShort,
            FaultCode::PessimisticFearPruning,
            FaultCode::PostPromotionHorizonStop,
            FaultCode::CandidateOmissionBlunder,
            FaultCode::ImpulsiveObviousBlunder,
            FaultCode::EinstellungFixationTrap,
            FaultCode::HopeChessTrapAttempt,
            FaultCode::PassiveRetreatBias,
            FaultCode::CircularBranchThrashing,
            FaultCode::GhostChasingSelfSabotage,
            FaultCode::MissedOpponentIntermezzo,
            FaultCode::MoveOrderInversionFault,
            FaultCode::MissedRetroactiveRootInversion,
            FaultCode::MissedOpponentDefensiveResource,
            FaultCode::TabooSquareFilteringError,
            FaultCode::IrreversiblePawnImpulseFault,
            FaultCode::PrematureTensionRelease,
            FaultCode::WorstPieceNeglect,
            FaultCode::BadBishopBailoutOrSelfLock,
            FaultCode::ImpatientCashInCounterplayFault,
            FaultCode::CriticalMomentInitiativeDecay,
            FaultCode::InvertedBlurryHorizonHierarchy,
            FaultCode::CorrectCalculationFaultyLeafEval,
            FaultCode::EndgameTempoOrBahrMiscount,
            FaultCode::EndgameOppositionOrTriangulationFault,
            FaultCode::EndgamePrematureReserveTempoBurn,
            FaultCode::EndgameOcbBlockadeColorBlunder,
            FaultCode::EndgameStalemateOrUnderpromotionTrap,
            FaultCode::DecisionNotFull,
            FaultCode::JustificationNotFull,
        ];
        for fault in all_faults {
            let val = serde_json::to_value(fault).unwrap();
            let key = val.as_str().unwrap();
            for tier in [
                TemplateTier::Pinpoint,
                TemplateTier::GeometricHint,
                TemplateTier::Sparring,
            ] {
                assert!(
                    CATALOG
                        .tiers
                        .get(tier.as_str())
                        .and_then(|map| map.get(key))
                        .is_some(),
                    "missing {} template for fault {}",
                    tier.as_str(),
                    key
                );
            }
        }

        let outcomes = [
            ResolutionOutcome::InitialSuccess,
            ResolutionOutcome::InitialAssistedSuccess,
            ResolutionOutcome::UnassistedCorrection,
            ResolutionOutcome::AssistedCorrection,
            ResolutionOutcome::GivenUp,
            ResolutionOutcome::ClosedWithoutCorrection,
            ResolutionOutcome::ClosedNotAssessed,
            ResolutionOutcome::Abandoned,
        ];
        for outcome in outcomes {
            let val = serde_json::to_value(outcome).unwrap();
            let key = val.as_str().unwrap();
            assert!(
                CATALOG
                    .tiers
                    .get(TemplateTier::Receipt.as_str())
                    .and_then(|map| map.get(key))
                    .is_some(),
                "missing RECEIPT template for outcome {}",
                key
            );
        }

        let banned = [
            "fear",
            "afraid",
            "fixation",
            "einstellung",
            "hope chess",
            "impulsive",
            "passive",
            "coward",
            "greedy",
            "lazy",
            "inattentive",
            "tunnel",
            "self-sabotage",
            "hesitat",
            "slump",
            "tilt",
            "psycholog",
            "blindness",
            "blurry",
            "careless",
            "panic",
            "excitement",
            "fatigue",
            "because you",
            "you failed because",
            "wait—reword",
        ];

        for (tier, entries) in &CATALOG.tiers {
            for (key, text) in entries {
                let lower = text.to_ascii_lowercase();
                for word in banned {
                    assert!(
                        !lower.contains(word),
                        "banned term `{word}` found in {tier}.{key}: {text}"
                    );
                }
                assert!(!text.is_empty(), "empty template in {tier}.{key}");
                assert!(
                    text.encode_utf16().count() <= MAX_TEXT_UTF16,
                    "template too long in {tier}.{key}"
                );
                if matches!(
                    tier.as_str(),
                    "PINPOINT" | "GEOMETRIC_HINT" | "BLIND_CHECK" | "SELF_CHECK"
                ) {
                    assert!(
                        !text.contains("{move}"),
                        "move placeholder leaked in {tier}.{key}"
                    );
                }
            }
        }
    }

    #[test]
    fn parameter_verification_falls_back_on_unverified_facts() {
        let fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
        let facts = TemplateFacts::from_fen(fen);
        let fallback = render(
            Some("WITH_PIECE_AND_SQUARE"),
            TemplateTier::GeometricHint,
            &TemplateParams {
                piece: Some("queen"),
                square: Some("a5"),
                ..TemplateParams::default()
            },
            &facts,
        );
        assert!(!fallback.contains("a5"));
        assert!(!fallback.contains("queen"));

        let verified = render(
            Some("WITH_PIECE_AND_SQUARE"),
            TemplateTier::GeometricHint,
            &TemplateParams {
                piece: Some("pawn"),
                square: Some("e4"),
                ..TemplateParams::default()
            },
            &facts,
        );
        assert!(verified.contains("pawn"));
        assert!(verified.contains("e4"));

        let missing = render(
            Some("DOES_NOT_EXIST"),
            TemplateTier::Pinpoint,
            &TemplateParams::default(),
            &facts,
        );
        assert_eq!(
            missing,
            render(
                None,
                TemplateTier::Pinpoint,
                &TemplateParams::default(),
                &facts
            )
        );
    }
}
