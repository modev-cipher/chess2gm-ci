use chess2gm_api::progression;
use sqlx::postgres::PgPoolOptions;
use std::{env, process::ExitCode};

#[tokio::main]
async fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("rebuild") => {}
        _ => {
            eprintln!("Usage: progression rebuild");
            return ExitCode::from(2);
        }
    }

    let url = match chess2gm_api::config::database_url_from_env() {
        Ok(url) => url,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    let Ok(pool) = PgPoolOptions::new().max_connections(2).connect(&url).await else {
        eprintln!("Failed to connect to database");
        return ExitCode::from(1);
    };

    let Ok(mut tx) = pool.begin().await else {
        eprintln!("Failed to start transaction");
        return ExitCode::from(1);
    };

    if let Err(err) = progression::rebuild(&mut tx).await {
        eprintln!("Rebuild failed: {err:?}");
        return ExitCode::from(1);
    }

    if let Err(err) = tx.commit().await {
        eprintln!("Commit failed: {err:?}");
        return ExitCode::from(1);
    }

    println!(
        "Progression projections rebuilt (version: {})",
        progression::PROJECTION_VERSION
    );
    ExitCode::SUCCESS
}
