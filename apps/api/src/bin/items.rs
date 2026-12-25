use std::{collections::HashMap, env, fs, path::Path, process::ExitCode};

use chess2gm_api::engine::manifest::VerifiedEngine;
use chess2gm_api::grading::{
    admit::{AdmissionCandidate, admit},
    floor::{FloorReportOptions, build_floor_report, format_table, manifest_sha256_from_path},
    item_file::{ImportOutcome, ItemDefinitionFile, import_item_file},
    seed::{SeedItemReport, SeedOptions, seed_items},
    verify::{
        RecordedTranscriptEngine, RecordedTranscriptSet, TranscriptFile, VerificationEngine,
        record_verification_and_run, reverify_validated_versions,
    },
};
use serde_json::json;
use sqlx::{Row, postgres::PgPoolOptions};

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!(
            "usage: items <validate|import|seed|verify|admit|reverify|report|floor-report|forms|lessons> ..."
        );
        return ExitCode::from(2);
    };

    if cmd == "validate" {
        let Some(target) = args.get(1) else {
            eprintln!("usage: items validate <dir|file>");
            return ExitCode::from(2);
        };
        return match load_items(Path::new(target)) {
            Ok(files) => {
                println!("validated={}", files.len());
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("validation failed: {err}");
                ExitCode::from(1)
            }
        };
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
            eprintln!("database error: {err}");
            return ExitCode::from(1);
        }
    };

    match cmd {
        "import" => {
            let Some(target) = args.get(1) else {
                eprintln!("usage: items import <dir|file>");
                return ExitCode::from(2);
            };
            let files = match load_items(Path::new(target)) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("validation failed: {e}");
                    return ExitCode::from(1);
                }
            };
            let (mut inserted, mut unchanged) = (0u64, 0u64);
            for (_, item) in files {
                match import_item_file(&pool, &item).await {
                    Ok(ImportOutcome::InsertedDraft { .. }) => inserted += 1,
                    Ok(ImportOutcome::Unchanged { .. }) => unchanged += 1,
                    Err(e) => {
                        eprintln!("import failed for {}: {e}", item.item_id);
                        return ExitCode::from(1);
                    }
                }
            }
            println!("imported={inserted} unchanged={unchanged}");
            ExitCode::SUCCESS
        }
        "seed" => {
            let parsed = match parse_seed_args(&args[1..]) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("{err}");
                    eprintln!(
                        "usage: items seed <items-dir> [--lessons <dir>] [--depth N] [--margin-cp N]"
                    );
                    return ExitCode::from(2);
                }
            };
            let files = match load_items(Path::new(parsed.target)) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("validation failed: {e}");
                    return ExitCode::from(1);
                }
            };
            let engine = match env::var_os("CHESS2GM_ENGINE_PATH") {
                Some(path) => match VerifiedEngine::open(Path::new(&path)) {
                    Ok(engine) => Some(engine),
                    Err(error) => {
                        eprintln!("engine verification failed: {error:?}");
                        return ExitCode::from(1);
                    }
                },
                None => None,
            };
            let options = SeedOptions {
                min_depth: parsed.depth,
                default_margin_cp: parsed.margin_cp,
                timeout: std::time::Duration::from_secs(120),
            };
            let items: Vec<ItemDefinitionFile> = files.into_iter().map(|(_, item)| item).collect();
            let reports = match seed_items(&pool, engine.as_ref(), &items, &options).await {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("seed failed: {e}");
                    return ExitCode::from(1);
                }
            };
            let lessons = match parsed.lessons {
                Some(dir) => {
                    match chess2gm_api::storage::lessons::import_lesson_path(&pool, Path::new(dir))
                        .await
                    {
                        Ok(report) => Some(report),
                        Err(err) => {
                            eprintln!("lessons import failed: {err}");
                            return ExitCode::from(1);
                        }
                    }
                }
                None => None,
            };
            let admitted = reports
                .iter()
                .filter(|r| matches!(r.status, "ADMITTED" | "CURRENT"))
                .count();
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "manifestSha256": engine.as_ref().map(VerifiedEngine::manifest_sha256),
                    "playable": admitted,
                    "items": reports,
                    "lessons": lessons,
                }))
                .unwrap_or_default()
            );
            seed_exit_code(&reports, engine.is_some())
        }
        "verify" => {
            let parsed = match parse_verify_args(&args[1..]) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("{err}");
                    eprintln!(
                        "usage: items verify <file> --manifest <sha> --transcript <json> [--depth N] [--margin-cp N]"
                    );
                    return ExitCode::from(2);
                }
            };
            let (msha, tpath, target, depth, margin_cp) = (
                parsed.manifest,
                parsed.transcript,
                parsed.target,
                parsed.depth,
                parsed.margin_cp,
            );
            let Ok(tr_raw) = fs::read_to_string(tpath) else {
                eprintln!("unable to read transcript");
                return ExitCode::from(1);
            };
            let Ok(transcript) = serde_json::from_str::<TranscriptFile>(&tr_raw) else {
                eprintln!("invalid transcript json");
                return ExitCode::from(1);
            };
            let engine: Box<dyn VerificationEngine> = match transcript {
                TranscriptFile::Single(analysis) => Box::new(RecordedTranscriptEngine {
                    analysis: Some(analysis),
                }),
                TranscriptFile::Multi(bundle) => Box::new(RecordedTranscriptSet {
                    searches: bundle.searches,
                }),
            };
            let items = match load_items(Path::new(target)) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("load failed: {e}");
                    return ExitCode::from(1);
                }
            };
            for (_, item) in items {
                let current_ver: Option<String> = sqlx::query_scalar(
                    "SELECT exercise_version_id::text FROM c2gm.current_exercise_versions WHERE item_id = $1",
                )
                .bind(&item.item_id)
                .fetch_optional(&pool)
                .await
                .unwrap_or(None);
                let Some(ver_id) = current_ver else {
                    eprintln!("item {} has not been imported yet", item.item_id);
                    return ExitCode::from(1);
                };
                match record_verification_and_run(
                    &pool,
                    engine.as_ref(),
                    &item,
                    &ver_id,
                    msha,
                    depth,
                    margin_cp,
                )
                .await
                {
                    Ok(out) => println!("{}", serde_json::to_string(&out).unwrap()),
                    Err(e) => {
                        eprintln!("verify failed for {}: {e}", item.item_id);
                        return ExitCode::from(1);
                    }
                }
            }
            ExitCode::SUCCESS
        }
        "admit" => {
            let Some(target) = args.get(1) else {
                eprintln!("usage: items admit <file>");
                return ExitCode::from(2);
            };
            let items = match load_items(Path::new(target)) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("load failed: {e}");
                    return ExitCode::from(1);
                }
            };
            for (_, item) in items {
                let mut tx = pool.begin().await.unwrap();
                let next_ver_num: i64 = sqlx::query_scalar(
                    "SELECT COALESCE(max(version_number), 0) + 1 FROM c2gm.exercise_versions WHERE item_id = $1",
                )
                .bind(&item.item_id)
                .fetch_one(&mut *tx)
                .await
                .unwrap_or(1);
                let vid = format!("{}-v{next_ver_num}", item.item_id);
                match admit(
                    &mut tx,
                    AdmissionCandidate {
                        item: &item,
                        target_version_id: &vid,
                        caller_principal_id: None,
                        repertoire_digest: None,
                    },
                )
                .await
                {
                    Ok(out) => {
                        tx.commit().await.unwrap();
                        println!("{}", serde_json::to_string(&out).unwrap());
                    }
                    Err(e) => {
                        eprintln!("admit refused for {}: {e}", item.item_id);
                        return ExitCode::from(1);
                    }
                }
            }
            ExitCode::SUCCESS
        }
        "reverify" => {
            let parsed = match parse_reverify_args(&args[1..]) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("{err}");
                    eprintln!(
                        "usage: items reverify --manifest <sha> --transcript <json> [--depth N] [--margin-cp N]"
                    );
                    return ExitCode::from(2);
                }
            };
            let (msha, tpath, depth, margin_cp) = (
                parsed.manifest,
                parsed.transcript,
                parsed.depth,
                parsed.margin_cp,
            );
            let tr_raw = fs::read_to_string(tpath).unwrap();
            let transcript: TranscriptFile = serde_json::from_str(&tr_raw).unwrap();
            let engine: Box<dyn VerificationEngine> = match transcript {
                TranscriptFile::Single(analysis) => Box::new(RecordedTranscriptEngine {
                    analysis: Some(analysis),
                }),
                TranscriptFile::Multi(bundle) => Box::new(RecordedTranscriptSet {
                    searches: bundle.searches,
                }),
            };
            match reverify_validated_versions(&pool, engine.as_ref(), msha, depth, margin_cp).await
            {
                Ok((passed, withdrawn)) => {
                    println!("reverified_passed={passed} withdrawn={withdrawn}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("reverify failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        "report" => {
            let rows = sqlx::query(
                "SELECT ev.skill, ev.theme, i.pool, ev.depth, ev.truth_source_type,
                        COALESCE(ev.admission_route, 'NONE') AS route, cv.status, count(*)::bigint AS total
                 FROM c2gm.current_exercise_versions cv
                 JOIN c2gm.exercise_versions ev USING(exercise_version_id)
                 JOIN c2gm.items i ON i.item_id = cv.item_id
                 GROUP BY 1, 2, 3, 4, 5, 6, 7
                 ORDER BY 1, 2, 3, 4",
            )
            .fetch_all(&pool)
            .await
            .unwrap_or_default();
            let list: Vec<_> = rows
                .into_iter()
                .map(|r| {
                    json!({
                        "skill": r.get::<String, _>("skill"),
                        "theme": r.get::<String, _>("theme"),
                        "pool": r.get::<String, _>("pool"),
                        "depth": r.get::<String, _>("depth"),
                        "truthSourceType": r.get::<String, _>("truth_source_type"),
                        "admissionRoute": r.get::<String, _>("route"),
                        "status": r.get::<String, _>("status"),
                        "count": r.get::<i64, _>("total"),
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({"report": list})).unwrap()
            );
            ExitCode::SUCCESS
        }
        "floor-report" => {
            let parsed = match parse_floor_report_args(&args[1..]) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("{err}");
                    eprintln!(
                        "usage: items floor-report [--json] [--min-training N] [--min-benchmark-forms N] [--min-themes-per-skill N] [--manifest <path>]"
                    );
                    return ExitCode::from(2);
                }
            };
            let manifest_sha256 = match manifest_sha256_from_path(parsed.manifest.map(Path::new)) {
                Ok(sha) => sha,
                Err(err) => {
                    eprintln!("manifest error: {err}");
                    return ExitCode::from(1);
                }
            };
            let options = FloorReportOptions {
                min_training: parsed.min_training,
                min_benchmark_forms: parsed.min_benchmark_forms,
                min_themes_per_skill: parsed.min_themes_per_skill,
                manifest_sha256,
            };
            match build_floor_report(&pool, &options).await {
                Ok(report) => {
                    if parsed.json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        print!("{}", format_table(&report));
                    }
                    if report.overall_pass {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::from(1)
                    }
                }
                Err(err) => {
                    eprintln!("floor-report failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        "forms" => {
            if args.get(1).map(String::as_str) != Some("build") {
                eprintln!(
                    "usage: items forms build --family <id> [--band <1..10>] [--skill-mix <json>] [--allow-single]"
                );
                return ExitCode::from(2);
            }
            let Some(family) = arg_value(&args, "--family") else {
                eprintln!("--family <id> is required");
                return ExitCode::from(2);
            };
            let band: Option<i32> = arg_value(&args, "--band").and_then(|s| s.parse().ok());
            let skill_mix = match arg_value(&args, "--skill-mix") {
                Some(raw) => match serde_json::from_str(raw) {
                    Ok(parsed) => Some(parsed),
                    Err(err) => {
                        eprintln!("invalid --skill-mix JSON: {err}");
                        return ExitCode::from(2);
                    }
                },
                None => None,
            };
            let allow_single = args.iter().any(|a| a == "--allow-single");
            match chess2gm_api::storage::benchmarks::build_forms(
                &pool,
                family,
                band,
                skill_mix,
                allow_single,
            )
            .await
            {
                Ok(report) => {
                    println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("forms build failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        "lessons" => {
            if args.get(1).map(String::as_str) != Some("import") {
                eprintln!("usage: items lessons import <file|dir>");
                return ExitCode::from(2);
            }
            let Some(target) = args.get(2) else {
                eprintln!("lesson file or directory path is required");
                return ExitCode::from(2);
            };
            match chess2gm_api::storage::lessons::import_lesson_path(&pool, Path::new(target)).await
            {
                Ok(report) => {
                    println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("lessons import failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            ExitCode::from(2)
        }
    }
}

fn arg_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].as_str())
}

struct SeedCliArgs<'a> {
    target: &'a str,
    lessons: Option<&'a str>,
    depth: u32,
    margin_cp: i64,
}

struct VerifyCliArgs<'a> {
    target: &'a str,
    manifest: &'a str,
    transcript: &'a str,
    depth: u32,
    margin_cp: i64,
}

struct ReverifyCliArgs<'a> {
    manifest: &'a str,
    transcript: &'a str,
    depth: u32,
    margin_cp: i64,
}

struct FloorReportCliArgs<'a> {
    json: bool,
    min_training: usize,
    min_benchmark_forms: usize,
    min_themes_per_skill: usize,
    manifest: Option<&'a str>,
}

fn parse_positive_usize(raw: &str, flag: &str) -> Result<usize, String> {
    let val: usize = raw
        .parse()
        .map_err(|_| format!("invalid {flag} value: {raw}"))?;
    if val < 1 {
        return Err(format!("{flag} must be >= 1"));
    }
    Ok(val)
}

fn parse_floor_report_args(tail: &[String]) -> Result<FloorReportCliArgs<'_>, String> {
    let mut json = false;
    let mut min_training = 6usize;
    let mut min_benchmark_forms = 2usize;
    let mut min_themes_per_skill = 1usize;
    let mut manifest: Option<&str> = None;
    let mut seen_min_training = false;
    let mut seen_min_forms = false;
    let mut seen_min_themes = false;

    let mut i = 0;
    while i < tail.len() {
        match tail[i].as_str() {
            "--json" => {
                if json {
                    return Err("duplicate flag: --json".into());
                }
                json = true;
                i += 1;
            }
            "--min-training" => {
                if seen_min_training {
                    return Err("duplicate flag: --min-training".into());
                }
                let val = tail
                    .get(i + 1)
                    .ok_or_else(|| "missing value for --min-training".to_owned())?;
                min_training = parse_positive_usize(val, "--min-training")?;
                seen_min_training = true;
                i += 2;
            }
            "--min-benchmark-forms" => {
                if seen_min_forms {
                    return Err("duplicate flag: --min-benchmark-forms".into());
                }
                let val = tail
                    .get(i + 1)
                    .ok_or_else(|| "missing value for --min-benchmark-forms".to_owned())?;
                min_benchmark_forms = parse_positive_usize(val, "--min-benchmark-forms")?;
                seen_min_forms = true;
                i += 2;
            }
            "--min-themes-per-skill" => {
                if seen_min_themes {
                    return Err("duplicate flag: --min-themes-per-skill".into());
                }
                let val = tail
                    .get(i + 1)
                    .ok_or_else(|| "missing value for --min-themes-per-skill".to_owned())?;
                min_themes_per_skill = parse_positive_usize(val, "--min-themes-per-skill")?;
                seen_min_themes = true;
                i += 2;
            }
            "--manifest" => {
                if manifest.is_some() {
                    return Err("duplicate flag: --manifest".into());
                }
                let val = tail
                    .get(i + 1)
                    .ok_or_else(|| "missing value for --manifest".to_owned())?;
                if val.trim().is_empty() || val.starts_with('-') {
                    return Err("invalid value for --manifest".into());
                }
                manifest = Some(val.as_str());
                i += 2;
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    Ok(FloorReportCliArgs {
        json,
        min_training,
        min_benchmark_forms,
        min_themes_per_skill,
        manifest,
    })
}

fn parse_flags<'a>(
    tail: &'a [String],
    allowed: &[&'static str],
) -> Result<(Vec<&'a str>, HashMap<&'static str, &'a str>), String> {
    let mut positional = Vec::new();
    let mut flags = HashMap::new();
    let mut i = 0;
    while i < tail.len() {
        let tok = tail[i].as_str();
        if tok.starts_with("--") {
            let Some(&known) = allowed.iter().find(|&&f| f == tok) else {
                return Err(format!("unknown flag: {tok}"));
            };
            if flags.contains_key(known) {
                return Err(format!("duplicate flag: {tok}"));
            }
            let val = tail
                .get(i + 1)
                .map(String::as_str)
                .ok_or_else(|| format!("missing value for {tok}"))?;
            flags.insert(known, val);
            i += 2;
        } else {
            positional.push(tok);
            i += 1;
        }
    }
    Ok((positional, flags))
}

fn parse_depth(raw: Option<&str>, default: u32) -> Result<u32, String> {
    match raw {
        None => Ok(default),
        Some(v) => {
            let d: u32 = v
                .parse()
                .map_err(|_| format!("invalid --depth value: {v}"))?;
            if d < 1 {
                return Err("--depth must be >= 1".into());
            }
            Ok(d)
        }
    }
}

fn parse_margin_cp(raw: Option<&str>, default: i64) -> Result<i64, String> {
    match raw {
        None => Ok(default),
        Some(v) => {
            let m: i64 = v
                .parse()
                .map_err(|_| format!("invalid --margin-cp value: {v}"))?;
            if m < 0 {
                return Err("--margin-cp must be >= 0".into());
            }
            Ok(m)
        }
    }
}

fn parse_seed_args(tail: &[String]) -> Result<SeedCliArgs<'_>, String> {
    let (positional, flags) = parse_flags(tail, &["--lessons", "--depth", "--margin-cp"])?;
    if positional.len() != 1 {
        return Err("expected <items-dir>".into());
    }
    Ok(SeedCliArgs {
        target: positional[0],
        lessons: flags.get("--lessons").copied(),
        depth: parse_depth(flags.get("--depth").copied(), 20)?,
        margin_cp: parse_margin_cp(flags.get("--margin-cp").copied(), 100)?,
    })
}

fn parse_verify_args(tail: &[String]) -> Result<VerifyCliArgs<'_>, String> {
    let (positional, flags) = parse_flags(
        tail,
        &["--manifest", "--transcript", "--depth", "--margin-cp"],
    )?;
    if positional.len() != 1 {
        return Err("expected <file>".into());
    }
    let manifest = flags
        .get("--manifest")
        .copied()
        .ok_or_else(|| "--manifest is required".to_owned())?;
    let transcript = flags
        .get("--transcript")
        .copied()
        .ok_or_else(|| "--transcript is required".to_owned())?;
    Ok(VerifyCliArgs {
        target: positional[0],
        manifest,
        transcript,
        depth: parse_depth(flags.get("--depth").copied(), 12)?,
        margin_cp: parse_margin_cp(flags.get("--margin-cp").copied(), 100)?,
    })
}

fn parse_reverify_args(tail: &[String]) -> Result<ReverifyCliArgs<'_>, String> {
    let (positional, flags) = parse_flags(
        tail,
        &["--manifest", "--transcript", "--depth", "--margin-cp"],
    )?;
    if !positional.is_empty() {
        return Err(format!("unexpected argument: {}", positional[0]));
    }
    let manifest = flags
        .get("--manifest")
        .copied()
        .ok_or_else(|| "--manifest <sha> is required".to_owned())?;
    let transcript = flags
        .get("--transcript")
        .copied()
        .ok_or_else(|| "--transcript <json> is required".to_owned())?;
    Ok(ReverifyCliArgs {
        manifest,
        transcript,
        depth: parse_depth(flags.get("--depth").copied(), 12)?,
        margin_cp: parse_margin_cp(flags.get("--margin-cp").copied(), 100)?,
    })
}

fn seed_exit_code(reports: &[SeedItemReport], has_engine: bool) -> ExitCode {
    let any_failed = reports
        .iter()
        .any(|r| matches!(r.status, "VERIFICATION_FAILED" | "NOT_ADMITTED"));
    let any_draft = reports.iter().any(|r| r.status == "IMPORTED_DRAFT");
    let admitted = reports
        .iter()
        .filter(|r| matches!(r.status, "ADMITTED" | "CURRENT"))
        .count();
    if any_failed || (has_engine && (any_draft || (!reports.is_empty() && admitted == 0))) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn load_items(path: &Path) -> Result<Vec<(String, ItemDefinitionFile)>, String> {
    let mut files = Vec::new();
    collect_json(path, &mut files)?;
    files.sort();
    let mut out = Vec::with_capacity(files.len());
    for p in files {
        let raw = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let parsed = ItemDefinitionFile::parse_json_str(&raw)
            .map_err(|code| format!("{}: {code}", p.display()))?;
        out.push((p.display().to_string(), parsed));
    }
    Ok(out)
}

fn collect_json(path: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    let entries = fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
    for entry in entries {
        let p = entry.map_err(|e| e.to_string())?.path();
        if p.is_dir() {
            collect_json(&p, out)?;
        } else if p.extension().and_then(|e| e.to_str()) == Some("json") {
            out.push(p);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_owned()).collect()
    }

    #[test]
    fn seed_cli_parser_rejects_invalid_and_missing_flags() {
        assert!(parse_seed_args(&s(&["content/items", "--depth", "abc"])).is_err());
        assert!(parse_seed_args(&s(&["content/items", "--depth", "0"])).is_err());
        assert!(parse_seed_args(&s(&["content/items", "--margin-cp", "-1"])).is_err());
        assert!(parse_seed_args(&s(&["content/items", "--depth"])).is_err());
        assert!(parse_seed_args(&s(&["content/items", "--bogus", "1"])).is_err());
        assert!(parse_seed_args(&s(&["--lessons", "content/lessons"])).is_err());

        let seed_args = s(&[
            "content/items",
            "--lessons",
            "content/lessons",
            "--depth",
            "20",
            "--margin-cp",
            "0",
        ]);
        let ok = parse_seed_args(&seed_args).unwrap();
        assert_eq!(ok.target, "content/items");
        assert_eq!(ok.lessons, Some("content/lessons"));
        assert_eq!(ok.depth, 20);
        assert_eq!(ok.margin_cp, 0);
    }

    #[test]
    fn verify_and_reverify_cli_parsers_validate_flags() {
        assert!(
            parse_verify_args(&s(&[
                "item.json",
                "--manifest",
                "a",
                "--transcript",
                "t.json",
                "--depth",
                "0"
            ]))
            .is_err()
        );
        assert!(
            parse_reverify_args(&s(&["extra", "--manifest", "a", "--transcript", "t.json"]))
                .is_err()
        );
        assert!(
            parse_reverify_args(&s(&[
                "--manifest",
                "a",
                "--transcript",
                "t.json",
                "--margin-cp",
                "-5"
            ]))
            .is_err()
        );
        let reverify_args = s(&[
            "--manifest",
            "a",
            "--transcript",
            "t.json",
            "--depth",
            "14",
            "--margin-cp",
            "50",
        ]);
        let ok = parse_reverify_args(&reverify_args).unwrap();
        assert_eq!(ok.depth, 14);
        assert_eq!(ok.margin_cp, 50);
    }

    #[test]
    fn floor_report_cli_parser_defaults_and_rejects_bad_flags() {
        let def = parse_floor_report_args(&[]).unwrap();
        assert!(!def.json);
        assert_eq!(def.min_training, 6);
        assert_eq!(def.min_benchmark_forms, 2);
        assert_eq!(def.min_themes_per_skill, 1);
        assert!(def.manifest.is_none());

        let custom_args = s(&[
            "--json",
            "--min-training",
            "8",
            "--min-benchmark-forms",
            "3",
            "--min-themes-per-skill",
            "2",
            "--manifest",
            "apps/api/engine.lock.json",
        ]);
        let custom = parse_floor_report_args(&custom_args).unwrap();
        assert!(custom.json);
        assert_eq!(custom.min_training, 8);
        assert_eq!(custom.min_benchmark_forms, 3);
        assert_eq!(custom.min_themes_per_skill, 2);
        assert_eq!(custom.manifest, Some("apps/api/engine.lock.json"));

        assert!(parse_floor_report_args(&s(&["--min-training", "0"])).is_err());
        assert!(parse_floor_report_args(&s(&["--min-benchmark-forms", "abc"])).is_err());
        assert!(parse_floor_report_args(&s(&["--json", "--json"])).is_err());
        assert!(parse_floor_report_args(&s(&["--manifest"])).is_err());
        assert!(parse_floor_report_args(&s(&["--manifest", "--json"])).is_err());
        assert!(parse_floor_report_args(&s(&["--manifest", ""])).is_err());
        assert!(parse_floor_report_args(&s(&["unexpected"])).is_err());
    }

    #[test]
    fn seed_exit_code_fails_on_refusal_or_unadmitted_engine_run() {
        let admitted = SeedItemReport {
            item_id: "i1".into(),
            status: "ADMITTED",
            exercise_version_id: Some("v1".into()),
            reason: None,
            details: None,
        };
        let draft = SeedItemReport {
            item_id: "i2".into(),
            status: "IMPORTED_DRAFT",
            exercise_version_id: Some("v1".into()),
            reason: None,
            details: None,
        };
        let failed = SeedItemReport {
            item_id: "i3".into(),
            status: "VERIFICATION_FAILED",
            exercise_version_id: Some("v1".into()),
            reason: Some("FAIL".into()),
            details: None,
        };
        assert_eq!(
            seed_exit_code(std::slice::from_ref(&admitted), true),
            ExitCode::SUCCESS
        );
        assert_eq!(
            seed_exit_code(std::slice::from_ref(&draft), false),
            ExitCode::SUCCESS
        );
        assert_ne!(seed_exit_code(&[draft], true), ExitCode::SUCCESS);
        assert_ne!(seed_exit_code(&[admitted, failed], true), ExitCode::SUCCESS);
    }
}
