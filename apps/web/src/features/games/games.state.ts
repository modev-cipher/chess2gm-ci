import type {
  GameListItem,
  GamePlatform,
  ImportCounts,
  ImportPlatform,
  ImportState,
  TimeControlClass,
} from "@chess2gm/contracts";

export const LINKED_HANDLES_PREF_KEYS = {
  chessCom: "linkedHandle.chessCom",
  lichess: "linkedHandle.lichess",
} as const;

export const GAME_PLATFORM_LABELS: Readonly<Record<GamePlatform, string>> = {
  CHESS_COM: "Chess.com",
  LICHESS: "Lichess",
  CURATED: "Curated",
};

export const IMPORT_PLATFORM_LABELS: Readonly<Record<ImportPlatform, string>> =
  {
    CHESS_COM: "Chess.com",
    LICHESS: "Lichess",
  };

export const TIME_CONTROL_LABELS: Readonly<Record<TimeControlClass, string>> = {
  BULLET: "Bullet",
  BLITZ: "Blitz",
  RAPID: "Rapid",
  CLASSICAL: "Classical",
  UNKNOWN: "Unknown",
};

export interface GamesFilterOptions {
  readonly excludeBulletAndAborts: boolean;
}

export const SHORT_ABORT_MAX_PLIES = 20;

export function filterGamesList<
  T extends {
    readonly timeControlClass: string;
    readonly pliesDone: number;
    readonly totalPlies?: number | undefined;
    readonly analysisState?: string | undefined;
  },
>(games: readonly T[], options: GamesFilterOptions): readonly T[] {
  if (!options.excludeBulletAndAborts) {
    return games;
  }
  return games.filter((game) => {
    if (game.timeControlClass.toUpperCase() === "BULLET") {
      return false;
    }
    if (typeof game.totalPlies === "number") {
      if (game.totalPlies < SHORT_ABORT_MAX_PLIES) {
        return false;
      }
      return true;
    }
    if (
      game.analysisState === "COMPLETE" &&
      game.pliesDone > 0 &&
      game.pliesDone < SHORT_ABORT_MAX_PLIES
    ) {
      return false;
    }
    return true;
  });
}

export type SyncHealthStatusKey =
  "QUEUED" | "RUNNING" | "RATE_LIMITED" | "COMPLETE" | "FAILED" | "CANCELLED";

export interface SyncHealthJobLike {
  readonly state: ImportState | "RATE_LIMITED" | "CANCELED" | string;
  readonly errorCode?: string | null;
  readonly counts?: ImportCounts | null;
}

export interface SyncHealthStatusDisplay {
  readonly statusKey: SyncHealthStatusKey;
  readonly icon: string;
  readonly label: string;
  readonly detail: string | null;
  readonly isFailure: boolean;
  readonly isWaiting: boolean;
}

export function formatSyncHealthStatus(
  job: SyncHealthJobLike,
): SyncHealthStatusDisplay {
  if (job.errorCode === "RATE_LIMITED" || job.state === "RATE_LIMITED") {
    return {
      statusKey: "RATE_LIMITED",
      icon: "◷",
      label: "Waiting on provider rate limit",
      detail:
        "Provider cooldown active. Sync remains queued and will resume automatically.",
      isFailure: false,
      isWaiting: true,
    };
  }

  switch (job.state) {
    case "QUEUED":
      return {
        statusKey: "QUEUED",
        icon: "◌",
        label: "Queued for sync",
        detail: "Waiting for an import worker slot.",
        isFailure: false,
        isWaiting: true,
      };
    case "RUNNING":
      return {
        statusKey: "RUNNING",
        icon: "↻",
        label: "Syncing games",
        detail: null,
        isFailure: false,
        isWaiting: false,
      };
    case "COMPLETE":
      return {
        statusKey: "COMPLETE",
        icon: "✓",
        label: "Sync complete",
        detail: null,
        isFailure: false,
        isWaiting: false,
      };
    case "CANCELLED":
    case "CANCELED":
      return {
        statusKey: "CANCELLED",
        icon: "⊘",
        label: "Sync canceled",
        detail: "Import canceled. Games already stored remain in your library.",
        isFailure: false,
        isWaiting: false,
      };
    case "FAILED":
      return {
        statusKey: "FAILED",
        icon: "!",
        label:
          job.errorCode === "UNKNOWN_HANDLE"
            ? "Sync failed — username not found"
            : "Sync failed",
        detail: job.errorCode
          ? `Provider reported ${job.errorCode}. Verify the username and retry.`
          : "Verify the username and retry.",
        isFailure: true,
        isWaiting: false,
      };
    default:
      return {
        statusKey: "QUEUED",
        icon: "◌",
        label: "Waiting on sync status",
        detail: null,
        isFailure: false,
        isWaiting: true,
      };
  }
}

export interface ImportCountsSummary {
  readonly importedCount: number;
  readonly skippedUnsupportedCount: number;
  readonly fetchedCount: number;
  readonly duplicateCount: number;
  readonly refusedCount: number;
}

export function summarizeImportCounts(
  counts: ImportCounts | null | undefined,
): ImportCountsSummary {
  if (!counts) {
    return {
      importedCount: 0,
      skippedUnsupportedCount: 0,
      fetchedCount: 0,
      duplicateCount: 0,
      refusedCount: 0,
    };
  }
  return {
    importedCount: counts.stored,
    skippedUnsupportedCount: counts.unsupported,
    fetchedCount: counts.fetched,
    duplicateCount: counts.duplicates,
    refusedCount: counts.refused,
  };
}

export function formatShortTimestamp(iso: string | null | undefined): string {
  if (!iso) return "Not synced yet";
  const parsed = Date.parse(iso);
  if (Number.isNaN(parsed)) return iso;
  return new Date(parsed).toLocaleString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function getLatestSyncedTimestamp(
  games: readonly Pick<GameListItem, "playedAt">[],
  lastCompletedAt?: string | null,
): string | null {
  let bestIso: string | null = lastCompletedAt ?? null;
  let bestMs = bestIso ? Date.parse(bestIso) : Number.NEGATIVE_INFINITY;
  if (Number.isNaN(bestMs)) bestMs = Number.NEGATIVE_INFINITY;

  for (const game of games) {
    if (!game.playedAt) continue;
    const ms = Date.parse(game.playedAt);
    if (!Number.isNaN(ms) && ms > bestMs) {
      bestMs = ms;
      bestIso = game.playedAt;
    }
  }
  return bestIso;
}

export function formatAnalysisStateLabel(analysisState: string): string {
  switch (analysisState) {
    case "COMPLETE":
      return "Analyzed";
    case "QUEUED":
    case "RUNNING":
      return "Analyzing…";
    case "WAITING_FOR_BUDGET":
      return "Waiting for daily budget";
    case "PARTIAL":
      return "Partially analyzed";
    case "CANCELLED":
      return "Cancelled";
    case "FAILED":
      return "Analysis failed";
    case "NOT_QUEUED":
    default:
      return "Not analyzed";
  }
}
