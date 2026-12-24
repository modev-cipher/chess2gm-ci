import type { PlayoutResponse, ReceiptView } from "@chess2gm/contracts";
import { MODE_LABELS } from "../capture/visual.policy";
import {
  computeCleanDepth,
  computeWinProbDelta,
  fenTurnSide,
  findDivergencePly,
  formatCausalTakeaway,
  formatElapsedSeconds,
  scoreToWinPercent,
} from "./review.state";

export interface ReceiptInspectTarget {
  readonly source: "COMMITTED" | "BEST" | "ALT";
  readonly altIndex?: number;
  readonly moves: readonly string[];
  readonly ply: number;
}

export interface AnalysisReceiptProps {
  readonly receipt: ReceiptView;
  readonly elapsedMs?: number | null;
  readonly keptItemId: string | null;
  readonly keepBusy?: boolean;
  readonly playoutBusy?: boolean;
  readonly playoutResult?: PlayoutResponse | null;
  readonly actionError?: string | null;
  readonly inspectTarget: ReceiptInspectTarget | null;
  readonly onInspectMove: (target: ReceiptInspectTarget) => void;
  readonly onKeepToggle: () => void;
  readonly onTestMyIdea: () => void;
  readonly onStartPlayout?: () => void;
}

const OUTCOME_LABELS: Readonly<
  Record<ReceiptView["resolution"]["outcome"], string>
> = {
  INITIAL_SUCCESS: "Initial success",
  INITIAL_ASSISTED_SUCCESS: "Initial assisted success",
  UNASSISTED_CORRECTION: "Unassisted correction",
  ASSISTED_CORRECTION: "Assisted correction",
  GIVEN_UP: "Given up",
  CLOSED_WITHOUT_CORRECTION: "Closed without correction",
  CLOSED_NOT_ASSESSED: "Closed (not assessed)",
  ABANDONED: "Abandoned",
};

export function AnalysisReceipt({
  receipt,
  elapsedMs = null,
  keptItemId,
  keepBusy = false,
  playoutBusy = false,
  playoutResult = null,
  actionError = null,
  inspectTarget,
  onInspectMove,
  onKeepToggle,
  onTestMyIdea,
  onStartPlayout,
}: AnalysisReceiptProps) {
  const rootSide = fenTurnSide(receipt.rootFen);
  const initialScore = receipt.initialAudit?.objectiveScore ?? null;
  const finalScore = receipt.finalAudit?.objectiveScore ?? null;
  const winProbDelta = computeWinProbDelta(initialScore, finalScore, rootSide);
  const displayWinPct = finalScore
    ? scoreToWinPercent(finalScore, rootSide)
    : initialScore
      ? scoreToWinPercent(initialScore, rootSide)
      : null;

  const committedLine = receipt.playerLines[0] ?? [];
  const divergencePly = findDivergencePly(committedLine, receipt.bestLine);
  const cleanDepth = computeCleanDepth(receipt);
  const takeaway = formatCausalTakeaway(receipt);
  const activeGrade =
    receipt.finalAudit?.grade ?? receipt.initialAudit?.grade ?? null;

  return (
    <section
      className="receipt-card"
      aria-label="Analysis receipt"
      data-testid="analysis-receipt"
    >
      {/* Band 1: Precision & Impact */}
      <div className="receipt-band" data-testid="receipt-band-impact">
        <div className="receipt-band-header">
          <h2>Analysis receipt</h2>
          <span
            className="receipt-outcome-chip"
            data-outcome={receipt.resolution.outcome}
            data-testid="receipt-outcome-chip"
          >
            {OUTCOME_LABELS[receipt.resolution.outcome]}
          </span>
        </div>

        <div className="receipt-metrics-grid">
          <div className="receipt-metric">
            <span className="receipt-metric-label">Win probability</span>
            <strong
              className="receipt-metric-value"
              data-testid="receipt-win-prob"
            >
              {displayWinPct !== null
                ? `${displayWinPct.toFixed(1)}%`
                : "Not assessed"}
              {winProbDelta !== null &&
              initialScore !== finalScore &&
              winProbDelta !== 0
                ? ` (${winProbDelta > 0 ? "+" : ""}${winProbDelta.toFixed(1)} pp)`
                : ""}
            </strong>
          </div>

          <div className="receipt-metric">
            <span className="receipt-metric-label">Mode</span>
            <strong className="receipt-metric-value">
              {MODE_LABELS[receipt.mode]}
            </strong>
          </div>

          <div className="receipt-metric">
            <span className="receipt-metric-label">Clean depth</span>
            <strong
              className="receipt-metric-value"
              data-testid="receipt-clean-depth"
            >
              {cleanDepth !== null
                ? `${cleanDepth} ${cleanDepth === 1 ? "ply" : "plies"}`
                : "—"}
            </strong>
          </div>

          <div className="receipt-metric">
            <span className="receipt-metric-label">Think time</span>
            <strong
              className="receipt-metric-value"
              data-testid="receipt-elapsed-time"
            >
              {elapsedMs !== null ? formatElapsedSeconds(elapsedMs) : "—"}
            </strong>
          </div>
        </div>
      </div>

      {/* Band 2: Tree Audit Diff */}
      <div className="receipt-band" data-testid="receipt-band-diff">
        <h3 className="receipt-band-title">Tree audit diff</h3>

        <div className="receipt-diff-row">
          <span className="receipt-diff-label">Committed</span>
          {committedLine.length === 0 ? (
            <span className="receipt-diff-empty">No committed moves</span>
          ) : (
            <ol className="receipt-line-moves">
              {committedLine.map((uci, idx) => {
                const ply = idx + 1;
                const isDivergence = divergencePly === ply;
                const isActive =
                  inspectTarget?.source === "COMMITTED" &&
                  inspectTarget.ply === ply;
                return (
                  <li key={`committed-${ply}-${uci}`}>
                    <button
                      type="button"
                      className={`receipt-move-btn${isDivergence ? " is-divergence-ply" : ""}${isActive ? " is-active" : ""}`}
                      {...(isDivergence
                        ? { "data-divergence-ply": "true" }
                        : {})}
                      data-testid={`receipt-committed-ply-${ply}`}
                      onClick={() =>
                        onInspectMove({
                          source: "COMMITTED",
                          moves: committedLine,
                          ply,
                        })
                      }
                    >
                      {ply}.{uci}
                    </button>
                  </li>
                );
              })}
            </ol>
          )}
        </div>

        <div className="receipt-diff-row">
          <span className="receipt-diff-label">Critical line</span>
          {!receipt.bestLine || receipt.bestLine.length === 0 ? (
            <span className="receipt-diff-empty">Not available</span>
          ) : (
            <ol className="receipt-line-moves">
              {receipt.bestLine.map((uci, idx) => {
                const ply = idx + 1;
                const isDivergence = divergencePly === ply;
                const isActive =
                  inspectTarget?.source === "BEST" && inspectTarget.ply === ply;
                return (
                  <li key={`best-${ply}-${uci}`}>
                    <button
                      type="button"
                      className={`receipt-move-btn${isDivergence ? " is-divergence-ply" : ""}${isActive ? " is-active" : ""}`}
                      {...(isDivergence
                        ? { "data-divergence-ply": "true" }
                        : {})}
                      data-testid={`receipt-best-ply-${ply}`}
                      onClick={() =>
                        onInspectMove({
                          source: "BEST",
                          moves: receipt.bestLine!,
                          ply,
                        })
                      }
                    >
                      {ply}.{uci}
                    </button>
                  </li>
                );
              })}
            </ol>
          )}
        </div>

        {receipt.alternatives.length > 0 ? (
          <div className="receipt-alternatives">
            <span className="receipt-diff-label">Alternatives</span>
            <ul className="receipt-alt-list">
              {receipt.alternatives.map((alt, altIndex) => (
                <li key={`alt-${altIndex}`} className="receipt-alt-item">
                  <ol className="receipt-line-moves">
                    {alt.moves.map((uci, idx) => {
                      const ply = idx + 1;
                      const isActive =
                        inspectTarget?.source === "ALT" &&
                        inspectTarget.altIndex === altIndex &&
                        inspectTarget.ply === ply;
                      return (
                        <li key={`alt-${altIndex}-${ply}-${uci}`}>
                          <button
                            type="button"
                            className={`receipt-move-btn${isActive ? " is-active" : ""}`}
                            onClick={() =>
                              onInspectMove({
                                source: "ALT",
                                altIndex,
                                moves: alt.moves,
                                ply,
                              })
                            }
                          >
                            {ply}.{uci}
                          </button>
                        </li>
                      );
                    })}
                  </ol>
                  {alt.label ? (
                    <span className="receipt-alt-label">{alt.label}</span>
                  ) : null}
                </li>
              ))}
            </ul>
          </div>
        ) : null}
      </div>

      {/* Band 3: Causal Takeaway */}
      <div className="receipt-band" data-testid="receipt-band-takeaway">
        <h3 className="receipt-band-title">Causal takeaway</h3>
        <div className="receipt-takeaway">
          <strong
            className="receipt-takeaway-class"
            data-testid="receipt-error-class"
          >
            {takeaway.headline}
          </strong>
          <p className="receipt-takeaway-detail">{takeaway.detail}</p>
        </div>
      </div>

      {/* Band 4: Six-Skill & Recurrence Strip */}
      <div className="receipt-band" data-testid="receipt-band-skills">
        <h3 className="receipt-band-title">Resolution &amp; provenance</h3>
        <div className="receipt-strip">
          <span className="receipt-strip-badge">Attempt 1 preserved</span>
          {activeGrade ? (
            <span className="receipt-strip-badge">
              Branches {activeGrade.coveredBranches}/{activeGrade.totalBranches}{" "}
              · {activeGrade.basePoints}/{activeGrade.maxBasePoints} pts
            </span>
          ) : null}
          {receipt.challenges.length > 0 ? (
            <span className="receipt-strip-badge">
              Sparring challenges: {receipt.challenges.length}
            </span>
          ) : null}
          {receipt.sourceGame ? (
            <span className="receipt-strip-badge">
              Game {receipt.sourceGame.sourceGameId} · ply{" "}
              {receipt.sourceGame.ply}
            </span>
          ) : null}
          {receipt.recallSoundness ? (
            <span className="receipt-strip-badge">
              Recall {receipt.recallSoundness.evaluatedMoveUci}:{" "}
              {receipt.recallSoundness.assessment}
            </span>
          ) : null}
        </div>

        {receipt.gradeBreakdown && receipt.gradeBreakdown.length > 0 ? (
          <ul className="receipt-slot-list">
            {receipt.gradeBreakdown.map((slot) => (
              <li key={slot.slotId} className="receipt-slot-item">
                <span>{slot.slotId}</span>
                <span className="receipt-slot-status">{slot.status}</span>
                {slot.points !== null ? <span>{slot.points} pts</span> : null}
              </li>
            ))}
          </ul>
        ) : null}
      </div>

      {/* Band 5: Action Footer */}
      <div className="receipt-band" data-testid="receipt-band-actions">
        {actionError ? (
          <div className="session-inline-error" role="status">
            {actionError}
          </div>
        ) : null}

        {playoutResult ? (
          <div
            className="receipt-playout-banner"
            role="status"
            data-testid="receipt-playout-status"
          >
            Play-out active (attempt {playoutResult.attemptNumber}, target{" "}
            {playoutResult.targetBand}).
          </div>
        ) : null}

        <div className="review-actions-row">
          <button
            type="button"
            className="control-btn"
            disabled={keepBusy}
            data-testid={
              keptItemId ? "receipt-archive-btn" : "receipt-keep-btn"
            }
            onClick={onKeepToggle}
          >
            {keptItemId ? "Mastered / Archive" : "Queue Spaced Retest"}
          </button>

          <button
            type="button"
            className="control-btn"
            data-testid="receipt-test-idea-btn"
            onClick={onTestMyIdea}
          >
            Test My Idea
          </button>

          {onStartPlayout ? (
            <button
              type="button"
              className="commit-submit-btn"
              disabled={playoutBusy}
              data-testid="receipt-playout-btn"
              onClick={onStartPlayout}
            >
              {playoutBusy ? "Starting…" : "Play Out From Position"}
            </button>
          ) : null}
        </div>
      </div>
    </section>
  );
}
