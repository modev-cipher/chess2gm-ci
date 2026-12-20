use crate::{
    grading::key::KeyTruthDocument,
    identity::sha256_hex,
    storage::{
        StorageError,
        exercises::{ExerciseItem, ExercisePosition, insert_item, insert_position},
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
            | TruthSourceType::KeyedAnswer
            | TruthSourceType::Repertoire => {
                let doc: KeyTruthDocument =
                    serde_json::from_value(self.truth.clone()).map_err(|_| "INVALID_TRUTH_DOC")?;
                doc.validate_for_exercise(self.answer_kind, &self.prompt)
                    .map_err(|e| e.code())?;
                match &doc {
                    KeyTruthDocument::PreparedSolution {
                        r#move, key_reply, ..
                    } => {
                        let mut line = vec![r#move.clone()];
                        if let Some(reply) = key_reply {
                            line.push(reply.clone());
                        }
                        ensure_legal_line(&self.position.root_fen, &line)?;
                    }
                    KeyTruthDocument::AcceptSet { members, .. } => {
                        for m in members {
                            ensure_legal_line(
                                &self.position.root_fen,
                                std::slice::from_ref(&m.r#move),
                            )?;
                        }
                    }
                    KeyTruthDocument::KeyedAnswer { answer, .. } => {
                        if let SnapshotAnswer::PawnMove { r#move } = answer {
                            ensure_legal_line(
                                &self.position.root_fen,
                                std::slice::from_ref(r#move),
                            )?;
                        }
                    }
                    KeyTruthDocument::Repertoire { expected_moves, .. } => {
                        for mv in expected_moves {
                            ensure_legal_line(&self.position.root_fen, std::slice::from_ref(mv))?;
                        }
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
        "SELECT pool, owner_principal_id::text FROM c2gm.items WHERE item_id = $1 FOR UPDATE",
    )
    .bind(&file.item_id)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some(row) = existing_item {
        let current_pool: String = row.get("pool");
        let owner: Option<String> = row.get("owner_principal_id");
        if current_pool != expected_pool_str {
            return Err(StorageError::Invalid("ITEM_POOL_IMMUTABLE"));
        }
        if owner.is_some() {
            // T-031-01: File importer never modifies private player items.
            return Err(StorageError::Invalid("IMPORT_REFUSED_PRIVATE_ITEM"));
        }
    } else {
        insert_item(
            &mut tx,
            &ExerciseItem {
                item_id: file.item_id.clone(),
                pool: file.pool,
                owner_principal_id: None,
                source: db_source,
            },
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
