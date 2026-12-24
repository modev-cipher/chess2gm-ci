import type {
  BoundedRate,
  ConsistencyWeekView,
  GameMeasures,
  ProgressMeasureValue,
  ReliableChangeVerdict,
  SkillBandRelative,
} from "@chess2gm/contracts";

export interface VerdictDisplay {
  readonly verdict: ReliableChangeVerdict;
  readonly icon: string;
  readonly label: string;
  readonly text: string;
}

const VERDICT_MAP: Readonly<Record<ReliableChangeVerdict, VerdictDisplay>> = {
  IMPROVED: {
    verdict: "IMPROVED",
    icon: "↑",
    label: "Improved",
    text: "↑ Improved",
  },
  DECLINED: {
    verdict: "DECLINED",
    icon: "↓",
    label: "Declined",
    text: "↓ Declined",
  },
  NO_RELIABLE_CHANGE: {
    verdict: "NO_RELIABLE_CHANGE",
    icon: "—",
    label: "No reliable change yet",
    text: "— No reliable change yet",
  },
  NOT_ENOUGH_DATA: {
    verdict: "NOT_ENOUGH_DATA",
    icon: "○",
    label: "Not enough data",
    text: "○ Not enough data",
  },
};

export function formatVerdictLabel(
  verdict: ReliableChangeVerdict,
): VerdictDisplay {
  return VERDICT_MAP[verdict];
}

export function formatBoundedRate(
  bounded:
    | Pick<BoundedRate, "numerator" | "denominator" | "rate" | "belowMinSample">
    | null
    | undefined,
): string {
  if (!bounded) {
    return "—";
  }
  if (
    bounded.belowMinSample ||
    bounded.rate === null ||
    bounded.denominator === 0
  ) {
    return `${bounded.numerator} / ${bounded.denominator}`;
  }
  const pct = Math.round(bounded.rate * 100);
  return `${pct}% (n=${bounded.denominator})`;
}

export interface EstimateSeriesLike {
  readonly status: string;
  readonly assessedSample: number;
  readonly minSample: number;
  readonly intervalLow: number | null;
  readonly intervalHigh: number | null;
}

export function isProvisionalEstimate(
  series: EstimateSeriesLike | null | undefined,
): boolean {
  if (!series) {
    return true;
  }
  if (series.status !== "READY") {
    return true;
  }
  if (series.assessedSample < series.minSample) {
    return true;
  }
  if (
    series.intervalLow !== null &&
    series.intervalHigh !== null &&
    series.intervalHigh - series.intervalLow > 0.25
  ) {
    return true;
  }
  return false;
}

export function formatPendingAbandonedLine(
  pendingRuns: number,
  abandonedRuns: number,
): string {
  const safePending = Math.max(0, Math.trunc(pendingRuns));
  const safeAbandoned = Math.max(0, Math.trunc(abandonedRuns));
  const attemptWord = safeAbandoned === 1 ? "attempt" : "attempts";
  return `${safePending} unfinished, not counted yet; ${safeAbandoned} left unfinished, counted as first ${attemptWord}`;
}

export function formatShortDateLabel(iso: string | null | undefined): string {
  if (!iso) return "—";
  const parsed = Date.parse(iso);
  if (Number.isNaN(parsed)) return iso;
  return new Date(parsed).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export function formatPeriodRange(
  start: string | null | undefined,
  end: string | null | undefined,
): string {
  if (!start && !end) return "Period not set";
  if (start && end) {
    const startText = formatShortDateLabel(start);
    const endText = formatShortDateLabel(end);
    return startText === endText ? startText : `${startText} – ${endText}`;
  }
  return formatShortDateLabel(start ?? end);
}

export function formatTimeSpentMs(totalMs: number): string {
  const totalMinutes = Math.max(0, Math.round(totalMs / 60_000));
  if (totalMinutes < 60) {
    return `${totalMinutes}m`;
  }
  const hours = Math.floor(totalMinutes / 60);
  const mins = totalMinutes % 60;
  return mins === 0 ? `${hours}h` : `${hours}h ${mins}m`;
}

export function formatMeasureValue(
  measure: ProgressMeasureValue | null,
  valueKind: "RATE" | "RATING",
  hideRatings: boolean,
): string {
  if (!measure || measure.value === null) {
    return measure ? `n=${measure.sampleSize}` : "Not enough data";
  }
  if (valueKind === "RATING") {
    if (hideRatings) {
      return `Rating hidden (n=${measure.sampleSize})`;
    }
    const base = Math.round(measure.value);
    if (measure.intervalLow !== null && measure.intervalHigh !== null) {
      return `${Math.round(measure.intervalLow)}–${Math.round(measure.intervalHigh)} (${base} est., n=${measure.sampleSize})`;
    }
    return `${base} (n=${measure.sampleSize})`;
  }
  const pct = Math.round(measure.value * 100);
  if (measure.intervalLow !== null && measure.intervalHigh !== null) {
    return `${pct}% [${Math.round(measure.intervalLow * 100)}–${Math.round(measure.intervalHigh * 100)}%] (n=${measure.sampleSize})`;
  }
  return `${pct}% (n=${measure.sampleSize})`;
}

export function formatAreaLabel(area: string): string {
  const labels: Readonly<Record<string, string>> = {
    RATING: "Rating",
    OPENING_EXACT: "Opening exact moves",
    MIDDLEGAME_EXACT: "Middlegame exact moves",
    ENDGAME_EXACT: "Endgame exact moves",
    CONVERSION: "Winning conversion",
    OVERALL: "Overall held-out score",
    TACTICS: "Tactics",
    CALCULATION: "Calculation",
    POSITIONAL: "Positional",
    STRATEGY: "Strategy",
    ENDGAME: "Endgame",
    OPENING: "Opening",
  };
  return (
    labels[area] ??
    area
      .toLowerCase()
      .replace(/_/g, " ")
      .replace(/\b\w/g, (c) => c.toUpperCase())
  );
}

export function formatPracticeSkillBand(band: SkillBandRelative): string {
  switch (band) {
    case "STRONGER":
      return "Above overall practice band";
    case "SIMILAR":
      return "Near overall practice band";
    case "WEAKER":
      return "Below overall practice band";
    case "NOT_ENOUGH_EVIDENCE":
      return "Not enough practice data";
  }
}

export function formatFaultFamilyLabel(family: string): string {
  return family
    .toLowerCase()
    .replace(/_/g, " ")
    .replace(/\b\w/g, (c) => c.toUpperCase());
}

export function computeLongestStreakWeeks(
  recentWeeks: readonly ConsistencyWeekView[],
): number {
  if (recentWeeks.length === 0) return 0;
  const sorted = [...recentWeeks].sort((a, b) =>
    a.weekStart.localeCompare(b.weekStart),
  );
  let longest = 0;
  let current = 0;
  for (const week of sorted) {
    if (week.met) {
      current += 1;
      if (current > longest) longest = current;
    } else if (!week.inProgress) {
      current = 0;
    }
  }
  return longest;
}

export interface GameDiagnosticsSummary {
  readonly analyzedGamesCount: number;
  readonly blundersPerGame: number | null;
  readonly avgRepertoireDepthMoves: number | null;
  readonly lowClockErrorsTotal: number;
}

export function summarizeGameMeasures(
  measuresList: readonly GameMeasures[],
): GameDiagnosticsSummary {
  if (measuresList.length === 0) {
    return {
      analyzedGamesCount: 0,
      blundersPerGame: null,
      avgRepertoireDepthMoves: null,
      lowClockErrorsTotal: 0,
    };
  }
  let totalBlunders = 0;
  let totalLowClock = 0;
  let depthSum = 0;
  let depthCount = 0;

  for (const m of measuresList) {
    totalBlunders +=
      m.moveQualityByPhase.opening.blunder +
      m.moveQualityByPhase.middlegame.blunder +
      m.moveQualityByPhase.endgame.blunder;
    if (m.timeUse) {
      totalLowClock += m.timeUse.lowClockErrors;
    }
    if (
      m.depthBeforeDeparture !== undefined &&
      m.depthBeforeDeparture !== null
    ) {
      depthSum += m.depthBeforeDeparture;
      depthCount += 1;
    }
  }

  return {
    analyzedGamesCount: measuresList.length,
    blundersPerGame:
      Math.round((totalBlunders / measuresList.length) * 10) / 10,
    avgRepertoireDepthMoves:
      depthCount > 0 ? Math.round((depthSum / depthCount) * 10) / 10 : null,
    lowClockErrorsTotal: totalLowClock,
  };
}
