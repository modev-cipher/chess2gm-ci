import type {
  AllocationReasonCode,
  ConsistencyWeekView,
  HomeDueReviewItem,
  HomeView,
  PlanView,
} from "@chess2gm/contracts";

export const DEFAULT_DAILY_REVIEW_CAP = 12;
export const DAILY_REVIEW_CAP_OPTIONS = [6, 12, 20, 30] as const;
export const BENCHMARK_OFFER_DECLINED_KEY = "benchmarkOfferDeclined";

export const SKILL_ORDER = [
  "TACTICS",
  "CALCULATION",
  "POSITIONAL",
  "STRATEGY",
  "ENDGAME",
  "OPENING",
] as const;

export const DEPTH_ORDER = ["FLUENCY", "DECISION", "DEEP_ANALYSIS"] as const;

export const SKILL_LABELS: Readonly<Record<string, string>> = {
  TACTICS: "Tactics",
  CALCULATION: "Calculation",
  POSITIONAL: "Positional",
  STRATEGY: "Strategy",
  ENDGAME: "Endgame",
  OPENING: "Opening",
};

export const DEPTH_LABELS: Readonly<Record<string, string>> = {
  FLUENCY: "Fluency",
  DECISION: "Decision",
  DEEP_ANALYSIS: "Deep Analysis",
};

export const REASON_CODE_PROSE: Readonly<Record<AllocationReasonCode, string>> =
  {
    DEFAULT_SHARE: "baseline curriculum share",
    DEMONSTRATED_NEED: "recent first-exposure error rate",
    DUE_REVIEW: "due spaced-repetition items",
    GOAL: "active training goal weighting",
    COVERAGE: "periodic breadth coverage",
    PLAYER_OVERRIDE: "manual focus override",
    NO_CONTENT: "no unseen items available; share redistributed",
  };

export function resolveDailyReviewCap(raw: unknown): number {
  if (typeof raw === "number" && Number.isInteger(raw) && raw >= 1) {
    return raw;
  }
  return DEFAULT_DAILY_REVIEW_CAP;
}

export interface DailyReviewCapResult<T> {
  readonly activeDue: readonly T[];
  readonly overflowCount: number;
}

export function applyDailyReviewCap<T>(
  dueItems: readonly T[],
  dailyCap: number = DEFAULT_DAILY_REVIEW_CAP,
): DailyReviewCapResult<T> {
  const safeCap = Number.isFinite(dailyCap)
    ? Math.max(0, Math.trunc(dailyCap))
    : DEFAULT_DAILY_REVIEW_CAP;
  const activeDue = dueItems.slice(0, safeCap);
  const overflowCount = Math.max(0, dueItems.length - activeDue.length);
  return { activeDue, overflowCount };
}

export interface RollingConsistencyRatio {
  readonly activeDays: number;
  readonly windowDays: number;
  readonly label: string;
}

export function computeRollingConsistencyRatio(
  recentWeeks: readonly ConsistencyWeekView[],
): RollingConsistencyRatio {
  const windowDays = 14;
  if (recentWeeks.length === 0) {
    return { activeDays: 0, windowDays, label: `0/${windowDays}d` };
  }
  const sorted = [...recentWeeks].sort((a, b) =>
    b.weekStart.localeCompare(a.weekStart),
  );
  const lastTwo = sorted.slice(0, 2);
  let total = 0;
  for (const week of lastTwo) {
    const clamped = Number.isFinite(week.activeDays)
      ? Math.max(0, Math.min(7, Math.trunc(week.activeDays)))
      : 0;
    total += clamped;
  }
  const activeDays = Math.min(windowDays, total);
  return {
    activeDays,
    windowDays,
    label: `${activeDays}/${windowDays}d`,
  };
}

export function shouldShowBenchmarkOffer(
  home:
    | Pick<HomeView, "calibrationCompleted" | "hasBenchmarkBaseline">
    | null
    | undefined,
  declined: boolean,
): boolean {
  if (!home) return false;
  return home.calibrationCompleted && !home.hasBenchmarkBaseline && !declined;
}

export function formatReasonCodesProse(
  codes: readonly AllocationReasonCode[],
): string {
  if (codes.length === 0) {
    return "standard session balance";
  }
  const unique = Array.from(new Set(codes));
  return unique
    .map((code) => REASON_CODE_PROSE[code] ?? "standard balance")
    .join("; ");
}

export interface PlanReasonEntry {
  readonly key: string;
  readonly label: string;
  readonly sharePct: number;
  readonly prose: string;
}

export function buildPlanReasonEntries(plan: PlanView): {
  readonly skillEntries: readonly PlanReasonEntry[];
  readonly depthEntries: readonly PlanReasonEntry[];
  readonly overrideSummary: string | null;
} {
  const skillEntries: PlanReasonEntry[] = Object.entries(
    plan.allocation.skillShares,
  )
    .filter(([, weighted]) => weighted.share > 0)
    .sort((a, b) => b[1].share - a[1].share)
    .map(([skill, weighted]) => {
      const codes = plan.reasons.skills[skill] ?? weighted.reasons;
      return {
        key: skill,
        label: SKILL_LABELS[skill] ?? skill,
        sharePct: Math.round(weighted.share * 100),
        prose: formatReasonCodesProse(codes),
      };
    });

  const depthEntries: PlanReasonEntry[] = Object.entries(
    plan.allocation.depthShares,
  )
    .filter(([, weighted]) => weighted.share > 0)
    .sort((a, b) => b[1].share - a[1].share)
    .map(([depth, weighted]) => {
      const codes = plan.reasons.depths[depth] ?? weighted.reasons;
      return {
        key: depth,
        label: DEPTH_LABELS[depth] ?? depth,
        sharePct: Math.round(weighted.share * 100),
        prose: formatReasonCodesProse(codes),
      };
    });

  let overrideSummary: string | null = null;
  if (plan.reasons.override) {
    const parts: string[] = [];
    if (
      plan.reasons.override.skills &&
      plan.reasons.override.skills.length > 0
    ) {
      parts.push(
        `Skills: ${plan.reasons.override.skills.map((s) => SKILL_LABELS[s] ?? s).join(", ")}`,
      );
    }
    if (
      plan.reasons.override.depths &&
      plan.reasons.override.depths.length > 0
    ) {
      parts.push(
        `Depths: ${plan.reasons.override.depths.map((d) => DEPTH_LABELS[d] ?? d).join(", ")}`,
      );
    }
    if (plan.reasons.override.difficultyBand !== null) {
      parts.push(`Band ${plan.reasons.override.difficultyBand}`);
    }
    overrideSummary =
      parts.length > 0
        ? `Active override — ${parts.join(" · ")}.`
        : "Manual override applied to this plan.";
  }

  return { skillEntries, depthEntries, overrideSummary };
}

export function formatReviewScheduleKind(
  kind: HomeDueReviewItem["kind"],
): string {
  switch (kind) {
    case "RETENTION":
      return "Retention";
    case "TRANSFER":
      return "Transfer";
    case "MAINTENANCE":
      return "Maintenance";
  }
}

export const HOME_PLAN_CACHE_PREFIX = "c2gm.home.plan.v1:";

export function clearCachedHomePlan(): void {
  if (typeof sessionStorage === "undefined") return;
  try {
    const keys: string[] = [];
    for (let i = 0; i < sessionStorage.length; i++) {
      const key = sessionStorage.key(i);
      if (key && key.startsWith(HOME_PLAN_CACHE_PREFIX)) {
        keys.push(key);
      }
    }
    for (const key of keys) {
      sessionStorage.removeItem(key);
    }
  } catch {
    // Ignore storage access errors in private mode.
  }
}
