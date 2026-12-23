import type { ChallengeAttemptResult, SparringView } from "@chess2gm/contracts";
import { HintLadder } from "./HintLadder";
import {
  SOUND_ALTERNATIVE_MESSAGE,
  isSoundAlternativeAttempt,
} from "./review.state";

export interface SparringMoveStep {
  readonly uci: string;
  readonly san: string | null;
  readonly fen: string;
}

export interface SparringGeometricHint {
  readonly assistanceEventId: string;
  readonly highlightSquares: readonly string[];
  readonly question: string;
}

export interface SparringPanelProps {
  readonly mode: "server" | "sandbox";
  readonly view?: SparringView & { readonly stage: "SPARRING" };
  readonly moves: readonly SparringMoveStep[];
  readonly lastFeedback: ChallengeAttemptResult | null;
  readonly geometricHint?: SparringGeometricHint | null;
  readonly busy?: boolean;
  readonly errorMessage?: string | null;
  readonly canRequestGeometric?: boolean;
  readonly onSubmitAttempt?: () => void;
  readonly onUndoMove: () => void;
  readonly onResetToStart: () => void;
  readonly onCloseSandbox?: () => void;
  readonly onRequestGeometric?: () => void;
  readonly onGiveUp?: () => void;
  readonly onLeave?: () => void;
}

export function SparringPanel({
  mode,
  view,
  moves,
  lastFeedback,
  geometricHint = null,
  busy = false,
  errorMessage = null,
  canRequestGeometric = false,
  onSubmitAttempt,
  onUndoMove,
  onResetToStart,
  onCloseSandbox,
  onRequestGeometric,
  onGiveUp,
  onLeave,
}: SparringPanelProps) {
  const isServer = mode === "server" && view !== undefined;
  const feedbackCopy = (() => {
    if (!lastFeedback) return null;
    if (lastFeedback.verificationStatus === "UNAVAILABLE") {
      return { tone: "warn" as const, text: lastFeedback.message };
    }
    if (isSoundAlternativeAttempt(lastFeedback)) {
      return { tone: "info" as const, text: SOUND_ALTERNATIVE_MESSAGE };
    }
    if (lastFeedback.verified && !lastFeedback.repaired) {
      return {
        tone: "warn" as const,
        text: "That continuation leaves the fault unresolved. Try a stronger line.",
      };
    }
    return null;
  })();

  return (
    <section
      className="review-card"
      aria-label={isServer ? "Sparring challenge" : "Sideline sandbox"}
      data-testid={isServer ? "review-sparring" : "sparring-sandbox"}
    >
      <div className="review-card-header">
        <h2>{isServer ? "Sparring" : "Test My Idea"}</h2>
        <span className="review-stage-badge">
          {isServer ? "Pip 3" : "Sideline"}
        </span>
      </div>

      <p className="review-question" data-testid="sparring-question">
        {isServer
          ? view.question
          : "Explore a sideline on the board. Attempt 1 remains immutable."}
      </p>

      {isServer && geometricHint ? (
        <div
          className="sparring-feedback is-info"
          role="status"
          aria-live="polite"
          data-testid="sparring-geometric-hint"
        >
          <p className="review-neutral-copy">{geometricHint.question}</p>
          {geometricHint.highlightSquares.length > 0 ? (
            <div
              className="pinpoint-squares"
              data-testid="sparring-hint-squares"
            >
              <span>Focus squares:</span>
              {geometricHint.highlightSquares.map((sq) => (
                <code key={sq} className="pinpoint-square-chip">
                  {sq}
                </code>
              ))}
            </div>
          ) : null}
        </div>
      ) : null}

      {moves.length === 0 ? (
        <p className="capture-empty" data-testid="sparring-empty">
          Play a legal move on the board to build your continuation.
        </p>
      ) : (
        <ol className="sparring-moves-list" data-testid="sparring-moves">
          {moves.map((step, idx) => (
            <li key={`${step.uci}-${idx}`} className="capture-line-item">
              <span className="capture-line-ply">{idx + 1}.</span>
              <span className="capture-line-move">{step.san ?? step.uci}</span>
            </li>
          ))}
        </ol>
      )}

      {feedbackCopy ? (
        <div
          className={`sparring-feedback is-${feedbackCopy.tone}`}
          role="status"
          aria-live="polite"
          data-testid="sparring-feedback"
        >
          {feedbackCopy.text}
        </div>
      ) : null}

      {errorMessage ? (
        <div
          className="session-inline-error"
          role="status"
          data-testid="sparring-error"
        >
          {errorMessage}
        </div>
      ) : null}

      <div className="review-actions-row">
        {isServer && onSubmitAttempt ? (
          <button
            type="button"
            className="commit-submit-btn"
            disabled={busy || moves.length === 0}
            data-testid="sparring-submit"
            onClick={onSubmitAttempt}
          >
            {busy ? "Verifying…" : "Test continuation"}
          </button>
        ) : null}

        <button
          type="button"
          className="control-btn"
          disabled={busy || moves.length === 0}
          data-testid="sparring-undo"
          onClick={onUndoMove}
        >
          Undo ply
        </button>

        <button
          type="button"
          className="control-btn"
          disabled={busy || moves.length === 0}
          data-testid="sparring-reset"
          onClick={onResetToStart}
        >
          Reset line
        </button>

        {!isServer && onCloseSandbox ? (
          <button
            type="button"
            className="control-btn"
            data-testid="sparring-close-sandbox"
            onClick={onCloseSandbox}
          >
            Back to receipt
          </button>
        ) : null}

        {isServer && onLeave && view.actions.includes("LEAVE") ? (
          <button
            type="button"
            className="control-btn"
            disabled={busy}
            data-testid="sparring-leave"
            onClick={onLeave}
          >
            Leave
          </button>
        ) : null}
      </div>

      {isServer && onGiveUp ? (
        <HintLadder
          activeRung={3}
          busy={busy}
          canGeometric={
            canRequestGeometric && view.actions.includes("REQUEST_HINT")
          }
          canGiveUp={view.actions.includes("GIVE_UP")}
          {...(onRequestGeometric ? { onRequestGeometric } : {})}
          onConfirmGiveUp={onGiveUp}
        />
      ) : null}
    </section>
  );
}
