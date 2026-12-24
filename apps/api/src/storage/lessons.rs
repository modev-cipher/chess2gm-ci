use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};

use chess2gm_contracts::{exercise::ExerciseRights, views::RunPurpose};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    activity::{self, ActivityEventInput, ActivityKind},
    identity::sha256_hex,
    lessons::{LessonBoardSpec, LessonFile, LessonSectionSpec},
    settings,
    storage::{
        StorageError,
        commands::{StartRun, command_digest, create_run, with_entitled_receipt},
        exposures::{ExposureSource, ShownBoard, record_shown},
        lock_active_principal,
    },
};

const MAX_LESSON_FILE_BYTES: u64 = 1_048_576;
const MAX_LESSON_BATCH_FILES: usize = 256;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedLessonReport {
    pub created: bool,
    pub lesson_id: String,
    pub lesson_version_id: String,
    pub version_number: i64,
    pub theme: String,
    pub status: String,
    pub teaching_positions: usize,
    pub practice_items: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonPracticeItemView {
    pub ordinal: i32,
    pub exercise_version_id: String,
    pub label: Option<String>,
    pub position_id: String,
    pub drill: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonView {
    pub lesson_id: String,
    pub lesson_version_id: String,
    pub version_number: i64,
    pub theme: String,
    pub skill: String,
    pub title: String,
    pub sections: Vec<LessonSectionSpec>,
    pub boards: Vec<LessonBoardSpec>,
    pub practice_items: Vec<LessonPracticeItemView>,
    pub exposures_recorded: u64,
}

fn enum_label<T: Serialize>(value: &T, err: &'static str) -> Result<String, StorageError> {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .ok_or(StorageError::Invalid(err))
}

fn classify_lesson_db_error(err: sqlx::Error) -> StorageError {
    if let Some(db) = err.as_database_error()
        && db.code().as_deref() == Some("23514")
    {
        return match db.constraint() {
            Some("pool_position_disjoint") => StorageError::Invalid("POOL_POSITION_DISJOINT"),
            Some("lesson_item_pool_valid") => StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM"),
            _ => StorageError::Invalid("INVALID_LESSON"),
        };
    }
    if let Some(db) = err.as_database_error()
        && db.code().as_deref() == Some("23505")
    {
        return StorageError::Conflict;
    }
    StorageError::Database(err)
}

/// Imports a validated `LessonFile` idempotently, creating a new version when content changes.
pub async fn import_lesson_file(
    pool: &PgPool,
    lesson: &LessonFile,
) -> Result<ImportedLessonReport, StorageError> {
    lesson.validate().map_err(StorageError::Invalid)?;
    let base_digest = lesson.content_digest().map_err(StorageError::Invalid)?;
    let skill_str = enum_label(&lesson.skill, "INVALID_LESSON")?;
    let rights_str = enum_label(&lesson.rights_tag, "INVALID_LESSON")?;
    let version_status = if lesson.rights_tag == ExerciseRights::Pending {
        "DRAFT"
    } else {
        "PUBLISHED"
    };
    let content_val =
        serde_json::to_value(lesson).map_err(|_| StorageError::Invalid("INVALID_LESSON_JSON"))?;
    let teaching_keys = lesson
        .teaching_position_keys()
        .map_err(StorageError::Invalid)?;
    let unique_teaching: BTreeSet<(i32, String)> = teaching_keys.into_iter().collect();

    let mut tx = pool.begin().await?;

    // Resolve all practice items first inside the transaction so version bumps fold into
    // content_sha256 and failed resolutions leave c2gm.lessons untouched.
    let mut resolved_items: Vec<(i32, String, String)> =
        Vec::with_capacity(lesson.practice_items.len());
    let mut seen_ev_ids: HashSet<String> = HashSet::with_capacity(lesson.practice_items.len());
    for spec in &lesson.practice_items {
        let (ev_id, pos_key) = match (spec.item_id.as_deref(), spec.exercise_version_id.as_deref())
        {
            (Some(item_id), None) => {
                let locked: Option<String> = sqlx::query_scalar(
                    "SELECT item_id::text
                     FROM c2gm.items
                     WHERE item_id = $1
                       AND pool = 'TRAINING'
                       AND owner_principal_id IS NULL
                       AND access_tier = 'FREE'
                     FOR SHARE",
                )
                .bind(item_id)
                .fetch_optional(&mut *tx)
                .await?;
                if locked.is_none() {
                    return Err(StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM"));
                }
                let row: Option<(String, String)> = sqlx::query_as(
                    "SELECT cv.exercise_version_id::text, p.position_key
                     FROM c2gm.current_exercise_versions cv
                     JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
                     JOIN c2gm.positions p ON p.position_id = ev.position_id
                     WHERE cv.item_id = $1
                       AND cv.status = 'VALIDATED'",
                )
                .bind(item_id)
                .fetch_optional(&mut *tx)
                .await?;
                row.ok_or(StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM"))?
            }
            (None, Some(exercise_version_id)) => {
                let pos_key: Option<String> = sqlx::query_scalar(
                    "SELECT p.position_key
                     FROM c2gm.exercise_versions ev
                     JOIN c2gm.positions p USING(position_id)
                     JOIN c2gm.items i ON i.item_id = ev.item_id
                     WHERE ev.exercise_version_id = $1
                       AND i.access_tier = 'FREE'",
                )
                .bind(exercise_version_id)
                .fetch_optional(&mut *tx)
                .await?;
                let pos_key =
                    pos_key.ok_or(StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM"))?;
                (exercise_version_id.to_owned(), pos_key)
            }
            _ => return Err(StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM")),
        };
        if !seen_ev_ids.insert(ev_id.clone()) {
            return Err(StorageError::Invalid("DUPLICATE_LESSON_PRACTICE_ITEM"));
        }
        resolved_items.push((spec.ordinal, ev_id, pos_key));
    }

    let mut ordered_pairs: Vec<(i32, &str)> = resolved_items
        .iter()
        .map(|(ordinal, ev_id, _)| (*ordinal, ev_id.as_str()))
        .collect();
    ordered_pairs.sort_by_key(|(ordinal, _)| *ordinal);
    let has_item_id = lesson.practice_items.iter().any(|p| p.item_id.is_some());
    let content_sha256 = if !has_item_id || ordered_pairs.is_empty() {
        base_digest
    } else {
        let pairs_json = serde_json::to_string(&ordered_pairs)
            .map_err(|_| StorageError::Invalid("INVALID_LESSON_JSON"))?;
        sha256_hex(&format!("{base_digest}\n{pairs_json}"))
    };

    let existing_lesson: Option<(String, String)> = sqlx::query_as(
        "SELECT theme::text, skill FROM c2gm.lessons WHERE lesson_id = $1 FOR UPDATE",
    )
    .bind(&lesson.lesson_id)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((existing_theme, existing_skill)) = existing_lesson {
        if existing_theme != lesson.theme || existing_skill != skill_str {
            return Err(StorageError::Conflict);
        }
        sqlx::query("UPDATE c2gm.lessons SET title = $2, rights_tag = $3 WHERE lesson_id = $1")
            .bind(&lesson.lesson_id)
            .bind(&lesson.title)
            .bind(&rights_str)
            .execute(&mut *tx)
            .await
            .map_err(classify_lesson_db_error)?;
    } else {
        sqlx::query(
            "INSERT INTO c2gm.lessons(lesson_id, theme, skill, title, rights_tag)
             VALUES($1, $2, $3, $4, $5)",
        )
        .bind(&lesson.lesson_id)
        .bind(&lesson.theme)
        .bind(&skill_str)
        .bind(&lesson.title)
        .bind(&rights_str)
        .execute(&mut *tx)
        .await
        .map_err(classify_lesson_db_error)?;
    }

    let existing_ver: Option<(String, i64, String)> = sqlx::query_as(
        "SELECT lesson_version_id::text, version_number, status
         FROM c2gm.lesson_versions
         WHERE lesson_id = $1 AND content_sha256 = $2
         ORDER BY version_number DESC
         LIMIT 1",
    )
    .bind(&lesson.lesson_id)
    .bind(&content_sha256)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((lesson_version_id, version_number, status)) = existing_ver {
        tx.commit().await?;
        return Ok(ImportedLessonReport {
            created: false,
            lesson_id: lesson.lesson_id.clone(),
            lesson_version_id,
            version_number,
            theme: lesson.theme.clone(),
            status,
            teaching_positions: unique_teaching.len(),
            practice_items: resolved_items.len(),
        });
    }

    let next_ver: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version_number), 0) + 1
         FROM c2gm.lesson_versions
         WHERE lesson_id = $1",
    )
    .bind(&lesson.lesson_id)
    .fetch_one(&mut *tx)
    .await?;

    let lesson_version_id = format!("{}-v{next_ver}", lesson.lesson_id);
    if lesson_version_id.len() > 128 {
        return Err(StorageError::Invalid("INVALID_LESSON"));
    }

    sqlx::query(
        "INSERT INTO c2gm.lesson_versions(
           lesson_version_id, lesson_id, version_number, status, content, content_sha256
         ) VALUES($1, $2, $3, $4, $5, $6)",
    )
    .bind(&lesson_version_id)
    .bind(&lesson.lesson_id)
    .bind(next_ver)
    .bind(version_status)
    .bind(&content_val)
    .bind(&content_sha256)
    .execute(&mut *tx)
    .await
    .map_err(classify_lesson_db_error)?;

    for (ordinal, pos_key) in &unique_teaching {
        sqlx::query(
            "INSERT INTO c2gm.lesson_positions(
               lesson_version_id, ordinal, position_key, role, exercise_version_id
             ) VALUES($1, $2, $3, 'TEACHING_BOARD', NULL)",
        )
        .bind(&lesson_version_id)
        .bind(ordinal)
        .bind(pos_key)
        .execute(&mut *tx)
        .await
        .map_err(classify_lesson_db_error)?;
    }

    for (ordinal, exercise_version_id, pos_key) in &resolved_items {
        sqlx::query(
            "INSERT INTO c2gm.lesson_positions(
               lesson_version_id, ordinal, position_key, role, exercise_version_id
             ) VALUES($1, $2, $3, 'PRACTICE_ITEM', $4)",
        )
        .bind(&lesson_version_id)
        .bind(ordinal)
        .bind(pos_key)
        .bind(exercise_version_id)
        .execute(&mut *tx)
        .await
        .map_err(classify_lesson_db_error)?;
    }

    tx.commit().await?;
    Ok(ImportedLessonReport {
        created: true,
        lesson_id: lesson.lesson_id.clone(),
        lesson_version_id,
        version_number: next_ver,
        theme: lesson.theme.clone(),
        status: version_status.to_owned(),
        teaching_positions: unique_teaching.len(),
        practice_items: resolved_items.len(),
    })
}

/// Imports one `.json` lesson file or all sorted top-level `.json` files in a directory.
pub async fn import_lesson_path(
    pool: &PgPool,
    path: &Path,
) -> Result<Vec<ImportedLessonReport>, StorageError> {
    let meta =
        std::fs::metadata(path).map_err(|_| StorageError::Invalid("LESSON_PATH_NOT_FOUND"))?;
    let mut files = Vec::new();
    if meta.is_dir() {
        for entry in
            std::fs::read_dir(path).map_err(|_| StorageError::Invalid("LESSON_PATH_UNREADABLE"))?
        {
            let entry = entry.map_err(|_| StorageError::Invalid("LESSON_PATH_UNREADABLE"))?;
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") && p.is_file() {
                files.push(p);
                if files.len() > MAX_LESSON_BATCH_FILES {
                    return Err(StorageError::Invalid("TOO_MANY_LESSON_FILES"));
                }
            }
        }
        files.sort();
    } else if meta.is_file() {
        files.push(path.to_path_buf());
    } else {
        return Err(StorageError::Invalid("LESSON_PATH_NOT_FOUND"));
    }

    let mut reports = Vec::with_capacity(files.len());
    for file_path in files {
        let fmeta = std::fs::metadata(&file_path)
            .map_err(|_| StorageError::Invalid("LESSON_PATH_UNREADABLE"))?;
        if fmeta.len() > MAX_LESSON_FILE_BYTES {
            return Err(StorageError::Invalid("LESSON_FILE_TOO_LARGE"));
        }
        let raw = std::fs::read_to_string(&file_path)
            .map_err(|_| StorageError::Invalid("LESSON_PATH_UNREADABLE"))?;
        let parsed = LessonFile::parse_json_str(&raw).map_err(StorageError::Invalid)?;
        reports.push(import_lesson_file(pool, &parsed).await?);
    }
    Ok(reports)
}

pub async fn list_lessons(pool: &PgPool) -> Result<Value, StorageError> {
    let rows = sqlx::query(
        "SELECT l.theme::text AS theme, l.skill, l.title,
                lv.lesson_version_id::text AS lesson_version_id,
                (SELECT count(*) FROM c2gm.lesson_positions lp
                  WHERE lp.lesson_version_id = lv.lesson_version_id
                    AND lp.role = 'TEACHING_BOARD')::bigint AS boards,
                (SELECT count(*) FROM c2gm.lesson_positions lp
                  WHERE lp.lesson_version_id = lv.lesson_version_id
                    AND lp.role = 'PRACTICE_ITEM')::bigint AS practice_items
         FROM c2gm.lessons l
         JOIN LATERAL (
           SELECT v.lesson_version_id FROM c2gm.lesson_versions v
           WHERE v.lesson_id = l.lesson_id AND v.status = 'PUBLISHED'
           ORDER BY v.version_number DESC LIMIT 1
         ) lv ON true
         WHERE l.rights_tag IN ('SYNTHETIC', 'USABLE')
         ORDER BY l.skill, l.title, l.theme",
    )
    .fetch_all(pool)
    .await?;
    let lessons: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "theme": r.get::<String, _>("theme"),
                "skill": r.get::<String, _>("skill"),
                "title": r.get::<String, _>("title"),
                "lessonVersionId": r.get::<String, _>("lesson_version_id"),
                "boards": r.get::<i64, _>("boards"),
                "practiceItems": r.get::<i64, _>("practice_items"),
            })
        })
        .collect();
    Ok(json!({ "lessons": lessons }))
}

/// Loads the latest published lesson for `theme`, recording `LESSON` exposures and `LESSON_VIEW` activity.
pub async fn get_lesson_by_theme(
    pool: &PgPool,
    principal_id: &str,
    theme: &str,
    duration_ms: Option<i32>,
) -> Result<LessonView, StorageError> {
    if !crate::http::valid_identifier(theme) {
        return Err(StorageError::Invalid("INVALID_THEME"));
    }
    let raw_duration = duration_ms.unwrap_or(0);
    if raw_duration < 0 {
        return Err(StorageError::Invalid("NEGATIVE_ACTIVITY_DURATION"));
    }

    let mut tx = pool.begin().await?;
    lock_active_principal(&mut tx, principal_id).await?;

    let row = sqlx::query(
        "SELECT l.lesson_id::text AS lesson_id,
                l.theme::text AS theme,
                l.skill,
                l.title,
                lv.lesson_version_id::text AS lesson_version_id,
                lv.version_number,
                lv.content,
                to_char(clock_timestamp() AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS now_utc
         FROM c2gm.lessons l
         JOIN c2gm.lesson_versions lv USING(lesson_id)
         WHERE l.theme = $1
           AND lv.status = 'PUBLISHED'
         ORDER BY lv.version_number DESC
         LIMIT 1",
    )
    .bind(theme)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(StorageError::NotFound)?;

    let lesson_id: String = row.get("lesson_id");
    let theme_val: String = row.get("theme");
    let skill: String = row.get("skill");
    let title: String = row.get("title");
    let lesson_version_id: String = row.get("lesson_version_id");
    let version_number: i64 = row.get("version_number");
    let content_val: Value = row.get("content");
    let now_utc: String = row.get("now_utc");

    let parsed: LessonFile =
        serde_json::from_value(content_val).map_err(|_| StorageError::Invalid("CORRUPT_LESSON"))?;

    let boards: Vec<ShownBoard<'_>> = parsed
        .boards
        .iter()
        .map(|b| ShownBoard {
            root_fen: &b.root_fen,
            lines: &b.lines,
        })
        .collect();
    let exposures_recorded =
        record_shown(&mut tx, principal_id, &boards, ExposureSource::Lesson).await?;

    let current_settings = settings::current(&mut tx).await?;
    let activity_max_ms: i32 = current_settings
        .settings
        .get("activityMaxMs")
        .and_then(Value::as_i64)
        .filter(|&ms| ms > 0)
        .and_then(|ms| i32::try_from(ms).ok())
        .ok_or(StorageError::Invalid("MISSING_ACTIVITY_SETTING"))?;
    let (bounded_ms, capped) = if raw_duration > activity_max_ms {
        (activity_max_ms, true)
    } else {
        (raw_duration, false)
    };

    activity::record(
        &mut tx,
        &ActivityEventInput {
            principal_id,
            kind: ActivityKind::LessonView,
            purpose: None,
            skill: Some(&skill),
            theme: Some(&theme_val),
            depth: None,
            run_id: None,
            exercise_version_id: None,
            settings_version_id: &current_settings.settings_version_id,
            started_at: &now_utc,
            duration_ms: bounded_ms,
            capped,
        },
    )
    .await?;

    let item_rows = sqlx::query(
        "SELECT lp.ordinal,
                lp.exercise_version_id::text AS exercise_version_id,
                ev.position_id::text AS position_id,
                ev.drill
         FROM c2gm.lesson_positions lp
         JOIN c2gm.exercise_versions ev USING(exercise_version_id)
         WHERE lp.lesson_version_id = $1
           AND lp.role = 'PRACTICE_ITEM'
         ORDER BY lp.ordinal ASC",
    )
    .bind(&lesson_version_id)
    .fetch_all(&mut *tx)
    .await?;

    let practice_items = item_rows
        .into_iter()
        .map(|r| {
            let ordinal: i32 = r.get("ordinal");
            let label = parsed
                .practice_items
                .iter()
                .find(|p| p.ordinal == ordinal)
                .and_then(|p| p.label.clone());
            LessonPracticeItemView {
                ordinal,
                exercise_version_id: r.get("exercise_version_id"),
                label,
                position_id: r.get("position_id"),
                drill: r.get("drill"),
            }
        })
        .collect();

    tx.commit().await?;
    Ok(LessonView {
        lesson_id,
        lesson_version_id,
        version_number,
        theme: theme_val,
        skill,
        title,
        sections: parsed.sections,
        boards: parsed.boards,
        practice_items,
        exposures_recorded,
    })
}

/// Starts a `LESSON_ATTEMPT` run for an embedded lesson practice item (`IMMEDIATE`, `countsTowardMastery: false`).
pub async fn start_lesson_item_run(
    pool: &PgPool,
    principal_id: &str,
    lesson_version_id: &str,
    ordinal: i32,
    command_key: &str,
    mode: &str,
    linked_run_id: Option<&str>,
) -> Result<Value, StorageError> {
    if !crate::http::valid_identifier(lesson_version_id) || !(0..=256).contains(&ordinal) {
        return Err(StorageError::NotFound);
    }
    if !matches!(mode, "GUIDED" | "STANDARD" | "STRICT_OTB") {
        return Err(StorageError::Invalid("INVALID_MODE"));
    }

    let digest = command_digest(json!({
        "lessonVersionId": lesson_version_id,
        "ordinal": ordinal,
        "mode": mode,
        "linkedRunId": linked_run_id,
    }))?;

    with_entitled_receipt(
        pool,
        principal_id,
        "START_LESSON_ITEM_RUN",
        command_key,
        &digest,
        async |tx| {
            let item = sqlx::query(
                "SELECT ev.exercise_version_id::text AS exercise_version_id,
                        ev.position_id::text AS position_id,
                        ev.drill
                 FROM c2gm.lesson_versions lv
                 JOIN c2gm.lesson_positions lp USING(lesson_version_id)
                 JOIN c2gm.exercise_versions ev USING(exercise_version_id)
                 WHERE lv.lesson_version_id = $1
                   AND lv.status = 'PUBLISHED'
                   AND lp.ordinal = $2
                   AND lp.role = 'PRACTICE_ITEM'",
            )
            .bind(lesson_version_id)
            .bind(ordinal)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            let exercise_version_id: String = item.get("exercise_version_id");
            let position_id: String = item.get("position_id");
            let drill: String = item.get("drill");

            create_run(
                tx,
                principal_id,
                &StartRun {
                    command_key,
                    position_id: &position_id,
                    exercise_version_id: Some(&exercise_version_id),
                    mode,
                    drill: &drill,
                    linked_run_id,
                    purpose: RunPurpose::LessonAttempt,
                    force_next_move_immediate: false,
                },
            )
            .await
        },
    )
    .await
}
