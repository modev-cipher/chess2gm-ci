export type DailyReviewCap = 8 | 12 | 20 | null;

export const DAILY_REVIEW_CAP_OPTIONS: ReadonlyArray<{
  value: DailyReviewCap;
  label: string;
  id: string;
}> = [
  { value: 8, label: "8 / day", id: "8" },
  { value: 12, label: "12 / day", id: "12" },
  { value: 20, label: "20 / day", id: "20" },
  { value: null, label: "Unlimited", id: "unlimited" },
];

export interface ReviewCapWindow {
  totalDue: number;
  dailyCap: DailyReviewCap;
  visibleCount: number;
  reserveCount: number;
  isCapped: boolean;
  summaryText: string;
}

export function normalizeDailyReviewCap(raw: unknown): DailyReviewCap {
  if (raw === null) return null;
  if (raw === 8 || raw === 12 || raw === 20) return raw;
  return 12;
}

export function computeReviewCapWindow(
  totalDue: number,
  dailyCap: DailyReviewCap,
): ReviewCapWindow {
  const safeDue = Math.max(
    0,
    Math.floor(Number.isFinite(totalDue) ? totalDue : 0),
  );
  if (safeDue === 0) {
    return {
      totalDue: 0,
      dailyCap,
      visibleCount: 0,
      reserveCount: 0,
      isCapped: false,
      summaryText: "No reviews due right now",
    };
  }
  if (dailyCap === null) {
    return {
      totalDue: safeDue,
      dailyCap: null,
      visibleCount: safeDue,
      reserveCount: 0,
      isCapped: false,
      summaryText: `${safeDue} due, no daily cap`,
    };
  }
  const visibleCount = Math.min(safeDue, dailyCap);
  const reserveCount = Math.max(0, safeDue - dailyCap);
  const isCapped = reserveCount > 0;
  const summaryText = isCapped
    ? `${visibleCount} of ${safeDue} due today. The other ${reserveCount} can wait.`
    : `${safeDue} due, within your cap of ${dailyCap} a day`;
  return {
    totalDue: safeDue,
    dailyCap,
    visibleCount,
    reserveCount,
    isCapped,
    summaryText,
  };
}

export type DrillsTabId =
  "drills" | "lessons" | "openings" | "benchmarks" | "kept";

export const DRILLS_TAB_IDS: readonly DrillsTabId[] = [
  "drills",
  "lessons",
  "openings",
  "benchmarks",
  "kept",
];

export function parseDrillsTab(search: string, hash = ""): DrillsTabId {
  const raw = new URLSearchParams(search).get("tab");
  if (
    raw === "drills" ||
    raw === "lessons" ||
    raw === "openings" ||
    raw === "benchmarks" ||
    raw === "kept"
  ) {
    return raw;
  }
  if (hash === "#unseen-tests") {
    return "benchmarks";
  }
  return "drills";
}

export function withDrillsTab(tab: DrillsTabId, search: string): string {
  const params = new URLSearchParams(search);
  params.set("tab", tab);
  return `?${params.toString()}`;
}

export function nextDrillsTabIndex(
  currentIndex: number,
  key: string,
  total = DRILLS_TAB_IDS.length,
): number | null {
  if (total <= 0) return null;
  if (key === "ArrowRight") return (currentIndex + 1) % total;
  if (key === "ArrowLeft") return (currentIndex - 1 + total) % total;
  if (key === "Home") return 0;
  if (key === "End") return total - 1;
  return null;
}

export function buildDrillsTabHref(
  tab: DrillsTabId,
  currentSearch: string,
): string {
  const params = new URLSearchParams(currentSearch);
  params.set("tab", tab);
  const query = params.toString();
  return query ? `/drills?${query}` : "/drills";
}
