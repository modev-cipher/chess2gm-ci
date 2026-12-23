import { useState } from "react";
import type { BlindCheckView } from "@chess2gm/contracts";

export interface BlindCheckPanelProps {
  readonly view: BlindCheckView & { readonly stage: "BLIND_CHECK" };
  readonly busy?: boolean;
  readonly errorMessage?: string | null;
  readonly onConfirm: () => void;
  readonly onRevise: () => void;
  readonly onGiveUp: () => void;
  readonly onLeave: () => void;
}

export function BlindCheckPanel({
  view,
  busy = false,
  errorMessage = null,
  onConfirm,
  onRevise,
  onGiveUp,
  onLeave,
}: BlindCheckPanelProps) {
  const [confirmGiveUp, setConfirmGiveUp] = useState(false);

  const hasAction = (action: BlindCheckView["actions"][number]) =>
    view.actions.includes(action);

  return (
    <section
      className="review-card"
      aria-label="Post-commit blind check"
      data-testid="review-blind-check"
    >
      <div className="review-card-header">
        <h2>Blind check</h2>
        <span className="review-stage-badge">Attempt {view.attemptIndex}</span>
      </div>

      <p className="review-neutral-copy" data-testid="blind-check-prompt">
        Review your submitted analysis before evaluation. Confirm your committed
        line or reopen the tree for a single unassisted revision.
      </p>

      {errorMessage ? (
        <div className="session-inline-error" role="status">
          {errorMessage}
        </div>
      ) : null}

      <div className="review-actions-row">
        {hasAction("CONFIRM") ? (
          <button
            type="button"
            className="commit-submit-btn"
            disabled={busy}
            data-testid="blind-check-confirm"
            onClick={onConfirm}
          >
            Confirm analysis
          </button>
        ) : null}

        {hasAction("REVISE") ? (
          <button
            type="button"
            className="control-btn"
            disabled={busy}
            data-testid="blind-check-revise"
            onClick={onRevise}
          >
            Revise analysis
          </button>
        ) : null}

        {hasAction("LEAVE") ? (
          <button
            type="button"
            className="control-btn"
            disabled={busy}
            data-testid="blind-check-leave"
            onClick={onLeave}
          >
            Leave
          </button>
        ) : null}

        {hasAction("GIVE_UP") && !confirmGiveUp ? (
          <button
            type="button"
            className="control-btn review-danger-btn"
            disabled={busy}
            data-testid="blind-check-give-up"
            onClick={() => setConfirmGiveUp(true)}
          >
            Give up
          </button>
        ) : null}
      </div>

      {confirmGiveUp ? (
        <div
          className="review-confirm-dialog"
          role="alertdialog"
          aria-label="Confirm give up"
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
                setConfirmGiveUp(false);
                onGiveUp();
              }}
            >
              Confirm give up
            </button>
            <button
              type="button"
              className="control-btn"
              disabled={busy}
              data-testid="cancel-give-up"
              onClick={() => setConfirmGiveUp(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : null}
    </section>
  );
}
