import type { OperationalView } from "@chess2gm/contracts";
import { Button } from "../../components/Button";
import { Lights } from "../../components/Lights";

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
    <div className="sb-check" role="status" data-stage={view.stage}>
      <Lights still={isError} className="sb-check-lw" />
      <p>
        {isError
          ? "Try the check again, or end this position."
          : "Feedback opens as soon as the check is done."}
      </p>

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
