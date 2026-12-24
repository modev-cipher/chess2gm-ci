import type {
  ExerciseDrill,
  OutcomeLevel,
  PracticeSessionKind,
  ResolutionOutcome,
} from "@chess2gm/contracts";

export type OutcomeTone = "up" | "coach" | "down" | "neutral";

export const DRILL_LABELS: Readonly<Record<ExerciseDrill, string>> = {
  MIXED: "Mixed analysis",
  NEXT_MOVE: "Next move",
  FIND_THE_WIN: "Find the win",
  QUESTION: "Judgment question",
  RESOURCE_HUNT: "Resource hunt",
  CLEAN_CONVERSION: "Clean conversion",
  CHECKPOINT_369: "Checkpoint 3-6-9",
  TIMED_MIXED_BLOCK: "Timed mixed block",
  ASSISTED_EVAL_BAR: "Evaluation bar",
  PLAY_OUT: "Play out",
};

export const OUTCOME_LABELS: Readonly<Record<ResolutionOutcome, string>> = {
  INITIAL_SUCCESS: "Sound on the first try",
  INITIAL_ASSISTED_SUCCESS: "Sound with help",
  UNASSISTED_CORRECTION: "Corrected without help",
  ASSISTED_CORRECTION: "Corrected with help",
  GIVEN_UP: "Solution shown",
  CLOSED_WITHOUT_CORRECTION: "Closed for review",
  CLOSED_NOT_ASSESSED: "Recorded",
  ABANDONED: "Abandoned",
};

/** For a queue entry kept in the browser, where the outcome is plain text. */
export function outcomeWords(outcome: string | undefined): string | undefined {
  return outcome !== undefined && Object.hasOwn(OUTCOME_LABELS, outcome)
    ? OUTCOME_LABELS[outcome as ResolutionOutcome]
    : undefined;
}

export function isFirstTry(outcome: string | undefined): boolean {
  return (
    outcome === "INITIAL_SUCCESS" || outcome === "INITIAL_ASSISTED_SUCCESS"
  );
}

export const LEVEL_LABELS: Readonly<Record<OutcomeLevel, string>> = {
  FULL: "Full",
  PARTIAL: "Partial",
  NOT_YET: "Not yet",
  NOT_ASSESSED: "Not assessed",
};

export const SESSION_KIND_LABELS: Readonly<
  Record<PracticeSessionKind, string>
> = {
  DAILY: "Daily workbench",
  CALIBRATION: "Calibration",
  AD_HOC_GROUP: "Practice group",
};

export function classifyOutcomeTone(outcome: ResolutionOutcome): OutcomeTone {
  switch (outcome) {
    case "INITIAL_SUCCESS":
    case "INITIAL_ASSISTED_SUCCESS":
      return "up";
    case "UNASSISTED_CORRECTION":
    case "ASSISTED_CORRECTION":
      return "coach";
    case "GIVEN_UP":
    case "CLOSED_WITHOUT_CORRECTION":
    case "ABANDONED":
      return "down";
    case "CLOSED_NOT_ASSESSED":
      return "neutral";
  }
}

export type ArchiveView = "all" | "first" | "corrected" | "shown";

const VIEW_OF_TONE: Readonly<Record<OutcomeTone, ArchiveView>> = {
  up: "first",
  coach: "corrected",
  down: "shown",
  neutral: "all",
};

export function isInView(
  outcome: ResolutionOutcome,
  view: ArchiveView,
): boolean {
  return view === "all" || VIEW_OF_TONE[classifyOutcomeTone(outcome)] === view;
}

/** The local day a position was finished, as short as it can be said. */
export function dayLabel(iso: string, now: Date = new Date()): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (date.toDateString() === now.toDateString()) return "Today";
  if (date.toDateString() === yesterday.toDateString()) return "Yesterday";
  return date.toLocaleDateString("en-GB", {
    day: "numeric",
    month: "short",
    ...(date.getFullYear() === now.getFullYear() ? {} : { year: "numeric" }),
  });
}

export function formatIsoTimestamp(iso: string): string {
  const parsed = Date.parse(iso);
  if (Number.isNaN(parsed)) return iso;
  const date = new Date(parsed);
  const thisYear = date.getFullYear() === new Date().getFullYear();
  return date.toLocaleString("en-GB", {
    ...(thisYear ? {} : { year: "numeric" }),
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export type SyncHealthTone = "active" | "analyzing" | "warn" | "ready";

export interface SyncHealthInput {
  readonly importState: string | null;
  readonly importFetched: number;
  readonly importMax: number;
  readonly analyzingCount: number;
  readonly latestGamePlayedAt: string | null;
  readonly dailyImportsUsed: number | null;
  readonly dailyImportsLimit: number | null;
  readonly primaryAccount: {
    readonly platform: "LICHESS" | "CHESS_COM";
    readonly handle: string;
  } | null;
}

export interface SyncHealthSummary {
  readonly tone: SyncHealthTone;
  readonly statusLabel: string;
  readonly lastSyncedLabel: string;
  readonly budgetLabel: string | null;
  readonly quotaExhausted: boolean;
  readonly canResync: boolean;
}

export function summarizeSyncHealth(input: SyncHealthInput): SyncHealthSummary {
  const quotaExhausted =
    input.dailyImportsLimit !== null &&
    input.dailyImportsLimit > 0 &&
    input.dailyImportsUsed !== null &&
    input.dailyImportsUsed >= input.dailyImportsLimit;

  const budgetLabel =
    input.dailyImportsLimit !== null && input.dailyImportsUsed !== null
      ? `${input.dailyImportsUsed} of ${input.dailyImportsLimit} imports today`
      : null;

  const lastSyncedLabel = input.latestGamePlayedAt
    ? `Latest game ${formatIsoTimestamp(input.latestGamePlayedAt)}`
    : "No recent game date";

  const isImporting =
    input.importState === "QUEUED" || input.importState === "RUNNING";

  if (isImporting) {
    return {
      tone: "active",
      statusLabel: `Syncing, ${input.importFetched} of up to ${input.importMax}`,
      lastSyncedLabel,
      budgetLabel,
      quotaExhausted,
      canResync: false,
    };
  }

  if (input.importState === "FAILED") {
    return {
      tone: "warn",
      statusLabel: "Last import interrupted",
      lastSyncedLabel,
      budgetLabel,
      quotaExhausted,
      canResync: input.primaryAccount !== null && !quotaExhausted,
    };
  }

  if (input.analyzingCount > 0) {
    return {
      tone: "analyzing",
      statusLabel:
        input.analyzingCount === 1
          ? "Analyzing 1 game"
          : `Analyzing ${input.analyzingCount} games`,
      lastSyncedLabel,
      budgetLabel,
      quotaExhausted,
      canResync: input.primaryAccount !== null && !quotaExhausted,
    };
  }

  if (quotaExhausted) {
    return {
      tone: "warn",
      statusLabel: "Daily sync limit reached",
      lastSyncedLabel,
      budgetLabel,
      quotaExhausted,
      canResync: false,
    };
  }

  return {
    tone: "ready",
    statusLabel: "Up to date",
    lastSyncedLabel,
    budgetLabel,
    quotaExhausted,
    canResync: input.primaryAccount !== null,
  };
}
