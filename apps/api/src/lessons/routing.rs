use serde::Serialize;
use sqlx::{PgConnection, Row};

use crate::{lessons::LessonRoutingConfig, progression::PROJECTION_VERSION, storage::StorageError};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecommendedLesson {
    pub lesson_id: String,
    pub lesson_version_id: String,
    pub theme: String,
    pub skill: String,
    pub title: String,
    pub reason: &'static str,
    pub error_rate: f64,
    pub sample_size: u64,
}

/// Recommends published theme lessons for weak themes observed in non-lesson, non-calibration
/// `FIRST_EXPOSURE` evidence (`T-029-04`).
pub async fn recommend_lessons(
    conn: &mut PgConnection,
    principal_id: &str,
    cfg: &LessonRoutingConfig,
) -> Result<Vec<RecommendedLesson>, StorageError> {
    let rows = sqlx::query(
        "SELECT ep.theme::text AS theme,
                ep.skill,
                sum((ep.decision_counts->>'FULL')::bigint)::bigint AS full_n,
                sum((ep.decision_counts->>'PARTIAL')::bigint + (ep.decision_counts->>'NOT_YET')::bigint)::bigint AS weak_n,
                l.lesson_id::text,
                lv.lesson_version_id::text,
                l.title
         FROM c2gm.evidence_projection ep
         JOIN c2gm.lessons l ON l.theme = ep.theme
         JOIN LATERAL (
           SELECT lesson_version_id
           FROM c2gm.lesson_versions v
           WHERE v.lesson_id = l.lesson_id AND v.status = 'PUBLISHED'
           ORDER BY v.version_number DESC
           LIMIT 1
         ) lv ON true
         WHERE ep.principal_id IN (SELECT c2gm.principal_scope($1))
           AND ep.projection_version = $2
           AND ep.exposure = 'FIRST_EXPOSURE'
           AND ep.purpose NOT IN ('LESSON_ATTEMPT', 'CALIBRATION', 'BENCHMARK')
           AND NOT EXISTS (
             SELECT FROM c2gm.activity_events ae
             WHERE ae.principal_id IN (SELECT c2gm.principal_scope($1))
               AND ae.kind = 'LESSON_VIEW'
               AND ae.theme = l.theme
               AND ae.started_at >= clock_timestamp() - interval '7 days'
           )
         GROUP BY ep.theme, ep.skill, l.lesson_id, lv.lesson_version_id, l.title
         ORDER BY ep.theme ASC",
    )
    .bind(principal_id)
    .bind(PROJECTION_VERSION)
    .fetch_all(&mut *conn)
    .await?;

    let mut ranked = Vec::new();
    for row in rows {
        let full_n = u64::try_from(row.get::<i64, _>("full_n").max(0)).unwrap_or(0);
        let weak_n = u64::try_from(row.get::<i64, _>("weak_n").max(0)).unwrap_or(0);
        let total = full_n + weak_n;
        if total < cfg.min_sample {
            continue;
        }
        let error_rate = weak_n as f64 / total as f64;
        if error_rate < cfg.weak_error_threshold {
            continue;
        }
        ranked.push(RecommendedLesson {
            lesson_id: row.get("lesson_id"),
            lesson_version_id: row.get("lesson_version_id"),
            theme: row.get("theme"),
            skill: row.get("skill"),
            title: row.get("title"),
            reason: "WEAK_THEME_FIRST_EXPOSURE",
            error_rate,
            sample_size: total,
        });
    }

    ranked.sort_by(|a, b| {
        b.error_rate
            .total_cmp(&a.error_rate)
            .then_with(|| a.theme.cmp(&b.theme))
    });
    ranked.truncate(cfg.max_recommendations);
    Ok(ranked)
}
