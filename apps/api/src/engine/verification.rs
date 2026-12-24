//! Offline key verification for curated content. Runs the pinned, hash-verified engine in its
//! own process so MultiPV never leaks into the shared audit pool.
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    process::Stdio,
    time::Duration,
};

use chess2gm_contracts::worker::WorkerBudget;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    task::JoinHandle,
    time,
};

use super::manifest::VerifiedEngine;
use crate::grading::verify::{EngineLine, TranscriptAnalysis};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_LINE_BYTES: usize = 64 * 1024;
const MAX_STDERR_BYTES: usize = 16 * 1024;
const STDERR_DRAIN_TIMEOUT: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    Configuration(String),
    EngineExited(String),
    Protocol(String),
    Timeout(String),
}

impl AnalysisError {
    fn with_stderr(self, stderr: &str) -> Self {
        if stderr.is_empty() {
            return self;
        }
        let append = |msg: String| {
            if msg.is_empty() {
                format!("stderr: {stderr}")
            } else {
                format!("{msg}; stderr: {stderr}")
            }
        };
        match self {
            Self::Configuration(msg) => Self::Configuration(append(msg)),
            Self::EngineExited(msg) => Self::EngineExited(append(msg)),
            Self::Protocol(msg) => Self::Protocol(append(msg)),
            Self::Timeout(msg) => Self::Timeout(append(msg)),
        }
    }
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuration(msg) => write!(f, "engine configuration error: {msg}"),
            Self::EngineExited(msg) => write!(f, "engine exited unexpectedly: {msg}"),
            Self::Protocol(msg) => write!(f, "engine protocol error: {msg}"),
            Self::Timeout(msg) => write!(f, "engine timeout: {msg}"),
        }
    }
}

impl std::error::Error for AnalysisError {}

pub struct VerificationSearch {
    pub depth: u32,
    pub multi_pv: usize,
    pub timeout: Duration,
}

struct Session {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    stderr: JoinHandle<String>,
}

async fn read_stderr_tail<R: AsyncRead + Unpin>(reader: R) -> String {
    let mut buf = Vec::new();
    let _ = reader
        .take(MAX_STDERR_BYTES as u64)
        .read_to_end(&mut buf)
        .await;
    String::from_utf8_lossy(&buf).trim().to_owned()
}

fn spawn_stderr_reader(stderr: Option<ChildStderr>) -> JoinHandle<String> {
    tokio::spawn(async move {
        let Some(stderr) = stderr else {
            return String::new();
        };
        read_stderr_tail(stderr).await
    })
}

impl Session {
    async fn open(engine: &VerifiedEngine, multi_pv: usize) -> Result<Self, AnalysisError> {
        let network = engine
            .network()
            .to_str()
            .filter(|path| !path.contains(['\r', '\n']))
            .ok_or_else(|| AnalysisError::Configuration("invalid network path".into()))?
            .to_owned();
        let budget: WorkerBudget = serde_json::from_value(engine.descriptor()["budget"].clone())
            .map_err(|err| AnalysisError::Configuration(err.to_string()))?;
        let mut child = Command::new(engine.binary())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|err| AnalysisError::EngineExited(err.to_string()))?;
        let input = child
            .stdin
            .take()
            .ok_or_else(|| AnalysisError::EngineExited("missing stdin".into()))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| AnalysisError::EngineExited("missing stdout".into()))?;
        let stderr = spawn_stderr_reader(child.stderr.take());
        let mut session = Self {
            child,
            input,
            output: BufReader::new(output),
            stderr,
        };
        let handshake = time::timeout(HANDSHAKE_TIMEOUT, async {
            session.send("uci").await?;
            session.wait_for("uciok").await?;
            for setting in [
                format!("Threads value {}", budget.threads.get()),
                format!("Hash value {}", budget.hash_mi_b.get()),
                format!("MultiPV value {multi_pv}"),
                "UCI_Chess960 value false".to_owned(),
                "UCI_ShowWDL value false".to_owned(),
                format!("EvalFile value {network}"),
            ] {
                session.send(&format!("setoption name {setting}")).await?;
            }
            session.send("isready").await?;
            session.wait_for("readyok").await
        })
        .await;
        match handshake {
            Ok(Ok(())) => Ok(session),
            Ok(Err(err)) => {
                let stderr = session.finish().await;
                Err(err.with_stderr(&stderr))
            }
            Err(_) => {
                let stderr = session.finish().await;
                Err(AnalysisError::Timeout("UCI handshake timed out".into()).with_stderr(&stderr))
            }
        }
    }

    async fn send(&mut self, command: &str) -> Result<(), AnalysisError> {
        self.input
            .write_all(format!("{command}\n").as_bytes())
            .await
            .map_err(|err| AnalysisError::EngineExited(err.to_string()))
    }

    async fn read_line(&mut self) -> Result<String, AnalysisError> {
        let mut buffer = Vec::new();
        let read = (&mut self.output)
            .take(MAX_LINE_BYTES as u64)
            .read_until(b'\n', &mut buffer)
            .await
            .map_err(|err| AnalysisError::EngineExited(err.to_string()))?;
        if read == 0 {
            return Err(AnalysisError::EngineExited("EOF on stdout".into()));
        }
        if !buffer.ends_with(b"\n") {
            return Err(AnalysisError::Protocol(
                "line exceeded MAX_LINE_BYTES".into(),
            ));
        }
        String::from_utf8(buffer)
            .map(|line| line.trim_end().to_owned())
            .map_err(|err| AnalysisError::Protocol(err.to_string()))
    }

    async fn wait_for(&mut self, marker: &str) -> Result<(), AnalysisError> {
        while self.read_line().await? != marker {}
        Ok(())
    }

    async fn finish(mut self) -> String {
        let _ = self.send("quit").await;
        if time::timeout(Duration::from_secs(2), self.child.wait())
            .await
            .is_err()
        {
            let _ = self.child.kill().await;
            let _ = self.child.wait().await;
        }
        match time::timeout(STDERR_DRAIN_TIMEOUT, self.stderr).await {
            Ok(Ok(tail)) => tail,
            _ => String::new(),
        }
    }
}

fn parse_info(line: &str) -> Option<(usize, u32, EngineLine)> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.first() != Some(&"info") || tokens.get(1) == Some(&"string") {
        return None;
    }
    let search_tokens = match tokens.iter().position(|token| *token == "string") {
        Some(idx) => &tokens[..idx],
        None => &tokens[..],
    };
    if search_tokens.contains(&"lowerbound") || search_tokens.contains(&"upperbound") {
        return None;
    }
    let value_after = |key: &str| {
        search_tokens
            .iter()
            .position(|token| *token == key)
            .and_then(|index| search_tokens.get(index + 1))
    };
    let depth: u32 = value_after("depth")?.parse().ok()?;
    let multipv: usize = value_after("multipv")
        .map_or(Some(1), |v| v.parse().ok())
        .filter(|&v| v >= 1)?;
    let score_index = search_tokens.iter().position(|token| *token == "score")?;
    let kind = *search_tokens.get(score_index + 1)?;
    let value: i64 = search_tokens.get(score_index + 2)?.parse().ok()?;
    let first_move = value_after("pv")?;
    let (centipawns, mate_in) = match kind {
        "cp" => (Some(value), None),
        "mate" => (None, Some(i32::try_from(value).ok()?)),
        _ => return None,
    };
    Some((
        multipv,
        depth,
        EngineLine {
            uci: (*first_move).to_owned(),
            centipawns,
            mate_in,
        },
    ))
}

fn select_completed_depth(
    by_depth: BTreeMap<u32, BTreeMap<usize, EngineLine>>,
    expected_lines: usize,
) -> TranscriptAnalysis {
    if expected_lines == 0 {
        return TranscriptAnalysis {
            completed_depth: 0,
            lines: Vec::new(),
        };
    }
    for (&depth, bucket) in by_depth.iter().rev() {
        if bucket.len() < expected_lines {
            continue;
        }
        let mut seen = BTreeSet::new();
        if bucket.values().all(|line| seen.insert(line.uci.as_str())) {
            return TranscriptAnalysis {
                completed_depth: depth,
                lines: bucket.values().cloned().collect(),
            };
        }
    }
    TranscriptAnalysis {
        completed_depth: 0,
        lines: Vec::new(),
    }
}

fn format_position_command(root_fen: &str, moves: &[String]) -> String {
    if moves.is_empty() {
        format!("position fen {root_fen}")
    } else {
        format!("position fen {root_fen} moves {}", moves.join(" "))
    }
}

fn validate_position_request(
    root_fen: &str,
    moves: &[String],
    search_move: Option<&str>,
    search: &VerificationSearch,
) -> Result<(usize, usize), AnalysisError> {
    if root_fen.contains(['\r', '\n']) || search.multi_pv == 0 || search.depth == 0 {
        return Err(AnalysisError::Configuration(
            "invalid root FEN or search bounds".into(),
        ));
    }
    if moves.iter().any(|mv| mv.contains(['\r', '\n'])) {
        return Err(AnalysisError::Configuration("invalid move prefix".into()));
    }
    let replayed = chess2gm_domain::replay(&chess2gm_contracts::ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: moves.to_vec(),
    })
    .map_err(|_| AnalysisError::Configuration("invalid root FEN or move prefix".into()))?;
    if replayed.first_illegal_ply.is_some() {
        return Err(AnalysisError::Configuration("illegal move prefix".into()));
    }
    let legal = chess2gm_domain::legal_uci_moves(&replayed.last_legal_fen)
        .map_err(|_| AnalysisError::Configuration("invalid position".into()))?;
    if let Some(sm) = search_move {
        if sm.contains(['\r', '\n']) || !legal.iter().any(|mv| mv == sm) {
            return Err(AnalysisError::Configuration("invalid searchmove".into()));
        }
        return Ok((1, 1));
    }
    Ok((search.multi_pv, legal.len().min(search.multi_pv)))
}

/// Scores are from the side to move, matching the ranking in `evaluate_truth_against_transcript`.
pub async fn analyze_root(
    engine: &VerifiedEngine,
    root_fen: &str,
    search: &VerificationSearch,
) -> Result<TranscriptAnalysis, AnalysisError> {
    analyze_position(engine, root_fen, &[], None, search).await
}

pub async fn analyze_position(
    engine: &VerifiedEngine,
    root_fen: &str,
    moves: &[String],
    search_move: Option<&str>,
    search: &VerificationSearch,
) -> Result<TranscriptAnalysis, AnalysisError> {
    let (multi_pv, expected_lines) =
        validate_position_request(root_fen, moves, search_move, search)?;
    let position_cmd = format_position_command(root_fen, moves);
    let go_cmd = match search_move {
        Some(sm) => format!("go depth {} searchmoves {sm}", search.depth),
        None => format!("go depth {}", search.depth),
    };

    let mut session = Session::open(engine, multi_pv).await?;
    let result = time::timeout(search.timeout, async {
        session.send("ucinewgame").await?;
        session.send(&position_cmd).await?;
        session.send(&go_cmd).await?;
        let mut by_depth: BTreeMap<u32, BTreeMap<usize, EngineLine>> = BTreeMap::new();
        loop {
            let line = session.read_line().await?;
            if line.starts_with("bestmove") {
                break;
            }
            if let Some((index, depth, pv_line)) = parse_info(&line) {
                by_depth.entry(depth).or_default().insert(index, pv_line);
            }
        }
        Ok::<_, AnalysisError>(by_depth)
    })
    .await;
    let stderr = session.finish().await;
    let by_depth = match result {
        Ok(Ok(by_depth)) => by_depth,
        Ok(Err(err)) => return Err(err.with_stderr(&stderr)),
        Err(_) => {
            return Err(AnalysisError::Timeout("UCI search timed out".into()).with_stderr(&stderr));
        }
    };
    Ok(select_completed_depth(by_depth, expected_lines))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[test]
    fn parses_multipv_scores_and_skips_bounds() {
        let (index, depth, line) =
            parse_info("info depth 18 seldepth 24 multipv 2 score cp -35 nodes 10 pv e7e5 g1f3")
                .unwrap();
        assert_eq!(index, 2);
        assert_eq!(depth, 18);
        assert_eq!(line.uci, "e7e5");
        assert_eq!(line.centipawns, Some(-35));
        let (_, _, mate) = parse_info("info depth 9 multipv 1 score mate -3 pv h7h8").unwrap();
        assert_eq!(mate.mate_in, Some(-3));
        assert!(parse_info("info depth 9 multipv 1 score cp 20 lowerbound pv e2e4").is_none());
        assert!(parse_info("info depth 9 multipv 1 score cp 20 upperbound pv e2e4").is_none());
        assert!(parse_info("info string NNUE evaluation enabled").is_none());
        assert!(
            parse_info("info depth 20 string multipv 1 score cp 900 pv e2e4").is_none(),
            "trailing string tokens must not spoof score/pv"
        );
        let (single, _, _) = parse_info("info depth 5 score cp 10 pv d2d4").unwrap();
        assert_eq!(single, 1);
    }

    #[test]
    fn depth_bucketing_picks_highest_complete_homogeneous_depth() {
        let mut by_depth: BTreeMap<u32, BTreeMap<usize, EngineLine>> = BTreeMap::new();
        for (idx, uci, cp) in [
            (1, "d5c7", 450),
            (2, "d5f6", 440),
            (3, "e2e4", 10),
            (4, "d2d4", 5),
        ] {
            by_depth.entry(19).or_default().insert(
                idx,
                EngineLine {
                    uci: uci.into(),
                    centipawns: Some(cp),
                    mate_in: None,
                },
            );
        }
        // Partial depth 20 only emitted 1 PV line; must NOT mix with depth 19 or bypass AMBIGUOUS_SECOND_MOVE.
        by_depth.entry(20).or_default().insert(
            1,
            EngineLine {
                uci: "d5c7".into(),
                centipawns: Some(460),
                mate_in: None,
            },
        );

        let selected = select_completed_depth(by_depth, 4);
        assert_eq!(selected.completed_depth, 19);
        assert_eq!(selected.lines.len(), 4);
        assert_eq!(selected.lines[1].uci, "d5f6");
    }

    #[test]
    fn depth_bucketing_returns_incomplete_when_no_depth_has_all_expected_lines() {
        let mut by_depth: BTreeMap<u32, BTreeMap<usize, EngineLine>> = BTreeMap::new();
        by_depth.entry(12).or_default().insert(
            1,
            EngineLine {
                uci: "e2e4".into(),
                centipawns: Some(30),
                mate_in: None,
            },
        );
        let selected = select_completed_depth(by_depth, 4);
        assert_eq!(selected.completed_depth, 0);
        assert!(selected.lines.is_empty());

        // Duplicate UCI moves at depth 12 also reject completion.
        let mut dup_depth: BTreeMap<u32, BTreeMap<usize, EngineLine>> = BTreeMap::new();
        for idx in [1, 2] {
            dup_depth.entry(12).or_default().insert(
                idx,
                EngineLine {
                    uci: "e2e4".into(),
                    centipawns: Some(30),
                    mate_in: None,
                },
            );
        }
        let dup_selected = select_completed_depth(dup_depth, 2);
        assert_eq!(dup_selected.completed_depth, 0);
    }

    #[tokio::test]
    async fn stderr_tail_captures_bounded_diagnostics() {
        let (mut writer, reader) = tokio::io::duplex(32 * 1024);
        let payload = "E".repeat(MAX_STDERR_BYTES + 512);
        tokio::spawn(async move {
            let _ = writer.write_all(payload.as_bytes()).await;
            let _ = writer.shutdown().await;
        });
        let captured = read_stderr_tail(reader).await;
        assert_eq!(captured.len(), MAX_STDERR_BYTES);

        let err = AnalysisError::EngineExited("EOF on stdout".into()).with_stderr("missing NNUE");
        assert!(err.to_string().contains("missing NNUE"));
    }

    #[test]
    fn position_command_and_prefix_searchmove_validation() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let search = VerificationSearch {
            depth: 18,
            multi_pv: 8,
            timeout: Duration::from_secs(5),
        };
        assert_eq!(
            format_position_command(fen, &[]),
            format!("position fen {fen}")
        );
        let prefix = vec!["e2e4".to_owned(), "e7e5".to_owned()];
        assert_eq!(
            format_position_command(fen, &prefix),
            format!("position fen {fen} moves e2e4 e7e5")
        );
        assert_eq!(
            validate_position_request(fen, &prefix, None, &search).unwrap(),
            (8, 8)
        );
        assert_eq!(
            validate_position_request(fen, &prefix, Some("g1f3"), &search).unwrap(),
            (1, 1)
        );
        assert!(validate_position_request(fen, &["e2e5".into()], None, &search).is_err());
        assert!(validate_position_request(fen, &prefix, Some("e1e3"), &search).is_err());
        assert!(validate_position_request(fen, &["e2e4\nquit".into()], None, &search).is_err());
    }
}
