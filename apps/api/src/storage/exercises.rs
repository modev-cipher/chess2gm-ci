use chess2gm_contracts::{
    HistoryReplayRequest, PositionHistory,
    exercise::{ExerciseMetadata, ExercisePool, ExerciseRights, ExerciseSource, TruthSourceType},
};
use chess2gm_domain::{position_key, replay_with_history};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, types::Json};

use super::StorageError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ItemAccess {
    #[default]
    Free,
    Pro,
}

impl ItemAccess {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Free => "FREE",
            Self::Pro => "PRO",
        }
    }

    pub const fn is_free(&self) -> bool {
        matches!(self, Self::Free)
    }
}

pub fn validate_item_access(
    pool: ExercisePool,
    owner_principal_id: Option<&str>,
    source_id: &str,
    access: ItemAccess,
) -> Result<(), &'static str> {
    if access == ItemAccess::Pro && pool == ExercisePool::Benchmark {
        return Err("PRO_BENCHMARK_FORBIDDEN");
    }
    if access == ItemAccess::Pro && owner_principal_id.is_some() {
        return Err("PRO_PRIVATE_ITEM_FORBIDDEN");
    }
    let source = source_id.trim().to_ascii_lowercase();
    if owner_principal_id.is_none()
        && (source.starts_with("book-") || source.starts_with("gm-"))
        && (access != ItemAccess::Pro || pool != ExercisePool::Training)
    {
        return Err("SOURCE_REQUIRES_PRO_TRAINING");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExerciseItem {
    pub item_id: String,
    pub pool: ExercisePool,
    pub owner_principal_id: Option<String>,
    pub source: ExerciseSource,
    #[serde(default, skip_serializing_if = "ItemAccess::is_free")]
    pub access: ItemAccess,
}

pub struct ExercisePosition {
    pub position_id: String,
    pub root_fen: String,
    pub history: PositionHistory,
    pub provenance: Value,
    pub rights: ExerciseRights,
    pub owner_principal_id: Option<String>,
}

pub struct ExerciseVersionDraft {
    pub exercise_version_id: String,
    pub position_id: String,
    pub metadata: ExerciseMetadata,
    pub truth: Value,
}

pub struct StoredExerciseVersion {
    pub exercise_version_id: String,
    pub position_id: String,
    pub position_key: Option<String>,
    pub status: String,
    pub truth_source_type: TruthSourceType,
    pub truth: Value,
    pub metadata: Option<ExerciseMetadata>,
    pub item: Option<ExerciseItem>,
}

pub async fn insert_item(
    connection: &mut PgConnection,
    item: &ExerciseItem,
) -> Result<(), StorageError> {
    insert_item_with_kind(connection, item, "STANDARD").await
}

pub async fn insert_item_with_kind(
    connection: &mut PgConnection,
    item: &ExerciseItem,
    position_kind: &str,
) -> Result<(), StorageError> {
    item.source.validate().map_err(StorageError::Invalid)?;
    validate_item_access(
        item.pool,
        item.owner_principal_id.as_deref(),
        &item.source.source_id,
        item.access,
    )
    .map_err(StorageError::Invalid)?;
    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag,access_tier,position_kind)
         VALUES($1,($2::jsonb)#>>'{}',$3,$4,($4::jsonb)->>'rightsTag',$5,$6)",
    )
    .bind(&item.item_id)
    .bind(Json(item.pool))
    .bind(&item.owner_principal_id)
    .bind(Json(&item.source))
    .bind(item.access.as_str())
    .bind(position_kind)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn insert_position(
    connection: &mut PgConnection,
    position: &ExercisePosition,
) -> Result<String, StorageError> {
    let key = position_key(&position.root_fen)
        .map_err(|_| StorageError::Invalid("INVALID_EXERCISE_POSITION"))?;
    replay_with_history(&HistoryReplayRequest {
        root_fen: position.root_fen.clone(),
        history: position.history.clone(),
        moves: Vec::new(),
    })
    .map_err(|_| StorageError::Invalid("INVALID_POSITION_HISTORY"))?;
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,
             owner_principal_id,position_key)
         VALUES($1,$2,$3,$4,($5::jsonb)#>>'{}',$6,$7)",
    )
    .bind(&position.position_id)
    .bind(&position.root_fen)
    .bind(Json(&position.history))
    .bind(&position.provenance)
    .bind(Json(position.rights))
    .bind(&position.owner_principal_id)
    .bind(&key)
    .execute(connection)
    .await?;
    Ok(key)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentExerciseVersion {
    pub exercise_version_id: String,
    pub position_id: String,
    pub item_id: String,
    pub version_number: i64,
    pub status: String,
    pub verification_sha256: Option<String>,
}

pub async fn insert_exercise_version(
    connection: &mut PgConnection,
    version: &ExerciseVersionDraft,
) -> Result<(), StorageError> {
    version.metadata.validate().map_err(StorageError::Invalid)?;
    let kind = serde_json::to_value(version.metadata.truth_source_type)
        .map_err(|_| StorageError::Invalid("INVALID_EXERCISE_TRUTH"))?;
    if !version.truth.is_object() || version.truth["kind"] != kind {
        return Err(StorageError::Invalid("INVALID_EXERCISE_TRUTH"));
    }
    let mut tx = sqlx::Connection::begin(connection).await?;
    sqlx::query("SELECT 1 FROM c2gm.items WHERE item_id=$1 FOR UPDATE")
        .bind(&version.metadata.item_id)
        .fetch_optional(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
            exercise_version_id,position_id,rubric,status,item_id,version_number,skill,theme,depth,
            truth_source_type,default_review_policy,interaction,answer_kind,difficulty_band,
            review_form,must_know,drill,prompt
         )
         SELECT $1,$2,$3,'DRAFT',m->>'itemId',(m->>'versionNumber')::bigint,
                m->>'skill',m->>'theme',m->>'depth',m->>'truthSourceType',m->>'defaultReviewPolicy',
                m->>'interaction',m->>'answerKind',(m->>'difficultyBand')::smallint,m->>'reviewForm',
                (m->>'mustKnow')::boolean,m->>'drill',m->'prompt'
         FROM (SELECT $4::jsonb AS m) metadata",
    )
    .bind(&version.exercise_version_id)
    .bind(&version.position_id)
    .bind(&version.truth)
    .bind(Json(&version.metadata))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn current_version(
    connection: &mut PgConnection,
    item_id: &str,
) -> Result<Option<CurrentExerciseVersion>, StorageError> {
    let row: Option<(String, String, String, i64, String, Option<String>)> = sqlx::query_as(
        "SELECT exercise_version_id,position_id,item_id,version_number,status,verification_sha256
         FROM c2gm.current_exercise_versions
         WHERE item_id=$1",
    )
    .bind(item_id)
    .fetch_optional(connection)
    .await?;
    Ok(row.map(
        |(
            exercise_version_id,
            position_id,
            item_id,
            version_number,
            status,
            verification_sha256,
        )| CurrentExerciseVersion {
            exercise_version_id,
            position_id,
            item_id,
            version_number,
            status,
            verification_sha256,
        },
    ))
}

#[derive(sqlx::FromRow)]
struct ExerciseRow {
    exercise_version_id: String,
    position_id: String,
    position_key: Option<String>,
    status: String,
    truth_source_type: Json<TruthSourceType>,
    truth: Value,
    metadata: Option<Json<ExerciseMetadata>>,
    item: Option<Json<ExerciseItem>>,
}

pub async fn exercise_version(
    pool: &PgPool,
    viewer: &str,
    version_id: &str,
) -> Result<Option<StoredExerciseVersion>, StorageError> {
    let row: Option<ExerciseRow> = sqlx::query_as(
        "SELECT e.exercise_version_id::text,e.position_id::text,p.position_key,e.status,
                to_jsonb(COALESCE(e.truth_source_type,'RUBRIC')) AS truth_source_type,e.rubric AS truth,
                CASE WHEN e.item_id IS NOT NULL THEN jsonb_build_object(
                    'itemId',e.item_id,'versionNumber',e.version_number,'skill',e.skill,'theme',e.theme,
                    'depth',e.depth,'truthSourceType',e.truth_source_type,'defaultReviewPolicy',e.default_review_policy,
                    'interaction',e.interaction,'answerKind',e.answer_kind,'difficultyBand',e.difficulty_band,
                    'reviewForm',e.review_form,'mustKnow',e.must_know,'drill',e.drill,'prompt',e.prompt
                ) END AS metadata,
                CASE WHEN i.item_id IS NOT NULL THEN jsonb_build_object(
                    'itemId',i.item_id,'pool',i.pool,'ownerPrincipalId',i.owner_principal_id,
                    'source',i.source,'access',i.access_tier
                ) END AS item
         FROM c2gm.exercise_versions e JOIN c2gm.positions p USING(position_id)
         LEFT JOIN c2gm.items i USING(item_id)
         WHERE e.exercise_version_id=$2
           AND (p.owner_principal_id IS NULL OR p.owner_principal_id IN (SELECT c2gm.principal_scope($1)))
           AND (i.owner_principal_id IS NULL OR i.owner_principal_id IN (SELECT c2gm.principal_scope($1)))",
    )
    .bind(viewer)
    .bind(version_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| StoredExerciseVersion {
        exercise_version_id: row.exercise_version_id,
        position_id: row.position_id,
        position_key: row.position_key,
        status: row.status,
        truth_source_type: row.truth_source_type.0,
        truth: row.truth,
        metadata: row.metadata.map(|metadata| metadata.0),
        item: row.item.map(|item| item.0),
    }))
}
