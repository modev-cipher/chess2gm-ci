use std::{
    num::NonZeroU32,
    process::Stdio,
    sync::{Arc, Mutex as StdMutex},
    time::Duration,
};

use chess2gm_contracts::{
    ReplayRequest, Terminal,
    worker::{WorkerBudget, WorkerRequestV2},
};
use chess2gm_domain::replay;
use serde_json::json;
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::{Mutex, Semaphore, watch},
    time,
};

use super::manifest::VerifiedEngine;

const MAX_LINE_BYTES: usize = 64 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(3);
const SEARCH_GRACE: Duration = Duration::from_millis(500);
const STOP_GRACE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UciError {
    Configuration,
    InvalidRequest,
    InvalidMove,
    EngineExited,
    Timeout,
    LineTooLong,
    Protocol,
    PoolClosed,
}

impl UciError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Configuration => "ENGINE_CONFIGURATION",
            Self::InvalidRequest | Self::InvalidMove => "INVALID_WORK_INPUT",
            Self::EngineExited => "ENGINE_EXITED",
            Self::Timeout => "ENGINE_TIMEOUT",
            Self::LineTooLong => "ENGINE_OUTPUT_LIMIT",
            Self::Protocol => "ENGINE_PROTOCOL",
            Self::PoolClosed => "ENGINE_POOL_CLOSED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawSearchStatus {
    Finished,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawScoreKind {
    Centipawns,
    Mate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawBound {
    Exact,
    Lower,
    Upper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawScore {
    pub kind: RawScoreKind,
    pub value: i32,
    pub bound: RawBound,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchProgress {
    pub score: Option<RawScore>,
    pub depth: Option<u32>,
    pub nodes: Option<u64>,
    pub elapsed_ms: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RawSearch {
    pub status: RawSearchStatus,
    pub best_move: Option<String>,
    pub progress: SearchProgress,
}

impl RawSearch {
    fn partial(progress: SearchProgress) -> Self {
        Self {
            status: RawSearchStatus::Partial,
            best_move: None,
            progress,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DepthEvaluation {
    pub status: RawSearchStatus,
    pub score: Option<RawScore>,
    pub best_move: Option<String>,
    pub terminal: Terminal,
    pub side_to_move_is_white: bool,
}

pub struct UciPool {
    engine: VerifiedEngine,
    process_count: NonZeroU32,
    permits: Semaphore,
    state: Mutex<PoolState>,
    interactive: InteractiveTracker,
    metrics: Option<Arc<crate::observe::MetricsRegistry>>,
}

#[derive(Default)]
struct PoolState {
    closed: bool,
    initialized_slots: u32,
    idle: Vec<UciProcess>,
}

struct InteractiveTracker {
    count: StdMutex<usize>,
    tx: watch::Sender<usize>,
}

impl InteractiveTracker {
    fn new() -> Self {
        let (tx, _) = watch::channel(0);
        Self {
            count: StdMutex::new(0),
            tx,
        }
    }

    fn enter(&self) -> InteractiveGuard<'_> {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *count += 1;
        self.tx.send_replace(*count);
        InteractiveGuard(self)
    }

    fn leave(&self) {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *count = count.saturating_sub(1);
        self.tx.send_replace(*count);
    }

    async fn wait_idle(&self) {
        let mut rx = self.tx.subscribe();
        let _ = rx.wait_for(|&count| count == 0).await;
    }
}

struct InteractiveGuard<'a>(&'a InteractiveTracker);

impl Drop for InteractiveGuard<'_> {
    fn drop(&mut self) {
        self.0.leave();
    }
}

impl UciPool {
    pub fn configured(engine: VerifiedEngine) -> Result<Self, UciError> {
        let count = match std::env::var("CHESS2GM_ENGINE_PROCESSES") {
            Ok(value) => value
                .parse::<NonZeroU32>()
                .map_err(|_| UciError::Configuration)?,
            Err(std::env::VarError::NotPresent) => NonZeroU32::MIN,
            Err(std::env::VarError::NotUnicode(_)) => return Err(UciError::Configuration),
        };
        Self::new(engine, count)
    }

    pub fn new(engine: VerifiedEngine, process_count: NonZeroU32) -> Result<Self, UciError> {
        let count = process_count.get() as usize;
        if count > Semaphore::MAX_PERMITS {
            return Err(UciError::Configuration);
        }
        Ok(Self {
            engine,
            process_count,
            permits: Semaphore::new(count),
            state: Mutex::default(),
            interactive: InteractiveTracker::new(),
            metrics: None,
        })
    }

    pub fn with_metrics(mut self, metrics: Arc<crate::observe::MetricsRegistry>) -> Self {
        self.metrics = Some(metrics);
        self
    }

    pub fn manifest_sha256(&self) -> &str {
        self.engine.manifest_sha256()
    }

    pub fn descriptor(&self) -> &serde_json::Value {
        self.engine.descriptor()
    }

    pub(crate) fn accepts_objective_manifest(&self, digest: &str) -> bool {
        self.engine.accepts_objective_manifest(digest)
    }

    pub(crate) fn matches_budget(&self, request: &WorkerRequestV2) -> bool {
        self.engine.descriptor()["budget"] == json!(request.budget)
    }

    pub async fn search(
        &self,
        request: &WorkerRequestV2,
        stop: watch::Receiver<bool>,
    ) -> Result<RawSearch, UciError> {
        request.validate().map_err(|_| UciError::InvalidRequest)?;
        if !self.matches_budget(request) {
            return Err(UciError::InvalidRequest);
        }
        let _interactive = self.interactive.enter();
        let position_cmd = position_command(request);
        let go_cmd = format!("go nodes {}", request.budget.nodes.get());
        let deadline = Duration::from_millis(request.budget.time_ms.get());
        self.run_command(&position_cmd, &go_cmd, deadline, stop)
            .await
    }

    pub async fn evaluate_depth(
        &self,
        root_fen: &str,
        moves: &[String],
        depth: u32,
        timeout: Duration,
        stop: watch::Receiver<bool>,
    ) -> Result<DepthEvaluation, UciError> {
        let _interactive = self.interactive.enter();
        self.evaluate_depth_inner(root_fen, moves, depth, timeout, stop)
            .await
    }

    pub async fn evaluate_background_depth(
        &self,
        root_fen: &str,
        moves: &[String],
        depth: u32,
        timeout: Duration,
        mut stop: watch::Receiver<bool>,
    ) -> Result<DepthEvaluation, UciError> {
        tokio::select! {
            biased;
            _ = stop_requested(&mut stop) => return Err(UciError::PoolClosed),
            _ = self.interactive.wait_idle() => {}
        }
        self.evaluate_depth_inner(root_fen, moves, depth, timeout, stop)
            .await
    }

    async fn evaluate_depth_inner(
        &self,
        root_fen: &str,
        moves: &[String],
        depth: u32,
        timeout: Duration,
        stop: watch::Receiver<bool>,
    ) -> Result<DepthEvaluation, UciError> {
        if root_fen.is_empty() || root_fen.len() > 256 || root_fen.chars().any(char::is_control) {
            return Err(UciError::InvalidRequest);
        }
        if moves
            .iter()
            .any(|mv| mv.len() > 8 || mv.chars().any(char::is_control))
        {
            return Err(UciError::InvalidMove);
        }
        let root_played = replay(&ReplayRequest {
            root_fen: root_fen.to_owned(),
            moves: Vec::new(),
        })
        .map_err(|_| UciError::InvalidRequest)?;
        let played = if moves.is_empty() {
            root_played
        } else {
            replay(&ReplayRequest {
                root_fen: root_fen.to_owned(),
                moves: moves.to_vec(),
            })
            .map_err(|_| UciError::InvalidMove)?
        };
        if played.first_illegal_ply.is_some() {
            return Err(UciError::InvalidMove);
        }
        let side_to_move_is_white = match played.last_legal_fen.split_whitespace().nth(1) {
            Some("w") => true,
            Some("b") => false,
            _ => return Err(UciError::Protocol),
        };
        if played.terminal != Terminal::None {
            return Ok(DepthEvaluation {
                status: RawSearchStatus::Finished,
                score: None,
                best_move: None,
                terminal: played.terminal,
                side_to_move_is_white,
            });
        }

        let position_cmd = position_fen_moves(root_fen.trim(), moves);
        let bounded_depth = depth.clamp(1, 30);
        let bounded_timeout = timeout.clamp(Duration::from_millis(250), Duration::from_secs(30));
        let timeout_ms = u64::try_from(bounded_timeout.as_millis()).unwrap_or(30_000);
        let go_cmd = format!("go depth {bounded_depth} movetime {timeout_ms}");
        let deadline = bounded_timeout + SEARCH_GRACE;
        let raw = self
            .run_command(&position_cmd, &go_cmd, deadline, stop)
            .await?;
        Ok(DepthEvaluation {
            status: raw.status,
            score: raw.progress.score,
            best_move: raw.best_move,
            terminal: Terminal::None,
            side_to_move_is_white,
        })
    }

    async fn run_command(
        &self,
        position_cmd: &str,
        go_cmd: &str,
        deadline: Duration,
        mut stop: watch::Receiver<bool>,
    ) -> Result<RawSearch, UciError> {
        let _permit = tokio::select! {
            biased;
            _ = stop_requested(&mut stop) => return Ok(RawSearch::partial(SearchProgress::default())),
            permit = self.permits.acquire() => permit.map_err(|_| UciError::PoolClosed)?,
        };
        let (idle_process, is_restart) = {
            let mut state = self.state.lock().await;
            if state.closed {
                return Err(UciError::PoolClosed);
            }
            match state.idle.pop() {
                Some(process) => (Some(process), false),
                None => {
                    let restart = state.initialized_slots >= self.process_count.get();
                    if !restart {
                        state.initialized_slots += 1;
                    }
                    (None, restart)
                }
            }
        };
        let mut process = match idle_process {
            Some(process) => process,
            None => {
                if is_restart {
                    if let Some(metrics) = &self.metrics {
                        metrics.record_engine_restart();
                    } else {
                        crate::observe::metrics::record_process_engine_restart();
                    }
                }
                UciProcess::open(&self.engine).await?
            }
        };
        let search = process
            .run_command(position_cmd, go_cmd, deadline, stop)
            .await;
        if search
            .as_ref()
            .is_ok_and(|result| result.status == RawSearchStatus::Finished)
        {
            let mut state = self.state.lock().await;
            if !state.closed {
                state.idle.push(process);
                return search;
            }
        }
        process.quit().await;
        search
    }

    pub async fn shutdown(&self) {
        self.state.lock().await.closed = true;
        if let Ok(_all) = self.permits.acquire_many(self.process_count.get()).await {
            self.permits.close();
            let idle = std::mem::take(&mut self.state.lock().await.idle);
            for mut process in idle {
                process.quit().await;
            }
        }
    }
}

struct UciProcess {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    line: Vec<u8>,
}

impl UciProcess {
    async fn open(engine: &VerifiedEngine) -> Result<Self, UciError> {
        let network = engine
            .network()
            .to_str()
            .filter(|path| !path.contains(['\r', '\n']))
            .ok_or(UciError::Configuration)?;
        let budget: WorkerBudget = serde_json::from_value(engine.descriptor()["budget"].clone())
            .map_err(|_| UciError::Configuration)?;
        let chess960 = engine.descriptor()["uci"]["UCI_Chess960"]
            .as_bool()
            .ok_or(UciError::Configuration)?;
        let show_wdl = engine.descriptor()["uci"]["UCI_ShowWDL"]
            .as_bool()
            .ok_or(UciError::Configuration)?;
        let mut child = Command::new(engine.binary())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| UciError::EngineExited)?;
        let input = child.stdin.take().ok_or(UciError::EngineExited)?;
        let output = child.stdout.take().ok_or(UciError::EngineExited)?;
        let mut process = Self {
            child,
            input,
            output: BufReader::new(output),
            line: Vec::new(),
        };
        let handshake = time::timeout(HANDSHAKE_TIMEOUT, async {
            process.send("uci").await?;
            process.wait_for("uciok").await?;
            for setting in [
                format!("Threads value {}", budget.threads.get()),
                format!("Hash value {}", budget.hash_mi_b.get()),
                format!("MultiPV value {}", budget.multi_pv.get()),
                format!("UCI_Chess960 value {chess960}"),
                format!("UCI_ShowWDL value {show_wdl}"),
                format!("EvalFile value {network}"),
            ] {
                process.send(&format!("setoption name {setting}")).await?;
            }
            process.ready().await
        })
        .await
        .unwrap_or(Err(UciError::Timeout));
        if let Err(error) = handshake {
            process.quit().await;
            return Err(error);
        }
        Ok(process)
    }

    #[cfg(test)]
    async fn search(
        &mut self,
        request: &WorkerRequestV2,
        deadline: Duration,
        stop: watch::Receiver<bool>,
    ) -> Result<RawSearch, UciError> {
        let position_cmd = position_command(request);
        let go_cmd = format!("go nodes {}", request.budget.nodes.get());
        self.run_command(&position_cmd, &go_cmd, deadline, stop)
            .await
    }

    async fn run_command(
        &mut self,
        position_cmd: &str,
        go_cmd: &str,
        deadline: Duration,
        mut stop: watch::Receiver<bool>,
    ) -> Result<RawSearch, UciError> {
        let mut progress = SearchProgress::default();
        let prepared = tokio::select! {
            biased;
            _ = stop_requested(&mut stop) => return Ok(RawSearch::partial(progress)),
            result = time::timeout(HANDSHAKE_TIMEOUT, async {
                self.send("ucinewgame").await?;
                self.ready().await?;
                self.send(position_cmd).await
            }) => result.unwrap_or(Err(UciError::Timeout)),
        };
        prepared?;
        let outcome = tokio::select! {
            biased;
            _ = stop_requested(&mut stop) => None,
            result = time::timeout(deadline, async {
                self.send(go_cmd).await?;
                self.bestmove(&mut progress).await
            }) => Some(result.unwrap_or(Err(UciError::Timeout))),
        };
        match outcome {
            Some(Ok(best_move)) => Ok(RawSearch {
                status: RawSearchStatus::Finished,
                best_move,
                progress,
            }),
            Some(Err(error)) => {
                if error == UciError::Timeout {
                    let _ = time::timeout(STOP_GRACE, self.send("stop")).await;
                }
                Err(error)
            }
            None => self.stop_search(progress).await,
        }
    }

    async fn stop_search(&mut self, mut progress: SearchProgress) -> Result<RawSearch, UciError> {
        let stopped = time::timeout(STOP_GRACE, async {
            self.send("stop").await?;
            self.bestmove(&mut progress).await
        })
        .await;
        if let Ok(Err(error @ (UciError::LineTooLong | UciError::Protocol))) = stopped {
            return Err(error);
        }
        Ok(RawSearch::partial(progress))
    }

    async fn send(&mut self, command: &str) -> Result<(), UciError> {
        self.input
            .write_all(command.as_bytes())
            .await
            .map_err(|_| UciError::EngineExited)?;
        self.input
            .write_all(b"\n")
            .await
            .map_err(|_| UciError::EngineExited)
    }

    async fn ready(&mut self) -> Result<(), UciError> {
        self.send("isready").await?;
        self.wait_for("readyok").await
    }

    async fn wait_for(&mut self, marker: &str) -> Result<(), UciError> {
        while self.read_line().await? != marker {}
        Ok(())
    }

    async fn read_line(&mut self) -> Result<&str, UciError> {
        bounded_line(&mut self.output, &mut self.line).await?;
        let line = std::str::from_utf8(&self.line)
            .map_err(|_| UciError::Protocol)?
            .trim_end_matches(['\r', '\n']);
        if line.starts_with("info string CRITICAL ERROR") {
            return Err(UciError::Protocol);
        }
        Ok(line)
    }

    async fn bestmove(
        &mut self,
        progress: &mut SearchProgress,
    ) -> Result<Option<String>, UciError> {
        loop {
            let line = self.read_line().await?;
            if let Some(rest) = line.strip_prefix("bestmove ") {
                let movement = rest
                    .split_ascii_whitespace()
                    .next()
                    .ok_or(UciError::Protocol)?;
                return match movement {
                    "(none)" | "0000" => Ok(None),
                    value if value.is_ascii() && matches!(value.len(), 4 | 5) => {
                        Ok(Some(value.into()))
                    }
                    _ => Err(UciError::Protocol),
                };
            }
            apply_info(line, progress);
        }
    }

    async fn quit(&mut self) {
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            return;
        }
        let exit = time::timeout(STOP_GRACE, async {
            let _ = self.send("quit").await;
            self.child.wait().await
        })
        .await;
        if !matches!(exit, Ok(Ok(_))) {
            let _ = self.child.start_kill();
            let _ = self.child.wait().await;
        }
    }
}

fn position_fen_moves(start_fen: &str, moves: &[String]) -> String {
    let mut position = format!("position fen {start_fen}");
    if !moves.is_empty() {
        position.push_str(" moves");
        for movement in moves {
            position.push(' ');
            position.push_str(movement);
        }
    }
    position
}

fn position_command(request: &WorkerRequestV2) -> String {
    let mut position = format!("position fen {}", request.history.start_fen);
    let moves = request.history.moves.iter().chain(&request.moves_from_root);
    if moves.clone().next().is_some() {
        position.push_str(" moves");
        for movement in moves {
            position.push(' ');
            position.push_str(movement);
        }
    }
    position
}

async fn bounded_line(
    reader: &mut (impl AsyncBufRead + Unpin),
    buffer: &mut Vec<u8>,
) -> Result<(), UciError> {
    buffer.clear();
    loop {
        let bytes = reader
            .fill_buf()
            .await
            .map_err(|_| UciError::EngineExited)?;
        if bytes.is_empty() {
            return Err(UciError::EngineExited);
        }
        let newline = bytes.iter().position(|&byte| byte == b'\n');
        let len = newline.map_or(bytes.len(), |position| position + 1);
        if buffer.len() + len > MAX_LINE_BYTES + usize::from(newline.is_some()) {
            return Err(UciError::LineTooLong);
        }
        buffer.extend_from_slice(&bytes[..len]);
        reader.consume(len);
        if newline.is_some() {
            return Ok(());
        }
    }
}

fn merge_max<T: Ord>(current: Option<T>, incoming: Option<T>) -> Option<T> {
    match (current, incoming) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    }
}

pub(super) fn apply_info(line: &str, progress: &mut SearchProgress) {
    let mut words = line.split_ascii_whitespace().peekable();
    if words.next() != Some("info") || words.peek() == Some(&"string") {
        return;
    }
    let mut latest = SearchProgress::default();
    let mut primary = true;
    while let Some(word) = words.next() {
        match word {
            "depth" => latest.depth = words.next().and_then(|value| value.parse().ok()),
            "nodes" => latest.nodes = words.next().and_then(|value| value.parse().ok()),
            "time" => latest.elapsed_ms = words.next().and_then(|value| value.parse().ok()),
            "multipv" => primary = words.next() == Some("1"),
            "score" => {
                let kind = match words.next() {
                    Some("cp") => Some(RawScoreKind::Centipawns),
                    Some("mate") => Some(RawScoreKind::Mate),
                    _ => None,
                };
                let value = words.next().and_then(|value| value.parse().ok());
                let bound = match words.peek().copied() {
                    Some("lowerbound") => {
                        words.next();
                        RawBound::Lower
                    }
                    Some("upperbound") => {
                        words.next();
                        RawBound::Upper
                    }
                    _ => RawBound::Exact,
                };
                latest.score = kind
                    .zip(value)
                    .map(|(kind, value)| RawScore { kind, value, bound });
            }
            "pv" | "string" => break,
            _ => {}
        }
    }
    if primary && let Some(latest_score) = latest.score {
        let keep_prior_exact = matches!(
            progress.score,
            Some(RawScore {
                kind: prev_kind,
                bound: RawBound::Exact,
                ..
            }) if latest_score.bound != RawBound::Exact
                && !(prev_kind == RawScoreKind::Centipawns
                    && latest_score.kind == RawScoreKind::Mate)
        );
        if keep_prior_exact {
            // A fail-high/low line is an unfinished aspiration re-search; keep the last completed iteration's score.
            progress.nodes = merge_max(progress.nodes, latest.nodes);
            progress.elapsed_ms = merge_max(progress.elapsed_ms, latest.elapsed_ms);
        } else {
            *progress = SearchProgress {
                nodes: merge_max(progress.nodes, latest.nodes),
                elapsed_ms: merge_max(progress.elapsed_ms, latest.elapsed_ms),
                ..latest
            };
        }
    } else if primary {
        if progress.score.is_none() {
            progress.depth = latest.depth.or(progress.depth);
        }
        progress.nodes = merge_max(progress.nodes, latest.nodes);
        progress.elapsed_ms = merge_max(progress.elapsed_ms, latest.elapsed_ms);
    }
}

async fn stop_requested(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|requested| *requested).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    fn fixture(engine: &VerifiedEngine) -> WorkerRequestV2 {
        serde_json::from_value(json!({
            "schemaVersion":"2.0.0","jobId":"job","workUnitId":"unit","submissionId":"submit","coverageKey":"node",
            "inputSha256":"a".repeat(64),"workInputSha256":"b".repeat(64),
            "evaluatorManifestSha256":engine.manifest_sha256(),"leaseToken":1,
            "history":{"startFen":START,"moves":[],"completeness":"COMPLETE"},
            "rootFen":START,"movesFromRoot":[],"fen":START,"budget":engine.descriptor()["budget"],
        })).unwrap()
    }

    fn verified() -> VerifiedEngine {
        let path = PathBuf::from(std::env::var_os("CHESS2GM_ENGINE_PATH").unwrap());
        VerifiedEngine::open(&path).unwrap()
    }

    #[test]
    fn position_command_contains_rules_history_then_the_captured_path() {
        let fixtures: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../../packages/contracts/fixtures/worker-v2.json"
        ))
        .unwrap();
        let fixture = fixtures
            .into_iter()
            .find(|entry| entry["id"] == "position-work")
            .unwrap();
        let mut request: WorkerRequestV2 =
            serde_json::from_value(fixture["payload"].clone()).unwrap();
        request.history.start_fen = START.into();
        request.history.moves = vec!["e2e4".into(), "e7e5".into()];
        request.moves_from_root = vec!["g1f3".into(), "b8c6".into()];
        assert_eq!(
            position_command(&request),
            format!("position fen {START} moves e2e4 e7e5 g1f3 b8c6")
        );
    }

    #[test]
    fn raw_score_retains_its_bound_and_search_context() {
        let mut progress = SearchProgress::default();
        apply_info(
            "info depth 9 nodes 1024 time 5 score cp 65 lowerbound pv e2e4",
            &mut progress,
        );
        apply_info(
            "info depth 30 nodes 9999 multipv 2 score mate -2 upperbound",
            &mut progress,
        );
        apply_info("info depth 10 nodes 1200", &mut progress);
        assert_eq!(progress.depth, Some(9));
        assert_eq!(progress.nodes, Some(1200));
        assert_eq!(progress.elapsed_ms, Some(5));
        assert_eq!(
            progress.score,
            Some(RawScore {
                kind: RawScoreKind::Centipawns,
                value: 65,
                bound: RawBound::Lower
            })
        );
        apply_info(
            "info depth 12 nodes 4000 time 10 score mate -3 upperbound",
            &mut progress,
        );
        assert_eq!(
            progress.score,
            Some(RawScore {
                kind: RawScoreKind::Mate,
                value: -3,
                bound: RawBound::Upper
            })
        );
        assert_eq!(progress.depth, Some(12));
    }

    #[test]
    fn mate_bound_overrides_prior_exact_centipawns_and_counters_stay_monotonic() {
        let mut progress = SearchProgress::default();
        apply_info(
            "info depth 13 nodes 59048 time 115 multipv 1 score cp 180 pv e2e4",
            &mut progress,
        );
        apply_info(
            "info depth 14 nodes 50000 time 100 multipv 1 score cp 220 lowerbound pv e2e4",
            &mut progress,
        );
        assert_eq!(progress.depth, Some(13));
        assert_eq!(progress.nodes, Some(59048));
        assert_eq!(progress.elapsed_ms, Some(115));
        assert_eq!(
            progress.score,
            Some(RawScore {
                kind: RawScoreKind::Centipawns,
                value: 180,
                bound: RawBound::Exact
            })
        );
        apply_info(
            "info depth 14 nodes 75000 time 140 multipv 1",
            &mut progress,
        );
        assert_eq!(progress.depth, Some(13));
        assert_eq!(progress.nodes, Some(75000));
        assert_eq!(progress.elapsed_ms, Some(140));
        apply_info(
            "info depth 14 nodes 90000 time 165 multipv 1 score mate 3 lowerbound pv d1h5",
            &mut progress,
        );
        assert_eq!(progress.depth, Some(14));
        assert_eq!(progress.nodes, Some(90000));
        assert_eq!(progress.elapsed_ms, Some(165));
        assert_eq!(
            progress.score,
            Some(RawScore {
                kind: RawScoreKind::Mate,
                value: 3,
                bound: RawBound::Lower
            })
        );
        apply_info(
            "info depth 15 multipv 1 score mate 3 pv d1h5",
            &mut progress,
        );
        assert_eq!(progress.depth, Some(15));
        assert_eq!(progress.nodes, Some(90000));
        assert_eq!(progress.elapsed_ms, Some(165));
        assert_eq!(
            progress.score,
            Some(RawScore {
                kind: RawScoreKind::Mate,
                value: 3,
                bound: RawBound::Exact
            })
        );
    }

    #[test]
    fn bound_lines_after_a_completed_iteration_keep_its_exact_score() {
        let mut progress = SearchProgress::default();
        apply_info(
            "info depth 13 nodes 59048 time 115 multipv 1 score cp -25 pv c7c5",
            &mut progress,
        );
        apply_info(
            "info depth 14 nodes 100066 time 198 multipv 1 score cp -38 lowerbound pv e7e5",
            &mut progress,
        );
        assert_eq!(progress.depth, Some(13));
        assert_eq!(progress.nodes, Some(100066));
        assert_eq!(progress.elapsed_ms, Some(198));
        assert_eq!(
            progress.score,
            Some(RawScore {
                kind: RawScoreKind::Centipawns,
                value: -25,
                bound: RawBound::Exact
            })
        );
        apply_info(
            "info depth 14 nodes 112000 time 215 multipv 1 score cp -33 pv e7e5",
            &mut progress,
        );
        assert_eq!(progress.depth, Some(14));
        assert_eq!(
            progress.score,
            Some(RawScore {
                kind: RawScoreKind::Centipawns,
                value: -33,
                bound: RawBound::Exact
            })
        );
    }

    #[tokio::test]
    async fn output_line_limit_applies_before_allocating_the_rest_of_the_line() {
        let mut buffer = Vec::new();
        let mut sized = vec![b'x'; MAX_LINE_BYTES];
        sized.push(b'\n');
        bounded_line(&mut BufReader::new(sized.as_slice()), &mut buffer)
            .await
            .unwrap();
        assert_eq!(buffer.len(), MAX_LINE_BYTES + 1);
        let oversized = vec![b'x'; MAX_LINE_BYTES + 1];
        assert_eq!(
            bounded_line(&mut BufReader::new(oversized.as_slice()), &mut buffer).await,
            Err(UciError::LineTooLong)
        );
        assert!(buffer.len() <= MAX_LINE_BYTES);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn search_uses_node_only_go_command_and_retires_child_on_safety_timeout() {
        use sha2::{Digest, Sha256};
        use std::os::unix::fs::PermissionsExt;

        let mut random = [0u8; 16];
        getrandom::fill(&mut random).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "chess2gm-uci-nodes-{:032x}",
            u128::from_ne_bytes(random)
        ));
        std::fs::create_dir_all(&dir).unwrap();

        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(dir.clone());

        let script = concat!(
            "#!/bin/sh\n",
            "mode=\"fast\"\n",
            "while IFS= read -r line; do\n",
            "  case \"$line\" in\n",
            "    uci) echo \"id name FakeUCI\"; echo \"uciok\" ;;\n",
            "    isready) echo \"readyok\" ;;\n",
            "    setoption*|ucinewgame) ;;\n",
            "    position*\" moves e2e4\"*) mode=\"stall\" ;;\n",
            "    position*) mode=\"fast\" ;;\n",
            "    \"go nodes 10000\")\n",
            "      if [ \"$mode\" = \"stall\" ]; then\n",
            "        sleep 2\n",
            "      else\n",
            "        echo \"info depth 10 nodes 10000 time 5 score cp 25 pv e2e4\"\n",
            "        echo \"bestmove e2e4\"\n",
            "      fi ;;\n",
            "    go*)\n",
            "      echo \"info string CRITICAL ERROR unexpected go command: $line\" ;;\n",
            "    quit) exit 0 ;;\n",
            "  esac\n",
            "done\n",
        );
        let nnue = b"fake-nnue";
        let binary_path = dir.join("fake-uci");
        let nnue_path = dir.join("fake.nnue");
        std::fs::write(&binary_path, script).unwrap();
        std::fs::write(&nnue_path, nnue).unwrap();
        let mut perms = std::fs::metadata(&binary_path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&binary_path, perms).unwrap();

        let lock = json!({
            "engine": "FakeUCI",
            "version": "1",
            "target": "test",
            "binary": { "sha256": format!("{:x}", Sha256::digest(script.as_bytes())), "bytes": script.len() },
            "network": { "name": "fake.nnue", "sha256": format!("{:x}", Sha256::digest(nnue)), "bytes": nnue.len() },
            "uci": { "UCI_Chess960": false, "UCI_ShowWDL": false },
            "budget": { "timeMs": 80, "nodes": 10000, "threads": 1, "hashMiB": 16, "multiPv": 1 }
        })
        .to_string();

        let verified = VerifiedEngine::open_locked_for_test(&binary_path, &lock).unwrap();
        let pool = UciPool::new(verified, NonZeroU32::MIN).unwrap();
        let (_hold, stop) = watch::channel(false);

        let fast_req = fixture(&pool.engine);
        let fast = pool.search(&fast_req, stop.clone()).await.unwrap();
        assert_eq!(fast.status, RawSearchStatus::Finished);
        assert_eq!(fast.best_move.as_deref(), Some("e2e4"));
        assert_eq!(fast.progress.nodes, Some(10_000));
        assert_eq!(pool.state.lock().await.idle.len(), 1);

        let mut stall_req = fixture(&pool.engine);
        stall_req.moves_from_root = vec!["e2e4".into()];
        stall_req.fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into();
        let err = pool.search(&stall_req, stop).await.unwrap_err();
        assert_eq!(err, UciError::Timeout);
        assert!(
            pool.state.lock().await.idle.is_empty(),
            "timed-out child must be retired rather than returned to idle pool"
        );
        pool.shutdown().await;
    }

    #[tokio::test]
    #[ignore = "Requires approved Stockfish and NNUE; see README.md"]
    async fn real_stockfish_handshake_sets_pinned_options_and_quits() {
        let engine = verified();
        let request = fixture(&engine);
        let mut process = UciProcess::open(&engine).await.unwrap();
        assert!(process.child.id().is_some());
        process.ready().await.unwrap();
        process.send(&position_command(&request)).await.unwrap();
        process.send("go infinite").await.unwrap();
        let mut progress = SearchProgress::default();
        time::timeout(Duration::from_secs(2), async {
            while progress.score.is_none() {
                apply_info(process.read_line().await.unwrap(), &mut progress);
            }
        })
        .await
        .unwrap();
        let interrupted = process.stop_search(progress).await.unwrap();
        assert_eq!(interrupted.status, RawSearchStatus::Partial);
        assert!(interrupted.progress.depth.unwrap() >= progress.depth.unwrap());
        assert!(interrupted.progress.nodes.unwrap() >= progress.nodes.unwrap());
        process.quit().await;
        assert!(process.child.try_wait().unwrap().unwrap().success());
    }

    #[tokio::test]
    #[ignore = "Requires approved Stockfish and NNUE; see README.md"]
    async fn real_stockfish_killed_mid_search_is_reaped_and_replaced() {
        let engine = verified();
        let request = fixture(&engine);
        let pool = UciPool::new(engine, NonZeroU32::MIN).unwrap();
        let mut child = UciProcess::open(&pool.engine).await.unwrap();
        child.send(&position_command(&request)).await.unwrap();
        child.send("go infinite").await.unwrap();
        time::timeout(Duration::from_secs(2), async {
            while !child.read_line().await.unwrap().starts_with("info depth ") {}
        })
        .await
        .unwrap();
        child.child.start_kill().unwrap();
        let mut progress = SearchProgress::default();
        assert_eq!(
            child.bestmove(&mut progress).await,
            Err(UciError::EngineExited)
        );
        child.quit().await;
        assert!(child.child.try_wait().unwrap().is_some());
        pool.state.lock().await.idle.push(child);
        let (_hold, stop) = watch::channel(false);
        assert_eq!(
            pool.search(&request, stop.clone()).await.unwrap_err(),
            UciError::EngineExited
        );
        assert_eq!(
            pool.search(&request, stop).await.unwrap().status,
            RawSearchStatus::Finished
        );
        pool.shutdown().await;
    }

    #[tokio::test]
    #[ignore = "Requires approved Stockfish and NNUE; see README.md"]
    async fn real_stockfish_timeout_forces_reaping_of_a_stalled_child() {
        let engine = verified();
        let request = fixture(&engine);
        let mut child = UciProcess::open(&engine).await.unwrap();
        let pid = child.child.id().unwrap();
        let stopped = Command::new("kill")
            .arg("-STOP")
            .arg(pid.to_string())
            .status()
            .await
            .unwrap();
        assert!(stopped.success());
        let (_hold, stop) = watch::channel(false);
        assert_eq!(
            child
                .search(&request, Duration::from_millis(20), stop)
                .await
                .unwrap_err(),
            UciError::Timeout
        );
        child.quit().await;
        assert!(child.child.try_wait().unwrap().is_some());
    }
}
