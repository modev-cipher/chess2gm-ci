use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    env,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use chess2gm_api::{
    engine::{
        manifest::VerifiedEngine,
        verification::{AnalysisError, AnalysisSession, VerificationSearch},
    },
    finder::{
        Candidate, CandidateKind, DEFAULT_JOBS, OBVIOUS_DEPTH, OutputConfig, SCAN_DEPTH,
        SCAN_MIN_LEGAL_MOVES, SCAN_MIN_PLY, SCAN_MULTI_PV, SEARCH_TIMEOUT, ScanPosition,
        build::{SearchError, Searcher, build_and_judge},
        classify::{
            ScanMatch, classify_position, is_obvious_at_a_glance, pick_refuted_sacrifice,
            select_candidates,
        },
    },
    grading::{
        item_file::{ItemDefinitionFile, ItemRightsTag},
        verify::TranscriptAnalysis,
        win_chance::{line_win_chance, rank_lines},
    },
    storage::exercises::{ItemAccess, validate_item_access},
};
use chess2gm_contracts::{Terminal, exercise::ExercisePool};
use chess2gm_domain::{
    apply_move, legal_uci_moves, move_attributes,
    pgn::{game_mainline_uci, read_games},
    position_key,
};
use serde::Serialize;
use tokio::{sync::watch, task::JoinSet};

struct CliArgs {
    pgn: PathBuf,
    engine: PathBuf,
    engine_lock: Option<PathBuf>,
    out: PathBuf,
    source_id: String,
    access: ItemAccess,
    rights_tag: ItemRightsTag,
    reference: Option<String>,
    locator: String,
    jobs: usize,
    max_games: Option<usize>,
    skip_games: usize,
    report: PathBuf,
}

#[derive(Debug, Clone)]
struct GameJob {
    index: usize,
    root_fen: String,
    moves: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct RunReport {
    games_total: usize,
    games_finished: usize,
    games_skipped: usize,
    skipped_reasons: BTreeMap<String, usize>,
    candidates_by_kind: BTreeMap<String, usize>,
    results_by_kind: BTreeMap<String, usize>,
    drops_by_kind: BTreeMap<String, BTreeMap<String, usize>>,
    interrupted: bool,
}

impl RunReport {
    fn record_skip(&mut self, reason: &str) {
        self.games_skipped += 1;
        *self.skipped_reasons.entry(reason.to_owned()).or_insert(0) += 1;
    }

    fn record_candidate(&mut self, kind: CandidateKind) {
        *self
            .candidates_by_kind
            .entry(kind.as_str().to_owned())
            .or_insert(0) += 1;
    }

    fn record_result(&mut self, kind: &str) {
        *self.results_by_kind.entry(kind.to_owned()).or_insert(0) += 1;
    }

    fn record_drop(&mut self, kind: &str, reason: &str) {
        *self
            .drops_by_kind
            .entry(kind.to_owned())
            .or_default()
            .entry(reason.to_owned())
            .or_insert(0) += 1;
    }
}

struct SessionSearcher {
    engine: Arc<VerifiedEngine>,
    session: Option<AnalysisSession>,
    cancel: watch::Receiver<bool>,
}

impl SessionSearcher {
    fn new(engine: Arc<VerifiedEngine>, cancel: watch::Receiver<bool>) -> Self {
        Self {
            engine,
            session: None,
            cancel,
        }
    }

    async fn close(&mut self) {
        if let Some(session) = self.session.take() {
            session.close().await;
        }
    }

    async fn ensure_session(&mut self) -> Result<(), SearchError> {
        if *self.cancel.borrow() {
            return Err(SearchError::Cancelled);
        }
        if self.session.is_none() {
            let opened = tokio::select! {
                biased;
                Ok(_) = self.cancel.wait_for(|v| *v) => return Err(SearchError::Cancelled),
                res = AnalysisSession::open(&self.engine) => res,
            };
            match opened {
                Ok(session) => self.session = Some(session),
                Err(AnalysisError::Timeout(msg)) => return Err(SearchError::Timeout(msg)),
                Err(err) => return Err(SearchError::Engine(err.to_string())),
            }
        }
        Ok(())
    }
}

impl Searcher for SessionSearcher {
    async fn search(
        &mut self,
        root_fen: &str,
        moves: &[String],
        search_move: Option<&str>,
        depth: u32,
        multi_pv: usize,
        timeout: Duration,
    ) -> Result<TranscriptAnalysis, SearchError> {
        self.ensure_session().await?;
        let req = VerificationSearch {
            depth,
            multi_pv,
            timeout,
        };
        let result = {
            let session = self.session.as_mut().expect("session initialized");
            let cancel = &mut self.cancel;
            tokio::select! {
                biased;
                Ok(_) = cancel.wait_for(|v| *v) => None,
                res = session.analyze(root_fen, moves, search_move, &req) => Some(res),
            }
        };
        let Some(result) = result else {
            self.session = None;
            return Err(SearchError::Cancelled);
        };
        match result {
            Ok(analysis) => Ok(analysis),
            Err(AnalysisError::Timeout(msg)) => {
                // Drop poisoned session so the next search opens a clean process.
                self.session = None;
                Err(SearchError::Timeout(msg))
            }
            Err(err) => {
                self.session = None;
                Err(SearchError::Engine(err.to_string()))
            }
        }
    }
}

struct SharedState {
    queue: Mutex<VecDeque<GameJob>>,
    seen_keys: Mutex<BTreeSet<String>>,
    report: Mutex<RunReport>,
    tmp_seq: AtomicUsize,
    out_dir: PathBuf,
    output: OutputConfig,
    total_games: usize,
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = match parse_args(env::args().skip(1).collect()) {
        Ok(args) => args,
        Err(msg) => {
            eprintln!("{msg}");
            eprintln!(
                "usage: find_exercises --pgn FILE --engine BIN [--engine-lock LOCK.json] --out DIR \
                 --source-id ID --access FREE|PRO --rights CC0|CLEARED|PLAYER_GAME \
                 [--reference TEXT] --locator TEXT [--jobs N=4] [--max-games N] [--skip-games N] \
                 --report FILE"
            );
            return ExitCode::from(2);
        }
    };

    let engine = match open_engine(&args.engine, args.engine_lock.as_deref()) {
        Ok(engine) => Arc::new(engine),
        Err(err) => {
            eprintln!("failed to open engine: {err}");
            return ExitCode::from(1);
        }
    };

    let pgn_raw = match fs::read_to_string(&args.pgn) {
        Ok(raw) => raw,
        Err(err) => {
            eprintln!("failed to read --pgn {}: {err}", args.pgn.display());
            return ExitCode::from(1);
        }
    };

    if let Err(err) = prepare_out_dir(&args.out) {
        eprintln!("invalid --out directory: {err}");
        return ExitCode::from(1);
    }

    let mut report = RunReport::default();
    let jobs = load_games(&pgn_raw, args.skip_games, args.max_games, &mut report);
    report.games_total = jobs.len() + report.games_skipped;
    let total_games = jobs.len();

    let output = OutputConfig {
        source_id: args.source_id,
        access: args.access,
        rights_tag: args.rights_tag,
        locator: args.locator,
        reference: args.reference,
        manifest_sha256: engine.manifest_sha256().to_owned(),
    };

    let shared = Arc::new(SharedState {
        queue: Mutex::new(jobs.into_iter().collect()),
        seen_keys: Mutex::new(BTreeSet::new()),
        report: Mutex::new(report),
        tmp_seq: AtomicUsize::new(0),
        out_dir: args.out.clone(),
        output,
        total_games,
    });

    let (cancel_tx, cancel_rx) = watch::channel(false);
    let signal_task = tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = cancel_tx.send(true);
        }
    });

    let mut workers = JoinSet::new();
    for _ in 0..args.jobs {
        let engine = Arc::clone(&engine);
        let shared = Arc::clone(&shared);
        let cancel = cancel_rx.clone();
        workers.spawn(async move {
            worker_loop(engine, shared, cancel).await;
        });
    }

    while workers.join_next().await.is_some() {}
    signal_task.abort();

    let interrupted = *cancel_rx.borrow();
    let final_report = {
        let mut guard = shared.report.lock().unwrap_or_else(|e| e.into_inner());
        guard.interrupted = interrupted;
        serde_json::to_vec_pretty(&*guard)
    };
    let report_bytes = match final_report {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("failed to serialize report: {err}");
            return ExitCode::from(1);
        }
    };
    if let Err(err) = write_atomic(&args.report, &report_bytes, &shared.tmp_seq) {
        eprintln!("failed to write report {}: {err}", args.report.display());
        return ExitCode::from(1);
    }

    if interrupted {
        ExitCode::from(130)
    } else {
        ExitCode::SUCCESS
    }
}

async fn worker_loop(
    engine: Arc<VerifiedEngine>,
    shared: Arc<SharedState>,
    cancel: watch::Receiver<bool>,
) {
    let mut searcher = SessionSearcher::new(engine, cancel.clone());
    loop {
        if *cancel.borrow() {
            break;
        }
        let job = {
            let mut q = shared.queue.lock().unwrap_or_else(|e| e.into_inner());
            q.pop_front()
        };
        let Some(job) = job else {
            break;
        };

        let (kept, dropped, cancelled) = process_game(&mut searcher, &shared, &job).await;
        {
            let mut report = shared.report.lock().unwrap_or_else(|e| e.into_inner());
            if !cancelled {
                report.games_finished += 1;
            }
        }
        println!(
            "game {}/{}: kept={} dropped={}{}",
            job.index + 1,
            shared.total_games,
            kept,
            dropped,
            if cancelled { " (cancelled)" } else { "" }
        );
        if cancelled {
            break;
        }
    }
    searcher.close().await;
}

async fn process_game(
    searcher: &mut SessionSearcher,
    shared: &SharedState,
    job: &GameJob,
) -> (usize, usize, bool) {
    let mut fen = job.root_fen.clone();
    let mut prev_move: Option<String> = None;
    let mut prev_was_capture = false;
    let mut scan_wp: Vec<Option<f64>> = vec![None; job.moves.len()];
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut cancelled = false;
    let mut dropped = 0usize;

    for (ply, mv) in job.moves.iter().enumerate() {
        if *searcher.cancel.borrow() {
            cancelled = true;
            break;
        }
        if ply >= SCAN_MIN_PLY {
            let Ok(legal) = legal_uci_moves(&fen) else {
                break;
            };
            if legal.len() >= SCAN_MIN_LEGAL_MOVES {
                match searcher
                    .search(&fen, &[], None, SCAN_DEPTH, SCAN_MULTI_PV, SEARCH_TIMEOUT)
                    .await
                {
                    Ok(analysis) => {
                        let ranked = rank_lines(&analysis.lines);
                        scan_wp[ply] = ranked.first().and_then(line_win_chance);
                        let prev_player_wp = ply.checked_sub(2).and_then(|i| scan_wp[i]);
                        let scan_pos = ScanPosition {
                            root_fen: fen.clone(),
                            ply,
                            prev_move_uci: prev_move.clone(),
                            prev_move_was_capture: prev_was_capture,
                            prev_player_wp,
                            analysis,
                        };
                        match classify_position(&scan_pos, &legal) {
                            Some(ScanMatch::Direct(cand)) => {
                                let obvious = if cand.kind.must_not_be_obvious() {
                                    match searcher
                                        .search(&fen, &[], None, OBVIOUS_DEPTH, 2, SEARCH_TIMEOUT)
                                        .await
                                    {
                                        Ok(glance) => ranked.first().is_none_or(|best| {
                                            is_obvious_at_a_glance(&glance.lines, &best.uci)
                                        }),
                                        Err(SearchError::Cancelled) => {
                                            cancelled = true;
                                            break;
                                        }
                                        Err(err) => {
                                            let mut report = shared
                                                .report
                                                .lock()
                                                .unwrap_or_else(|e| e.into_inner());
                                            report.record_drop("GLANCE", err.reason_code());
                                            true
                                        }
                                    }
                                } else {
                                    false
                                };
                                if obvious {
                                    let mut report =
                                        shared.report.lock().unwrap_or_else(|e| e.into_inner());
                                    report.record_drop(cand.kind.as_str(), "OBVIOUS_MOVE");
                                    dropped += 1;
                                } else {
                                    candidates.push(cand);
                                }
                            }
                            Some(ScanMatch::QuietGate {
                                root_fen,
                                ply,
                                w1,
                                w2,
                                sacrifice_candidates,
                            }) => {
                                let mut searched = Vec::new();
                                for sac in &sacrifice_candidates {
                                    match searcher
                                        .search(
                                            &root_fen,
                                            &[],
                                            Some(sac),
                                            SCAN_DEPTH,
                                            1,
                                            SEARCH_TIMEOUT,
                                        )
                                        .await
                                    {
                                        Ok(res) => searched.push((sac.clone(), res)),
                                        Err(SearchError::Cancelled) => {
                                            cancelled = true;
                                            break;
                                        }
                                        Err(err) => {
                                            let mut report = shared
                                                .report
                                                .lock()
                                                .unwrap_or_else(|e| e.into_inner());
                                            report.record_drop(
                                                CandidateKind::SacrificeRefuted.as_str(),
                                                err.reason_code(),
                                            );
                                            dropped += 1;
                                        }
                                    }
                                }
                                if cancelled {
                                    break;
                                }
                                if let Some((sac_move, _)) = pick_refuted_sacrifice(w1, &searched) {
                                    candidates.push(Candidate {
                                        kind: CandidateKind::SacrificeRefuted,
                                        root_fen,
                                        ply,
                                        w1,
                                        w1_minus_w2: w1 - w2,
                                        sac_move: Some(sac_move),
                                    });
                                } else {
                                    candidates.push(Candidate {
                                        kind: CandidateKind::Quiet,
                                        root_fen,
                                        ply,
                                        w1,
                                        w1_minus_w2: w1 - w2,
                                        sac_move: None,
                                    });
                                }
                            }
                            None => {}
                        }
                    }
                    Err(SearchError::Cancelled) => {
                        cancelled = true;
                        break;
                    }
                    Err(err) => {
                        let mut report = shared.report.lock().unwrap_or_else(|e| e.into_inner());
                        report.record_drop("SCAN", err.reason_code());
                        dropped += 1;
                    }
                }
            }
        }

        let was_capture = move_attributes(&fen, mv).is_ok_and(|a| a.capture);
        let Ok(applied) = apply_move(&fen, mv) else {
            break;
        };
        prev_move = Some(mv.clone());
        prev_was_capture = was_capture;
        fen = applied.fen;
        if applied.terminal != Terminal::None {
            break;
        }
    }

    if cancelled {
        return (0, dropped, true);
    }

    let selected = select_candidates(candidates);
    let mut kept = 0usize;
    for cand in selected {
        if *searcher.cancel.borrow() {
            return (kept, dropped, true);
        }
        {
            let mut report = shared.report.lock().unwrap_or_else(|e| e.into_inner());
            report.record_candidate(cand.kind);
        }
        if let Ok(key) = position_key(&cand.root_fen) {
            let already_seen = shared
                .seen_keys
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .contains(&key);
            if already_seen {
                let mut report = shared.report.lock().unwrap_or_else(|e| e.into_inner());
                report.record_drop(cand.kind.as_str(), "DUPLICATE_POSITION_KEY");
                dropped += 1;
                continue;
            }
        }

        match build_and_judge(searcher, &cand, &shared.output).await {
            Ok(built) => {
                let inserted = shared
                    .seen_keys
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(built.position_key.clone());
                if !inserted {
                    let mut report = shared.report.lock().unwrap_or_else(|e| e.into_inner());
                    report.record_drop(built.kind.as_str(), "DUPLICATE_POSITION_KEY");
                    dropped += 1;
                    continue;
                }
                match write_item_file(
                    &shared.out_dir,
                    &built.item,
                    built.kind.skill_dir(),
                    &shared.tmp_seq,
                ) {
                    Ok(()) => {
                        let mut report = shared.report.lock().unwrap_or_else(|e| e.into_inner());
                        report.record_result(built.kind.as_str());
                        kept += 1;
                    }
                    Err(err) => {
                        eprintln!("failed to write item {}: {err}", built.item.item_id);
                        shared
                            .seen_keys
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .remove(&built.position_key);
                        let mut report = shared.report.lock().unwrap_or_else(|e| e.into_inner());
                        report.record_drop(built.kind.as_str(), "WRITE_ERROR");
                        dropped += 1;
                    }
                }
            }
            Err(drop_outcome) => {
                if drop_outcome.cancelled {
                    return (kept, dropped, true);
                }
                let mut report = shared.report.lock().unwrap_or_else(|e| e.into_inner());
                report.record_drop(drop_outcome.kind, &drop_outcome.reason);
                dropped += 1;
            }
        }
    }

    (kept, dropped, false)
}

fn open_engine(engine_path: &Path, lock_path: Option<&Path>) -> Result<VerifiedEngine, String> {
    if let Some(lock_path) = lock_path {
        let lock_raw = fs::read_to_string(lock_path)
            .map_err(|err| format!("cannot read lock file {}: {err}", lock_path.display()))?;
        VerifiedEngine::open_locked_for_test(engine_path, &lock_raw)
            .map_err(|err| format!("{err:?}"))
    } else {
        VerifiedEngine::open(engine_path).map_err(|err| format!("{err:?}"))
    }
}

fn prepare_out_dir(out: &Path) -> Result<(), String> {
    if out.exists() {
        if !out.is_dir() {
            return Err("path exists and is not a directory".to_owned());
        }
        let mut entries = fs::read_dir(out).map_err(|e| e.to_string())?;
        if entries.next().is_some() {
            return Err("output directory is not empty".to_owned());
        }
    } else {
        fs::create_dir_all(out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_item_file(
    out_dir: &Path,
    item: &ItemDefinitionFile,
    skill_dir: &str,
    tmp_seq: &AtomicUsize,
) -> Result<(), String> {
    let dir = out_dir.join(skill_dir).join(&item.theme);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join(format!("{}.json", item.item_id));
    let bytes = serde_json::to_vec_pretty(item).map_err(|e| e.to_string())?;
    write_atomic(&target, &bytes, tmp_seq)
}

fn write_atomic(target: &Path, bytes: &[u8], tmp_seq: &AtomicUsize) -> Result<(), String> {
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let seq = tmp_seq.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        ".{}.tmp.{}.{seq}",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("output"),
        std::process::id()
    );
    let tmp_path = target.with_file_name(tmp_name);
    let result = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp_path, target)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    result.map_err(|e| e.to_string())
}

fn load_games(
    input: &str,
    skip_games: usize,
    max_games: Option<usize>,
    report: &mut RunReport,
) -> Vec<GameJob> {
    let chunks = split_pgn_games(input);
    let iter = chunks.into_iter().skip(skip_games);
    let mut jobs = Vec::new();
    for (seen, chunk) in iter.enumerate() {
        if max_games.is_some_and(|max| seen >= max) {
            break;
        }
        let parsed = match read_games(chunk, chunk.len(), 1) {
            Ok(mut games) => games.pop(),
            Err(code) => {
                report.record_skip(code);
                continue;
            }
        };
        let Some(game) = parsed else {
            report.record_skip("PGN_EMPTY");
            continue;
        };
        match game_mainline_uci(&game) {
            Ok((root_fen, moves)) => jobs.push(GameJob {
                index: jobs.len(),
                root_fen,
                moves,
            }),
            Err(code) => report.record_skip(code),
        }
    }
    jobs
}

fn split_pgn_games(input: &str) -> Vec<&str> {
    let bytes = input.as_bytes();
    let mut chunks = Vec::new();
    let mut start = 0usize;
    let mut in_brace = false;
    let mut in_line_comment = false;
    let mut in_header = false;
    let mut in_quote = false;
    let mut escape = false;
    let mut seen_header = false;
    let mut seen_movetext = false;
    let mut blank_after_header = false;
    let mut at_line_start = true;
    let mut line_has_content = false;

    for (i, &b) in bytes.iter().enumerate() {
        if in_line_comment {
            if matches!(b, b'\n' | b'\r') {
                in_line_comment = false;
                at_line_start = true;
                line_has_content = false;
            }
            continue;
        }
        if in_brace {
            if b == b'}' {
                in_brace = false;
            }
            continue;
        }
        if in_quote {
            if !escape && b == b'"' {
                in_quote = false;
            }
            escape = !escape && b == b'\\';
            continue;
        }

        if at_line_start
            && !in_header
            && b == b'['
            && (seen_movetext || (seen_header && blank_after_header))
        {
            let slice = input[start..i].trim();
            if !slice.is_empty() {
                chunks.push(slice);
            }
            start = i;
            seen_header = false;
            seen_movetext = false;
            blank_after_header = false;
        }

        match b {
            b'\r' => continue,
            b'\n' => {
                if seen_header && !seen_movetext && !line_has_content {
                    blank_after_header = true;
                }
                at_line_start = true;
                line_has_content = false;
            }
            b'%' if at_line_start && !in_header => {
                in_line_comment = true;
                at_line_start = false;
            }
            b' ' | b'\t' => {}
            b'"' if in_header => {
                in_quote = true;
                line_has_content = true;
                at_line_start = false;
            }
            b'[' if !in_header => {
                in_header = true;
                seen_header = true;
                blank_after_header = false;
                line_has_content = true;
                at_line_start = false;
            }
            b']' if in_header => {
                in_header = false;
                line_has_content = true;
                at_line_start = false;
            }
            b'{' if !in_header => {
                in_brace = true;
                line_has_content = true;
                at_line_start = false;
            }
            b';' if !in_header => {
                in_line_comment = true;
                line_has_content = true;
                at_line_start = false;
            }
            _ => {
                if !in_header {
                    seen_movetext = true;
                }
                line_has_content = true;
                at_line_start = false;
            }
        }
    }

    let tail = input[start..].trim();
    if !tail.is_empty() {
        chunks.push(tail);
    }
    chunks
}

fn parse_args(args: Vec<String>) -> Result<CliArgs, String> {
    let mut pgn = None;
    let mut engine = None;
    let mut engine_lock = None;
    let mut out = None;
    let mut source_id = None;
    let mut access = None;
    let mut rights_tag = None;
    let mut reference = None;
    let mut locator = None;
    let mut jobs = DEFAULT_JOBS;
    let mut max_games = None;
    let mut skip_games = 0usize;
    let mut report = None;

    let mut iter = args.into_iter();
    while let Some(flag) = iter.next() {
        let mut need = || {
            iter.next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--pgn" => pgn = Some(PathBuf::from(need()?)),
            "--engine" => engine = Some(PathBuf::from(need()?)),
            "--engine-lock" => engine_lock = Some(PathBuf::from(need()?)),
            "--out" => out = Some(PathBuf::from(need()?)),
            "--source-id" => source_id = Some(need()?),
            "--access" => {
                access = Some(match need()?.as_str() {
                    "FREE" => ItemAccess::Free,
                    "PRO" => ItemAccess::Pro,
                    other => return Err(format!("invalid --access: {other}")),
                });
            }
            "--rights" => {
                rights_tag = Some(match need()?.as_str() {
                    "CC0" => ItemRightsTag::Cc0,
                    "CLEARED" => ItemRightsTag::Cleared,
                    "PLAYER_GAME" => ItemRightsTag::PlayerGame,
                    other => return Err(format!("invalid --rights: {other}")),
                });
            }
            "--reference" => reference = Some(need()?),
            "--locator" => locator = Some(need()?),
            "--jobs" => {
                jobs = need()?
                    .parse::<usize>()
                    .map_err(|_| "invalid --jobs value".to_owned())?;
                if jobs == 0 {
                    return Err("--jobs must be >= 1".to_owned());
                }
            }
            "--max-games" => {
                max_games = Some(
                    need()?
                        .parse::<usize>()
                        .map_err(|_| "invalid --max-games value".to_owned())?,
                );
            }
            "--skip-games" => {
                skip_games = need()?
                    .parse::<usize>()
                    .map_err(|_| "invalid --skip-games value".to_owned())?;
            }
            "--report" => report = Some(PathBuf::from(need()?)),
            other => return Err(format!("unknown flag: {other}")),
        }
    }

    let source_id = source_id.ok_or("missing --source-id")?;
    let access = access.ok_or("missing --access")?;
    let rights_tag = rights_tag.ok_or("missing --rights")?;
    let locator = locator.ok_or("missing --locator")?;
    if source_id.trim().is_empty() {
        return Err("--source-id must not be empty".to_owned());
    }
    if locator.trim().is_empty() || locator.encode_utf16().count() > 512 {
        return Err("--locator must be 1..=512 UTF-16 code units".to_owned());
    }
    if rights_tag == ItemRightsTag::Cleared
        && reference.as_deref().is_none_or(|r| r.trim().is_empty())
    {
        return Err("--rights CLEARED requires --reference".to_owned());
    }
    validate_item_access(ExercisePool::Training, None, &source_id, access)
        .map_err(|code| format!("invalid source/access combination: {code}"))?;

    Ok(CliArgs {
        pgn: pgn.ok_or("missing --pgn")?,
        engine: engine.ok_or("missing --engine")?,
        engine_lock,
        out: out.ok_or("missing --out")?,
        source_id,
        access,
        rights_tag,
        reference,
        locator,
        jobs,
        max_games,
        skip_games,
        report: report.ok_or("missing --report")?,
    })
}
