import type { OperationalView } from "@chess2gm/contracts";
import { Button } from "../../components/Button";

export function AuditStatusCard({
  view,
  busy,
  onCancelJob,
  onRecover,
  onGiveUp,
  onLeave,
}: {
  view: OperationalView & { stage: "AUDITING" | "RECOVERABLE_ERROR" };
  busy: boolean;
  onCancelJob: (jobId: string) => void;
  onRecover: (submissionId: string) => void;
  onGiveUp: () => void;
  onLeave: () => void;
}) {
  const isError = view.stage === "RECOVERABLE_ERROR";

  return (
    <div className="sb-coachcard" role="status">
      <div className="voice">
        {isError ? "Audit interrupted" : "Checking your analysis"}
      </div>
      <h2 className="sb-h3">
        {isError
          ? "The engine check did not finish"
          : `Checking Attempt ${view.attemptIndex ?? 1}…`}
      </h2>
      <p>
        {isError
          ? "Your submitted analysis is saved safely. Retry the check or end this position."
          : "Your first submission is locked and preserved. Feedback will open once the check finishes."}
      </p>

      {!isError ? (
        <div className="wb-progress-bar" aria-hidden="true">
          <span className="wb-progress-ind" />
        </div>
      ) : null}

      <div className="row-actions">
        {isError && view.latestSubmissionId ? (
          <Button
            variant="primary"
            size="sm"
            disabled={busy}
            onClick={() => onRecover(view.latestSubmissionId!)}
          >
            Retry check
          </Button>
        ) : null}
        {!isError && view.jobId ? (
          <Button
            size="sm"
            disabled={busy}
            onClick={() => onCancelJob(view.jobId!)}
          >
            Cancel check
          </Button>
        ) : null}
        {view.actions.includes("GIVE_UP") ? (
          <Button variant="quiet" size="sm" disabled={busy} onClick={onGiveUp}>
            Show solution
          </Button>
        ) : null}
        <Button variant="quiet" size="sm" disabled={busy} onClick={onLeave}>
          Save and exit
        </Button>
      </div>
    </div>
  );
}
