use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
#[cfg(feature = "codegen")]
use {schemars::JsonSchema, ts_rs::TS};

use crate::{
    evidence::SafeInt,
    training::{id, nullable},
};

macro_rules! exercise_enum {
    ($name:ident { $($(#[$attribute:meta])* $variant:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name { $($(#[$attribute])* $variant),+ }
    };
}

exercise_enum!(ExercisePool {
    Training,
    Benchmark
});
exercise_enum!(ExerciseRights {
    Synthetic,
    Usable,
    Pending
});
exercise_enum!(ExerciseSkill {
    Tactics,
    Calculation,
    Positional,
    Strategy,
    Endgame,
    Opening
});
exercise_enum!(ExerciseDepth {
    Fluency,
    Decision,
    DeepAnalysis
});
exercise_enum!(TruthSourceType {
    Rubric,
    PreparedSolution,
    AcceptSet,
    KeyedAnswer,
    Tablebase,
    Repertoire,
    SoundMoves,
    PreparedLine
});
exercise_enum!(ReviewPolicy {
    Staged,
    Deferred,
    Immediate
});
exercise_enum!(ExerciseInteraction { Single, PlayOut });
exercise_enum!(AnswerKind {
    Tree,
    OnePly,
    MoveAndReply,
    ClosedAnswer,
    MoveSequence
});
exercise_enum!(ReviewForm {
    ExactPosition,
    SameTheme
});
exercise_enum!(ExerciseDrill {
    Mixed,
    NextMove,
    FindTheWin,
    Question,
    ResourceHunt,
    CleanConversion,
    #[serde(rename = "CHECKPOINT_369")]
    Checkpoint369,
    TimedMixedBlock,
    AssistedEvalBar,
    PlayOut
});
exercise_enum!(ClosedAnswerType {
    Band,
    Square,
    Piece,
    PawnMove,
    Plan
});

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExerciseSource {
    pub source_id: String,
    pub rights_tag: ExerciseRights,
    pub locator: String,
}

impl ExerciseSource {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.source_id) || self.locator.encode_utf16().count() > 512 {
            return Err("INVALID_EXERCISE_SOURCE");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PromptOption {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClosedAnswerPrompt {
    pub r#type: ClosedAnswerType,
    pub options: Vec<PromptOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExercisePrompt {
    #[serde(deserialize_with = "nullable")]
    pub question: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub closed_answer: Option<ClosedAnswerPrompt>,
    pub reasons: Vec<PromptOption>,
    pub free_text_reason: bool,
}

impl ExercisePrompt {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self
            .question
            .as_ref()
            .is_some_and(|question| !(1..=300).contains(&question.encode_utf16().count()))
            || !valid_options(&self.reasons)
            || self.closed_answer.as_ref().is_some_and(|closed| {
                (closed.r#type == ClosedAnswerType::Plan) == closed.options.is_empty()
                    || !valid_options(&closed.options)
            })
        {
            return Err("INVALID_EXERCISE_PROMPT");
        }
        Ok(())
    }
}

fn valid_options(options: &[PromptOption]) -> bool {
    let mut seen = BTreeSet::new();
    options
        .iter()
        .all(|option| id(&option.id) && !option.text.is_empty() && seen.insert(&option.id))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExerciseMetadata {
    pub item_id: String,
    pub version_number: SafeInt,
    pub skill: ExerciseSkill,
    pub theme: String,
    pub depth: ExerciseDepth,
    pub truth_source_type: TruthSourceType,
    pub default_review_policy: ReviewPolicy,
    pub interaction: ExerciseInteraction,
    pub answer_kind: AnswerKind,
    pub difficulty_band: u8,
    pub review_form: ReviewForm,
    pub must_know: bool,
    pub drill: ExerciseDrill,
    pub prompt: ExercisePrompt,
}

impl ExerciseMetadata {
    pub fn validate(&self) -> Result<(), &'static str> {
        self.prompt.validate()?;
        if !id(&self.item_id)
            || !id(&self.theme)
            || self.version_number.get() == 0
            || !(1..=5).contains(&self.difficulty_band)
            || (self.answer_kind == AnswerKind::ClosedAnswer) != self.prompt.closed_answer.is_some()
            || (self.interaction == ExerciseInteraction::PlayOut
                && self.answer_kind != AnswerKind::MoveSequence)
            || (self.drill == ExerciseDrill::PlayOut
                && (self.interaction != ExerciseInteraction::PlayOut
                    || self
                        .prompt
                        .question
                        .as_deref()
                        .is_none_or(|question| question.trim().is_empty())))
        {
            return Err("INVALID_EXERCISE_METADATA");
        }
        Ok(())
    }
}
