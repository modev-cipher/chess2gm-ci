use std::{num::NonZeroU32, time::Duration};

use sqlx::PgPool;
use tokio::{sync::watch, time};

use crate::{
    erasure::{process_pending_erasures, sweep_expired_guests},
    review::abandon::close_abandoned,
    storage::StorageError,
};

#[derive(Clone, Copy, Debug)]
pub struct MaintenanceTiming {
    pub interval: Duration,
    pub batch_limit: i64,
}

impl Default for MaintenanceTiming {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(60),
            batch_limit: 200,
        }
    }
}

impl MaintenanceTiming {
    pub fn with_interval_seconds(mut self, seconds: NonZeroU32) -> Self {
        self.interval = Duration::from_secs(u64::from(seconds.get()));
        self
    }

    pub fn with_batch_limit(mut self, limit: i64) -> Self {
        self.batch_limit = limit.clamp(1, 1000);
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MaintenancePassOutcome {
    pub swept_guests: u64,
    pub processed_erasures: u64,
    pub closed_abandoned: u64,
    pub owner_steps_forbidden: bool,
}

/// Runs one idempotent maintenance cycle: guest expiry sweep, pending erasures,
/// and abandoned-run closure. Non-owner database roles skip the owner-gated
/// erasure steps instead of failing the periodic sweep.
pub async fn run_maintenance_pass(
    pool: &PgPool,
    batch_limit: i64,
    run_owner_steps: bool,
) -> MaintenancePassOutcome {
    let limit = batch_limit.clamp(1, 1000);
    let mut outcome = MaintenancePassOutcome::default();

    if run_owner_steps {
        match sweep_expired_guests(pool, limit).await {
            Ok(n) => outcome.swept_guests = n,
            Err(StorageError::Forbidden) => {
                outcome.owner_steps_forbidden = true;
                eprintln!("Maintenance guest sweep skipped: database role lacks pg_database_owner");
            }
            Err(err) => {
                eprintln!("Maintenance guest sweep failed: {err}");
            }
        }
        if !outcome.owner_steps_forbidden {
            match process_pending_erasures(pool, limit).await {
                Ok(n) => outcome.processed_erasures = n,
                Err(StorageError::Forbidden) => {
                    outcome.owner_steps_forbidden = true;
                    eprintln!(
                        "Maintenance erasure pass skipped: database role lacks pg_database_owner"
                    );
                }
                Err(err) => {
                    eprintln!("Maintenance erasure pass failed: {err}");
                }
            }
        }
    }

    match close_abandoned(pool, None, limit).await {
        Ok(n) => outcome.closed_abandoned = n,
        Err(err) => {
            eprintln!("Maintenance abandoned-run sweep failed: {err}");
        }
    }

    outcome
}

async fn stop_requested(shutdown: &mut watch::Receiver<bool>) {
    let _ = shutdown.wait_for(|stopped| *stopped).await;
}

/// Periodically runs local maintenance until `shutdown` signals termination.
pub async fn supervise_maintenance(
    pool: PgPool,
    timing: MaintenanceTiming,
    mut shutdown: watch::Receiver<bool>,
) {
    let mut timer = time::interval(timing.interval);
    timer.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut run_owner_steps = true;
    loop {
        if *shutdown.borrow() {
            return;
        }
        tokio::select! {
            biased;
            _ = stop_requested(&mut shutdown) => return,
            _ = timer.tick() => {
                let outcome = run_maintenance_pass(&pool, timing.batch_limit, run_owner_steps).await;
                if outcome.owner_steps_forbidden {
                    run_owner_steps = false;
                }
            }
        }
    }
}
