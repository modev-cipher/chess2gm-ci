#![cfg(feature = "pgn")]

use chess2gm_contracts::game::{GamePlatform, PlayerColor};
use chess2gm_domain::pgn::{NormalizeError, NormalizeLimits, normalize};

const CHESS_COM: &str = include_str!("fixtures/normalize/chess-com.pgn");
const LICHESS: &str = include_str!("fixtures/normalize/lichess.pgn");

#[test]
fn chess_com_clocks_stay_nullable_and_variations_are_ignored() {
    let game = normalize(CHESS_COM, "fixturewhite", NormalizeLimits::default()).unwrap();
    assert_eq!(game.platform, GamePlatform::ChessCom);
    assert_eq!(
        game.source_url.as_deref(),
        Some("https://www.chess.com/game/live/123456789")
    );
    assert_eq!(game.player_color, PlayerColor::White);
    assert_eq!(game.player_rating, Some(1520));
    assert_eq!(game.opponent_rating, None);
    assert_eq!(game.moves, ["e2e4", "e7e5", "g1f3", "b8c6"]);
    assert_eq!(
        game.clocks_seconds,
        Some(vec![Some(299.7), None, Some(293.0), None])
    );
    assert_eq!(game.time_control.as_deref(), Some("300+5"));
    assert_eq!(game.result.as_str(), "1-0");

    let reformatted = format!("\n{CHESS_COM}\n");
    assert_eq!(
        game.content_sha256,
        normalize(&reformatted, "FixtureWhite", NormalizeLimits::default())
            .unwrap()
            .content_sha256
    );
}

#[test]
fn lichess_retains_setup_fen_player_side_and_explicit_gaps() {
    let game = normalize(LICHESS, "FixtureBlack", NormalizeLimits::default()).unwrap();
    assert_eq!(game.platform, GamePlatform::Lichess);
    assert_eq!(game.game_id, "AbCdEf12");
    assert_eq!(game.root_fen, "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
    assert_eq!(game.moves, ["e5d6", "a8b7"]);
    assert_eq!(game.player_color, PlayerColor::Black);
    assert_eq!(game.player_rating, Some(1901));
    assert_eq!(game.opponent_rating, None);
    assert_eq!(game.clocks_seconds, None);
    assert_eq!(game.time_control, None);
    assert_eq!(game.played_at.as_deref(), Some("2026-11-19T09:20:00Z"));
    assert_eq!(game.result.as_str(), "*");
}

#[test]
fn refuses_unsupported_variants_bad_roots_illegal_moves_and_unknown_handles() {
    let limits = NormalizeLimits::default();
    for variant in ["Chess960", "Horde"] {
        let changed = LICHESS
            .replace("From Position", variant)
            .replace("exd6", "Qa4");
        assert_eq!(
            normalize(&changed, "FixtureWhite", limits).unwrap_err(),
            NormalizeError::UnsupportedVariant
        );
    }
    let invalid_root = LICHESS.replace("k7/8/8/3pP3/8/8/8/4K3", "8/8/8/8/8/8/8/8");
    assert_eq!(
        normalize(&invalid_root, "FixtureWhite", limits).unwrap_err(),
        NormalizeError::InvalidRoot
    );
    let invalid_move = CHESS_COM.replace("1... e5", "1... e3");
    assert_eq!(
        normalize(&invalid_move, "FixtureWhite", limits).unwrap_err(),
        NormalizeError::IllegalMove
    );
    assert_eq!(
        normalize(LICHESS, "SomeoneElse", limits).unwrap_err(),
        NormalizeError::PlayerNotFound
    );
    assert_eq!(
        normalize(&format!("{LICHESS}\n{LICHESS}"), "FixtureWhite", limits).unwrap_err(),
        NormalizeError::MultipleGames
    );
}

#[test]
fn standard_castling_uses_king_destinations_and_untrusted_links_stay_absent() {
    let input = "[White \"FixtureWhite\"]\n[Black \"FixtureBlack\"]\n\
        [Link \"https://lichess.org.example/AbCdEf12\"]\n[SetUp \"1\"]\n\
        [FEN \"r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1\"]\n\n1. O-O O-O-O *";
    let input = format!("%{}\n{input}", "(".repeat(33));
    let game = normalize(&input, "FixtureWhite", NormalizeLimits::default()).unwrap();
    assert_eq!(game.moves, ["e1g1", "e8c8"]);
    assert_eq!(game.platform, GamePlatform::Curated);
    assert_eq!(game.source_url, None);
    assert_eq!(game.game_id, game.content_sha256);
}

#[test]
fn refuses_more_than_one_game_or_its_byte_ply_and_step_budgets() {
    let full = NormalizeLimits::default();
    let oversized = " ".repeat(256 * 1024 + 1);
    assert_eq!(
        normalize(&oversized, "FixtureWhite", full).unwrap_err(),
        NormalizeError::ByteLimit
    );
    let tight = NormalizeLimits {
        steps: LICHESS.len(),
        ..full
    };
    assert_eq!(
        normalize(LICHESS, "FixtureWhite", tight).unwrap_err(),
        NormalizeError::StepLimit
    );
    let too_many_moves = format!(
        "[White \"FixtureWhite\"]\n[Black \"FixtureBlack\"]\n\n{} *",
        "Nf3 Nf6 Ng1 Ng8 ".repeat(151)
    );
    assert_eq!(
        normalize(&too_many_moves, "FixtureWhite", full).unwrap_err(),
        NormalizeError::PlyLimit
    );
}
