import type {
  ImportCounts,
  ImportPlatform,
  ImportState,
} from "@chess2gm/contracts";
import {
  IMPORT_PLATFORM_LABELS,
  formatShortTimestamp,
  formatSyncHealthStatus,
  summarizeImportCounts,
} from "./games.state";

export interface ActiveSyncJob {
  readonly importId: string;
  readonly platform: ImportPlatform;
  readonly username: string;
  readonly state: ImportState;
  readonly counts: ImportCounts;
  readonly errorCode: string | null;
}

export interface SyncHealthPanelProps {
  readonly lastSyncedAt: string | null;
  readonly isExplicitSyncTimestamp?: boolean;
  readonly activeJob: ActiveSyncJob | null;
  readonly resyncTarget: {
    readonly platform: ImportPlatform;
    readonly username: string;
  } | null;
  readonly busy: boolean;
  readonly errorMessage: string | null;
  readonly onCancel: (importId: string) => void;
  readonly onForceResync: (platform: ImportPlatform, username: string) => void;
}

export function SyncHealthPanel({
  lastSyncedAt,
  isExplicitSyncTimestamp = true,
  activeJob,
  resyncTarget,
  busy,
  errorMessage,
  onCancel,
  onForceResync,
}: SyncHealthPanelProps) {
  const status = activeJob ? formatSyncHealthStatus(activeJob) : null;
  const counts = activeJob ? summarizeImportCounts(activeJob.counts) : null;
  const canCancel =
    activeJob !== null &&
    (activeJob.state === "QUEUED" || activeJob.state === "RUNNING");

  const effectiveResync = activeJob
    ? { platform: activeJob.platform, username: activeJob.username }
    : resyncTarget;

  return (
    <section
      className="games-card sync-health-panel"
      aria-labelledby="sync-health-heading"
      data-testid="sync-health-panel"
    >
      <div className="games-card-header">
        <div>
          <h2 id="sync-health-heading">Sync health</h2>
          <p className="games-meta-line">
            {isExplicitSyncTimestamp || !lastSyncedAt
              ? "Last Synced: "
              : "Latest game: "}
            <strong className="tabular-nums" data-testid="sync-last-synced">
              {formatShortTimestamp(lastSyncedAt)}
            </strong>
          </p>
        </div>

        <div className="sync-health-actions">
          {status ? (
            <span
              className="sync-status-pill tabular-nums"
              data-sync-state={status.statusKey}
              data-testid="sync-health-status"
            >
              <span aria-hidden="true">{status.icon}</span>{" "}
              <span>{status.label}</span>
            </span>
          ) : (
            <span
              className="sync-status-pill tabular-nums"
              data-sync-state="IDLE"
              data-testid="sync-health-status"
            >
              <span aria-hidden="true">○</span> <span>Idle</span>
            </span>
          )}

          {canCancel ? (
            <button
              type="button"
              className="control-btn"
              disabled={busy}
              data-testid="sync-cancel-btn"
              onClick={() => onCancel(activeJob.importId)}
            >
              Cancel
            </button>
          ) : null}

          <button
            type="button"
            className="control-btn"
            disabled={busy || !effectiveResync || canCancel}
            data-testid="sync-force-resync-btn"
            onClick={() => {
              if (effectiveResync) {
                onForceResync(
                  effectiveResync.platform,
                  effectiveResync.username,
                );
              }
            }}
          >
            Force Resync
          </button>
        </div>
      </div>

      {activeJob && counts ? (
        <div
          className="sync-counts-row tabular-nums"
          data-testid="sync-health-counts"
        >
          <span>
            Source:{" "}
            <strong>
              {IMPORT_PLATFORM_LABELS[activeJob.platform]} ·{" "}
              {activeJob.username}
            </strong>
          </span>
          <span>
            State: <strong>{activeJob.state}</strong>
          </span>
          <span>
            Imported:{" "}
            <strong data-testid="sync-imported-count">
              {counts.importedCount}
            </strong>
          </span>
          <span>
            Skipped unsupported:{" "}
            <strong data-testid="sync-skipped-count">
              {counts.skippedUnsupportedCount}
            </strong>
          </span>
          <span>
            Duplicates: <strong>{counts.duplicateCount}</strong>
          </span>
          <span>
            Fetched: <strong>{counts.fetchedCount}</strong>
          </span>
          {counts.refusedCount > 0 ? (
            <span>
              Refused: <strong>{counts.refusedCount}</strong>
            </span>
          ) : null}
        </div>
      ) : (
        <p className="games-meta-line">
          {effectiveResync
            ? `Linked handle ready: ${IMPORT_PLATFORM_LABELS[effectiveResync.platform]} (${effectiveResync.username}). Use Force Resync to pull new games.`
            : "Link a Chess.com or Lichess username above to start importing games."}
        </p>
      )}

      {status && !status.isFailure && status.detail ? (
        <div
          className="sync-notice-banner"
          role="status"
          data-testid="sync-health-notice"
        >
          {status.detail}
        </div>
      ) : null}

      {(status && status.isFailure) || errorMessage ? (
        <div
          className="session-inline-error"
          role="status"
          data-testid="sync-health-error"
        >
          {errorMessage ?? status?.detail ?? "Sync error."}
        </div>
      ) : null}
    </section>
  );
}
