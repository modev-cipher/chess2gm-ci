use sqlx::PgPool;
use std::time::Duration;

pub mod activity;
pub mod allocation;
pub mod audit;
pub mod billing;
pub mod budget;
pub mod config;
pub mod engine;
pub mod erasure;
pub mod export;
pub mod finder;
pub mod games;
pub mod grading;
mod http;
pub mod identity;
pub mod import;
pub mod lessons;
pub mod maintenance;
pub mod mining;
pub mod observe;
pub mod playout;
pub mod practice_mix;
pub mod progress;
pub mod progression;
pub mod repertoire;
pub mod review;
pub mod settings;
pub mod storage;

pub use billing::BillingConfig;
pub use http::{
    auth::GuestConfig, client_ip::TrustedProxies, error::ApiError, router, router_with_observe,
};
pub use identity::IdentityPort;
pub use observe::{
    LogRedactor, LogSink, MemoryLogSink, MetricsRegistry, ObserveHandle, StderrJsonSink,
    format_panic_log_line, install_redacted_panic_hook, metrics_router,
};
pub use storage::accounts::HandoffCipher;

#[derive(Clone, Default)]
pub struct AppState {
    pub database: Option<PgPool>,
    pub repository: Option<storage::Repository>,
    pub guest: GuestConfig,
    pub trusted_proxies: TrustedProxies,
    pub handoff_cipher: HandoffCipher,
    pub identity: Option<std::sync::Arc<dyn identity::IdentityPort>>,
    pub billing: BillingConfig,
    pub audit_engine_verified: bool,
}

impl AppState {
    async fn database_ready(&self) -> bool {
        let Some(pool) = &self.database else {
            return false;
        };
        matches!(
            tokio::time::timeout(
                Duration::from_secs(2),
                sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(pool)
            )
            .await,
            Ok(Ok(1))
        )
    }
}
