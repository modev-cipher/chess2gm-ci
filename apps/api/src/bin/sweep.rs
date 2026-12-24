use std::{env, process::ExitCode};

use chess2gm_api::review::abandon::close_abandoned;
use sqlx::postgres::PgPoolOptions;

const DEFAULT_BATCH_SIZE: i64 = 100;
const MAX_BATCH_SIZE: i64 = 1000;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(subcommand) = args.first().map(String::as_str) else {
        eprintln!("usage: sweep runs [--limit N]");
        return ExitCode::from(2);
    };
    if subcommand != "runs" {
        eprintln!("unknown subcommand: {subcommand}");
        return ExitCode::from(2);
    }

    let mut batch = match env::var("CHESS2GM_SWEEP_BATCH") {
        Ok(raw) => match raw.parse::<i64>() {
            Ok(value) if (1..=MAX_BATCH_SIZE).contains(&value) => value,
            _ => {
                eprintln!("CHESS2GM_SWEEP_BATCH must be between 1 and {MAX_BATCH_SIZE}");
                return ExitCode::from(2);
            }
        },
        Err(_) => DEFAULT_BATCH_SIZE,
    };

    if args.len() > 1 {
        if args.len() == 3 && args[1] == "--limit" {
            match args[2].parse::<i64>() {
                Ok(value) if (1..=MAX_BATCH_SIZE).contains(&value) => batch = value,
                _ => {
                    eprintln!("--limit must be between 1 and {MAX_BATCH_SIZE}");
                    return ExitCode::from(2);
                }
            }
        } else {
            eprintln!("usage: sweep runs [--limit N]");
            return ExitCode::from(2);
        }
    }

    let database_url = match chess2gm_api::config::database_url_from_env() {
        Ok(url) => url,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    let pool = match PgPoolOptions::new()
        .max_connections(4)
        .connect(&database_url)
        .await
    {
        Ok(pool) => pool,
        Err(error) => {
            eprintln!("failed to connect to database: {error}");
            return ExitCode::from(1);
        }
    };

    let mut total_closed = 0u64;
    loop {
        match close_abandoned(&pool, None, batch).await {
            Ok(closed) => {
                total_closed += closed;
                if i64::try_from(closed).is_ok_and(|n| n < batch) {
                    break;
                }
            }
            Err(error) => {
                eprintln!("abandon sweep failed: {error}");
                return ExitCode::from(1);
            }
        }
    }

    println!("closed_abandoned={total_closed}");
    ExitCode::SUCCESS
}
