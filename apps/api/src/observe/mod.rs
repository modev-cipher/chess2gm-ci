pub mod log;
pub mod metrics;

pub use log::{
    JobLogFields, LogRedactor, LogSink, MAX_LOG_LINE_BYTES, MemoryLogSink, NoopLogSink,
    RequestLogFields, StderrJsonSink, format_job_log_line, format_panic_log_line,
    format_request_log_line, install_redacted_panic_hook,
};
pub use metrics::{LiveDbMetrics, MetricsRegistry, metrics_router};

use crate::http::error::ErrorCodeExtension;
use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderName, HeaderValue, StatusCode},
    middleware::Next,
    response::Response,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

static FALLBACK_REQ_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct ObserveHandle {
    sink: Arc<dyn LogSink>,
    redactor: LogRedactor,
    metrics: Arc<MetricsRegistry>,
}

impl ObserveHandle {
    pub fn new(sink: Arc<dyn LogSink>, redactor: LogRedactor) -> Self {
        Self {
            sink,
            redactor,
            metrics: Arc::new(MetricsRegistry::with_process_counters()),
        }
    }

    pub fn with_registry(
        sink: Arc<dyn LogSink>,
        redactor: LogRedactor,
        metrics: Arc<MetricsRegistry>,
    ) -> Self {
        Self {
            sink,
            redactor,
            metrics,
        }
    }

    pub fn metrics(&self) -> Arc<MetricsRegistry> {
        self.metrics.clone()
    }

    pub fn sink(&self) -> &Arc<dyn LogSink> {
        &self.sink
    }

    pub fn redactor(&self) -> &LogRedactor {
        &self.redactor
    }

    pub fn log_job_event(
        &self,
        job_id: &str,
        job_kind: &str,
        state: &str,
        duration_ms: Option<u64>,
        error_code: Option<&str>,
    ) {
        let line = format_job_log_line(JobLogFields {
            job_id,
            job_kind,
            state,
            duration_ms,
            error_code,
        });
        self.sink.write_line(&line);
    }

    pub fn record_job_outcome(&self, job_kind: &str, outcome: &str) {
        self.metrics.record_job_outcome(job_kind, outcome);
    }
}

#[derive(Default)]
struct ObserveSlotInner {
    route_template: Option<String>,
    principal_id: Option<String>,
}

#[derive(Default)]
pub(crate) struct RequestObserveSlot {
    inner: Mutex<ObserveSlotInner>,
}

impl RequestObserveSlot {
    pub(crate) fn set_route_template(&self, route: &str) {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .route_template = Some(route.to_owned());
    }

    pub(crate) fn set_principal_id(&self, principal_id: &str) {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .principal_id = Some(principal_id.to_owned());
    }

    fn take(&self) -> (Option<String>, Option<String>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (guard.route_template.take(), guard.principal_id.take())
    }
}

pub(crate) async fn capture_matched_route(request: Request, next: Next) -> Response {
    if let (Some(slot), Some(matched)) = (
        request.extensions().get::<Arc<RequestObserveSlot>>(),
        request.extensions().get::<MatchedPath>(),
    ) {
        slot.set_route_template(matched.as_str());
    }
    next.run(request).await
}

pub(crate) async fn observe_requests(
    State(observe): State<Arc<ObserveHandle>>,
    mut request: Request,
    next: Next,
) -> Response {
    let started = Instant::now();
    let request_id = generate_request_id();
    let method = request.method().as_str().to_owned();
    let slot = Arc::new(RequestObserveSlot::default());
    request.extensions_mut().insert(slot.clone());

    let mut response = next.run(request).await;

    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let status = response.status();
    let status_code = status.as_u16();
    let error_code = response
        .extensions()
        .get::<ErrorCodeExtension>()
        .map(|ext| ext.0);
    let (route_template, principal_id) = slot.take();
    let route = route_template.as_deref().unwrap_or("<unmatched>");
    let principal_hash = principal_id
        .as_deref()
        .map(|pid| observe.redactor.hash_principal(pid));

    if status == StatusCode::TOO_MANY_REQUESTS {
        observe.metrics.record_rate_limit_rejection();
    }
    observe
        .metrics
        .record_http_request(route, status_code, duration_ms);

    let line = format_request_log_line(RequestLogFields {
        request_id: &request_id,
        method: &method,
        route_template: route,
        status: status_code,
        duration_ms,
        error_code,
        principal_hash: principal_hash.as_deref(),
    });
    observe.sink.write_line(&line);

    if let Ok(hv) = HeaderValue::from_str(&request_id) {
        response
            .headers_mut()
            .insert(HeaderName::from_static("x-request-id"), hv);
    }

    response
}

fn generate_request_id() -> String {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_ok() {
        let mut out = String::with_capacity(16);
        for b in bytes {
            use std::fmt::Write as _;
            let _ = write!(out, "{b:02x}");
        }
        out
    } else {
        let seq = FALLBACK_REQ_SEQ.fetch_add(1, Ordering::Relaxed);
        format!("{seq:016x}")
    }
}
