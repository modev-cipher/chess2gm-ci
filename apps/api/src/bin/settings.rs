use std::{env, fs, io::Read, process::ExitCode};

use chess2gm_api::settings::{ApplyOutcome, SettingsSpec, apply, diff, format_changes, show};
use sqlx::postgres::PgPoolOptions;

const MAX_SETTINGS_FILE_BYTES: u64 = 64 * 1024;
const USAGE: &str = "usage: settings <show | diff <file> | apply <file> --reason <text>>";

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Show,
    Diff { file: String },
    Apply { file: String, reason: String },
}

fn parse_args(args: &[String]) -> Result<Command, String> {
    let Some(subcommand) = args.first().map(String::as_str) else {
        return Err(USAGE.to_owned());
    };
    match subcommand {
        "show" => {
            if args.len() != 1 {
                return Err(USAGE.to_owned());
            }
            Ok(Command::Show)
        }
        "diff" => {
            if args.len() != 2 {
                return Err(USAGE.to_owned());
            }
            Ok(Command::Diff {
                file: args[1].clone(),
            })
        }
        "apply" => {
            let Some(file) = args.get(1) else {
                return Err(USAGE.to_owned());
            };
            let rest = &args[2..];
            let reason = match rest {
                [flag, value] if flag == "--reason" => value.clone(),
                [flag_value] if flag_value.starts_with("--reason=") => {
                    flag_value.trim_start_matches("--reason=").to_owned()
                }
                _ => return Err(USAGE.to_owned()),
            };
            Ok(Command::Apply {
                file: file.clone(),
                reason,
            })
        }
        _ => Err(format!("unknown subcommand: {subcommand}\n{USAGE}")),
    }
}

fn read_settings_file(path: &str) -> Result<SettingsSpec, String> {
    let metadata = fs::metadata(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    if metadata.len() > MAX_SETTINGS_FILE_BYTES {
        return Err(format!(
            "settings file exceeds {MAX_SETTINGS_FILE_BYTES} bytes"
        ));
    }
    let file = fs::File::open(path).map_err(|error| format!("cannot open {path}: {error}"))?;
    let mut raw = String::new();
    file.take(MAX_SETTINGS_FILE_BYTES + 1)
        .read_to_string(&mut raw)
        .map_err(|error| format!("cannot read {path}: {error}"))?;
    if raw.len() as u64 > MAX_SETTINGS_FILE_BYTES {
        return Err(format!(
            "settings file exceeds {MAX_SETTINGS_FILE_BYTES} bytes"
        ));
    }
    SettingsSpec::parse_json_str(&raw).map_err(|error| error.to_string())
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = match parse_args(&args) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };

    let parsed_spec = match &command {
        Command::Show => None,
        Command::Diff { file } | Command::Apply { file, .. } => match read_settings_file(file) {
            Ok(spec) => Some(spec),
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(2);
            }
        },
    };

    if let Command::Apply { reason, .. } = &command
        && let Err(error) = chess2gm_api::settings::validate_reason(reason)
    {
        eprintln!("{error}");
        return ExitCode::from(2);
    }

    let database_url = match chess2gm_api::config::database_url_from_env() {
        Ok(url) => url,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    let pool = match PgPoolOptions::new()
        .max_connections(2)
        .connect(&database_url)
        .await
    {
        Ok(pool) => pool,
        Err(error) => {
            eprintln!("failed to connect to database: {error}");
            return ExitCode::from(1);
        }
    };

    match command {
        Command::Show => {
            let mut conn = match pool.acquire().await {
                Ok(conn) => conn,
                Err(error) => {
                    eprintln!("failed to acquire database connection: {error}");
                    return ExitCode::from(1);
                }
            };
            match show(&mut conn).await {
                Ok(current) => match serde_json::to_string_pretty(&current) {
                    Ok(json) => {
                        println!("{json}");
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!("failed to encode settings: {error}");
                        ExitCode::from(1)
                    }
                },
                Err(error) => {
                    eprintln!("failed to read settings: {error}");
                    ExitCode::from(1)
                }
            }
        }
        Command::Diff { .. } => {
            let spec = parsed_spec.expect("spec validated");
            let mut conn = match pool.acquire().await {
                Ok(conn) => conn,
                Err(error) => {
                    eprintln!("failed to acquire database connection: {error}");
                    return ExitCode::from(1);
                }
            };
            match show(&mut conn).await {
                Ok(current) => match diff(&current.settings, &spec) {
                    Ok(changes) => {
                        if changes.is_empty() {
                            println!("unchanged ({})", current.settings_version_id);
                        } else {
                            print!("{}", format_changes(&changes));
                        }
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!("{error}");
                        ExitCode::from(2)
                    }
                },
                Err(error) => {
                    eprintln!("failed to read settings: {error}");
                    ExitCode::from(1)
                }
            }
        }
        Command::Apply { reason, .. } => {
            let spec = parsed_spec.expect("spec validated");
            let mut tx = match pool.begin().await {
                Ok(tx) => tx,
                Err(error) => {
                    eprintln!("failed to start transaction: {error}");
                    return ExitCode::from(1);
                }
            };
            match apply(&mut tx, &spec, &reason).await {
                Ok(ApplyOutcome::Inserted {
                    settings_version_id,
                }) => {
                    if let Err(error) = tx.commit().await {
                        eprintln!("failed to commit settings change: {error}");
                        return ExitCode::from(1);
                    }
                    println!("{settings_version_id}");
                    ExitCode::SUCCESS
                }
                Ok(ApplyOutcome::Unchanged {
                    settings_version_id,
                }) => {
                    let _ = tx.rollback().await;
                    println!("unchanged ({settings_version_id})");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    let _ = tx.rollback().await;
                    eprintln!("{error}");
                    ExitCode::from(2)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_subcommands() {
        let v = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        assert_eq!(parse_args(&v(&["show"])).unwrap(), Command::Show);
        assert_eq!(
            parse_args(&v(&["diff", "current.json"])).unwrap(),
            Command::Diff {
                file: "current.json".into()
            }
        );
        assert_eq!(
            parse_args(&v(&["apply", "next.json", "--reason", "raise cap"])).unwrap(),
            Command::Apply {
                file: "next.json".into(),
                reason: "raise cap".into()
            }
        );
        assert_eq!(
            parse_args(&v(&["apply", "next.json", "--reason=raise cap"])).unwrap(),
            Command::Apply {
                file: "next.json".into(),
                reason: "raise cap".into()
            }
        );
        assert!(parse_args(&v(&["apply", "next.json"])).is_err());
        assert!(parse_args(&v(&["other"])).is_err());
    }
}
