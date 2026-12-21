import type { SelfCheckView } from "@chess2gm/contracts";
import { HintLadder } from "./HintLadder";

export interface SelfCheckPanelProps {
  readonly view: SelfCheckView & { readonly stage: "SELF_CHECK" };
  readonly busy?: boolean;
  readonly errorMessage?: string | null;
  readonly onEditRetry: () => void;
  readonly onRequestPinpoint: () => void;
  readonly onGiveUp: () => void;
  readonly onLeave: () => void;
}

export function SelfCheckPanel({
  view,
  busy = false,
  errorMessage = null,
  onEditRetry,
  onRequestPinpoint,
  onGiveUp,
  onLeave,
}: SelfCheckPanelProps) {
  const hasAction = (action: SelfCheckView["actions"][number]) =>
    view.actions.includes(action);

  const promptCopy =
    view.prompt === "TRY_AGAIN_OR_REQUEST_HELP"
      ? "Your revision still contains an unresolved issue. Edit the tree to try again, or step the hint ladder."
      : "An issue was detected in your analysis. Recheck your lines unassisted before requesting a pinpoint.";

  return (
    <section
      className="review-card"
      aria-label="Unassisted self-check"
      data-testid="review-self-check"
    >
      <div className="review-card-header">
        <h2>Self-check</h2>
        <span className="review-stage-badge">Attempt {view.attemptIndex}</span>
      </div>

      <p className="review-neutral-copy" data-testid="self-check-prompt">
        {promptCopy}
      </p>

      <div className="review-actions-row">
        {hasAction("EDIT") || hasAction("RETRY") ? (
          <button
            type="button"
            className="commit-submit-btn"
            disabled={busy}
            data-testid="self-check-edit"
            onClick={onEditRetry}
          >
            Edit &amp; retry
          </button>
        ) : null}

        {hasAction("LEAVE") ? (
          <button
            type="button"
            className="control-btn"
            disabled={busy}
            data-testid="self-check-leave"
            onClick={onLeave}
          >
            Leave
          </button>
        ) : null}
      </div>

      <HintLadder
        activeRung={0}
        busy={busy}
        errorMessage={errorMessage}
        canPinpoint={hasAction("REQUEST_HELP")}
        canGiveUp={hasAction("GIVE_UP")}
        onRequestPinpoint={onRequestPinpoint}
        onConfirmGiveUp={onGiveUp}
      />
    </section>
  );
}
