import { useState } from "react";
import { HoldToRevealButton } from "./HoldToRevealButton";

export interface HintLadderProps {
  readonly activeRung: 0 | 1 | 2 | 3 | 4;
  readonly busy?: boolean;
  readonly errorMessage?: string | null;
  readonly canPinpoint?: boolean;
  readonly canGeometric?: boolean;
  readonly canSparring?: boolean;
  readonly canGiveUp?: boolean;
  readonly onRequestPinpoint?: () => void;
  readonly onRequestGeometric?: () => void;
  readonly onStartSparring?: () => void;
  readonly onConfirmGiveUp: () => void;
}

const RUNGS = [
  { rung: 1, label: "Pinpoint Divergence" },
  { rung: 2, label: "Geometric Nudge" },
  { rung: 3, label: "Test My Idea (Sparring)" },
  { rung: 4, label: "Reveal Solution" },
] as const;

export function HintLadder({
  activeRung,
  busy = false,
  errorMessage = null,
  canPinpoint = false,
  canGeometric = false,
  canSparring = false,
  canGiveUp = true,
  onRequestPinpoint,
  onRequestGeometric,
  onStartSparring,
  onConfirmGiveUp,
}: HintLadderProps) {
  const [confirmGiveUpOpen, setConfirmGiveUpOpen] = useState(false);

  return (
    <div
      className="hint-ladder"
      data-testid="hint-ladder"
      data-rung={activeRung}
    >
      <div className="hint-ladder-header">
        <span className="hint-ladder-title">Assistance ladder</span>
        <div
          className="hint-ladder-pips"
          aria-label={`Assistance rung ${activeRung} of 4`}
        >
          {RUNGS.map((item) => {
            const filled = activeRung >= item.rung;
            return (
              <span
                key={item.rung}
                className={`hint-pip${filled ? " is-filled" : ""}`}
                title={item.label}
                aria-hidden="true"
                data-pip={item.rung}
                data-filled={filled ? "true" : "false"}
              >
                {filled ? "●" : "○"}
              </span>
            );
          })}
        </div>
      </div>

      {errorMessage ? (
        <div
          className="session-inline-error"
          role="status"
          data-testid="hint-ladder-error"
        >
          {errorMessage}
        </div>
      ) : null}

      <div className="hint-ladder-actions">
        {canPinpoint && onRequestPinpoint ? (
          <HoldToRevealButton
            label="Hold for Pinpoint"
            disabled={busy}
            testId="hint-pinpoint-btn"
            onTrigger={onRequestPinpoint}
          />
        ) : null}

        {canGeometric && onRequestGeometric ? (
          <HoldToRevealButton
            label="Hold for Geometric Nudge"
            disabled={busy}
            testId="hint-geometric-btn"
            onTrigger={onRequestGeometric}
          />
        ) : null}

        {canSparring && onStartSparring ? (
          <HoldToRevealButton
            label="Test My Idea (Sparring)"
            disabled={busy}
            testId="hint-sparring-btn"
            onTrigger={onStartSparring}
          />
        ) : null}

        {canGiveUp && !confirmGiveUpOpen ? (
          <button
            type="button"
            className="control-btn review-danger-btn"
            disabled={busy}
            data-testid="hint-give-up-btn"
            onClick={() => setConfirmGiveUpOpen(true)}
          >
            Reveal Solution
          </button>
        ) : null}
      </div>

      {confirmGiveUpOpen ? (
        <div
          className="review-confirm-dialog"
          role="alertdialog"
          aria-label="Confirm reveal solution"
          data-testid="give-up-confirm-dialog"
        >
          <p className="review-confirm-copy">
            Reveal the verified solution and close this run as given up?
          </p>
          <div className="review-confirm-actions">
            <button
              type="button"
              className="control-btn review-danger-btn"
              disabled={busy}
              data-testid="confirm-give-up"
              onClick={() => {
                setConfirmGiveUpOpen(false);
                onConfirmGiveUp();
              }}
            >
              Confirm reveal
            </button>
            <button
              type="button"
              className="control-btn"
              disabled={busy}
              data-testid="cancel-give-up"
              onClick={() => setConfirmGiveUpOpen(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : null}
    </div>
  );
}
