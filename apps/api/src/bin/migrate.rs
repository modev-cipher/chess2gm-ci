use chess2gm_api::{config::database_url_from_env, storage::migrate};
use sqlx::postgres::PgPoolOptions;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let url = match database_url_from_env() {
        Ok(url) => url,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };
    let pool = match PgPoolOptions::new().max_connections(1).connect(&url).await {
        Ok(pool) => pool,
        Err(_) => {
            eprintln!("Failed to connect to database");
            return ExitCode::from(1);
        }
    };
    match migrate(&pool).await {
        Ok(()) => {
            println!("migrations applied");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("migration failed: {error}");
            ExitCode::from(1)
        }
    }
}
