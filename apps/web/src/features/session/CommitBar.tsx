import { useEffect, useRef, type KeyboardEvent } from "react";
import {
  PRE_COMMIT_REMINDER_TEXT,
  type CommitState,
  type DraftSyncState,
} from "./session.state";

export interface CommitBarProps {
  readonly committedNodeId: string | null;
  readonly committedMoveLabel: string | null;
  readonly draftSync: DraftSyncState;
  readonly commitState: CommitState;
  readonly elapsedMs: number;
  readonly unverdictedLeafCount?: number;
  readonly disabled?: boolean;
  readonly onCommitClick: () => void;
  readonly onConfirmReminder: () => void;
  readonly onCancelReminder: () => void;
  readonly onRetryCommit: () => void;
  readonly onSaveNow?: () => void;
}

function formatSyncLabel(draftSync: DraftSyncState): string {
  switch (draftSync.status) {
    case "SAVING":
      return "Saving draft…";
    case "SAVED":
      return `Draft saved (rev ${draftSync.revision})`;
    case "FORKED_CONFLICT":
      return `Draft saved as conflict branch (rev ${draftSync.revision})`;
    case "OFFLINE_LOCAL":
      return "Saved locally (offline — waiting to sync)";
    case "ERROR":
      if (draftSync.localStorageError !== null) {
        return `Not saved on this device (${draftSync.lastError ?? draftSync.localStorageError})`;
      }
      return `Draft saved locally (${draftSync.lastError ?? "sync error"})`;
    case "IDLE":
      if (draftSync.unsent) {
        return draftSync.localStorageError !== null
          ? "Unsaved changes (not stored on device)"
          : "Unsaved changes (local)";
      }
      return "Draft ready";
  }
}

function formatLocalStorageNotice(
  code: DraftSyncState["localStorageError"],
): string | null {
  if (code === "QUOTA_EXCEEDED") {
    return "Device storage is full — this draft is not saved on this device.";
  }
  if (code === "STORAGE_UNAVAILABLE") {
    return "Device storage is unavailable — this draft is not saved on this device.";
  }
  return null;
}

export function CommitBar({
  committedNodeId,
  committedMoveLabel,
  draftSync,
  commitState,
  elapsedMs,
  unverdictedLeafCount = 0,
  disabled = false,
  onCommitClick,
  onConfirmReminder,
  onCancelReminder,
  onRetryCommit,
  onSaveNow,
}: CommitBarProps) {
  const reminderConfirmRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (commitState.status === "REMINDER") {
      reminderConfirmRef.current?.focus();
    }
  }, [commitState.status]);

  const handleReminderKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape" && commitState.status === "REMINDER") {
      event.preventDefault();
      onCancelReminder();
    }
  };

  const isBusy =
    commitState.status === "VALIDATING" || commitState.status === "SUBMITTING";
  const isReceived = commitState.status === "RECEIVED";
  const commitDisabled =
    disabled || committedNodeId === null || isBusy || isReceived;

  const elapsedSeconds = Math.floor(elapsedMs / 1000);

  return (
    <section
      className="commit-bar-card"
      aria-label="Draft and submission"
      data-testid="commit-bar"
      onKeyDown={handleReminderKeyDown}
    >
      <div className="commit-bar-main">
        <div className="commit-bar-status">
          <span className="commit-sync-text" data-testid="draft-sync-status">
            {formatSyncLabel(draftSync)}
          </span>
          <span
            className="commit-elapsed commit-timer"
            data-testid="session-elapsed"
          >
            Active time: {elapsedSeconds}s
          </span>
          <span
            className="commit-candidate-summary"
            data-testid="commit-candidate-summary"
          >
            {committedMoveLabel
              ? `Committed candidate: ${committedMoveLabel}`
              : "No candidate committed yet"}
          </span>
        </div>

        <div className="commit-bar-actions">
          {onSaveNow ? (
            <button
              type="button"
              className="control-btn"
              disabled={disabled || draftSync.status === "SAVING"}
              onClick={onSaveNow}
              data-testid="draft-save-now"
            >
              Save draft
            </button>
          ) : null}

          <button
            type="button"
            className="commit-submit-btn"
            disabled={commitDisabled}
            onClick={onCommitClick}
            data-testid="commit-submit"
          >
            {isBusy
              ? "Submitting…"
              : isReceived
                ? "Received"
                : "Commit analysis"}
          </button>
        </div>
      </div>

      {(() => {
        const storageNotice = formatLocalStorageNotice(
          draftSync.localStorageError,
        );
        return storageNotice ? (
          <div
            className="commit-error-panel"
            role="alert"
            data-testid="local-storage-notice"
          >
            {storageNotice}
          </div>
        ) : null;
      })()}

      {commitState.status === "REMINDER" ? (
        <div
          className="commit-reminder-panel"
          role="alertdialog"
          aria-label="Pre-commit check"
          data-testid="pre-commit-reminder"
        >
          <p className="commit-reminder-text">{PRE_COMMIT_REMINDER_TEXT}</p>
          {unverdictedLeafCount > 0 ? (
            <p
              className="commit-reminder-note"
              data-testid="unverdicted-leaf-note"
            >
              {unverdictedLeafCount}{" "}
              {unverdictedLeafCount === 1
                ? "explored leaf line has"
                : "explored leaf lines have"}{" "}
              no declared verdict.
            </p>
          ) : null}
          <div className="commit-reminder-actions">
            <button
              ref={reminderConfirmRef}
              type="button"
              className="commit-submit-btn"
              data-testid="reminder-confirm"
              onClick={onConfirmReminder}
            >
              Commit anyway
            </button>
            <button
              type="button"
              className="control-btn"
              data-testid="reminder-cancel"
              onClick={onCancelReminder}
            >
              Keep analyzing
            </button>
          </div>
        </div>
      ) : null}

      {commitState.status === "RECEIVED" &&
      commitState.receivedResult &&
      "submissionId" in commitState.receivedResult ? (
        <div
          className="commit-received-panel"
          role="status"
          aria-live="polite"
          data-testid="commit-received"
        >
          <strong>Submission received.</strong>{" "}
          <span>
            Attempt {commitState.receivedResult.attemptIndex} queued (id{" "}
            <code>{commitState.receivedResult.submissionId}</code>).
          </span>
        </div>
      ) : null}

      {commitState.status === "STALE_CONFLICT" ? (
        <div
          className="commit-error-panel stale"
          role="status"
          aria-live="polite"
          data-testid="commit-stale-error"
        >
          {commitState.errorMessage}
        </div>
      ) : null}

      {commitState.status === "RETRYABLE_ERROR" ? (
        <div
          className="commit-error-panel retryable"
          role="status"
          aria-live="polite"
          data-testid="commit-retry-error"
        >
          <span>{commitState.errorMessage}</span>
          <button
            type="button"
            className="control-btn"
            data-testid="commit-retry"
            onClick={onRetryCommit}
          >
            Retry commit
          </button>
        </div>
      ) : null}

      {commitState.status === "ERROR" && commitState.errorMessage ? (
        <div
          className="commit-error-panel"
          role="status"
          aria-live="polite"
          data-testid="commit-error"
        >
          {commitState.errorMessage}
        </div>
      ) : null}
    </section>
  );
}
