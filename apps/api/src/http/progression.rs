use axum::{
    Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use chess2gm_contracts::progression::{
    BoundedRate, EvidenceRowView, FaultFamilyMetricView, ModeProgressionView, ProgressionResponse,
    ResolutionMetricsView,
};
use serde_json::{Value, json};
use sqlx::Row;

use crate::{
    AppState,
    http::{auth::Principal, error::ApiError},
    progression::{PROJECTION_VERSION, consistency, estimate, schedule::due_reviews_for_scope},
    settings,
    storage::StorageError,
};

const MODES: &[&str] = &["GUIDED", "STANDARD", "STRICT_OTB"];

fn bounded_rate(num: u64, den: u64, min_sample: u32) -> Option<BoundedRate> {
    if den == 0 {
        return None;
    }
    let below = den < u64::from(min_sample);
    Some(BoundedRate {
        numerator: num,
        denominator: den,
        rate: if below {
            None
        } else {
            Some(num as f64 / den as f64)
        },
        projection_version: PROJECTION_VERSION.to_owned(),
        below_min_sample: below,
    })
}

/// `GET /api/progression` reads exclusively from projections (`published_outcomes` via projections)
/// and `principal_scope`, never from `audits` or `outcome_records` directly (`T-016-06`).
pub(crate) async fn get_progression(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
) -> Result<impl IntoResponse, ApiError> {
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let mut modes_out = Vec::with_capacity(MODES.len());

    for &mode in MODES {
        let ev_rows = sqlx::query(
            "SELECT skill, theme::text, depth, purpose, truth_source_type, exposure,
                    difficulty_band, projection_version,
                    sum(n)::bigint AS n,
                    sum(not_assessed_n)::bigint AS not_assessed_n,
                    jsonb_build_object(
                      'FULL', sum((decision_counts->>'FULL')::bigint),
                      'PARTIAL', sum((decision_counts->>'PARTIAL')::bigint),
                      'NOT_YET', sum((decision_counts->>'NOT_YET')::bigint)
                    ) AS decision_counts,
                    jsonb_build_object(
                      'FULL', sum((justification_counts->>'FULL')::bigint),
                      'PARTIAL', sum((justification_counts->>'PARTIAL')::bigint),
                      'NOT_YET', sum((justification_counts->>'NOT_YET')::bigint)
                    ) AS justification_counts,
                    to_char(max(last_outcome_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_outcome_at
             FROM c2gm.evidence_projection
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND mode = $2
               AND projection_version = $3
             GROUP BY skill, theme, depth, purpose, truth_source_type, exposure, difficulty_band, projection_version
             ORDER BY skill, theme, depth, purpose, exposure, difficulty_band",
        )
        .bind(&principal_id)
        .bind(mode)
        .bind(PROJECTION_VERSION)
        .fetch_all(pool)
        .await
        .map_err(StorageError::Database)?;

        let evidence: Vec<EvidenceRowView> = ev_rows
            .into_iter()
            .map(|r| EvidenceRowView {
                skill: r.get("skill"),
                theme: r.get("theme"),
                depth: r.get("depth"),
                purpose: r.get("purpose"),
                truth_source_type: r.get("truth_source_type"),
                exposure: r.get("exposure"),
                difficulty_band: r.get("difficulty_band"),
                projection_version: r.get("projection_version"),
                n: u64::try_from(r.get::<i64, _>("n").max(0)).unwrap_or(0),
                not_assessed_n: u64::try_from(r.get::<i64, _>("not_assessed_n").max(0))
                    .unwrap_or(0),
                decision_counts: r.get("decision_counts"),
                justification_counts: r.get("justification_counts"),
                last_outcome_at: r.get("last_outcome_at"),
            })
            .collect();

        let res_rows = sqlx::query(
            "SELECT drill, projection_version,
                    sum(assessed_first_attempts)::bigint AS assessed_first_attempts,
                    sum(initially_flawed)::bigint AS initially_flawed,
                    sum(unassisted_corrections)::bigint AS unassisted_corrections,
                    sum(corrected_at_blind_check)::bigint AS corrected_at_blind_check,
                    sum(assisted_corrections)::bigint AS assisted_corrections,
                    sum(closed_without_correction)::bigint AS closed_without_correction,
                    sum(given_up)::bigint AS given_up,
                    sum(abandoned)::bigint AS abandoned,
                    sum(unresolved)::bigint AS unresolved,
                    sum(assessment_pending)::bigint AS assessment_pending,
                    sum(skipped)::bigint AS skipped
             FROM c2gm.resolution_metrics
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND mode = $2
               AND projection_version = $3
             GROUP BY drill, projection_version
             ORDER BY drill",
        )
        .bind(&principal_id)
        .bind(mode)
        .bind(PROJECTION_VERSION)
        .fetch_all(pool)
        .await
        .map_err(StorageError::Database)?;

        let resolutions: Vec<ResolutionMetricsView> = res_rows
            .into_iter()
            .map(|r| {
                let assessed =
                    u64::try_from(r.get::<i64, _>("assessed_first_attempts").max(0)).unwrap_or(0);
                let flawed = u64::try_from(r.get::<i64, _>("initially_flawed").max(0)).unwrap_or(0);
                let sound = assessed.saturating_sub(flawed);
                ResolutionMetricsView {
                    drill: r.get("drill"),
                    projection_version: r.get("projection_version"),
                    assessed_first_attempts: assessed,
                    initially_flawed: flawed,
                    initial_sound_rate: bounded_rate(sound, assessed, spec.rate_min_sample),
                    unassisted_corrections: u64::try_from(
                        r.get::<i64, _>("unassisted_corrections").max(0),
                    )
                    .unwrap_or(0),
                    corrected_at_blind_check: u64::try_from(
                        r.get::<i64, _>("corrected_at_blind_check").max(0),
                    )
                    .unwrap_or(0),
                    assisted_corrections: u64::try_from(
                        r.get::<i64, _>("assisted_corrections").max(0),
                    )
                    .unwrap_or(0),
                    closed_without_correction: u64::try_from(
                        r.get::<i64, _>("closed_without_correction").max(0),
                    )
                    .unwrap_or(0),
                    given_up: u64::try_from(r.get::<i64, _>("given_up").max(0)).unwrap_or(0),
                    abandoned: u64::try_from(r.get::<i64, _>("abandoned").max(0)).unwrap_or(0),
                    unresolved: u64::try_from(r.get::<i64, _>("unresolved").max(0)).unwrap_or(0),
                    assessment_pending: u64::try_from(r.get::<i64, _>("assessment_pending").max(0))
                        .unwrap_or(0),
                    skipped: u64::try_from(r.get::<i64, _>("skipped").max(0)).unwrap_or(0),
                }
            })
            .collect();

        let ff_rows = sqlx::query(
            "SELECT drill, family, exposure, difficulty_band, projection_version,
                    sum(assessed_n)::bigint AS assessed_n,
                    sum(present_n)::bigint AS present_n
             FROM c2gm.fault_family_metrics
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND mode = $2
               AND projection_version = $3
             GROUP BY drill, family, exposure, difficulty_band, projection_version
             ORDER BY drill, family, exposure, difficulty_band",
        )
        .bind(&principal_id)
        .bind(mode)
        .bind(PROJECTION_VERSION)
        .fetch_all(pool)
        .await
        .map_err(StorageError::Database)?;

        let fault_families: Vec<FaultFamilyMetricView> = ff_rows
            .into_iter()
            .map(|r| {
                let assessed = u64::try_from(r.get::<i64, _>("assessed_n").max(0)).unwrap_or(0);
                let present = u64::try_from(r.get::<i64, _>("present_n").max(0)).unwrap_or(0);
                FaultFamilyMetricView {
                    drill: r.get("drill"),
                    family: r.get("family"),
                    exposure: r.get("exposure"),
                    difficulty_band: r.get("difficulty_band"),
                    projection_version: r.get("projection_version"),
                    assessed_n: assessed,
                    present_n: present,
                    fault_rate: bounded_rate(present, assessed, spec.rate_min_sample),
                }
            })
            .collect();

        let est = estimate::estimate_for_mode(pool, &principal_id, mode, &spec).await?;
        let pending_runs = est.pending_runs;
        let abandoned_runs = est.abandoned_runs;
        modes_out.push(ModeProgressionView {
            mode: mode.to_owned(),
            projection_version: PROJECTION_VERSION.to_owned(),
            pending_runs,
            abandoned_runs,
            evidence,
            resolutions,
            fault_families,
            estimate: est,
        });
    }

    let due_reviews = due_reviews_for_scope(pool, &principal_id).await?;
    let goals = consistency::list_goals(pool, &principal_id).await?;
    let cons = consistency::consistency_summary(pool, &principal_id).await?;

    let resp = ProgressionResponse {
        projection_version: PROJECTION_VERSION.to_owned(),
        modes: modes_out,
        due_reviews: json!(due_reviews),
        goals,
        consistency: cons,
    };
    let val: Value = serde_json::to_value(resp)
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "SERIALIZE_ERROR", false))?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(val),
    ))
}
