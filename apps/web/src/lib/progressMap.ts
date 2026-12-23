import type { z } from "zod";
import type {
  BenchmarkProgressArea,
  GoalView,
  ModeProgressionSchema,
  ProgressSummaryResponse,
  ProgressionResponse,
  RealGameProgressArea,
  ReliableChangeVerdict,
} from "../api/schemas";
import type {
  Fraction,
  ProgressHero,
  ProgressViewModel,
  Status,
  TrainingView,
} from "../dev/fixtures";
import {
  ASSISTANCE_MODES,
  formatBaselinePeriod,
  formatPlatformLabel,
  formatShortWeek,
  formatTimeControlLabel,
  modeLabel,
  pluralize,
  skillLabel,
} from "./format";
import type { AssistanceMode } from "./router";

type ModeProgression = z.infer<typeof ModeProgressionSchema>;

const FAMILY_LABELS: Record<string, { row: string; nextStep: string }> = {
  FORCING_REPLY: {
    row: "Forcing replies",
    nextStep: "Look for forcing replies",
  },
  CANDIDATES: {
    row: "Candidate moves",
    nextStep: "Consider more candidate moves",
  },
  BOARD_UPDATE: {
    row: "Board state updates",
    nextStep: "Track vacated and occupied squares",
  },
  DECISION: {
    row: "Final move choice",
    nextStep: "Verify your final move",
  },
  JUSTIFICATION: {
    row: "Supporting lines",
    nextStep: "Complete the proving lines",
  },
  REQUIRED_SLOT: {
    row: "Required variations",
    nextStep: "Check every critical reply",
  },
};

const STICK_ROWS = [
  ["REPEAT_EXPOSURE", "Same positions"],
  ["FIRST_EXPOSURE", "Related positions"],
] as const;

function mapHeroVerdict(v: ReliableChangeVerdict): {
  status: Status;
  word: string;
} {
  switch (v) {
    case "IMPROVED":
      return { status: "up", word: "Improving" };
    case "NO_RELIABLE_CHANGE":
      return { status: "flat", word: "Steady" };
    case "DECLINED":
      return { status: "down", word: "Below baseline" };
    case "NOT_ENOUGH_DATA":
      return { status: "none", word: "Not enough data" };
  }
}

function mapTestVerdictWord(v: ReliableChangeVerdict): string {
  switch (v) {
    case "IMPROVED":
      return "Improved";
    case "NO_RELIABLE_CHANGE":
      return "No reliable change yet";
    case "DECLINED":
      return "Lower";
    case "NOT_ENOUGH_DATA":
      return "Not enough data";
  }
}

function mapRatingGoal(
  goals: GoalView[],
  platform: string,
  tc: string,
): number | null {
  for (const goal of goals) {
    if (goal.endedAt !== null || goal.kind !== "ONLINE_RATING") continue;
    const rawTarget = goal.detail.targetRating;
    if (typeof rawTarget !== "number" || !Number.isFinite(rawTarget)) continue;
    const goalPlatform = goal.detail.platform;
    const goalTc = goal.detail.timeControl;
    if (
      typeof goalPlatform === "string" &&
      goalPlatform.toUpperCase() !== platform.toUpperCase()
    ) {
      continue;
    }
    if (
      typeof goalTc === "string" &&
      goalTc.toUpperCase() !== tc.toUpperCase()
    ) {
      continue;
    }
    return Math.round(rawTarget);
  }
  return null;
}

function mapRealGamesReason(reason: string | null): string {
  if (
    reason === "POST_BASELINE_ANALYSIS_PENDING" ||
    reason === "BASELINE_ANALYSIS_PENDING" ||
    reason === "CONFIG_RECOMPUTING"
  ) {
    return "Real games: analysis pending";
  }
  if (reason === "NO_POST_BASELINE_GAMES") {
    return "Real games: no games since your baseline";
  }
  return "Real games: needs more baseline games";
}

function buildHero(
  realGames: RealGameProgressArea[],
  progression: ProgressionResponse,
  defaultMode: AssistanceMode,
): ProgressHero {
  const comparable =
    realGames.find(
      (g) =>
        g.area === "RATING" &&
        g.before?.value != null &&
        g.after?.value != null,
    ) ??
    realGames.find((g) => g.before?.value != null && g.after?.value != null) ??
    realGames[0];

  const beforeVal = comparable?.before?.value;
  const afterVal = comparable?.after?.value;

  if (
    comparable &&
    comparable.before !== null &&
    comparable.after !== null &&
    beforeVal != null &&
    afterVal != null
  ) {
    const before = comparable.before;
    const after = comparable.after;
    const periodLabel =
      formatBaselinePeriod(
        comparable.baselinePeriodStart,
        comparable.baselinePeriodEnd,
      ) ?? formatBaselinePeriod(before.periodStart, before.periodEnd);
    const { status, word } = mapHeroVerdict(comparable.verdict);
    const overlapSentence =
      status === "up" || status === "down"
        ? " The ranges no longer overlap, so this is more than normal variation."
        : status === "flat"
          ? " The ranges overlap, so this isn't a change yet."
          : "";

    if (comparable.valueKind === "RATING") {
      const was = Math.round(beforeVal);
      const now = Math.round(afterVal);
      const delta =
        comparable.change?.ratingPoints != null
          ? Math.round(comparable.change.ratingPoints)
          : Math.round(afterVal - beforeVal);
      const nowRange: [number, number] | null =
        after.intervalLow !== null && after.intervalHigh !== null
          ? [Math.round(after.intervalLow), Math.round(after.intervalHigh)]
          : null;
      const wasRange: [number, number] | null =
        before.intervalLow !== null && before.intervalHigh !== null
          ? [Math.round(before.intervalLow), Math.round(before.intervalHigh)]
          : null;

      return {
        kind: "rating",
        source: `Your ${formatPlatformLabel(comparable.platform)} ${formatTimeControlLabel(comparable.timeControlClass)} rating`,
        now,
        was,
        delta,
        status,
        word,
        tip: `${before.sampleSize} games in your baseline, ${after.sampleSize} since.${overlapSentence}`,
        periodLabel,
        goal: mapRatingGoal(
          progression.goals,
          comparable.platform,
          comparable.timeControlClass,
        ),
        sample: { before: before.sampleSize, after: after.sampleSize },
        nowRange,
        wasRange,
      };
    }

    const areaText =
      comparable.area === "OVERALL"
        ? "real games"
        : comparable.area.toLowerCase().replaceAll("_", " ");
    const source =
      comparable.platform === "ALL"
        ? `Your ${areaText}`
        : `Your ${formatPlatformLabel(comparable.platform)} ${formatTimeControlLabel(comparable.timeControlClass)} ${areaText}`;

    return {
      kind: "rate",
      source,
      nowPct: Math.round(afterVal * 100),
      wasPct: Math.round(beforeVal * 100),
      status,
      word,
      tip: `${before.sampleSize} moves in your baseline, ${after.sampleSize} since.${overlapSentence}`,
      periodLabel,
      sample: { before: before.sampleSize, after: after.sampleSize },
    };
  }

  const defaultModeProg = progression.modes.find((m) => m.mode === defaultMode);
  const maxMinSample = progression.modes.reduce(
    (max, m) => Math.max(max, m.estimate.decision.minSample),
    0,
  );
  const n = defaultModeProg?.estimate.decision.assessedSample ?? 0;
  const of =
    defaultModeProg?.estimate.decision.minSample ??
    (maxMinSample > 0 ? maxMinSample : 10);

  const missingGames = !comparable || comparable.platform === "ALL";
  return {
    kind: "forming",
    modeLabel: modeLabel(defaultMode),
    n,
    of,
    tip: "Each mode keeps its own baseline. This one is for your default mode, set in Settings. Only first attempts on new positions count.",
    realGames: missingGames
      ? {
          label: "Real games: not imported yet",
          action: { label: "Import games", href: "/games" },
        }
      : {
          label: mapRealGamesReason(comparable.reason),
          action: null,
        },
  };
}

function conditionMode(b: BenchmarkProgressArea): string | null {
  if (
    b.conditions &&
    typeof b.conditions === "object" &&
    !Array.isArray(b.conditions)
  ) {
    const condMode = (b.conditions as Record<string, unknown>).mode;
    if (typeof condMode === "string" && condMode.length > 0) {
      return condMode;
    }
  }
  return null;
}

function buildTestsForMode(
  benchmarks: BenchmarkProgressArea[],
  mode: AssistanceMode,
): TrainingView["tests"] {
  const modeSpecific = benchmarks.filter((b) => conditionMode(b) === mode);
  const modeLess = benchmarks.filter((b) => conditionMode(b) === null);
  const matching = [...modeSpecific, ...modeLess];
  const area =
    matching.find(
      (b) =>
        b.area === "OVERALL" &&
        b.before?.value != null &&
        b.after?.value != null,
    ) ??
    matching.find((b) => b.before?.value != null && b.after?.value != null) ??
    matching.find((b) => b.area === "OVERALL" && b.before?.value != null) ??
    matching.find((b) => b.before?.value != null) ??
    matching.find((b) => b.area === "OVERALL") ??
    matching[0];

  if (
    !area ||
    !area.before ||
    area.before.value === null ||
    area.before.sampleSize <= 0
  ) {
    return { kind: "none" };
  }

  const before = area.before;
  const was: Fraction = {
    n: Math.round((before.value ?? 0) * before.sampleSize),
    of: before.sampleSize,
  };

  if (!area.after || area.after.value === null || area.after.sampleSize <= 0) {
    return { kind: "baseline", was };
  }

  const after = area.after;
  const now: Fraction = {
    n: Math.round((after.value ?? 0) * after.sampleSize),
    of: after.sampleSize,
  };
  const word = mapTestVerdictWord(area.verdict);
  const tipParts: string[] = [];
  if (before.intervalLow !== null && before.intervalHigh !== null) {
    const a = Math.round(before.intervalLow * before.sampleSize);
    const b = Math.round(before.intervalHigh * before.sampleSize);
    tipParts.push(`Baseline likely ${a} to ${b} of ${before.sampleSize}.`);
  }
  if (after.intervalLow !== null && after.intervalHigh !== null) {
    const c = Math.round(after.intervalLow * after.sampleSize);
    const d = Math.round(after.intervalHigh * after.sampleSize);
    tipParts.push(`Now likely ${c} to ${d} of ${after.sampleSize}.`);
  }
  const labelsText = area.labels.join(". ");
  if (labelsText) tipParts.push(labelsText);

  return {
    kind: "compare",
    now,
    was,
    word,
    tip:
      tipParts.length > 0
        ? tipParts.join(" ")
        : "Positions you have never seen and never train on.",
  };
}

function buildPracticeForMode(
  mode: ModeProgression | null,
): TrainingView["practice"] {
  if (!mode) return { kind: "none" };

  let decFull = 0;
  let decTotal = 0;
  let justFull = 0;
  let justTotal = 0;

  for (const ev of mode.evidence) {
    if (
      ev.exposure !== "FIRST_EXPOSURE" ||
      ev.purpose === "BENCHMARK" ||
      ev.purpose === "REVIEW"
    ) {
      continue;
    }
    const dF = ev.decisionCounts.FULL ?? 0;
    const dP = ev.decisionCounts.PARTIAL ?? 0;
    const dN = ev.decisionCounts.NOT_YET ?? 0;
    decFull += dF;
    decTotal += dF + dP + dN;

    const jF = ev.justificationCounts.FULL ?? 0;
    const jP = ev.justificationCounts.PARTIAL ?? 0;
    const jN = ev.justificationCounts.NOT_YET ?? 0;
    justFull += jF;
    justTotal += jF + jP + jN;
  }

  const minSample = mode.estimate.decision.minSample;
  if (decTotal < minSample) {
    return { kind: "forming", n: decTotal, of: minSample };
  }

  return {
    kind: "rates",
    decisions: { n: decFull, of: decTotal },
    lines: justTotal > 0 ? { n: justFull, of: justTotal } : null,
    tip: `Practice isn't proof of improvement: positions get harder as you improve, so these can fall while you get better. Not counted: ${mode.pendingRuns} open, ${mode.abandonedRuns} abandoned.`,
  };
}

function aggregateFaultFamilies(
  mode: ModeProgression | null,
): Array<{ family: string; title: string; present: number; total: number }> {
  if (!mode) return [];
  const totals = new Map<string, { present: number; total: number }>();
  for (const row of mode.faultFamilies) {
    if (row.exposure !== "FIRST_EXPOSURE" || row.assessedN <= 0) continue;
    const prev = totals.get(row.family) ?? { present: 0, total: 0 };
    totals.set(row.family, {
      present: prev.present + row.presentN,
      total: prev.total + row.assessedN,
    });
  }
  const out: Array<{
    family: string;
    title: string;
    present: number;
    total: number;
  }> = [];
  for (const [family, counts] of totals.entries()) {
    if (counts.total <= 0) continue;
    const label = FAMILY_LABELS[family]?.row ?? family.toLowerCase();
    out.push({
      family,
      title: label,
      present: counts.present,
      total: counts.total,
    });
  }
  out.sort((a, b) => b.present - a.present || b.total - a.total);
  return out;
}

function aggregateStick(
  mode: ModeProgression | null,
): Array<{ title: string } & Fraction> | null {
  if (!mode) return null;
  const counts = new Map<string, Fraction>();
  for (const ev of mode.evidence) {
    if (ev.purpose !== "REVIEW") continue;
    const full = ev.decisionCounts.FULL ?? 0;
    const partial = ev.decisionCounts.PARTIAL ?? 0;
    const notYet = ev.decisionCounts.NOT_YET ?? 0;
    const of = full + partial + notYet;
    if (of <= 0) continue;
    const prev = counts.get(ev.exposure) ?? { n: 0, of: 0 };
    counts.set(ev.exposure, { n: prev.n + full, of: prev.of + of });
  }
  const out: Array<{ title: string } & Fraction> = [];
  for (const [exposure, title] of STICK_ROWS) {
    const frac = counts.get(exposure);
    if (frac && frac.of > 0) {
      out.push({ title, n: frac.n, of: frac.of });
    }
  }
  return out.length > 0 ? out : null;
}

function selectMostAssessedMode(
  modes: ModeProgression[],
  preferred: AssistanceMode,
): ModeProgression | null {
  if (modes.length === 0) return null;
  let best: ModeProgression | null = null;
  let bestScore = -1;
  for (const m of modes) {
    const assessed = m.resolutions.reduce(
      (sum, r) => sum + r.assessedFirstAttempts,
      0,
    );
    const pref = m.mode === preferred ? 0.5 : 0;
    const score = assessed + pref;
    if (score > bestScore) {
      bestScore = score;
      best = m;
    }
  }
  return best;
}

function isAssistanceMode(value: string): value is AssistanceMode {
  return value === "GUIDED" || value === "STANDARD" || value === "STRICT_OTB";
}

export function buildProgressViewModel(
  summary: ProgressSummaryResponse,
  progression: ProgressionResponse,
  defaultMode: AssistanceMode,
): ProgressViewModel {
  const hero = buildHero(summary.realGames, progression, defaultMode);
  const subtitle =
    hero.kind === "forming"
      ? "Your baseline is forming"
      : hero.periodLabel
        ? `Against your baseline from ${hero.periodLabel}`
        : "Against your baseline";

  const defaultModeProg =
    progression.modes.find((m) => m.mode === defaultMode) ?? null;
  const defaultFaults = aggregateFaultFamilies(defaultModeProg);
  let nextMode: AssistanceMode = defaultMode;
  let topFault = defaultFaults.find((f) => f.total >= 5 && f.present > 0);
  if (!topFault) {
    const fallbackProg = selectMostAssessedMode(progression.modes, defaultMode);
    if (fallbackProg && fallbackProg !== defaultModeProg) {
      const found = aggregateFaultFamilies(fallbackProg).find(
        (f) => f.total >= 5 && f.present > 0,
      );
      if (found) {
        topFault = found;
        if (isAssistanceMode(fallbackProg.mode)) {
          nextMode = fallbackProg.mode;
        }
      }
    }
  }

  const totalReviews =
    progression.dueReviews.retention.length +
    progression.dueReviews.transfer.length +
    progression.dueReviews.maintenance.length;
  const also =
    totalReviews > 0
      ? `${pluralize(totalReviews, "review", "reviews")} due too`
      : null;

  const hasAssessedOrPending = progression.modes.some(
    (m) =>
      m.pendingRuns > 0 ||
      m.estimate.pendingRuns > 0 ||
      m.estimate.decision.assessedSample > 0 ||
      m.resolutions.some((r) => r.assessedFirstAttempts > 0),
  );

  const next = topFault
    ? {
        title:
          FAMILY_LABELS[topFault.family]?.nextStep ??
          `Practice ${topFault.title.toLowerCase()}`,
        miss: { n: topFault.present, of: topFault.total },
        sub: null,
        actionLabel: "Practice",
        href: `/session?mode=${nextMode}`,
        also,
      }
    : hasAssessedOrPending
      ? {
          title: "Today's session",
          miss: null,
          sub: "Continue your daily practice",
          actionLabel: "Continue",
          href: "/today",
          also,
        }
      : {
          title: "Start today's session",
          miss: null,
          sub: null,
          actionLabel: "Start session",
          href: "/today",
          also,
        };

  const trainingEntries = ASSISTANCE_MODES.map((mode) => {
    const modeProg = progression.modes.find((m) => m.mode === mode) ?? null;
    const faults = aggregateFaultFamilies(modeProg);
    const view: TrainingView = {
      tests: buildTestsForMode(summary.benchmarks, mode),
      practice: buildPracticeForMode(modeProg),
      misses:
        faults.length > 0
          ? faults.map((f) => ({
              title: f.title,
              n: f.present,
              of: f.total,
            }))
          : null,
      stick: aggregateStick(modeProg),
      skills:
        modeProg && modeProg.estimate.perSkill.length > 0
          ? modeProg.estimate.perSkill.map((entry) => ({
              skill: entry.skill,
              label: skillLabel(entry.skill),
              assessedSample: entry.assessedSample,
              fullCount: entry.fullCount,
              band: entry.band,
              provisional:
                entry.band === "NOT_ENOUGH_EVIDENCE" ||
                entry.assessedSample < 5,
            }))
          : null,
      trees: null,
    };
    return [mode, view] as const;
  });

  const training = Object.fromEntries(trainingEntries) as Record<
    AssistanceMode,
    TrainingView
  >;

  const cons = progression.consistency;
  const recentEight = cons.recentWeeks.slice(0, 8).reverse();
  const firstActiveIdx = recentEight.findIndex((w) => w.activeDays > 0);

  return {
    subtitle,
    hero,
    next,
    defaultMode,
    training,
    consistency: {
      enabled: cons.enabled,
      streakWeeks: cons.currentStreakWeeks,
      currentDays: cons.currentWeekActiveDays,
      targetDays: cons.currentTargetDays ?? 3,
      weeks: recentEight.map((w, idx) => ({
        label: w.inProgress ? "This week" : formatShortWeek(w.weekStart),
        activeDays: w.activeDays,
        targetDays: w.targetDays,
        now: w.inProgress,
        beforeStart:
          firstActiveIdx === -1 ? !w.inProgress : idx < firstActiveIdx,
      })),
    },
  };
}
