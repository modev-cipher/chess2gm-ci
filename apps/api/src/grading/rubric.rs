pub use chess2gm_contracts::rubric::*;

use chess2gm_domain::{ReplayRequest, replay};
use serde_json::Value;

#[derive(Debug, PartialEq, Eq)]
pub enum RubricError {
    InvalidShape,
    InvalidRubric(&'static str),
    InvalidPosition,
    IllegalAlternative,
}

pub fn parse_rubric(value: &Value, root_fen: &str) -> Result<RubricV2, RubricError> {
    let rubric: RubricV2 =
        serde_json::from_value(value.clone()).map_err(|_| RubricError::InvalidShape)?;
    rubric.validate().map_err(RubricError::InvalidRubric)?;
    let mut request = ReplayRequest {
        root_fen: root_fen.into(),
        moves: Vec::new(),
    };
    replay(&request).map_err(|_| RubricError::InvalidPosition)?;
    let candidates = rubric.question.iter().flat_map(QuestionBinding::candidates);
    for candidate in candidates {
        request.moves.clear();
        request.moves.push(candidate.into());
        validate_path(&request)?;
    }
    for alternative in rubric.alternatives() {
        request.moves.clone_from(&alternative.moves);
        validate_path(&request)?;
    }
    Ok(rubric)
}

fn validate_path(request: &ReplayRequest) -> Result<(), RubricError> {
    match replay(request) {
        Ok(result) if result.first_illegal_ply.is_none() => Ok(()),
        _ => Err(RubricError::IllegalAlternative),
    }
}
