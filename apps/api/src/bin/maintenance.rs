use std::{env, process::ExitCode};

use chess2gm_api::erasure::{
    process_pending_erasures, reapply_erasure_ledger, sweep_expired_guests,
};
use sqlx::postgres::PgPoolOptions;

const DEFAULT_BATCH: i64 = 200;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!("usage: maintenance <erase|guests-expire|reapply-ledger> [--limit N]");
        return ExitCode::from(2);
    };

    let mut limit = DEFAULT_BATCH;
    if args.len() > 1 {
        if args.len() == 3 && args[1] == "--limit" {
            match args[2].parse::<i64>() {
                Ok(v) if (1..=5_000).contains(&v) => limit = v,
                _ => {
                    eprintln!("--limit must be between 1 and 5000");
                    return ExitCode::from(2);
                }
            }
        } else {
            eprintln!("usage: maintenance <erase|guests-expire|reapply-ledger> [--limit N]");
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
        Ok(p) => p,
        Err(err) => {
            eprintln!("failed to connect: {err}");
            return ExitCode::from(1);
        }
    };

    match cmd {
        "erase" => match process_pending_erasures(&pool, limit).await {
            Ok(n) => {
                println!("erased_jobs={n}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("erasure failed: {err}");
                ExitCode::from(1)
            }
        },
        "guests-expire" => match sweep_expired_guests(&pool, limit).await {
            Ok(n) => {
                println!("swept_guests={n}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("guest expiry sweep failed: {err}");
                ExitCode::from(1)
            }
        },
        "reapply-ledger" => match reapply_erasure_ledger(&pool, limit).await {
            Ok(n) => {
                println!("reapplied_ledger={n}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("ledger reapply failed: {err}");
                ExitCode::from(1)
            }
        },
        other => {
            eprintln!("unknown subcommand: {other}");
            ExitCode::from(2)
        }
    }
}
