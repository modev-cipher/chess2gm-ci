import { useEffect, useState } from "react";
import type { PlayOutAttemptView } from "../../api/schemas";
import { Button } from "../../components/Button";
import { fenMoveNumber, fenTurn, formatLineSan } from "../../lib/domainClient";
import { formatUciCoord } from "../capture/treeState";

function formatTargetBand(band: string): string {
  switch (band) {
    case "WIN":
      return "Convert the win";
    case "HOLD":
      return "Hold the draw";
    default:
      return band;
  }
}

function formatPlayoutSequence(
  startFen: string,
  uciMoves: readonly string[],
  sans: readonly string[],
): string {
  const startTurn = fenTurn(startFen);
  const startNum = fenMoveNumber(startFen);
  const parts: string[] = [];
  for (let i = 0; i < uciMoves.length; i += 1) {
    const label = sans[i] ?? formatUciCoord(uciMoves[i] ?? "");
    const isWhite = startTurn === "w" ? i % 2 === 0 : i % 2 === 1;
    const moveNum =
      startNum + Math.floor((i + (startTurn === "b" ? 1 : 0)) / 2);
    if (isWhite) {
      parts.push(`${moveNum}.${label}`);
    } else if (i === 0) {
      parts.push(`${moveNum}…${label}`);
    } else {
      parts.push(label);
    }
  }
  return parts.join(" ");
}

export function PlayOutPanel({
  attempt,
  startFen,
  purpose = "PRACTICE",
  stopReason,
  retriesRemaining,
  busy,
  onRetry,
  onLeave,
  onReturnToReceipt,
}: {
  attempt: PlayOutAttemptView;
  startFen?: string | undefined;
  purpose?: "PRACTICE" | "ASSESSMENT" | undefined;
  stopReason?: string | null | undefined;
  retriesRemaining?: number | undefined;
  busy: boolean;
  onRetry: () => void;
  onLeave: () => void;
  onReturnToReceipt?: (() => void) | undefined;
}) {
  const finished = Boolean(attempt.outcome || attempt.endedAtMs !== null);
  const practiceStopped =
    purpose === "PRACTICE" &&
    Boolean(stopReason && stopReason !== "TARGET_ACHIEVED");

  const interleavedUci: string[] = [];
  const maxPairs = Math.max(
    attempt.playerMoves.length,
    attempt.engineMoves.length,
  );
  for (let i = 0; i < maxPairs; i += 1) {
    const pm = attempt.playerMoves[i];
    if (pm) interleavedUci.push(pm);
    const em = attempt.engineMoves[i];
    if (em) interleavedUci.push(em);
  }

  const [sans, setSans] = useState<string[]>([]);
  const baseFen = startFen ?? attempt.currentFen;

  useEffect(() => {
    let active = true;
    if (!startFen || interleavedUci.length === 0) {
      setSans([]);
      return;
    }
    formatLineSan(startFen, interleavedUci)
      .then((res) => {
        if (active) setSans(res);
      })
      .catch(() => {
        if (active) setSans([]);
      });
    return () => {
      active = false;
    };
  }, [startFen, interleavedUci.join(",")]);

  return (
    <div className="sb-coachcard" data-stage="PLAY_OUT">
      <div className="voice">
        Play it out, {purpose === "ASSESSMENT" ? "assessment" : "practice"},{" "}
        {formatTargetBand(attempt.targetBand)}
      </div>
      <h2 className="sb-h3">
        {practiceStopped
          ? "Result shifted — retry from this position"
          : finished
            ? (attempt.outcomeSummary ?? attempt.outcome ?? "Play-out complete")
            : "Play the position out against the engine"}
      </h2>
      <p>
        {practiceStopped
          ? "Your last move gave away the target evaluation. Try a stronger continuation without revealing the engine line."
          : finished
            ? `Completed in ${attempt.ply} plies.`
            : attempt.engineVerificationPending
              ? "Waiting for engine response…"
              : "Make your next legal move on the board."}
      </p>

      {interleavedUci.length > 0 ? (
        <div className="wb-sparring-moves">
          <span className="wb-quote-k">Played sequence</span>
          <p className="wb-sparring-line">
            {formatPlayoutSequence(baseFen, interleavedUci, sans)}
          </p>
        </div>
      ) : null}

      <div className="row-actions">
        {finished || practiceStopped ? (
          <>
            {retriesRemaining === undefined || retriesRemaining > 0 ? (
              <Button
                variant="primary"
                size="sm"
                disabled={busy}
                onClick={onRetry}
              >
                {practiceStopped ? "Retry from here" : "Play again"}
              </Button>
            ) : null}
            {onReturnToReceipt ? (
              <Button size="sm" disabled={busy} onClick={onReturnToReceipt}>
                Back to receipt
              </Button>
            ) : null}
          </>
        ) : (
          <Button size="sm" disabled={busy} onClick={onLeave}>
            End play-out
          </Button>
        )}
      </div>
    </div>
  );
}
