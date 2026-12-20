use ring::hmac;
use serde::Serialize;
use std::{
    fmt,
    io::Write,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub const MAX_LOG_LINE_BYTES: usize = 1024;
const PRINCIPAL_HASH_HEX_BYTES: usize = 8;

pub trait LogSink: Send + Sync {
    fn write_line(&self, line: &str);
}

#[derive(Debug, Default, Clone, Copy)]
pub struct StderrJsonSink;

impl LogSink for StderrJsonSink {
    fn write_line(&self, line: &str) {
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "{line}");
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoopLogSink;

impl LogSink for NoopLogSink {
    fn write_line(&self, _line: &str) {}
}

#[derive(Debug, Default, Clone)]
pub struct MemoryLogSink {
    lines: Arc<Mutex<Vec<String>>>,
}

impl MemoryLogSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn lines(&self) -> Vec<String> {
        self.lines.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn joined(&self) -> String {
        self.lines().join("\n")
    }

    pub fn clear(&self) {
        self.lines.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

impl LogSink for MemoryLogSink {
    fn write_line(&self, line: &str) {
        self.lines
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(line.to_owned());
    }
}

#[derive(Clone)]
pub struct LogRedactor {
    key: hmac::Key,
}

impl fmt::Debug for LogRedactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LogRedactor").finish_non_exhaustive()
    }
}

impl Default for LogRedactor {
    fn default() -> Self {
        Self::ephemeral()
    }
}

impl LogRedactor {
    pub fn from_key_bytes(key_bytes: &[u8; 32]) -> Self {
        Self {
            key: hmac::Key::new(hmac::HMAC_SHA256, key_bytes),
        }
    }

    pub fn from_hex_str(raw: &str) -> Result<Self, &'static str> {
        let trimmed = raw.trim();
        if trimmed.len() != 64 {
            return Err("CHESS2GM_LOG_HMAC_KEY_HEX must be 64 hex characters");
        }
        let mut bytes = [0u8; 32];
        for (i, chunk) in trimmed.as_bytes().as_chunks::<2>().0.iter().enumerate() {
            let s = std::str::from_utf8(chunk).map_err(|_| "INVALID_LOG_HMAC_KEY_HEX")?;
            bytes[i] = u8::from_str_radix(s, 16).map_err(|_| "INVALID_LOG_HMAC_KEY_HEX")?;
        }
        Ok(Self::from_key_bytes(&bytes))
    }

    pub fn ephemeral() -> Self {
        let mut key_bytes = [0u8; 32];
        getrandom::fill(&mut key_bytes).expect("system entropy for ephemeral log redactor");
        Self::from_key_bytes(&key_bytes)
    }

    pub fn hash_principal(&self, principal_id: &str) -> String {
        let tag = hmac::sign(&self.key, principal_id.as_bytes());
        let mut out = String::with_capacity(PRINCIPAL_HASH_HEX_BYTES * 2);
        for byte in &tag.as_ref()[..PRINCIPAL_HASH_HEX_BYTES] {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02x}");
        }
        out
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HttpRequestLogEvent {
    ts: String,
    kind: &'static str,
    request_id: String,
    method: String,
    route_template: String,
    status: u16,
    duration_ms: u64,
    error_code: Option<String>,
    principal_hash: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JobLogEvent {
    ts: String,
    kind: &'static str,
    job_id: String,
    job_kind: String,
    state: String,
    duration_ms: Option<u64>,
    error_code: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PanicLogEvent {
    ts: String,
    kind: &'static str,
    file: Option<String>,
    line: Option<u32>,
    column: Option<u32>,
}

pub struct RequestLogFields<'a> {
    pub request_id: &'a str,
    pub method: &'a str,
    pub route_template: &'a str,
    pub status: u16,
    pub duration_ms: u64,
    pub error_code: Option<&'a str>,
    pub principal_hash: Option<&'a str>,
}

pub struct JobLogFields<'a> {
    pub job_id: &'a str,
    pub job_kind: &'a str,
    pub state: &'a str,
    pub duration_ms: Option<u64>,
    pub error_code: Option<&'a str>,
}

pub fn format_request_log_line(fields: RequestLogFields<'_>) -> String {
    let ts = now_rfc3339();
    let event = HttpRequestLogEvent {
        ts: ts.clone(),
        kind: "http_request",
        request_id: sanitize_head(fields.request_id, 64),
        method: sanitize_head(fields.method, 16),
        route_template: sanitize_head(fields.route_template, 160),
        status: fields.status,
        duration_ms: fields.duration_ms,
        error_code: fields.error_code.map(|c| sanitize_head(c, 64)),
        principal_hash: fields.principal_hash.map(|h| sanitize_head(h, 64)),
    };
    serialize_bounded(&event, || HttpRequestLogEvent {
        ts,
        kind: "http_request",
        request_id: sanitize_head(fields.request_id, 32),
        method: sanitize_head(fields.method, 8),
        route_template: sanitize_head(fields.route_template, 48),
        status: fields.status,
        duration_ms: fields.duration_ms,
        error_code: fields.error_code.map(|c| sanitize_head(c, 32)),
        principal_hash: fields.principal_hash.map(|h| sanitize_head(h, 32)),
    })
}

pub fn format_job_log_line(fields: JobLogFields<'_>) -> String {
    let ts = now_rfc3339();
    let event = JobLogEvent {
        ts: ts.clone(),
        kind: "job_event",
        job_id: sanitize_head(fields.job_id, 128),
        job_kind: sanitize_head(fields.job_kind, 32),
        state: sanitize_head(fields.state, 32),
        duration_ms: fields.duration_ms,
        error_code: fields.error_code.map(|c| sanitize_head(c, 64)),
    };
    serialize_bounded(&event, || JobLogEvent {
        ts,
        kind: "job_event",
        job_id: sanitize_head(fields.job_id, 48),
        job_kind: sanitize_head(fields.job_kind, 16),
        state: sanitize_head(fields.state, 24),
        duration_ms: fields.duration_ms,
        error_code: fields.error_code.map(|c| sanitize_head(c, 32)),
    })
}

pub fn format_panic_log_line(file: Option<&str>, line: Option<u32>, column: Option<u32>) -> String {
    let ts = now_rfc3339();
    let event = PanicLogEvent {
        ts: ts.clone(),
        kind: "panic",
        file: file.map(|f| sanitize_tail(f, 160)),
        line,
        column,
    };
    serialize_bounded(&event, || PanicLogEvent {
        ts,
        kind: "panic",
        file: file.map(|f| sanitize_tail(f, 64)),
        line,
        column,
    })
}

pub fn install_redacted_panic_hook(sink: Arc<dyn LogSink>) {
    std::panic::set_hook(Box::new(move |info| {
        let loc = info.location();
        let line = format_panic_log_line(
            loc.map(|l| l.file()),
            loc.map(|l| l.line()),
            loc.map(|l| l.column()),
        );
        sink.write_line(&line);
    }));
}

fn serialize_bounded<T: Serialize>(primary: &T, fallback: impl FnOnce() -> T) -> String {
    if let Ok(line) = serde_json::to_string(primary)
        && line.len() <= MAX_LOG_LINE_BYTES
    {
        return line;
    }
    if let Ok(line) = serde_json::to_string(&fallback())
        && line.len() <= MAX_LOG_LINE_BYTES
    {
        return line;
    }
    r#"{"ts":"1970-01-01T00:00:00Z","kind":"log_truncated"}"#.to_owned()
}

fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            format!("{secs}")
        })
}

fn sanitize_head(input: &str, max_bytes: usize) -> String {
    let mut out = String::with_capacity(input.len().min(max_bytes));
    for ch in input.chars().filter(|c| !c.is_control()) {
        if out.len() + ch.len_utf8() > max_bytes {
            break;
        }
        out.push(ch);
    }
    out
}

fn sanitize_tail(input: &str, max_bytes: usize) -> String {
    let cleaned: String = input.chars().filter(|c| !c.is_control()).collect();
    if cleaned.len() <= max_bytes {
        return cleaned;
    }
    let mut start = cleaned.len().saturating_sub(max_bytes);
    while start < cleaned.len() && !cleaned.is_char_boundary(start) {
        start += 1;
    }
    cleaned[start..].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn redactor_hashes_principals_deterministically_and_never_echoes_clear_id() {
        let redactor = LogRedactor::from_key_bytes(&[0x55u8; 32]);
        let principal = "guest-0123456789abcdef0123456789abcdef";
        let hash1 = redactor.hash_principal(principal);
        let hash2 = redactor.hash_principal(principal);
        assert_eq!(hash1, hash2);
        assert_eq!(hash1.len(), 16);
        assert!(hash1.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(!hash1.contains("guest"));
        assert!(!format!("{redactor:?}").contains("55"));

        let other = LogRedactor::from_key_bytes(&[0x66u8; 32]);
        assert_ne!(hash1, other.hash_principal(principal));
    }

    #[test]
    fn redactor_hex_key_parsing_validates_exact_32_byte_hex() {
        assert!(LogRedactor::from_hex_str("abcd").is_err());
        assert!(LogRedactor::from_hex_str(&"z".repeat(64)).is_err());
        assert!(LogRedactor::from_hex_str(&"a".repeat(64)).is_ok());
    }

    #[test]
    fn request_and_job_log_lines_are_bounded_valid_single_line_json() {
        let huge_route = format!("/api/{}", "x".repeat(2000));
        let line = format_request_log_line(RequestLogFields {
            request_id: "req-1",
            method: "POST",
            route_template: &huge_route,
            status: 429,
            duration_ms: 12,
            error_code: Some("RATE_LIMITED"),
            principal_hash: Some("0123456789abcdef"),
        });
        assert!(line.len() <= MAX_LOG_LINE_BYTES);
        assert!(!line.contains('\n'));
        let parsed: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed["kind"], "http_request");
        assert_eq!(parsed["status"], 429);
        assert_eq!(parsed["errorCode"], "RATE_LIMITED");
        assert_eq!(parsed["principalHash"], "0123456789abcdef");

        let job_line = format_job_log_line(JobLogFields {
            job_id: "job-abc",
            job_kind: "audit",
            state: "WAITING_FOR_BUDGET",
            duration_ms: Some(42),
            error_code: Some("WAITING_FOR_BUDGET"),
        });
        assert!(job_line.len() <= MAX_LOG_LINE_BYTES);
        let parsed_job: Value = serde_json::from_str(&job_line).unwrap();
        assert_eq!(parsed_job["kind"], "job_event");
        assert_eq!(parsed_job["jobId"], "job-abc");
        assert_eq!(parsed_job["state"], "WAITING_FOR_BUDGET");
    }

    #[test]
    fn panic_log_line_records_location_only() {
        let line = format_panic_log_line(Some("apps/api/src/http/drafts.rs"), Some(42), Some(9));
        assert!(line.len() <= MAX_LOG_LINE_BYTES);
        let parsed: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed["kind"], "panic");
        assert_eq!(parsed["file"], "apps/api/src/http/drafts.rs");
        assert_eq!(parsed["line"], 42);
        assert_eq!(parsed["column"], 9);
        let obj = parsed.as_object().unwrap();
        assert!(!obj.contains_key("payload"));
        assert!(!obj.contains_key("message"));
    }
}
