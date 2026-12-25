use crate::{
    grading::key::KeyTruthDocument,
    identity::sha256_hex,
    storage::{
        StorageError,
        exercises::{
            ExerciseItem, ExercisePosition, ItemAccess, insert_item_with_kind, insert_position,
            validate_item_access,
        },
    },
};
use chess2gm_contracts::{
    HistoryReplayRequest, PositionHistory, ReplayRequest,
    evidence::SafeInt,
    exercise::{
        AnswerKind, ExerciseDepth, ExerciseDrill, ExerciseInteraction, ExerciseMetadata,
        ExercisePool, ExercisePrompt, ExerciseRights, ExerciseSkill, ExerciseSource, ReviewForm,
        ReviewPolicy, TruthSourceType,
    },
    training::SnapshotAnswer,
};
use chess2gm_domain::{replay, replay_with_history};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, Row, types::Json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ItemRightsTag {
    Own,
    Cc0,
    Tablebase,
    PlayerGame,
    Cleared,
}

impl ItemRightsTag {
    pub fn to_db_rights(self) -> ExerciseRights {
        match self {
            Self::Own => ExerciseRights::Synthetic,
            Self::Cc0 | Self::Tablebase | Self::PlayerGame | Self::Cleared => {
                ExerciseRights::Usable
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemSourceSpec {
    pub source_id: String,
    pub rights_tag: ItemRightsTag,
    pub locator: String,
    #[serde(default)]
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemPositionSpec {
    pub position_id: String,
    pub root_fen: String,
    pub history: PositionHistory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IndependentRoute {
    PublishedAnnotation,
    SecondReviewer,
    SelfRekey,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IndependentReadingSpec {
    pub route: IndependentRoute,
    pub key: Value,
    #[serde(default)]
    pub citation: Option<String>,
    #[serde(default)]
    pub reviewer: Option<String>,
    #[serde(default)]
    pub initial_date: Option<String>,
    #[serde(default)]
    pub rekey_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadingsSpec {
    pub author_key: Value,
    #[serde(default)]
    pub independent: Option<IndependentReadingSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemDefinitionFile {
    pub item_id: String,
    pub pool: ExercisePool,
    #[serde(default, skip_serializing_if = "ItemAccess::is_free")]
    pub access: ItemAccess,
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
    pub position: ItemPositionSpec,
    pub prompt: ExercisePrompt,
    pub truth: Value,
    pub explanation: String,
    pub source: ItemSourceSpec,
    #[serde(default)]
    pub tempting_non_members: Vec<String>,
    #[serde(default)]
    pub readings: Option<ReadingsSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportOutcome {
    Unchanged {
        exercise_version_id: String,
        version_number: i64,
        content_sha256: String,
    },
    InsertedDraft {
        exercise_version_id: String,
        version_number: i64,
        content_sha256: String,
    },
}

impl ItemDefinitionFile {
    pub fn parse_json_str(raw: &str) -> Result<Self, &'static str> {
        let item: Self = serde_json::from_str(raw).map_err(|_| "INVALID_ITEM_JSON")?;
        item.validate()?;
        Ok(item)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let meta = self.metadata(1)?;
        meta.validate()?;
        self.validate_source()?;
        validate_item_access(self.pool, None, &self.source.source_id, self.access)?;

        if self.explanation.trim().is_empty() || self.explanation.encode_utf16().count() > 4000 {
            return Err("INVALID_EXPLANATION");
        }

        // Validate root position & history legality via chess2gm_domain.
        let base_replay = replay_with_history(&HistoryReplayRequest {
            root_fen: self.position.root_fen.clone(),
            history: self.position.history.clone(),
            moves: Vec::new(),
        })
        .map_err(|_| "INVALID_POSITION_HISTORY")?;
        if base_replay.first_illegal_ply.is_some() {
            return Err("ILLEGAL_POSITION_HISTORY");
        }

        match self.truth_source_type {
            TruthSourceType::PreparedSolution
            | TruthSourceType::AcceptSet
            | TruthSourceType::SoundMoves
            | TruthSourceType::PreparedLine
            | TruthSourceType::KeyedAnswer
            | TruthSourceType::Repertoire => {
                if matches!(
                    self.truth_source_type,
                    TruthSourceType::SoundMoves | TruthSourceType::PreparedLine
                ) && self.pool != ExercisePool::Training
                {
                    return Err("TRAINING_POOL_ONLY");
                }
                if self.truth_source_type == TruthSourceType::SoundMoves
                    && (self.interaction != ExerciseInteraction::Single
                        || self.answer_kind != AnswerKind::OnePly
                        || self.default_review_policy != ReviewPolicy::Immediate
                        || self.drill != ExerciseDrill::NextMove
                        || self.prompt.question.is_some()
                        || self.prompt.closed_answer.is_some()
                        || !self.prompt.reasons.is_empty()
                        || self.prompt.free_text_reason)
                {
                    return Err("INVALID_SOUND_MOVES_EXERCISE");
                }
                if self.truth_source_type == TruthSourceType::PreparedLine
                    && (self.interaction != ExerciseInteraction::Single
                        || self.answer_kind != AnswerKind::MoveSequence
                        || self.default_review_policy != ReviewPolicy::Immediate
                        || self.drill != ExerciseDrill::NextMove
                        || self.prompt.question.is_some()
                        || self.prompt.closed_answer.is_some()
                        || !self.prompt.reasons.is_empty()
                        || self.prompt.free_text_reason)
                {
                    return Err("INVALID_PREPARED_LINE_EXERCISE");
                }
                let doc: KeyTruthDocument =
                    serde_json::from_value(self.truth.clone()).map_err(|_| "INVALID_TRUTH_DOC")?;
                doc.validate_for_exercise(self.answer_kind, &self.prompt)
                    .map_err(|e| e.code())?;
                match (self.truth_source_type, &doc) {
                    (
                        TruthSourceType::PreparedSolution,
                        KeyTruthDocument::PreparedSolution {
                            r#move, key_reply, ..
                        },
                    ) => {
                        let mut line = vec![r#move.clone()];
                        if let Some(reply) = key_reply {
                            line.push(reply.clone());
                        }
                        ensure_legal_line(&self.position.root_fen, &line)?;
                    }
                    (TruthSourceType::AcceptSet, KeyTruthDocument::AcceptSet { members, .. }) => {
                        for m in members {
                            ensure_legal_line(
                                &self.position.root_fen,
                                std::slice::from_ref(&m.r#move),
                            )?;
                        }
                    }
                    (TruthSourceType::SoundMoves, KeyTruthDocument::SoundMoves { members, .. }) => {
                        for m in members {
                            ensure_legal_line(
                                &self.position.root_fen,
                                std::slice::from_ref(&m.r#move),
                            )?;
                        }
                    }
                    (
                        TruthSourceType::PreparedLine,
                        KeyTruthDocument::PreparedLine { steps, .. },
                    ) => {
                        let mut prefix = Vec::new();
                        for step in steps {
                            for mv in step.accepted.iter().chain(step.tempting.iter()) {
                                let mut line = prefix.clone();
                                line.push(mv.clone());
                                ensure_legal_line(&self.position.root_fen, &line)?;
                            }
                            if let Some(reply) = step.reply.as_deref() {
                                prefix.push(step.accepted[0].clone());
                                prefix.push(reply.to_owned());
                                ensure_legal_line(&self.position.root_fen, &prefix)?;
                            }
                        }
                    }
                    (
                        TruthSourceType::KeyedAnswer,
                        KeyTruthDocument::KeyedAnswer { answer, .. },
                    ) => {
                        if let SnapshotAnswer::PawnMove { r#move } = answer {
                            ensure_legal_line(
                                &self.position.root_fen,
                                std::slice::from_ref(r#move),
                            )?;
                        }
                    }
                    (
                        TruthSourceType::Repertoire,
                        KeyTruthDocument::Repertoire { expected_moves, .. },
                    ) => {
                        for mv in expected_moves {
                            ensure_legal_line(&self.position.root_fen, std::slice::from_ref(mv))?;
                        }
                    }
                    _ => {
                        return Err("INVALID_TRUTH_DOC");
                    }
                }
            }
            TruthSourceType::Rubric => {
                let Some(obj) = self.truth.as_object() else {
                    return Err("INVALID_TRUTH_DOC");
                };
                if obj.get("kind").and_then(Value::as_str) != Some("RUBRIC") {
                    return Err("INVALID_TRUTH_DOC");
                }
                if let Some(accepted) = obj.get("accepted").and_then(Value::as_array) {
                    for mv in accepted {
                        let uci = mv.as_str().ok_or("INVALID_TRUTH_DOC")?;
                        ensure_legal_line(&self.position.root_fen, &[uci.to_owned()])?;
                    }
                }
                if let Some(rubric_val) = obj.get("rubric") {
                    let parsed =
                        crate::grading::rubric::parse_rubric(rubric_val, &self.position.root_fen)
                            .map_err(|err| match err {
                            crate::grading::rubric::RubricError::IllegalAlternative => {
                                "ILLEGAL_RUBRIC_MOVE"
                            }
                            crate::grading::rubric::RubricError::InvalidShape
                            | crate::grading::rubric::RubricError::InvalidRubric(_)
                            | crate::grading::rubric::RubricError::InvalidPosition => {
                                "INVALID_RUBRIC"
                            }
                        })?;
                    if parsed.position_id != self.position.position_id {
                        return Err("RUBRIC_POSITION_MISMATCH");
                    }
                    let expected_side = match self.position.root_fen.split_whitespace().nth(1) {
                        Some("w") => chess2gm_contracts::rubric::TrainingSide::White,
                        Some("b") => chess2gm_contracts::rubric::TrainingSide::Black,
                        _ => return Err("INVALID_ROOT_FEN"),
                    };
                    if parsed.training_side != expected_side {
                        return Err("RUBRIC_SIDE_MISMATCH");
                    }
                } else if self.default_review_policy == ReviewPolicy::Staged {
                    return Err("MISSING_RUBRIC");
                }
            }
            TruthSourceType::Tablebase => {
                if !self.truth.is_object() {
                    return Err("INVALID_TRUTH_DOC");
                }
            }
        }

        for mv in &self.tempting_non_members {
            ensure_legal_line(&self.position.root_fen, std::slice::from_ref(mv))?;
        }

        if let Some(ref readings) = self.readings
            && let Some(ref ind) = readings.independent
        {
            match ind.route {
                IndependentRoute::PublishedAnnotation => {
                    if ind.citation.as_deref().is_none_or(|c| c.trim().is_empty()) {
                        return Err("MISSING_CITATION");
                    }
                }
                IndependentRoute::SecondReviewer => {
                    if ind.reviewer.as_deref().is_none_or(|r| r.trim().is_empty()) {
                        return Err("MISSING_REVIEWER");
                    }
                }
                IndependentRoute::SelfRekey => {
                    let (Some(d1), Some(d2)) =
                        (ind.initial_date.as_deref(), ind.rekey_date.as_deref())
                    else {
                        return Err("MISSING_SELF_REKEY_DATES");
                    };
                    parse_iso_date(d1)?;
                    parse_iso_date(d2)?;
                }
            }
        }

        Ok(())
    }

    pub fn validate_source(&self) -> Result<(), &'static str> {
        if self.source.source_id.trim().is_empty()
            || self.source.locator.trim().is_empty()
            || self.source.locator.encode_utf16().count() > 512
        {
            return Err("INVALID_EXERCISE_SOURCE");
        }
        if self.source.rights_tag == ItemRightsTag::Cleared
            && self
                .source
                .reference
                .as_deref()
                .is_none_or(|r| r.trim().is_empty())
        {
            return Err("CLEARED_REQUIRES_REFERENCE");
        }
        Ok(())
    }

    pub fn metadata(&self, version_number: u64) -> Result<ExerciseMetadata, &'static str> {
        let ver = SafeInt::try_from(version_number).map_err(|_| "INVALID_VERSION_NUMBER")?;
        Ok(ExerciseMetadata {
            item_id: self.item_id.clone(),
            version_number: ver,
            skill: self.skill,
            theme: self.theme.clone(),
            depth: self.depth,
            truth_source_type: self.truth_source_type,
            default_review_policy: self.default_review_policy,
            interaction: self.interaction,
            answer_kind: self.answer_kind,
            difficulty_band: self.difficulty_band,
            review_form: self.review_form,
            must_know: self.must_know,
            drill: self.drill,
            prompt: self.prompt.clone(),
        })
    }

    pub fn db_source(&self) -> ExerciseSource {
        ExerciseSource {
            source_id: self.source.source_id.clone(),
            rights_tag: self.source.rights_tag.to_db_rights(),
            locator: match &self.source.reference {
                Some(ref_str) if !ref_str.trim().is_empty() => {
                    format!("{} ({})", self.source.locator, ref_str.trim())
                }
                _ => self.source.locator.clone(),
            },
        }
    }

    pub fn position_kind(&self) -> &'static str {
        if self.truth_source_type == TruthSourceType::SoundMoves {
            crate::practice_mix::PositionKind::NoTactic.as_str()
        } else {
            crate::practice_mix::PositionKind::Standard.as_str()
        }
    }

    pub fn content_digest(&self) -> Result<String, &'static str> {
        let canonical = serde_json::to_string(self).map_err(|_| "INVALID_ITEM_JSON")?;
        Ok(sha256_hex(&canonical))
    }
}

pub async fn import_item_file(
    pool: &PgPool,
    file: &ItemDefinitionFile,
) -> Result<ImportOutcome, StorageError> {
    file.validate().map_err(StorageError::Invalid)?;
    let content_sha = file.content_digest().map_err(StorageError::Invalid)?;
    let db_source = file.db_source();
    let expected_pool_str = serde_json::to_value(file.pool)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .ok_or(StorageError::Invalid("INVALID_POOL"))?;

    let mut tx = pool.begin().await?;

    let existing_item = sqlx::query(
        "SELECT pool, owner_principal_id::text, access_tier, position_kind FROM c2gm.items WHERE item_id = $1 FOR UPDATE",
    )
    .bind(&file.item_id)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some(row) = existing_item {
        let current_pool: String = row.get("pool");
        let owner: Option<String> = row.get("owner_principal_id");
        let current_access: String = row.get("access_tier");
        let current_position_kind: String = row.get("position_kind");
        if current_pool != expected_pool_str {
            return Err(StorageError::Invalid("ITEM_POOL_IMMUTABLE"));
        }
        if owner.is_some() {
            // T-031-01: File importer never modifies private player items.
            return Err(StorageError::Invalid("IMPORT_REFUSED_PRIVATE_ITEM"));
        }
        if current_access != file.access.as_str() {
            return Err(StorageError::Invalid("ITEM_ACCESS_IMMUTABLE"));
        }
        if current_position_kind != file.position_kind() {
            return Err(StorageError::Invalid("ITEM_KIND_IMMUTABLE"));
        }
    } else {
        insert_item_with_kind(
            &mut tx,
            &ExerciseItem {
                item_id: file.item_id.clone(),
                pool: file.pool,
                owner_principal_id: None,
                source: db_source,
                access: file.access,
            },
            file.position_kind(),
        )
        .await?;
    }

    let pos_exists: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT root_fen, owner_principal_id::text FROM c2gm.positions WHERE position_id = $1",
    )
    .bind(&file.position.position_id)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((existing_fen, existing_owner)) = pos_exists {
        if existing_owner.is_some() || existing_fen != file.position.root_fen {
            return Err(StorageError::Invalid("POSITION_MISMATCH"));
        }
    } else {
        insert_position(
            &mut tx,
            &ExercisePosition {
                position_id: file.position.position_id.clone(),
                root_fen: file.position.root_fen.clone(),
                history: file.position.history.clone(),
                provenance: serde_json::json!({
                    "sourceId": file.source.source_id,
                    "rightsTag": file.source.rights_tag,
                }),
                rights: file.source.rights_tag.to_db_rights(),
                owner_principal_id: None,
            },
        )
        .await?;
    }

    let latest: Option<(String, i64, Option<String>)> = sqlx::query_as(
        "SELECT exercise_version_id::text, version_number, content_sha256::text
         FROM c2gm.exercise_versions
         WHERE item_id = $1
         ORDER BY version_number DESC
         LIMIT 1",
    )
    .bind(&file.item_id)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((latest_id, ver_num, Some(latest_digest))) = latest.clone()
        && latest_digest == content_sha
    {
        tx.commit().await?;
        return Ok(ImportOutcome::Unchanged {
            exercise_version_id: latest_id,
            version_number: ver_num,
            content_sha256: content_sha,
        });
    }

    let next_ver = latest.map(|(_, n, _)| n + 1).unwrap_or(1);
    let version_id = format!("{}-v{next_ver}", file.item_id);
    let meta = file
        .metadata(
            u64::try_from(next_ver).map_err(|_| StorageError::Invalid("INVALID_VERSION_NUMBER"))?,
        )
        .map_err(StorageError::Invalid)?;

    // T-031-01 & T-031-03: Importer always inserts as DRAFT; ONLY admit.rs may insert VALIDATED.
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
            exercise_version_id, position_id, rubric, status, item_id, version_number,
            skill, theme, depth, truth_source_type, default_review_policy, interaction,
            answer_kind, difficulty_band, review_form, must_know, drill, prompt, content_sha256
         )
         SELECT $1, $2, $3, 'DRAFT', m->>'itemId', (m->>'versionNumber')::bigint,
                m->>'skill', m->>'theme', m->>'depth', m->>'truthSourceType',
                m->>'defaultReviewPolicy', m->>'interaction', m->>'answerKind',
                (m->>'difficultyBand')::smallint, m->>'reviewForm', (m->>'mustKnow')::boolean,
                m->>'drill', m->'prompt', $5
         FROM (SELECT $4::jsonb AS m) metadata",
    )
    .bind(&version_id)
    .bind(&file.position.position_id)
    .bind(&file.truth)
    .bind(Json(&meta))
    .bind(&content_sha)
    .execute(&mut *tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.constraint() == Some("pool_position_disjoint") => {
            StorageError::Invalid("POOL_POSITION_CONFLICT")
        }
        _ => StorageError::Database(e),
    })?;

    tx.commit().await?;
    Ok(ImportOutcome::InsertedDraft {
        exercise_version_id: version_id,
        version_number: next_ver,
        content_sha256: content_sha,
    })
}

fn ensure_legal_line(root_fen: &str, moves: &[String]) -> Result<(), &'static str> {
    let replayed = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: moves.to_vec(),
    })
    .map_err(|_| "ILLEGAL_KEY_MOVE")?;
    if replayed.first_illegal_ply.is_some() {
        return Err("ILLEGAL_KEY_MOVE");
    }
    Ok(())
}

pub fn parse_iso_date(raw: &str) -> Result<time::Date, &'static str> {
    let format = time::format_description::parse_borrowed::<2>("[year]-[month]-[day]")
        .map_err(|_| "DATE_FMT")?;
    time::Date::parse(raw.trim(), &format).map_err(|_| "INVALID_DATE")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    fn valid_rubric_v2() -> Value {
        json!({
            "rubricId": "rubric-test-1",
            "version": "1",
            "positionId": "pos-rubric-1",
            "trainingSide": "w",
            "goal": "FIND_THE_WIN",
            "drawClaimPolicy": "OPTIMAL_CLAIM",
            "maxBasePoints": 3.0,
            "items": [
                {
                    "itemId": "main-idea",
                    "points": 3.0,
                    "required": true,
                    "alternatives": [
                        {
                            "moves": ["e2e4"],
                            "verificationDigest": "a".repeat(64),
                            "creditPoints": 1.0
                        }
                    ],
                    "requiredDefenses": [
                        {
                            "defenseId": "reply-e5",
                            "points": 2.0,
                            "alternatives": [
                                {
                                    "moves": ["e2e4", "e7e5"],
                                    "verificationDigest": "b".repeat(64)
                                }
                            ]
                        }
                    ],
                    "transpositionPolicy": "EXACT_HISTORY",
                    "applicability": "ASSESSED"
                }
            ],
            "source": {
                "sourceId": "c2gm-synthetic",
                "rights": "SYNTHETIC",
                "locator": "unit test fixture"
            }
        })
    }

    fn rubric_item_json_with_policy(truth: Value, policy: &str) -> String {
        json!({
            "itemId": "item-rubric-1",
            "pool": "TRAINING",
            "skill": "CALCULATION",
            "theme": "central-break",
            "depth": "DEEP_ANALYSIS",
            "truthSourceType": "RUBRIC",
            "defaultReviewPolicy": policy,
            "interaction": "SINGLE",
            "answerKind": "TREE",
            "difficultyBand": 3,
            "reviewForm": "EXACT_POSITION",
            "mustKnow": false,
            "drill": "FIND_THE_WIN",
            "position": {
                "positionId": "pos-rubric-1",
                "rootFen": START_FEN,
                "history": {
                    "startFen": START_FEN,
                    "moves": [],
                    "completeness": "COMPLETE"
                }
            },
            "prompt": {
                "question": "Find the strongest continuation.",
                "closedAnswer": null,
                "reasons": [],
                "freeTextReason": false
            },
            "truth": truth,
            "explanation": "Central control keeps the initiative.",
            "source": {
                "sourceId": "c2gm-synthetic",
                "rightsTag": "OWN",
                "locator": "unit test"
            }
        })
        .to_string()
    }

    fn rubric_item_json(truth: Value) -> String {
        rubric_item_json_with_policy(truth, "STAGED")
    }

    #[test]
    fn rubric_item_validates_embedded_rubric_v2_and_move_legality() {
        // Without embedded rubric: rejected under STAGED, allowed under DEFERRED.
        let without_rubric_staged =
            rubric_item_json_with_policy(json!({ "kind": "RUBRIC" }), "STAGED");
        assert_eq!(
            ItemDefinitionFile::parse_json_str(&without_rubric_staged).unwrap_err(),
            "MISSING_RUBRIC"
        );
        let without_rubric_deferred =
            rubric_item_json_with_policy(json!({ "kind": "RUBRIC" }), "DEFERRED");
        assert!(ItemDefinitionFile::parse_json_str(&without_rubric_deferred).is_ok());

        // Valid RubricV2: allowed.
        let with_valid = rubric_item_json(json!({
            "kind": "RUBRIC",
            "rubric": valid_rubric_v2()
        }));
        assert!(ItemDefinitionFile::parse_json_str(&with_valid).is_ok());

        // Mismatched positionId: rejected as RUBRIC_POSITION_MISMATCH.
        let mut bad_pos = valid_rubric_v2();
        bad_pos["positionId"] = json!("pos-other");
        assert_eq!(
            ItemDefinitionFile::parse_json_str(&rubric_item_json(json!({
                "kind": "RUBRIC",
                "rubric": bad_pos
            })))
            .unwrap_err(),
            "RUBRIC_POSITION_MISMATCH"
        );

        // Mismatched trainingSide: rejected as RUBRIC_SIDE_MISMATCH.
        let mut bad_side = valid_rubric_v2();
        bad_side["trainingSide"] = json!("b");
        assert_eq!(
            ItemDefinitionFile::parse_json_str(&rubric_item_json(json!({
                "kind": "RUBRIC",
                "rubric": bad_side
            })))
            .unwrap_err(),
            "RUBRIC_SIDE_MISMATCH"
        );

        // Null rubric field: rejected as INVALID_RUBRIC.
        let with_null = rubric_item_json(json!({
            "kind": "RUBRIC",
            "rubric": Value::Null
        }));
        assert_eq!(
            ItemDefinitionFile::parse_json_str(&with_null).unwrap_err(),
            "INVALID_RUBRIC"
        );

        // Malformed RubricV2 bounds (empty items): rejected as INVALID_RUBRIC.
        let mut bad_bounds = valid_rubric_v2();
        bad_bounds["items"] = json!([]);
        assert_eq!(
            ItemDefinitionFile::parse_json_str(&rubric_item_json(json!({
                "kind": "RUBRIC",
                "rubric": bad_bounds
            })))
            .unwrap_err(),
            "INVALID_RUBRIC"
        );

        // Illegal move in rubric alternative: rejected as ILLEGAL_RUBRIC_MOVE.
        let mut illegal_alt = valid_rubric_v2();
        illegal_alt["items"][0]["alternatives"][0]["moves"] = json!(["a1h8"]);
        assert_eq!(
            ItemDefinitionFile::parse_json_str(&rubric_item_json(json!({
                "kind": "RUBRIC",
                "rubric": illegal_alt
            })))
            .unwrap_err(),
            "ILLEGAL_RUBRIC_MOVE"
        );

        // Illegal move in required defense: rejected as ILLEGAL_RUBRIC_MOVE.
        let mut illegal_def = valid_rubric_v2();
        illegal_def["items"][0]["requiredDefenses"][0]["alternatives"][0]["moves"] =
            json!(["e2e4", "e7e1"]);
        assert_eq!(
            ItemDefinitionFile::parse_json_str(&rubric_item_json(json!({
                "kind": "RUBRIC",
                "rubric": illegal_def
            })))
            .unwrap_err(),
            "ILLEGAL_RUBRIC_MOVE"
        );
    }

    #[test]
    fn prepared_line_enforces_presentation_and_interaction_limits() {
        let base = || {
            json!({
                "itemId": "item-line-limits",
                "pool": "TRAINING",
                "skill": "OPENING",
                "theme": "central-opening",
                "depth": "DECISION",
                "truthSourceType": "PREPARED_LINE",
                "defaultReviewPolicy": "IMMEDIATE",
                "interaction": "SINGLE",
                "answerKind": "MOVE_SEQUENCE",
                "difficultyBand": 3,
                "reviewForm": "EXACT_POSITION",
                "mustKnow": false,
                "drill": "NEXT_MOVE",
                "position": {
                    "positionId": "pos-line-limits",
                    "rootFen": START_FEN,
                    "history": {
                        "startFen": START_FEN,
                        "moves": [],
                        "completeness": "COMPLETE"
                    }
                },
                "prompt": {
                    "question": null,
                    "closedAnswer": null,
                    "reasons": [],
                    "freeTextReason": false
                },
                "truth": {
                    "kind": "PREPARED_LINE",
                    "steps": [
                        { "accepted": ["e2e4"], "tempting": [], "reply": "e7e5" },
                        { "accepted": ["g1f3"], "tempting": [], "reply": null }
                    ],
                    "verification": {
                        "verificationId": "kv-line-limits",
                        "manifestSha256": "a".repeat(64),
                        "depth": 18,
                        "marginCp": null,
                        "readings": []
                    },
                    "explanation": "Play e4 then Nf3."
                },
                "explanation": "Play e4 then Nf3.",
                "source": {
                    "sourceId": "c2gm-synthetic",
                    "rightsTag": "OWN",
                    "locator": "unit test"
                }
            })
        };
        assert!(ItemDefinitionFile::parse_json_str(&base().to_string()).is_ok());

        for mutate in [
            |v: &mut Value| v["interaction"] = json!("PLAY_OUT"),
            |v: &mut Value| v["defaultReviewPolicy"] = json!("DEFERRED"),
            |v: &mut Value| v["defaultReviewPolicy"] = json!("STAGED"),
            |v: &mut Value| v["drill"] = json!("FIND_THE_WIN"),
            |v: &mut Value| v["answerKind"] = json!("ONE_PLY"),
            |v: &mut Value| v["prompt"]["question"] = json!("Find the line"),
            |v: &mut Value| {
                v["answerKind"] = json!("CLOSED_ANSWER");
                v["prompt"]["closedAnswer"] = json!({ "type": "BAND", "options": [] });
            },
            |v: &mut Value| {
                v["prompt"]["reasons"] = json!([{ "id": "r1", "text": "Because" }]);
            },
            |v: &mut Value| v["prompt"]["freeTextReason"] = json!(true),
        ] {
            let mut item = base();
            mutate(&mut item);
            assert_eq!(
                ItemDefinitionFile::parse_json_str(&item.to_string()).unwrap_err(),
                "INVALID_PREPARED_LINE_EXERCISE",
                "{item}"
            );
        }

        let mut closed_mismatch = base();
        closed_mismatch["prompt"]["closedAnswer"] = json!({ "type": "BAND", "options": [] });
        assert_eq!(
            ItemDefinitionFile::parse_json_str(&closed_mismatch.to_string()).unwrap_err(),
            "INVALID_EXERCISE_METADATA"
        );
    }
}
