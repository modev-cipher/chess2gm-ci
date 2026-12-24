import { LinkButton } from "./Button";
import { buildAppHref } from "../lib/router";
import type { SessionState } from "../api/schemas";

export function ErrorState({
  title,
  message,
  onRetry,
  actionLabel = "Retry",
}: {
  title: string;
  message: string;
  onRetry?: (() => void) | undefined;
  actionLabel?: string | undefined;
}) {
  return (
    <div className="state-box" role="alert">
      <h2>{title}</h2>
      <p>{message}</p>
      {onRetry ? (
        <button type="button" className="b pri" onClick={onRetry}>
          {actionLabel}
        </button>
      ) : null}
    </div>
  );
}

export function NotFoundScreen({
  search,
  session,
}: {
  search: string;
  session: SessionState;
}) {
  const homePath = session.kind === "SIGNED_OUT" ? "/" : "/today";
  const homeLabel =
    session.kind === "SIGNED_OUT" ? "Back to home" : "Back to Today";
  return (
    <div className="scr">
      <main className="session-ph">
        <h1>Page not found</h1>
        <p className="muted">That route does not exist yet.</p>
        <div className="row-actions">
          <LinkButton variant="primary" href={buildAppHref(homePath, search)}>
            {homeLabel}
          </LinkButton>
          <LinkButton variant="quiet" href={buildAppHref("/drills", search)}>
            Go to Drills
          </LinkButton>
        </div>
      </main>
    </div>
  );
}
