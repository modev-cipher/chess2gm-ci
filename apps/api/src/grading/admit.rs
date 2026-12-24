//! Single admission gate (`T-031-03`): ONLY this module inserts `VALIDATED` exercise versions.
use crate::{
    grading::{
        item_file::{IndependentRoute, ItemDefinitionFile, parse_iso_date},
        verify::policy_for_truth_type,
    },
    identity::sha256_hex,
    settings,
    storage::StorageError,
};
use chess2gm_contracts::exercise::TruthSourceType;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row, types::Json};

#[derive(Debug, Clone)]
pub struct AdmissionCandidate<'a> {
    pub item: &'a ItemDefinitionFile,
    pub target_version_id: &'a str,
    pub caller_principal_id: Option<&'a str>,
    pub repertoire_digest: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AdmissionOutcome {
    pub exercise_version_id: String,
    pub version_number: i64,
    pub status: &'static str,
    pub admission_route: Option<&'static str>,
    pub verification_sha256: Option<String>,
    pub reason: Option<&'static str>,
}

/// Inserts a new immutable version (`VALIDATED` only when strict agreement & evidence rules pass,
/// otherwise `DRAFT` so it can remain lesson-only yielding `NOT_ASSESSED`).
pub async fn admit(
    tx: &mut PgConnection,
    candidate: AdmissionCandidate<'_>,
) -> Result<AdmissionOutcome, StorageError> {
    if candidate.item.truth_source_type == TruthSourceType::PreparedLine {
        return Err(StorageError::Invalid("LINE_PLAY_UNAVAILABLE"));
    }
    candidate.item.validate().map_err(StorageError::Invalid)?;

    let spec = settings::current(&mut *tx)
        .await
        .ok()
        .and_then(|v| serde_json::from_value::<settings::SettingsSpec>(v.settings).ok())
        .unwrap_or_default();

    let item_row = sqlx::query(
        "SELECT owner_principal_id::text, position_kind FROM c2gm.items WHERE item_id = $1 FOR UPDATE",
    )
    .bind(&candidate.item.item_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(StorageError::NotFound)?;
    if item_row.get::<String, _>("position_kind") != candidate.item.position_kind() {
        return Err(StorageError::Invalid("ITEM_KIND_IMMUTABLE"));
    }
    let item_owner: Option<String> = item_row.get("owner_principal_id");

    let max_ver: i64 = sqlx::query_scalar(
        "SELECT COALESCE(max(version_number), 0) FROM c2gm.exercise_versions WHERE item_id = $1",
    )
    .bind(&candidate.item.item_id)
    .fetch_one(&mut *tx)
    .await?;
    let next_ver = max_ver + 1;

    let (qualified, route, ver_sha, reason): (
        bool,
        Option<&'static str>,
        Option<String>,
        Option<&'static str>,
    ) = match candidate.item.truth_source_type {
        TruthSourceType::PreparedLine => {
            return Err(StorageError::Invalid("LINE_PLAY_UNAVAILABLE"));
        }
        TruthSourceType::SoundMoves => {
            let pass_sha = latest_passing_verification_sha(&mut *tx, candidate.item).await?;
            if let Some(sha) = pass_sha {
                (true, Some("ENGINE_TOLERANCE"), Some(sha), None)
            } else {
                (false, None, None, Some("MISSING_PASSING_VERIFICATION"))
            }
        }
        TruthSourceType::Repertoire => {
            // T-031-03: REPERTOIRE requires private item owned by caller + non-empty repertoire digest.
            let Some(caller) = candidate.caller_principal_id else {
                return Err(StorageError::Forbidden);
            };
            if item_owner.as_deref() != Some(caller) {
                return Err(StorageError::Forbidden);
            }
            let Some(digest) = candidate.repertoire_digest else {
                return Err(StorageError::Invalid("MISSING_REPERTOIRE_DIGEST"));
            };
            if digest.len() != 64
                || !digest
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            {
                return Err(StorageError::Invalid("INVALID_REPERTOIRE_DIGEST"));
            }
            (
                true,
                Some("REPERTOIRE_OWNER"),
                Some(digest.to_owned()),
                None,
            )
        }
        TruthSourceType::PreparedSolution | TruthSourceType::Tablebase => {
            let pass_sha = latest_passing_verification_sha(&mut *tx, candidate.item).await?;
            if let Some(sha) = pass_sha {
                let r = if candidate.item.truth_source_type == TruthSourceType::PreparedSolution {
                    "ENGINE_ONLY"
                } else {
                    "TABLEBASE_ONLY"
                };
                (true, Some(r), Some(sha), None)
            } else {
                (false, None, None, Some("MISSING_PASSING_VERIFICATION"))
            }
        }
        TruthSourceType::Rubric | TruthSourceType::AcceptSet | TruthSourceType::KeyedAnswer => {
            let pass_sha = latest_passing_verification_sha(&mut *tx, candidate.item).await?;

            match (pass_sha, &candidate.item.readings) {
                (None, _) => (false, None, None, Some("MISSING_PASSING_VERIFICATION")),
                (Some(_), None) => (false, None, None, Some("MISSING_INDEPENDENT_READING")),
                (Some(_), Some(readings)) if readings.independent.is_none() => {
                    (false, None, None, Some("MISSING_INDEPENDENT_READING"))
                }
                (Some(ver_sha), Some(readings)) => {
                    let ind = readings.independent.as_ref().expect("checked");
                    if ind.route == IndependentRoute::SelfRekey {
                        let d1 = parse_iso_date(ind.initial_date.as_deref().unwrap_or_default())
                            .map_err(StorageError::Invalid)?;
                        let d2 = parse_iso_date(ind.rekey_date.as_deref().unwrap_or_default())
                            .map_err(StorageError::Invalid)?;
                        let gap_days = (d2 - d1).whole_days();
                        if gap_days < i64::from(spec.auth.self_rekey_min_days) {
                            return Err(StorageError::Invalid("EARLY_SELF_REKEY"));
                        }
                    }
                    if ind.key != readings.author_key {
                        // Disagreement leaves version DRAFT (`NOT_ASSESSED`), never silently overrides!
                        (false, None, None, Some("READING_DISAGREEMENT"))
                    } else {
                        let route_name = match ind.route {
                            IndependentRoute::PublishedAnnotation => "PUBLISHED_ANNOTATION",
                            IndependentRoute::SecondReviewer => "SECOND_REVIEWER",
                            IndependentRoute::SelfRekey => "SELF_REKEY",
                        };
                        (true, Some(route_name), Some(ver_sha), None)
                    }
                }
            }
        }
    };

    let status = if qualified { "VALIDATED" } else { "DRAFT" };
    let content_sha = candidate
        .item
        .content_digest()
        .map_err(StorageError::Invalid)?;
    let meta = candidate
        .item
        .metadata(u64::try_from(next_ver).map_err(|_| StorageError::Invalid("INVALID_VERSION"))?)
        .map_err(StorageError::Invalid)?;

    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
            exercise_version_id, position_id, rubric, status, verification_sha256,
            item_id, version_number, skill, theme, depth, truth_source_type,
            default_review_policy, interaction, answer_kind, difficulty_band,
            review_form, must_know, drill, prompt, content_sha256, admission_route
         )
         SELECT $1, $2, $3, $4, $5,
                m->>'itemId', (m->>'versionNumber')::bigint,
                m->>'skill', m->>'theme', m->>'depth', m->>'truthSourceType',
                m->>'defaultReviewPolicy', m->>'interaction', m->>'answerKind',
                (m->>'difficultyBand')::smallint, m->>'reviewForm', (m->>'mustKnow')::boolean,
                m->>'drill', m->'prompt', $7, $8
         FROM (SELECT $6::jsonb AS m) metadata",
    )
    .bind(candidate.target_version_id)
    .bind(&candidate.item.position.position_id)
    .bind(&candidate.item.truth)
    .bind(status)
    .bind(&ver_sha)
    .bind(Json(&meta))
    .bind(&content_sha)
    .bind(route)
    .execute(&mut *tx)
    .await?;

    Ok(AdmissionOutcome {
        exercise_version_id: candidate.target_version_id.to_owned(),
        version_number: next_ver,
        status,
        admission_route: route,
        verification_sha256: ver_sha,
        reason,
    })
}

async fn latest_passing_verification_sha(
    tx: &mut PgConnection,
    item: &crate::grading::item_file::ItemDefinitionFile,
) -> Result<Option<String>, StorageError> {
    let meta = item.metadata(1).map_err(StorageError::Invalid)?;
    let policy = policy_for_truth_type(item.truth_source_type);
    let row = sqlx::query(
        "SELECT kv.verification_id::text, kv.manifest_sha256::text, kv.details
         FROM c2gm.key_verifications kv
         JOIN c2gm.exercise_versions ev USING(exercise_version_id)
         WHERE ev.item_id = $1
           AND ev.position_id = $2
           AND ev.truth_source_type = ($3::jsonb)->>'truthSourceType'
           AND ev.answer_kind = ($3::jsonb)->>'answerKind'
           AND ev.interaction = ($3::jsonb)->>'interaction'
           AND ev.rubric = $4::jsonb
           AND kv.policy = $5
           AND kv.result = 'PASS'
         ORDER BY kv.created_at DESC
         LIMIT 1",
    )
    .bind(&item.item_id)
    .bind(&item.position.position_id)
    .bind(Json(&meta))
    .bind(&item.truth)
    .bind(policy)
    .fetch_optional(&mut *tx)
    .await?;

    Ok(row.map(|r| {
        let vid: String = r.get("verification_id");
        let msha: String = r.get("manifest_sha256");
        let details: Value = r.get("details");
        sha256_hex(&json!({"v": vid, "m": msha, "d": details}).to_string())
    }))
}
