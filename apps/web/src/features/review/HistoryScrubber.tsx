import { useEffect, useRef, useState } from "react";
import type { TrainingHistory } from "@chess2gm/contracts";
import type { DomainAdapter } from "../capture/domainClient";

export interface HistoryFrame {
  readonly fen: string;
  readonly uci: string | null;
  readonly san: string | null;
  readonly plyIndex: number;
}

export interface HistoryScrubberProps {
  readonly history: TrainingHistory;
  readonly domain: DomainAdapter;
  readonly activePlyIndex: number | null;
  readonly onSelectFrame: (frame: HistoryFrame | null) => void;
}

export function HistoryScrubber({
  history,
  domain,
  activePlyIndex,
  onSelectFrame,
}: HistoryScrubberProps) {
  const [frames, setFrames] = useState<readonly HistoryFrame[]>([]);
  const [loading, setLoading] = useState(false);
  const historyGenRef = useRef(0);

  const replayCount = Math.min(4, history.moves.length);

  useEffect(() => {
    historyGenRef.current += 1;
    setFrames([]);
    setLoading(false);
    return () => {
      historyGenRef.current += 1;
    };
  }, [history.startFen, history.moves]);

  if (history.moves.length === 0) {
    return null;
  }

  const ensureFrames = async (): Promise<readonly HistoryFrame[]> => {
    if (frames.length > 0) return frames;
    const gen = historyGenRef.current;
    setLoading(true);
    try {
      const startIndex = Math.max(0, history.moves.length - replayCount);
      let cursorFen = history.startFen;
      const computed: HistoryFrame[] = [];
      for (let i = 0; i < history.moves.length; i++) {
        const uci = history.moves[i]!;
        if (i === startIndex) {
          computed.push({
            fen: cursorFen,
            uci: null,
            san: null,
            plyIndex: i,
          });
        }
        const applied = await domain.applyMove(cursorFen, uci);
        if (historyGenRef.current !== gen) return [];
        cursorFen = applied.fen;
        if (i >= startIndex) {
          computed.push({
            fen: applied.fen,
            uci,
            san: applied.san ?? uci,
            plyIndex: i + 1,
          });
        }
      }
      if (historyGenRef.current !== gen) return [];
      setFrames(computed);
      return computed;
    } catch {
      return [];
    } finally {
      if (historyGenRef.current === gen) {
        setLoading(false);
      }
    }
  };

  const handleToggleScrub = async () => {
    if (activePlyIndex !== null) {
      onSelectFrame(null);
      return;
    }
    const gen = historyGenRef.current;
    const built = await ensureFrames();
    if (historyGenRef.current !== gen) return;
    if (built.length > 0) {
      onSelectFrame(built[0]!);
    }
  };

  const handleStep = async (delta: -1 | 1) => {
    const gen = historyGenRef.current;
    const built = await ensureFrames();
    if (historyGenRef.current !== gen || built.length === 0) return;
    if (activePlyIndex === null) {
      onSelectFrame(built[0]!);
      return;
    }
    const idx = built.findIndex((f) => f.plyIndex === activePlyIndex);
    const nextIdx = Math.max(0, Math.min(built.length - 1, idx + delta));
    const target = built[nextIdx]!;
    if (nextIdx === built.length - 1) {
      onSelectFrame(null);
    } else {
      onSelectFrame(target);
    }
  };

  const isScrubbing = activePlyIndex !== null;

  return (
    <div className="history-scrubber" data-testid="history-scrubber">
      <button
        type="button"
        className="control-btn session-utility-btn"
        disabled={loading}
        aria-pressed={isScrubbing}
        data-testid="history-replay-btn"
        onClick={() => void handleToggleScrub()}
      >
        {isScrubbing ? "Exit history" : `Replay last ${replayCount} plies`}
      </button>

      {isScrubbing && frames.length > 0 ? (
        <div className="history-scrubber-steps">
          <button
            type="button"
            className="control-btn session-utility-btn"
            disabled={activePlyIndex === frames[0]?.plyIndex}
            data-testid="history-prev-btn"
            onClick={() => void handleStep(-1)}
          >
            Prev
          </button>
          <button
            type="button"
            className="control-btn session-utility-btn"
            data-testid="history-next-btn"
            onClick={() => void handleStep(1)}
          >
            Next
          </button>
          <span className="history-scrubber-label">
            {frames
              .filter((f) => f.uci !== null)
              .map((f) => (
                <button
                  key={f.plyIndex}
                  type="button"
                  className={`history-ply-pill${activePlyIndex === f.plyIndex ? " is-active" : ""}`}
                  onClick={() => onSelectFrame(f)}
                >
                  {f.san ?? f.uci}
                </button>
              ))}
          </span>
        </div>
      ) : null}
    </div>
  );
}
