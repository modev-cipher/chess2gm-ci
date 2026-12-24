use chess2gm_contracts::rubric::RubricV2;
use chess2gm_domain::{board_piece_name, inspect_move};
use serde_json::Value;

use super::templates::{self, TemplateFacts, TemplateParams, TemplateTier, valid_square};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeometricHint {
    pub highlight_squares: Vec<String>,
    pub question: String,
    pub available: bool,
}

pub fn build_geometric_hint(
    current_fen: &str,
    breakdown_node_id: &str,
    fault_code: Option<&str>,
    evidence: &Value,
    snapshot: &Value,
    rubric: Option<&RubricV2>,
) -> GeometricHint {
    let mut facts = TemplateFacts::from_fen(current_fen);
    let mut squares = Vec::new();
    let mut verified_piece: Option<&'static str> = None;

    if let Some(items) = evidence.get("highlightSquares").and_then(Value::as_array) {
        for item in items {
            if let Some(sq) = item.as_str()
                && valid_square(sq)
                && !squares.iter().any(|seen| seen == sq)
            {
                facts.allow_square(sq);
                if squares.is_empty()
                    && verified_piece.is_none()
                    && let Ok(Some(piece)) = board_piece_name(current_fen, sq)
                {
                    verified_piece = Some(piece);
                }
                squares.push(sq.to_owned());
                if squares.len() == 2 {
                    break;
                }
            }
        }
    }

    if squares.is_empty() {
        for key in ["forcingReply", "requiredDefense", "replyMove"] {
            if let Some(mv) = evidence.get(key).and_then(Value::as_str)
                && let Ok(move_fact) = inspect_move(current_fen, mv)
            {
                facts.allow_square(&move_fact.from);
                facts.allow_square(&move_fact.to);
                squares.push(move_fact.from);
                if move_fact.to != squares[0] {
                    squares.push(move_fact.to);
                }
                verified_piece = Some(move_fact.piece);
                break;
            }
        }
    }

    if squares.is_empty()
        && let Some(rubric) = rubric
        && let Some((from, to, piece)) =
            rubric_defense_squares(current_fen, breakdown_node_id, snapshot, rubric)
    {
        facts.allow_square(&from);
        facts.allow_square(&to);
        squares.push(from);
        if to != squares[0] {
            squares.push(to);
        }
        verified_piece = Some(piece);
    }

    if squares.is_empty() {
        let question = templates::render(
            Some("UNAVAILABLE"),
            TemplateTier::GeometricHint,
            &TemplateParams::default(),
            &facts,
        );
        return GeometricHint {
            highlight_squares: Vec::new(),
            question,
            available: false,
        };
    }

    let first_sq = squares[0].as_str();
    let second_sq = squares.get(1).map(String::as_str);
    let params = TemplateParams {
        piece: verified_piece,
        square: Some(first_sq),
        target_square: second_sq,
        movement: None,
    };

    let template_key = match (fault_code, verified_piece, second_sq) {
        (Some(code), _, _) => Some(code),
        (None, _, Some(_)) => Some("WITH_TWO_SQUARES"),
        (None, Some(_), None) => Some("WITH_PIECE_AND_SQUARE"),
        (None, None, None) => Some("WITH_SQUARE"),
    };

    let question = templates::render(template_key, TemplateTier::GeometricHint, &params, &facts);
    GeometricHint {
        highlight_squares: squares,
        question,
        available: true,
    }
}

fn rubric_defense_squares(
    current_fen: &str,
    breakdown_node_id: &str,
    snapshot: &Value,
    rubric: &RubricV2,
) -> Option<(String, String, &'static str)> {
    let prefix = path_moves_to_node(snapshot, breakdown_node_id)?;
    for item in rubric.items.iter().filter(|item| item.required) {
        for slot in &item.required_defenses {
            for alt in &slot.alternatives {
                if alt.moves.len() > prefix.len() && alt.moves[..prefix.len()] == prefix[..] {
                    let reply = &alt.moves[prefix.len()];
                    if let Ok(move_fact) = inspect_move(current_fen, reply) {
                        return Some((move_fact.from, move_fact.to, move_fact.piece));
                    }
                }
            }
        }
    }
    None
}

fn path_moves_to_node(snapshot: &Value, node_id: &str) -> Option<Vec<String>> {
    let nodes = snapshot.get("nodes")?.as_object()?;
    let mut reversed = Vec::new();
    let mut current = Some(node_id);
    for _ in 0..=256 {
        let Some(id) = current else {
            break;
        };
        if id == "root" {
            reversed.reverse();
            return Some(reversed);
        }
        let node = nodes.get(id)?;
        if let Some(mv) = node.get("move").and_then(Value::as_str) {
            reversed.push(mv.to_owned());
        }
        current = node.get("parentId").and_then(Value::as_str);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";

    #[test]
    fn builds_bounded_hint_without_leaking_moves() {
        let evidence = json!({
            "highlightSquares": ["e4", "d5", "a1"],
            "forcingReply": "d7d5"
        });
        let snapshot = json!({"nodes":{"root":{"parentId":null,"move":null}}});
        let hint = build_geometric_hint(
            AFTER_E4,
            "root",
            Some("OMITTED_FORCING_REPLY"),
            &evidence,
            &snapshot,
            None,
        );
        assert!(hint.available);
        assert_eq!(hint.highlight_squares, vec!["e4", "d5"]);
        assert!(!hint.question.contains("d7d5"));
        assert!(!hint.question.contains("d5\u{a}"));

        let reply_only = json!({ "forcingReply": "d7d5" });
        let derived = build_geometric_hint(
            AFTER_E4,
            "root",
            Some("OMITTED_FORCING_REPLY"),
            &reply_only,
            &snapshot,
            None,
        );
        assert!(derived.available);
        assert_eq!(derived.highlight_squares, vec!["d7", "d5"]);
        assert!(!derived.question.contains("d7d5"));
    }

    #[test]
    fn unavailable_when_no_board_grounded_fact_exists() {
        let snapshot = json!({"nodes":{"root":{"parentId":null,"move":null}}});
        let hint = build_geometric_hint(
            AFTER_E4,
            "root",
            Some("AUTHORED_REQUIRED_SLOT_UNMET"),
            &json!({}),
            &snapshot,
            None,
        );
        assert!(!hint.available);
        assert!(hint.highlight_squares.is_empty());
        assert!(
            hint.question
                .to_ascii_lowercase()
                .contains("no board-grounded hint")
        );
    }

    #[test]
    fn empty_first_square_does_not_borrow_piece_from_second_square() {
        let evidence = json!({
            "highlightSquares": ["e5", "e4"]
        });
        let snapshot = json!({"nodes":{"root":{"parentId":null,"move":null}}});
        let hint = build_geometric_hint(
            AFTER_E4,
            "root",
            Some("OMITTED_FORCING_REPLY"),
            &evidence,
            &snapshot,
            None,
        );
        assert!(hint.available);
        assert_eq!(hint.highlight_squares, vec!["e5", "e4"]);
        assert!(!hint.question.contains("pawn on e5"));
    }
}
