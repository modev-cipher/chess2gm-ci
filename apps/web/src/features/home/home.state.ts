import type {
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

export function describePlanOverride(plan: PlanView): string | null {
  const { override } = plan;
  if (!override) return null;
  const parts: string[] = [];
  if (override.skills && override.skills.length > 0) {
    parts.push(
      `Skills: ${override.skills.map((s) => SKILL_LABELS[s] ?? s).join(", ")}`,
    );
  }
  if (override.depths && override.depths.length > 0) {
    parts.push(
      `Depths: ${override.depths.map((d) => DEPTH_LABELS[d] ?? d).join(", ")}`,
    );
  }
  if (override.difficultyBand !== null) {
    parts.push(`Band ${override.difficultyBand}`);
  }
  return parts.length > 0
    ? `Active override — ${parts.join(" · ")}.`
    : "Manual override applied to this plan.";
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
