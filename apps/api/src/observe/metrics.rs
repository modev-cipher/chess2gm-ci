use axum::{
    Router,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use sqlx::PgPool;
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

const DURATION_BUCKETS_MS: [u64; 11] = [5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 15000];
const DB_METRICS_TIMEOUT: Duration = Duration::from_secs(1);

static PROCESS_ENGINE_RESTARTS: AtomicU64 = AtomicU64::new(0);
static PROCESS_BUDGET_UNITS_SPENT: AtomicU64 = AtomicU64::new(0);
static PROCESS_BUDGET_EXHAUSTED: AtomicU64 = AtomicU64::new(0);

pub(crate) fn record_process_engine_restart() {
    PROCESS_ENGINE_RESTARTS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn record_process_budget_spent(units: u64) {
    if units > 0 {
        PROCESS_BUDGET_UNITS_SPENT.fetch_add(units, Ordering::Relaxed);
    }
}

pub(crate) fn record_process_budget_exhausted() {
    PROCESS_BUDGET_EXHAUSTED.fetch_add(1, Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LiveDbMetrics {
    pub audit_queued: u64,
    pub audit_running: u64,
    pub engine_budget_daily_units_used: u64,
}

#[derive(Debug, Default)]
struct RouteLatency {
    buckets: [u64; DURATION_BUCKETS_MS.len()],
    count: u64,
    sum_ms: u64,
    max_ms: u64,
}

impl RouteLatency {
    fn observe(&mut self, duration_ms: u64) {
        self.count = self.count.saturating_add(1);
        self.sum_ms = self.sum_ms.saturating_add(duration_ms);
        if duration_ms > self.max_ms {
            self.max_ms = duration_ms;
        }
        for (idx, bound) in DURATION_BUCKETS_MS.iter().enumerate() {
            if duration_ms <= *bound {
                self.buckets[idx] = self.buckets[idx].saturating_add(1);
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct MetricsRegistry {
    include_process_counters: bool,
    http_requests: Mutex<BTreeMap<(String, u16), u64>>,
    http_durations: Mutex<BTreeMap<String, RouteLatency>>,
    job_outcomes: Mutex<BTreeMap<(String, String), u64>>,
    audit_queued_cached: AtomicU64,
    audit_running_cached: AtomicU64,
    engine_restarts: AtomicU64,
    engine_budget_units_spent: AtomicU64,
    engine_budget_exhausted: AtomicU64,
    rate_limit_rejections: AtomicU64,
}

impl MetricsRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_process_counters() -> Self {
        Self {
            include_process_counters: true,
            ..Self::default()
        }
    }

    pub fn record_http_request(&self, route_template: &str, status: u16, duration_ms: u64) {
        {
            let mut reqs = self.http_requests.lock().unwrap_or_else(|e| e.into_inner());
            let entry = reqs.entry((route_template.to_owned(), status)).or_insert(0);
            *entry = entry.saturating_add(1);
        }
        {
            let mut durs = self
                .http_durations
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            durs.entry(route_template.to_owned())
                .or_default()
                .observe(duration_ms);
        }
    }

    pub fn record_rate_limit_rejection(&self) {
        self.rate_limit_rejections.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_job_outcome(&self, job_kind: &str, outcome: &str) {
        let mut outcomes = self.job_outcomes.lock().unwrap_or_else(|e| e.into_inner());
        let entry = outcomes
            .entry((job_kind.to_owned(), outcome.to_owned()))
            .or_insert(0);
        *entry = entry.saturating_add(1);
    }

    pub fn record_engine_restart(&self) {
        self.engine_restarts.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_budget_spent(&self, units: u64) {
        if units > 0 {
            self.engine_budget_units_spent
                .fetch_add(units, Ordering::Relaxed);
        }
    }

    pub fn record_budget_exhausted(&self) {
        self.engine_budget_exhausted.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_audit_queue_depth(&self, queued: u64, running: u64) {
        self.audit_queued_cached.store(queued, Ordering::Relaxed);
        self.audit_running_cached.store(running, Ordering::Relaxed);
    }

    pub fn cached_queue_depth(&self) -> LiveDbMetrics {
        LiveDbMetrics {
            audit_queued: self.audit_queued_cached.load(Ordering::Relaxed),
            audit_running: self.audit_running_cached.load(Ordering::Relaxed),
            engine_budget_daily_units_used: 0,
        }
    }

    pub fn render_prometheus(&self, db: LiveDbMetrics) -> String {
        let mut out = String::with_capacity(2048);

        out.push_str("# HELP chess2gm_http_requests_total Total HTTP requests handled by route template and status.\n");
        out.push_str("# TYPE chess2gm_http_requests_total counter\n");
        {
            let reqs = self.http_requests.lock().unwrap_or_else(|e| e.into_inner());
            for ((route, status), count) in reqs.iter() {
                let class = status_class(*status);
                let _ = writeln!(
                    out,
                    "chess2gm_http_requests_total{{route=\"{}\",status=\"{status}\",status_class=\"{class}\"}} {count}",
                    escape_label(route)
                );
            }
        }

        out.push_str("# HELP chess2gm_http_request_duration_ms HTTP request duration in milliseconds by route template.\n");
        out.push_str("# TYPE chess2gm_http_request_duration_ms histogram\n");
        {
            let durs = self
                .http_durations
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            for (route, latency) in durs.iter() {
                let escaped = escape_label(route);
                for (idx, bound) in DURATION_BUCKETS_MS.iter().enumerate() {
                    let _ = writeln!(
                        out,
                        "chess2gm_http_request_duration_ms_bucket{{route=\"{escaped}\",le=\"{bound}\"}} {}",
                        latency.buckets[idx]
                    );
                }
                let _ = writeln!(
                    out,
                    "chess2gm_http_request_duration_ms_bucket{{route=\"{escaped}\",le=\"+Inf\"}} {}",
                    latency.count
                );
                let _ = writeln!(
                    out,
                    "chess2gm_http_request_duration_ms_sum{{route=\"{escaped}\"}} {}",
                    latency.sum_ms
                );
                let _ = writeln!(
                    out,
                    "chess2gm_http_request_duration_ms_count{{route=\"{escaped}\"}} {}",
                    latency.count
                );
            }

            out.push_str("# HELP chess2gm_http_request_duration_max_ms Maximum observed HTTP request duration in milliseconds by route template.\n");
            out.push_str("# TYPE chess2gm_http_request_duration_max_ms gauge\n");
            for (route, latency) in durs.iter() {
                let _ = writeln!(
                    out,
                    "chess2gm_http_request_duration_max_ms{{route=\"{}\"}} {}",
                    escape_label(route),
                    latency.max_ms
                );
            }
        }

        out.push_str("# HELP chess2gm_audit_queue_depth Current audit job queue depth by state.\n");
        out.push_str("# TYPE chess2gm_audit_queue_depth gauge\n");
        let _ = writeln!(
            out,
            "chess2gm_audit_queue_depth{{state=\"queued\"}} {}",
            db.audit_queued
        );
        let _ = writeln!(
            out,
            "chess2gm_audit_queue_depth{{state=\"running\"}} {}",
            db.audit_running
        );

        out.push_str("# HELP chess2gm_job_outcomes_total Total background job outcomes by job kind and outcome.\n");
        out.push_str("# TYPE chess2gm_job_outcomes_total counter\n");
        {
            let outcomes = self.job_outcomes.lock().unwrap_or_else(|e| e.into_inner());
            for ((kind, outcome), count) in outcomes.iter() {
                let _ = writeln!(
                    out,
                    "chess2gm_job_outcomes_total{{job_kind=\"{}\",outcome=\"{}\"}} {count}",
                    escape_label(kind),
                    escape_label(outcome)
                );
            }
        }

        let restarts = self.engine_restarts.load(Ordering::Relaxed)
            + if self.include_process_counters {
                PROCESS_ENGINE_RESTARTS.load(Ordering::Relaxed)
            } else {
                0
            };
        out.push_str("# HELP chess2gm_engine_restarts_total Total UCI engine process restarts.\n");
        out.push_str("# TYPE chess2gm_engine_restarts_total counter\n");
        let _ = writeln!(out, "chess2gm_engine_restarts_total {restarts}");

        let units_spent = self.engine_budget_units_spent.load(Ordering::Relaxed)
            + if self.include_process_counters {
                PROCESS_BUDGET_UNITS_SPENT.load(Ordering::Relaxed)
            } else {
                0
            };
        out.push_str("# HELP chess2gm_engine_budget_units_spent_total Total daily engine budget units spent.\n");
        out.push_str("# TYPE chess2gm_engine_budget_units_spent_total counter\n");
        let _ = writeln!(
            out,
            "chess2gm_engine_budget_units_spent_total {units_spent}"
        );

        let budget_exhausted = self.engine_budget_exhausted.load(Ordering::Relaxed)
            + if self.include_process_counters {
                PROCESS_BUDGET_EXHAUSTED.load(Ordering::Relaxed)
            } else {
                0
            };
        out.push_str("# HELP chess2gm_engine_budget_exhausted_total Total engine budget exhaustion events.\n");
        out.push_str("# TYPE chess2gm_engine_budget_exhausted_total counter\n");
        let _ = writeln!(
            out,
            "chess2gm_engine_budget_exhausted_total {budget_exhausted}"
        );

        out.push_str("# HELP chess2gm_engine_budget_daily_units_used Today's UTC engine budget units used in PostgreSQL.\n");
        out.push_str("# TYPE chess2gm_engine_budget_daily_units_used gauge\n");
        let _ = writeln!(
            out,
            "chess2gm_engine_budget_daily_units_used {}",
            db.engine_budget_daily_units_used
        );

        let rejections = self.rate_limit_rejections.load(Ordering::Relaxed);
        out.push_str("# HELP chess2gm_rate_limit_rejections_total Total HTTP 429 rate-limit and budget rejections.\n");
        out.push_str("# TYPE chess2gm_rate_limit_rejections_total counter\n");
        let _ = writeln!(out, "chess2gm_rate_limit_rejections_total {rejections}");

        out
    }
}

pub fn metrics_router(metrics: Arc<MetricsRegistry>, database: Option<PgPool>) -> Router {
    Router::new()
        .route("/metrics", get(metrics_handler))
        .with_state((metrics, database))
}

async fn metrics_handler(
    State((metrics, database)): State<(Arc<MetricsRegistry>, Option<PgPool>)>,
) -> impl IntoResponse {
    let snapshot = match database {
        Some(ref pool) => query_live_db_metrics(pool, &metrics).await,
        None => metrics.cached_queue_depth(),
    };
    let body = metrics.render_prometheus(snapshot);
    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        body,
    )
}

async fn query_live_db_metrics(pool: &PgPool, metrics: &MetricsRegistry) -> LiveDbMetrics {
    let cached = metrics.cached_queue_depth();
    let queue_res = tokio::time::timeout(
        DB_METRICS_TIMEOUT,
        sqlx::query_as::<_, (i64, i64)>(
            "SELECT
               count(*) FILTER (WHERE state = 'QUEUED')::bigint,
               count(*) FILTER (WHERE state = 'RUNNING')::bigint
             FROM c2gm.audit_jobs",
        )
        .fetch_one(pool),
    )
    .await;

    let (audit_queued, audit_running) = match queue_res {
        Ok(Ok((queued, running))) => {
            let q = u64::try_from(queued).unwrap_or(0);
            let r = u64::try_from(running).unwrap_or(0);
            metrics.set_audit_queue_depth(q, r);
            (q, r)
        }
        _ => (cached.audit_queued, cached.audit_running),
    };

    let budget_res = tokio::time::timeout(
        DB_METRICS_TIMEOUT,
        sqlx::query_scalar::<_, i64>(
            "SELECT COALESCE(
               (SELECT units_used FROM c2gm.engine_budget
                WHERE day = (clock_timestamp() AT TIME ZONE 'UTC')::date),
               0::bigint
             )",
        )
        .fetch_one(pool),
    )
    .await;

    let engine_budget_daily_units_used = match budget_res {
        Ok(Ok(used)) => u64::try_from(used).unwrap_or(0),
        _ => 0,
    };

    LiveDbMetrics {
        audit_queued,
        audit_running,
        engine_budget_daily_units_used,
    }
}

fn status_class(status: u16) -> &'static str {
    match status / 100 {
        1 => "1xx",
        2 => "2xx",
        3 => "3xx",
        4 => "4xx",
        5 => "5xx",
        _ => "other",
    }
}

fn escape_label(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[test]
    fn registry_tracks_counters_and_latency_buckets_in_prometheus_format() {
        let reg = MetricsRegistry::new();
        reg.record_http_request("/api/runs/{runId}/draft", 200, 12);
        reg.record_http_request("/api/runs/{runId}/draft", 429, 3);
        reg.record_rate_limit_rejection();
        reg.record_job_outcome("audit", "COMPLETE");
        reg.record_engine_restart();
        reg.record_budget_spent(4);
        reg.record_budget_exhausted();

        let text = reg.render_prometheus(LiveDbMetrics {
            audit_queued: 2,
            audit_running: 1,
            engine_budget_daily_units_used: 4,
        });

        assert!(text.contains(
            "chess2gm_http_requests_total{route=\"/api/runs/{runId}/draft\",status=\"200\",status_class=\"2xx\"} 1"
        ));
        assert!(text.contains(
            "chess2gm_http_requests_total{route=\"/api/runs/{runId}/draft\",status=\"429\",status_class=\"4xx\"} 1"
        ));
        assert!(text.contains(
            "chess2gm_http_request_duration_ms_bucket{route=\"/api/runs/{runId}/draft\",le=\"5\"} 1"
        ));
        assert!(text.contains(
            "chess2gm_http_request_duration_ms_bucket{route=\"/api/runs/{runId}/draft\",le=\"25\"} 2"
        ));
        assert!(text.contains(
            "chess2gm_http_request_duration_ms_sum{route=\"/api/runs/{runId}/draft\"} 15"
        ));
        assert!(text.contains(
            "chess2gm_http_request_duration_ms_count{route=\"/api/runs/{runId}/draft\"} 2"
        ));
        assert!(text.contains(
            "chess2gm_http_request_duration_max_ms{route=\"/api/runs/{runId}/draft\"} 12"
        ));
        assert!(text.contains("chess2gm_audit_queue_depth{state=\"queued\"} 2"));
        assert!(text.contains("chess2gm_audit_queue_depth{state=\"running\"} 1"));
        assert!(
            text.contains("chess2gm_job_outcomes_total{job_kind=\"audit\",outcome=\"COMPLETE\"} 1")
        );
        assert!(text.contains("chess2gm_engine_restarts_total 1"));
        assert!(text.contains("chess2gm_engine_budget_units_spent_total 4"));
        assert!(text.contains("chess2gm_engine_budget_exhausted_total 1"));
        assert!(text.contains("chess2gm_engine_budget_daily_units_used 4"));
        assert!(text.contains("chess2gm_rate_limit_rejections_total 1"));
    }

    #[tokio::test]
    async fn metrics_router_returns_prometheus_exposition_without_database() {
        let reg = Arc::new(MetricsRegistry::new());
        reg.record_http_request("/api/health/live", 200, 1);
        let app = metrics_router(reg, None);
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/metrics")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers()["content-type"],
            "text/plain; version=0.0.4; charset=utf-8"
        );
        let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec())
            .unwrap();
        assert!(body.contains("chess2gm_http_requests_total"));
        assert!(body.contains("chess2gm_http_request_duration_ms_count"));
        assert!(body.contains("chess2gm_rate_limit_rejections_total 0"));
    }
}
