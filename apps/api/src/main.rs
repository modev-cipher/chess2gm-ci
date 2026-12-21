use chess2gm_api::{
    AppState, LogSink, ObserveHandle, StderrJsonSink,
    audit::{
        evaluator::UnavailableAuditAdapter,
        supervisor::{WorkerTiming, supervise_with_observe},
    },
    engine::{
        manifest::VerifiedEngine,
        objective::{ObjectiveEvaluator, UciDepthEvaluator},
        uci::UciPool,
    },
    games::analysis::{
        GamePositionEvaluator, UnavailableGameEvaluator, supervise_game_analysis_with_observe,
    },
    grading::{
        assess::RubricAssessor,
        detectors::{DetectorRegistry, board_update, candidates, forcing_reply::ForcingReply},
    },
    import::{
        DEFAULT_MAX_GAMES,
        source::LiveGameSource,
        worker::{ImportWorkerTiming, supervise_imports_with_observe},
    },
    install_redacted_panic_hook,
    maintenance::{MaintenanceTiming, supervise_maintenance},
    metrics_router,
    playout::engine_opponent::EngineBandedOpponent,
    router_with_observe,
    storage::Repository,
};
use sqlx::postgres::PgPoolOptions;
use std::{
    env,
    num::{NonZeroU32, NonZeroUsize},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{Semaphore, watch};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let log_sink: Arc<dyn LogSink> = Arc::new(StderrJsonSink);
    install_redacted_panic_hook(log_sink.clone());

    let config = chess2gm_api::config::validate_startup_config(lookup_env)?;
    let max_pending_per_principal = positive_env("CHESS2GM_MAX_PENDING_PER_PRINCIPAL", 4)?;
    if max_pending_per_principal < 2 {
        return Err(
            "CHESS2GM_MAX_PENDING_PER_PRINCIPAL must be at least 2 for blind-check revisions"
                .into(),
        );
    }
    let max_pending_global = positive_env("CHESS2GM_MAX_PENDING_GLOBAL", 64)?;
    let blind_check_reservation_minutes = i32::try_from(positive_env(
        "CHESS2GM_BLIND_CHECK_RESERVATION_MINUTES",
        Repository::DEFAULT_BLIND_CHECK_RESERVATION_MINUTES.into(),
    )?)
    .ok()
    .filter(|&minutes| minutes <= Repository::MAX_BLIND_CHECK_RESERVATION_MINUTES)
    .ok_or("CHESS2GM_BLIND_CHECK_RESERVATION_MINUTES must be between 1 and 1440")?;
    let worker_count = match env::var("CHESS2GM_AUDIT_WORKERS") {
        Ok(value) => value
            .parse::<usize>()
            .map_err(|_| "CHESS2GM_AUDIT_WORKERS must be a nonnegative integer")?,
        Err(env::VarError::NotPresent) => 1,
        Err(env::VarError::NotUnicode(_)) => {
            return Err("Invalid CHESS2GM_AUDIT_WORKERS encoding".into());
        }
    };
    let import_workers = match env::var("CHESS2GM_IMPORT_WORKERS") {
        Ok(value) => value
            .parse::<usize>()
            .map_err(|_| "CHESS2GM_IMPORT_WORKERS must be a nonnegative integer")?,
        Err(env::VarError::NotPresent) => 1,
        Err(env::VarError::NotUnicode(_)) => {
            return Err("Invalid CHESS2GM_IMPORT_WORKERS encoding".into());
        }
    };
    let validation_parallelism =
        usize::try_from(positive_env("CHESS2GM_VALIDATION_PARALLELISM", 2)?)
            .ok()
            .filter(|&value| value <= Semaphore::MAX_PERMITS)
            .ok_or("CHESS2GM_VALIDATION_PARALLELISM exceeds the supported maximum")?;
    let reconcile_seconds = u32::try_from(positive_env("CHESS2GM_RECONCILE_SECONDS", 10)?)
        .ok()
        .and_then(NonZeroU32::new)
        .ok_or("CHESS2GM_RECONCILE_SECONDS exceeds the supported maximum")?;
    let recovery_limit = match env::var("CHESS2GM_RECOVERY_LIMIT") {
        Ok(value) => value.parse::<u32>().map_err(
            |_| "CHESS2GM_RECOVERY_LIMIT must be a nonnegative integer within the supported range",
        )?,
        Err(env::VarError::NotPresent) => Repository::DEFAULT_RECOVERY_LIMIT,
        Err(env::VarError::NotUnicode(_)) => {
            return Err("Invalid CHESS2GM_RECOVERY_LIMIT encoding".into());
        }
    };
    let worker_timing = WorkerTiming::default()
        .with_reconcile_seconds(reconcile_seconds)
        .with_recovery_limit(recovery_limit);
    let maintenance_seconds = match env::var("CHESS2GM_MAINTENANCE_SECONDS") {
        Ok(value) => value
            .parse::<u32>()
            .map_err(|_| "CHESS2GM_MAINTENANCE_SECONDS must be a nonnegative integer")?,
        Err(env::VarError::NotPresent) => 60,
        Err(env::VarError::NotUnicode(_)) => {
            return Err("Invalid CHESS2GM_MAINTENANCE_SECONDS encoding".into());
        }
    };
    let maintenance_batch = positive_env("CHESS2GM_MAINTENANCE_BATCH", 200)?.clamp(1, 1000);
    let maintenance_timing = NonZeroU32::new(maintenance_seconds).map(|secs| {
        MaintenanceTiming::default()
            .with_interval_seconds(secs)
            .with_batch_limit(maintenance_batch)
    });
    let observe = Arc::new(ObserveHandle::new(log_sink, config.log_redactor.clone()));
    let import_max_games = match env::var("CHESS2GM_IMPORT_MAX_GAMES") {
        Ok(limit) => limit
            .parse::<NonZeroU32>()
            .map_err(|_| "CHESS2GM_IMPORT_MAX_GAMES must be a positive integer")?,
        Err(env::VarError::NotPresent) => DEFAULT_MAX_GAMES,
        Err(env::VarError::NotUnicode(_)) => {
            return Err("Invalid CHESS2GM_IMPORT_MAX_GAMES encoding".into());
        }
    };
    let default_manifest = match env::var("CHESS2GM_DEFAULT_MANIFEST_SHA256") {
        Ok(hash) => Some(hash),
        Err(env::VarError::NotPresent) => None,
        Err(env::VarError::NotUnicode(_)) => {
            return Err("Invalid CHESS2GM_DEFAULT_MANIFEST_SHA256 encoding".into());
        }
    };
    let http_max_connections = u32::try_from(positive_env("CHESS2GM_DB_MAX_CONNECTIONS", 16)?)
        .map_err(|_| "CHESS2GM_DB_MAX_CONNECTIONS out of range")?
        .clamp(1, 200);
    let worker_max_connections =
        u32::try_from(positive_env("CHESS2GM_WORKER_DB_MAX_CONNECTIONS", 12)?)
            .map_err(|_| "CHESS2GM_WORKER_DB_MAX_CONNECTIONS out of range")?
            .clamp(1, 200);
    let db_acquire_timeout_ms =
        u64::try_from(positive_env("CHESS2GM_DB_ACQUIRE_TIMEOUT_MS", 5_000)?)
            .map_err(|_| "CHESS2GM_DB_ACQUIRE_TIMEOUT_MS out of range")?
            .clamp(500, 60_000);
    let (database, worker_database) = match config.database_url.as_deref() {
        Some(url) => {
            let http_pool = PgPoolOptions::new()
                .max_connections(http_max_connections)
                .acquire_timeout(Duration::from_millis(db_acquire_timeout_ms))
                .connect_lazy(url)
                .map_err(|_| "Invalid DATABASE_URL configuration")?;
            let worker_pool = PgPoolOptions::new()
                .max_connections(worker_max_connections)
                .acquire_timeout(Duration::from_millis(db_acquire_timeout_ms))
                .connect_lazy(url)
                .map_err(|_| "Invalid DATABASE_URL configuration")?;
            (Some(http_pool), Some(worker_pool))
        }
        None => (None, None),
    };
    let mut repository = database
        .as_ref()
        .map(|pool| {
            let repository = Repository::new(
                pool.clone(),
                validation_parallelism,
                max_pending_per_principal,
                max_pending_global,
            )?
            .with_recovery_limit(recovery_limit)
            .with_import_max_games(import_max_games)
            .with_blind_check_reservation(blind_check_reservation_minutes)?;
            match default_manifest.as_deref() {
                Some(hash) => repository.with_default_manifest(hash),
                None => Ok(repository),
            }
        })
        .transpose()?;
    let listener = tokio::net::TcpListener::bind(config.address).await?;
    let metrics_listener = match config.metrics_address {
        Some(addr) => Some(tokio::net::TcpListener::bind(addr).await?),
        None => None,
    };
    let mut rules = board_update::rules();
    rules.extend(candidates::rules());
    match env::var("CHESS2GM_FORCING_REPLY_MARGIN_CP") {
        Ok(value) => rules.push(Arc::new(ForcingReply::new(
            value
                .parse::<NonZeroU32>()
                .map_err(|_| "CHESS2GM_FORCING_REPLY_MARGIN_CP must be a positive integer")?,
        ))),
        Err(env::VarError::NotPresent) => {}
        Err(env::VarError::NotUnicode(_)) => {
            return Err("Invalid CHESS2GM_FORCING_REPLY_MARGIN_CP encoding".into());
        }
    }
    let parallelism =
        NonZeroUsize::new(validation_parallelism).ok_or("Missing audit parallelism")?;
    let detectors = Arc::new(
        DetectorRegistry::new(rules, parallelism, Duration::from_secs(1))
            .map_err(|_| "Invalid assessment detector settings")?,
    );
    let require_engine = config.is_prod && !config.allow_degraded_engine;
    let engine = if let Some(path) = config.engine_path {
        let detectors = detectors.clone();
        match tokio::task::spawn_blocking(move || {
            VerifiedEngine::open(&path)?.with_rubric_assessment(&detectors)
        })
        .await
        {
            Ok(Ok(engine)) => Some(engine),
            Ok(Err(error)) if require_engine => {
                return Err(format!("Audit engine verification failed ({error:?})").into());
            }
            Ok(Err(error)) => {
                eprintln!("Audit engine verification failed ({error:?})");
                None
            }
            Err(_) if require_engine => {
                return Err("Audit engine verification exited unexpectedly".into());
            }
            Err(_) => {
                eprintln!("Audit engine verification exited unexpectedly");
                None
            }
        }
    } else if require_engine {
        return Err(
            "CHESS2GM_ENGINE_PATH is required in production unless CHESS2GM_ALLOW_DEGRADED_ENGINE=1"
                .into(),
        );
    } else {
        None
    };
    let audit_engine_verified = engine.is_some();
    let manifest_registered = if let (Some(engine), Some(repository)) = (&engine, &repository) {
        let stored = tokio::time::timeout(
            Duration::from_secs(3),
            repository.register_engine_manifest(engine),
        )
        .await;
        let registered = matches!(stored, Ok(Ok(true)));
        if !registered {
            if require_engine {
                return Err("Audit evaluator manifest could not be registered".into());
            }
            eprintln!("Audit evaluator manifest could not be registered");
        }
        registered
    } else {
        if require_engine {
            return Err(
                "Audit evaluator manifest requires verified engine and repository in production"
                    .into(),
            );
        }
        false
    };
    let engine = if manifest_registered {
        match engine {
            Some(engine) => match UciPool::configured(engine) {
                Ok(pool) => Some(Arc::new(pool.with_metrics(observe.metrics()))),
                Err(error) if require_engine => {
                    return Err(format!(
                        "Audit engine process configuration failed ({})",
                        error.code()
                    )
                    .into());
                }
                Err(error) => {
                    eprintln!(
                        "Audit engine process configuration failed ({})",
                        error.code()
                    );
                    None
                }
            },
            None => None,
        }
    } else {
        None
    };
    let (worker_shutdown, worker_stop) = watch::channel(false);
    let (http_eval_shutdown, http_eval_stop) = watch::channel(false);
    if default_manifest.is_none()
        && let Some(engine) = &engine
    {
        repository = repository
            .map(|repo| repo.with_default_manifest(engine.manifest_sha256()))
            .transpose()?;
    }
    if let Some(engine) = &engine {
        let playout_eval = Arc::new(
            UciDepthEvaluator::with_stop(engine.clone(), http_eval_stop.clone())
                .with_timeout(Duration::from_millis(350)),
        );
        let soundness_eval = Arc::new(
            UciDepthEvaluator::with_stop(engine.clone(), http_eval_stop)
                .with_timeout(Duration::from_millis(700)),
        );
        let manifest_sha256 = Some(engine.manifest_sha256().to_owned());
        repository = repository.map(|repo| {
            let repo = if let Some(pool) = &database {
                let challenge_evaluator =
                    Arc::new(ObjectiveEvaluator::new(pool.clone(), engine.clone()));
                repo.with_challenge_evaluator(challenge_evaluator)
            } else {
                repo
            };
            repo.with_playout_opponent(Arc::new(EngineBandedOpponent::new(playout_eval)))
                .with_soundness_evaluator(soundness_eval, manifest_sha256)
        });
    }
    let assessor = engine
        .as_ref()
        .map(|engine| {
            RubricAssessor::new(detectors, parallelism, engine.manifest_sha256())
                .ok_or("Invalid assessment parallelism")
        })
        .transpose()?;

    if let Some(ref pool) = database {
        let spec = chess2gm_api::settings::current_spec(pool).await?;
        spec.validate()?;
    }

    eprintln!("chess2gm API listening on http://{}", config.address);
    let shutdown_pool = database.clone();
    let worker_shutdown_pool = worker_database.clone();
    let import_source = match (&worker_database, import_workers) {
        (Some(pool), n) if n > 0 => Some(LiveGameSource::production(pool.clone())?),
        _ => None,
    };
    let workers = worker_database.as_ref().map(|pool| {
        let pool = pool.clone();
        let engine = engine.clone();
        let worker_observe = observe.clone();
        let game_pool = pool.clone();
        let game_stop = worker_stop.clone();
        let game_observe = observe.clone();
        let game_evaluator: Arc<dyn GamePositionEvaluator> = engine
            .as_ref()
            .map(|pool| {
                Arc::new(
                    UciDepthEvaluator::with_stop(pool.clone(), worker_stop.clone())
                        .background()
                        .with_timeout(Duration::from_secs(5)),
                ) as Arc<dyn GamePositionEvaluator>
            })
            .unwrap_or_else(|| Arc::new(UnavailableGameEvaluator));
        let maintenance_pool = pool.clone();
        let maintenance_stop = worker_stop.clone();
        let import_timing = ImportWorkerTiming::new(60, Duration::from_secs(2))
            .expect("valid import worker timing");
        tokio::spawn(async move {
            let game_worker = tokio::spawn(supervise_game_analysis_with_observe(
                game_pool,
                game_evaluator,
                Duration::from_secs(2),
                30,
                game_stop,
                Some(game_observe),
            ));
            let maintenance_worker = maintenance_timing.map(|timing| {
                tokio::spawn(supervise_maintenance(
                    maintenance_pool,
                    timing,
                    maintenance_stop,
                ))
            });
            let mut import_handles = Vec::with_capacity(import_workers);
            if let Some(source) = import_source {
                for _ in 0..import_workers {
                    import_handles.push(tokio::spawn(supervise_imports_with_observe(
                        pool.clone(),
                        source.clone(),
                        import_timing,
                        worker_stop.clone(),
                        Some(worker_observe.clone()),
                    )));
                }
            }
            match engine.zip(assessor) {
                Some((engine, assessor)) => {
                    let evaluator = ObjectiveEvaluator::new(pool.clone(), engine);
                    supervise_with_observe(
                        pool,
                        worker_count,
                        worker_timing,
                        evaluator,
                        assessor,
                        worker_stop,
                        Some(worker_observe),
                    )
                    .await;
                }
                None => {
                    supervise_with_observe(
                        pool,
                        0,
                        worker_timing,
                        UnavailableAuditAdapter,
                        UnavailableAuditAdapter,
                        worker_stop,
                        Some(worker_observe),
                    )
                    .await;
                }
            }
            if let Err(err) = game_worker.await {
                eprintln!("Game analysis worker exited unexpectedly: {err}");
            }
            if let Some(handle) = maintenance_worker
                && let Err(err) = handle.await
            {
                eprintln!("Maintenance worker exited unexpectedly: {err}");
            }
            for handle in import_handles {
                match handle.await {
                    Ok(Ok(())) => {}
                    Ok(Err(err)) => eprintln!("Import worker failed: {err}"),
                    Err(err) => eprintln!("Import worker exited unexpectedly: {err}"),
                }
            }
        })
    });
    let mut composite =
        chess2gm_api::identity::CompositeIdentityPort::new(config.allow_test_identity);
    if let (Ok(cid), Ok(csec), Ok(redir)) = (
        std::env::var("GOOGLE_CLIENT_ID"),
        std::env::var("GOOGLE_CLIENT_SECRET"),
        std::env::var("GOOGLE_REDIRECT_URI"),
    ) && !cid.is_empty()
        && !csec.is_empty()
        && !redir.is_empty()
    {
        let gcfg = chess2gm_api::identity::GoogleOidcConfig {
            client_id: cid,
            client_secret: csec,
            redirect_uri: redir,
            ..Default::default()
        };
        let port = chess2gm_api::identity::HttpGoogleOidcPort::new(gcfg.clone())?;
        composite = composite.with_google(gcfg, Arc::new(port));
    }
    let identity: Arc<dyn chess2gm_api::IdentityPort> = Arc::new(composite);
    let billing_port: Option<Arc<dyn chess2gm_api::billing::polar::BillingPort>> =
        if config.billing_disabled {
            None
        } else {
            match std::env::var("POLAR_ACCESS_TOKEN") {
                Ok(tok) if !tok.trim().is_empty() => {
                    let api_base = std::env::var("POLAR_API_BASE_URL")
                        .ok()
                        .filter(|s| !s.trim().is_empty());
                    Some(Arc::new(
                        chess2gm_api::billing::polar::HttpPolarClient::new(tok, api_base)?,
                    ))
                }
                _ => None,
            }
        };
    let billing = chess2gm_api::BillingConfig {
        webhook_secret: if config.billing_disabled {
            None
        } else {
            config.webhook_secret
        },
        default_success_url: std::env::var("POLAR_DEFAULT_SUCCESS_URL")
            .ok()
            .filter(|s| !s.trim().is_empty()),
        port: billing_port,
        product_monthly: std::env::var("POLAR_PRODUCT_MONTHLY")
            .ok()
            .filter(|s| !s.trim().is_empty()),
        product_annual: std::env::var("POLAR_PRODUCT_ANNUAL")
            .ok()
            .filter(|s| !s.trim().is_empty()),
    };
    let mut metrics_stop = worker_shutdown.subscribe();
    let metrics_task = metrics_listener.map(|metrics_listener| {
        let app = metrics_router(observe.metrics(), database.clone());
        tokio::spawn(async move {
            let _ = axum::serve(metrics_listener, app)
                .with_graceful_shutdown(async move {
                    let _ = metrics_stop.wait_for(|stop| *stop).await;
                })
                .await;
        })
    });
    let signal = worker_shutdown.clone();
    let served = axum::serve(
        listener,
        router_with_observe(
            AppState {
                database,
                repository,
                guest: config.guest,
                trusted_proxies: config.trusted_proxies,
                handoff_cipher: config.handoff_cipher,
                identity: Some(identity),
                billing,
                audit_engine_verified,
            },
            observe,
        )
        .into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        #[cfg(unix)]
        {
            let mut terminate =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                    .expect("register SIGTERM");
            tokio::select! { _=tokio::signal::ctrl_c()=>{}, _=terminate.recv()=>{} }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
        signal.send_replace(true);
    })
    .await;
    worker_shutdown.send_replace(true);
    http_eval_shutdown.send_replace(true);
    if let Some(metrics_task) = metrics_task {
        let _ = metrics_task.await;
    }
    let worker_exit = match workers {
        Some(workers) => workers.await,
        None => Ok(()),
    };
    if let Some(engine) = engine {
        engine.shutdown().await;
    }
    if let Some(pool) = shutdown_pool {
        pool.close().await;
    }
    if let Some(pool) = worker_shutdown_pool {
        pool.close().await;
    }
    worker_exit?;
    Ok(served?)
}

fn lookup_env(name: &str) -> Result<Option<String>, String> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(format!("Invalid {name} encoding")),
    }
}

fn positive_env(name: &str, default: i64) -> Result<i64, String> {
    chess2gm_api::config::positive_lookup(&lookup_env, name, default)
}
