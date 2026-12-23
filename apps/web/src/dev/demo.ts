import type {
  ArchiveEntryView,
  AuditV2,
  LearnerReviewView,
  PinpointView,
  ReceiptView,
  ResolutionOutcome,
  RunStartView,
  SparringView,
} from "@chess2gm/contracts";
import type {
  AccountSession,
  ConsistencySummary,
  EntitlementView,
  GamesListResponse,
  GoalView,
  LessonView,
  PlanResponse,
  ProgressSummaryResponse,
  ProgressionResponse,
} from "../api/schemas";
import {
  saveRunStart,
  saveSessionQueue,
  setActivePrincipalScope,
  type SessionQueueState,
} from "../features/capture/localStore";
import { DEMO_STATE_KEY, isDemoOn, leaveDemo } from "../lib/demoMode";
import { replayLine } from "../lib/domainClient";
import type { AssistanceMode } from "../lib/router";
import {
  DEMO_POSITIONS,
  solvesDemoPosition,
  type DemoPositionId,
} from "./demoPositions";
import {
  getFixtureGameMeasures,
  getFixturePlanData,
  getFixtureTrainData,
} from "./fixtures";

const PRINCIPAL = "demo-player";
const HANDLE = "demo_player";
const PLAN_ID = "demo-plan";
const DAY = 86_400_000;

const ago = (days: number, hour = 19) => {
  const date = new Date(Date.now() - days * DAY);
  date.setHours(Math.min(hour, days === 0 ? date.getHours() : hour), 12, 0, 0);
  return date.toISOString();
};

interface DemoRun {
  runId: string;
  position: DemoPositionId;
  mode: AssistanceMode;
  drill: RunStartView["drill"];
  purpose: "PRACTICE" | "REVIEW";
  first: string[][] | null;
  submissions: number;
  checking: boolean;
  help: "NONE" | "PINPOINT" | "GEOMETRIC_HINT" | "SPARRING";
  outcome: ResolutionOutcome | null;
  resolvedAt: string | null;
}

interface DemoState {
  runs: Record<string, DemoRun>;
  archive: string[];
  personal: Array<{ position: DemoPositionId; attempted: boolean }>;
  kept: DemoPositionId[];
  consistency: ConsistencySummary;
  practiceLevel?: { level: string; source: "PLAYER" };
  goals: GoalView[];
}

const PLAN_SLOTS: ReadonlyArray<{
  position: DemoPositionId;
  purpose: "PRACTICE" | "REVIEW";
}> = [
  { position: "opera", purpose: "PRACTICE" },
  { position: "reti", purpose: "PRACTICE" },
  { position: "smothered", purpose: "REVIEW" },
  { position: "legal", purpose: "PRACTICE" },
];

function finishedRun(
  runId: string,
  position: DemoPositionId,
  outcome: ResolutionOutcome,
  resolvedAt: string,
  mode: AssistanceMode = "STANDARD",
  drill: RunStartView["drill"] = "MIXED",
): DemoRun {
  const spot = DEMO_POSITIONS[position];
  const line = [...spot.lines[0]!];
  const solved = outcome === "INITIAL_SUCCESS";
  return {
    runId,
    position,
    mode,
    drill,
    purpose: "PRACTICE",
    first: [solved ? line : line.slice(0, spot.stoppedAfter)],
    submissions: solved ? 1 : 2,
    checking: false,
    help: outcome === "ASSISTED_CORRECTION" ? "PINPOINT" : "NONE",
    outcome,
    resolvedAt,
  };
}

function monday(weeksAgo: number): string {
  const date = new Date();
  date.setDate(date.getDate() - ((date.getDay() + 6) % 7) - weeksAgo * 7);
  return date.toISOString().slice(0, 10);
}

function freshState(): DemoState {
  const past = [
    finishedRun("demo-1", "opera", "ASSISTED_CORRECTION", ago(0, 9)),
    finishedRun("demo-a", "backrank", "INITIAL_SUCCESS", ago(1)),
    finishedRun("demo-b", "evergreen", "GIVEN_UP", ago(1, 18)),
    finishedRun("demo-c", "legal", "UNASSISTED_CORRECTION", ago(3)),
    finishedRun(
      "demo-d",
      "smothered",
      "INITIAL_SUCCESS",
      ago(4),
      "GUIDED",
      "FIND_THE_WIN",
    ),
    finishedRun("demo-e", "reti", "GIVEN_UP", ago(6), "STRICT_OTB"),
    finishedRun(
      "demo-f",
      "backrank",
      "UNASSISTED_CORRECTION",
      ago(8),
      "STANDARD",
      "NEXT_MOVE",
    ),
    finishedRun("demo-g", "opera", "GIVEN_UP", ago(11)),
  ];
  const week = (weeksAgo: number, activeDays: number) => ({
    weekStart: monday(weeksAgo),
    targetDays: 3,
    activeDays,
    met: activeDays >= 3,
    inProgress: weeksAgo === 0,
  });
  return {
    runs: Object.fromEntries(past.map((run) => [run.runId, run])),
    archive: past.map((run) => run.runId),
    personal: [
      { position: "evergreen", attempted: false },
      { position: "backrank", attempted: false },
      { position: "legal", attempted: false },
    ],
    kept: ["reti", "opera"],
    consistency: {
      enabled: true,
      timezone: "UTC",
      currentStreakWeeks: 4,
      currentWeekActiveDays: 2,
      currentTargetDays: 3,
      recentWeeks: [2, 3, 4, 3, 3, 1, 3, 3].map((days, i) => week(i, days)),
    },
    goals: [
      {
        goalId: "demo-goal",
        kind: "ONLINE_RATING",
        detail: {
          platform: "LICHESS",
          timeControl: "RAPID",
          targetRating: 1700,
        },
        weightingEnabled: true,
        label: null,
        latestOnlineRating: {
          platform: "LICHESS",
          timeControl: "600+0",
          rating: 1576,
          playedAt: ago(1),
        },
        createdAt: ago(60),
        endedAt: null,
      },
    ],
  };
}

let state: DemoState;

function save(): void {
  window.localStorage.setItem(DEMO_STATE_KEY, JSON.stringify(state));
}

function startView(run: DemoRun): RunStartView {
  const { rootFen } = DEMO_POSITIONS[run.position];
  return {
    runId: run.runId,
    mode: run.mode,
    drill: run.drill,
    position: {
      positionId: `demo-pos-${run.position}`,
      rootFen,
      history: { startFen: rootFen, moves: [], completeness: "PARTIAL" },
    },
    runContext: {
      purpose: run.purpose,
      effectiveReviewPolicy: "STAGED",
      countsTowardMastery: true,
    },
    exercise: null,
  };
}

function begin(
  position: DemoPositionId,
  mode: AssistanceMode,
  purpose: "PRACTICE" | "REVIEW",
): RunStartView {
  const run: DemoRun = {
    runId: `demo-run-${Object.keys(state.runs).length + 1}`,
    position,
    mode,
    drill: "MIXED",
    purpose,
    first: null,
    submissions: 0,
    checking: false,
    help: "NONE",
    outcome: null,
    resolvedAt: null,
  };
  state.runs[run.runId] = run;
  save();
  return startView(run);
}

const EVIDENCE = "2.0.0" as const;
const submissionId = (run: DemoRun) => `${run.runId}-sub`;
const auditId = (run: DemoRun) => `${run.runId}-audit`;
const faultId = (run: DemoRun) => `${run.runId}-fault`;

function audit(run: DemoRun, sound: boolean): AuditV2 {
  const { rootFen, lines } = DEMO_POSITIONS[run.position];
  return {
    schemaVersion: EVIDENCE,
    auditId: sound ? `${auditId(run)}-final` : auditId(run),
    submissionId: submissionId(run),
    mode: run.mode,
    inputSha256: "0".repeat(64),
    evaluatorManifestSha256: "0".repeat(64),
    auditPurpose: "INITIAL",
    sequence: 1,
    createdAtMs: 1500,
    supersedesAuditId: null,
    status: "COMPLETE",
    primaryFault: sound ? null : faultId(run),
    faults: sound
      ? []
      : [
          {
            faultId: faultId(run),
            code: "OPTIMISTIC_STOPPING_SHORT",
            nodeId: "n1",
          },
        ],
    coverage: { required: ["n1"], assessed: ["n1"] },
    grade: null,
    objectiveScore: {
      kind: "MATE",
      distanceMoves: Math.ceil(lines[0]!.length / 2),
      distancePlies: null,
      winningColor: rootFen.split(" ")[1] === "w" ? "w" : "b",
      bound: "EXACT",
    },
    humanPolicy: null,
  };
}

function receipt(run: DemoRun, outcome: ResolutionOutcome): ReceiptView {
  const spot = DEMO_POSITIONS[run.position];
  const initialSound = outcome === "INITIAL_SUCCESS";
  const submitted = run.first !== null;
  const initial = submitted ? audit(run, initialSound) : null;
  const corrected =
    outcome === "UNASSISTED_CORRECTION" || outcome === "ASSISTED_CORRECTION";
  const final = corrected ? audit(run, true) : null;
  const proof = final ?? initial;
  return {
    schemaVersion: EVIDENCE,
    runId: run.runId,
    mode: run.mode,
    rootFen: spot.rootFen,
    resolution: {
      runId: run.runId,
      mode: run.mode,
      initialSubmissionId: submitted ? submissionId(run) : null,
      initialAuditId: initial?.auditId ?? null,
      finalSubmissionId: submitted ? submissionId(run) : null,
      outcome,
      verification:
        outcome === "GIVEN_UP" || proof === null
          ? { kind: "GIVE_UP" }
          : {
              kind: "SUBMISSION",
              submissionId: submissionId(run),
              auditId: proof.auditId,
            },
      resolvedAtMs: 2500,
      assistanceEventIds:
        run.help === "NONE" ? [] : [`${run.runId}-help-${run.help}`],
    },
    initialAudit: initial,
    finalAudit: final,
    challenges: [],
    playerLines: run.first ?? [],
    bestLine: [...spot.lines[0]!],
    alternatives: [],
    gradeBreakdown: null,
    summary: `${spot.source}. ${spot.summary}`,
  };
}

async function pinpoint(run: DemoRun): Promise<PinpointView> {
  const spot = DEMO_POSITIONS[run.position];
  const strong = run.help === "GEOMETRIC_HINT";
  const { lastLegalFen } = await replayLine(
    spot.rootFen,
    spot.lines[0]!.slice(0, 2),
  );
  return {
    schemaVersion: EVIDENCE,
    runId: run.runId,
    mode: run.mode,
    breakdownNodeId: "n2",
    faultIds: [faultId(run)],
    currentFen: lastLegalFen,
    question: strong ? spot.hint : "Look one move further from here.",
    highlightSquares: strong ? [...spot.hintSquares] : [],
    submissionId: submissionId(run),
    auditId: auditId(run),
    assistanceEventId: `${run.runId}-help-${run.help}`,
    assistanceTier: strong ? "GEOMETRIC_HINT" : "PINPOINT",
  };
}

async function sparring(run: DemoRun): Promise<SparringView> {
  const { currentFen } = await pinpoint(run);
  return {
    schemaVersion: EVIDENCE,
    runId: run.runId,
    mode: run.mode,
    challengeId: run.runId,
    submissionId: submissionId(run),
    auditId: auditId(run),
    assistanceEventId: `${run.runId}-help-SPARRING`,
    currentFen,
    question: "Play the move you stopped before.",
    actions: ["MOVE", "REQUEST_HINT", "LEAVE", "GIVE_UP"],
  };
}

async function review(run: DemoRun): Promise<LearnerReviewView> {
  if (run.outcome) {
    return { stage: "RECEIPT", ...receipt(run, run.outcome) };
  }
  const shared = {
    schemaVersion: EVIDENCE,
    runId: run.runId,
    mode: run.mode,
  };
  if (run.submissions === 0 || run.checking) {
    return {
      ...shared,
      stage: run.checking ? "AUDITING" : "ANALYZING",
      latestSubmissionId: run.checking ? submissionId(run) : null,
      attemptIndex: run.checking ? run.submissions : null,
      jobId: run.checking ? `job-${run.runId}` : null,
      retryAfterMs: run.checking ? 900 : null,
      actions: run.checking
        ? ["LEAVE", "GIVE_UP"]
        : ["SUBMIT", "LEAVE", "GIVE_UP"],
    };
  }
  if (run.help === "SPARRING") {
    return { stage: "SPARRING", ...(await sparring(run)) };
  }
  if (run.help !== "NONE") {
    return { stage: "PINPOINT", ...(await pinpoint(run)) };
  }
  return {
    ...shared,
    stage: "SELF_CHECK",
    attemptIndex: run.submissions,
    submissionId: submissionId(run),
    auditId: auditId(run),
    prompt:
      run.submissions > 1
        ? "TRY_AGAIN_OR_REQUEST_HELP"
        : "RECHECK_YOUR_ANALYSIS",
    actions: ["EDIT", "RETRY", "REQUEST_HELP", "LEAVE", "GIVE_UP"],
  };
}

function resolve(run: DemoRun, outcome: ResolutionOutcome): void {
  run.outcome = outcome;
  run.resolvedAt = new Date().toISOString();
  state.archive.unshift(run.runId);
  const mine = state.personal.find((p) => p.position === run.position);
  if (mine) mine.attempted = true;
}

function playedLines(snapshot: string): string[][] {
  const tree = JSON.parse(snapshot) as {
    candidateIds: string[];
    nodes: Record<string, { move: string | null; children: string[] }>;
  };
  const walk = (id: string, before: string[]): string[][] => {
    const node = tree.nodes[id];
    if (!node?.move) return [];
    const line = [...before, node.move];
    return node.children.length === 0
      ? [line]
      : node.children.flatMap((child) => walk(child, line));
  };
  return tree.candidateIds.flatMap((id) => walk(id, []));
}

const SESSION: AccountSession = {
  kind: "ACCOUNT",
  accountId: "demo-account",
  principalId: PRINCIPAL,
  linkedPrincipalIds: [PRINCIPAL],
  expiresAt: "2099-01-01T00:00:00Z",
  guestDecisionPending: false,
  guestSetAside: false,
  tier: "PRO",
};

function entitlement(): EntitlementView {
  const base = getFixturePlanData("signed").entitlement;
  return { ...base, features: { ...base.features, playOut: false } };
}

function games(): GamesListResponse {
  const rows: ReadonlyArray<
    readonly [string, string, string, string, number, number, number]
  > = [
    ["LICHESS", "RAPID", "w", "1-0", 1576, 1590, 1],
    ["LICHESS", "RAPID", "b", "1-0", 1568, 1621, 2],
    ["CHESS_COM", "BLITZ", "b", "1/2-1/2", 1492, 1480, 3],
    ["LICHESS", "RAPID", "w", "1-0", 1576, 1544, 5],
    ["CHESS_COM", "RAPID", "b", "0-1", 1534, 1512, 6],
    ["LICHESS", "CLASSICAL", "w", "0-1", 1601, 1688, 9],
    ["CHESS_COM", "BLITZ", "w", "1-0", 1484, 1466, 12],
    ["LICHESS", "BULLET", "b", "0-1", 1402, 1398, 13],
  ];
  const clocks: Record<string, string> = {
    RAPID: "600+0",
    BLITZ: "180+2",
    CLASSICAL: "1800+20",
    BULLET: "60+0",
  };
  return {
    games: rows.map(([platform, tc, color, result, mine, theirs, day], i) => ({
      sourceGameId: `demo-game-${i + 1}`,
      platform,
      upstreamGameId: `demo-upstream-${i + 1}`,
      playerColor: color,
      playerRating: mine,
      opponentRating: theirs,
      timeControl: clocks[tc] ?? null,
      timeControlClass: tc,
      gameResult: result,
      playedAt: ago(day, 20),
      analysisState: i < 5 ? "COMPLETE" : "NOT_QUEUED",
      pliesDone: i < 5 ? 62 : 0,
      measuresReady: i < 5,
      configVersion: "demo",
    })),
    limit: 50,
    offset: 0,
    configVersion: "demo",
  };
}

function baselines() {
  const one = (
    platform: string,
    timeControlClass: string,
    latestRating: number,
    earliestRatingInPeriod: number,
  ) => ({
    baselineId: `demo-base-${platform}-${timeControlClass}`,
    platform,
    handle: HANDLE,
    timeControlClass,
    ruleVersion: "v1",
    periodStart: ago(120),
    periodEnd: ago(60),
    gameCount: 84,
    configVersion: "demo",
    status: "READY" as const,
    figures: {
      totalPlayerMoves: 2610,
      openingExactRate: 0.78,
      openingMoves: 810,
      middlegameExactRate: 0.61,
      middlegameMoves: 1240,
      endgameExactRate: 0.66,
      endgameMoves: 560,
      conversionOpportunities: 31,
      conversionsHeld: 23,
      latestRating,
      earliestRatingInPeriod,
    },
    recomputingConfigVersion: false,
  });
  return [
    one("LICHESS", "RAPID", 1576, 1512),
    one("CHESS_COM", "BLITZ", 1492, 1470),
  ];
}

const counts = (FULL: number, of: number) => ({
  FULL,
  PARTIAL: 0,
  NOT_YET: of - FULL,
});

function modeProgress(
  mode: AssistanceMode,
  decisions: readonly [number, number],
  lines: readonly [number, number],
  faults: ReadonlyArray<readonly [string, number, number]>,
  reviews: readonly [number, number] | null,
): ProgressionResponse["modes"][number] {
  const row = (
    purpose: string,
    exposure: string,
    decision: readonly [number, number],
    line: readonly [number, number],
  ) => ({
    skill: "CALCULATION",
    theme: "mixed",
    depth: "TREE",
    purpose,
    truthSourceType: "ENGINE_AUDIT",
    exposure,
    difficultyBand: 3,
    projectionVersion: "demo",
    n: decision[1],
    notAssessedN: 0,
    decisionCounts: counts(...decision),
    justificationCounts: counts(...line),
    lastOutcomeAt: ago(1),
  });
  const series = {
    status: "READY",
    algorithmVersion: "demo",
    estimate: decisions[0] / decisions[1],
    intervalLow: null,
    intervalHigh: null,
    assessedSample: decisions[1],
    minSample: 10,
  };
  const skill = (
    name: string,
    fullCount: number,
    assessedSample: number,
    band: "STRONGER" | "SIMILAR" | "WEAKER" | "NOT_ENOUGH_EVIDENCE",
  ) => ({ skill: name, assessedSample, fullCount, band });
  return {
    mode,
    projectionVersion: "demo",
    pendingRuns: 1,
    abandonedRuns: 0,
    evidence: [
      row("PRACTICE", "FIRST_EXPOSURE", decisions, lines),
      ...(reviews
        ? [
            row("REVIEW", "REPEAT_EXPOSURE", reviews, reviews),
            row("REVIEW", "FIRST_EXPOSURE", [3, 5], [3, 5]),
          ]
        : []),
    ],
    resolutions: [],
    faultFamilies: faults.map(([family, presentN, assessedN]) => ({
      drill: "MIXED",
      family,
      exposure: "FIRST_EXPOSURE",
      difficultyBand: 3,
      projectionVersion: "demo",
      assessedN,
      presentN,
      faultRate: null,
    })),
    estimate: {
      pendingRuns: 1,
      abandonedRuns: 0,
      decision: series,
      justification: series,
      perSkill:
        mode === "STANDARD"
          ? [
              skill("CALCULATION", 12, 18, "SIMILAR"),
              skill("TACTICS", 13, 16, "STRONGER"),
              skill("DEFENSE", 4, 11, "WEAKER"),
              skill("ENDGAME", 3, 4, "NOT_ENOUGH_EVIDENCE"),
            ]
          : [],
    },
  };
}

function progression(): ProgressionResponse {
  const due = (i: number) => ({
    itemId: `demo-due-${i}`,
    kind: "RETENTION",
    dueAt: ago(0, 6),
    intervalIndex: 1,
    available: true,
    unavailableReason: null,
    settingsVersionId: "demo",
  });
  return {
    projectionVersion: "demo",
    modes: [
      modeProgress(
        "GUIDED",
        [18, 24],
        [15, 22],
        [
          ["FORCING_REPLY", 3, 12],
          ["CANDIDATES", 2, 10],
        ],
        null,
      ),
      modeProgress(
        "STANDARD",
        [31, 48],
        [26, 43],
        [
          ["FORCING_REPLY", 6, 14],
          ["CANDIDATES", 3, 11],
          ["DECISION", 2, 9],
          ["JUSTIFICATION", 1, 6],
        ],
        [9, 15],
      ),
      modeProgress("STRICT_OTB", [3, 6], [2, 6], [], null),
    ],
    dueReviews: {
      retention: [due(1), due(2)],
      transfer: [due(3)],
      maintenance: [],
    },
    goals: state.goals,
    consistency: state.consistency,
  };
}

function progressSummary(): ProgressSummaryResponse {
  const value = (
    v: number,
    low: number,
    high: number,
    sampleSize: number,
    from: number,
    to: number,
  ) => ({
    value: v,
    intervalLow: low,
    intervalHigh: high,
    sampleSize,
    periodStart: ago(from),
    periodEnd: ago(to),
  });
  return {
    projectionVersion: "demo",
    reliableChangeVersion: "demo",
    realGames: [
      {
        platform: "LICHESS",
        timeControlClass: "RAPID",
        area: "RATING",
        valueKind: "RATING",
        kindOfResult: "REAL_GAMES",
        configVersion: "demo",
        recomputingConfigVersion: false,
        verdict: "IMPROVED",
        reason: null,
        criteriaName: "demo",
        baselinePeriodStart: ago(120),
        baselinePeriodEnd: ago(60),
        before: value(1512, 1486, 1538, 84, 120, 60),
        after: value(1576, 1555, 1597, 96, 59, 0),
        change: {
          ratingPoints: 64,
          percentagePoints: null,
          relativePercent: null,
        },
      },
    ],
    benchmarks: [
      {
        conditions: { mode: "STANDARD" },
        area: "OVERALL",
        kindOfResult: "BENCHMARK_TESTS",
        verdict: "NO_RELIABLE_CHANGE",
        reason: null,
        criteriaName: "demo",
        labels: [],
        before: value(0.65, 0.43, 0.82, 20, 58, 58),
        after: value(0.75, 0.53, 0.89, 20, 12, 12),
        change: null,
      },
    ],
    training: [],
    timeSpent: [],
  };
}

function plan(minutes: number): PlanResponse {
  return {
    planId: PLAN_ID,
    parentPlanId: null,
    settingsVersionId: "demo",
    minutes,
    allocation: { PRACTICE: 3, REVIEW: 1 },
    reasons: { skills: { DEFENSE: ["WEAK_FIRST_EXPOSURE"] } },
    slots: PLAN_SLOTS.map((slot, ordinal) => ({
      ordinal,
      itemId: `demo-item-${slot.position}`,
      exerciseVersionId: `demo-ev-${slot.position}`,
      skill: "CALCULATION",
      depth: "TREE",
      difficultyBand: 3,
      purpose: slot.purpose,
      source: "CURATED",
      reasons: [],
    })),
    difficultySuggestion: null,
    recommendedLessons: [
      {
        lessonVersionId: "demo-lesson-smothered",
        theme: "smothered-mate",
        skill: "TACTICS",
        title: "The smothered mate",
      },
    ],
  };
}

const LESSONS: readonly LessonView[] = [
  {
    lessonVersionId: "demo-lesson-smothered",
    theme: "smothered-mate",
    skill: "TACTICS",
    title: "The smothered mate",
    sections: [
      {
        heading: "Make the king’s own army shut it in",
        body: "A queen sacrifice drags the rook next to the king. When every square around the king is taken by its own pieces, a knight check is mate.",
      },
    ],
    boards: [
      {
        ordinal: 0,
        rootFen: DEMO_POSITIONS.smothered.rootFen,
        lines: [[...DEMO_POSITIONS.smothered.lines[0]!]],
        caption: "Qg8+ forces the rook to g8, then Nf7 mates.",
      },
    ],
    practiceItems: [
      {
        ordinal: 0,
        exerciseVersionId: "demo-ev-smothered",
        label: "Find it yourself",
        positionId: "demo-pos-smothered",
        drill: "FIND_THE_WIN",
      },
    ],
  },
  {
    lessonVersionId: "demo-lesson-backrank",
    theme: "back-rank-mate",
    skill: "CALCULATION",
    title: "When the back rank is weak",
    sections: [
      {
        heading: "Look at the king’s way out",
        body: "Three unmoved pawns in front of a castled king leave it one row. Count who guards that row before you take a pawn somewhere else.",
      },
    ],
    boards: [
      {
        ordinal: 0,
        rootFen: DEMO_POSITIONS.backrank.rootFen,
        lines: [[...DEMO_POSITIONS.backrank.lines[0]!]],
        caption: "Qd1+ pulls the last defender away, then Rxd1 mates.",
      },
    ],
    practiceItems: [
      {
        ordinal: 0,
        exerciseVersionId: "demo-ev-backrank",
        label: "Find it yourself",
        positionId: "demo-pos-backrank",
        drill: "NEXT_MOVE",
      },
    ],
  },
];

const REPERTOIRE = {
  w: [
    ["rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", "e2e4"],
    ["rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2", "g1f3"],
    [
      "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
      "f1c4",
    ],
  ],
  b: [
    ["rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1", "c7c6"],
    ["rnbqkbnr/pp1ppppp/2p5/8/3PP3/8/PPP2PPP/RNBQKBNR b KQkq - 0 2", "d7d5"],
  ],
} as const;

function repertoire(side: "w" | "b") {
  return REPERTOIRE[side].map(([rootFen, moveUci], i) => ({
    moveId: `demo-rep-${side}-${i}`,
    side,
    positionKey: `demo-key-${side}-${i}`,
    rootFen,
    moveUci,
    source: "MANUAL",
    createdAt: ago(20 - i),
  }));
}

type Body = Record<string, unknown>;

function positionFrom(id: unknown): DemoPositionId {
  const name = String(id ?? "").replace(/^demo-(pos|ev|item)-/, "");
  return name in DEMO_POSITIONS ? (name as DemoPositionId) : "reti";
}

function modeFrom(body: Body): AssistanceMode {
  return body.mode === "GUIDED" || body.mode === "STRICT_OTB"
    ? body.mode
    : "STANDARD";
}

async function runRoute(
  run: DemoRun,
  action: string,
  method: string,
  body: Body,
): Promise<unknown> {
  switch (action) {
    case "":
      return startView(run);
    case "draft":
      return method === "PUT"
        ? { draftId: `${run.runId}-draft`, revision: 1, forked: false }
        : undefined;
    case "review":
      return review(run);
    case "receipt":
      return run.outcome ? receipt(run, run.outcome) : undefined;
    case "submissions": {
      const lines = playedLines(String(body.snapshot));
      run.submissions += 1;
      run.first ??= lines;
      run.checking = true;
      if (solvesDemoPosition(DEMO_POSITIONS[run.position], lines)) {
        resolve(
          run,
          run.submissions === 1
            ? "INITIAL_SUCCESS"
            : run.help === "NONE"
              ? "UNASSISTED_CORRECTION"
              : "ASSISTED_CORRECTION",
        );
      }
      return {
        submissionId: String(body.submissionId),
        jobId: `job-${run.runId}`,
        attemptIndex: run.submissions,
        duplicate: false,
      };
    }
    case "blind-check":
      return { runId: run.runId, confirmed: true };
    case "give-up":
      resolve(run, "GIVEN_UP");
      return {
        runId: run.runId,
        outcome: "GIVEN_UP",
        eventId: `${run.runId}-give-up`,
      };
    case "help":
      run.help = body.tier === "GEOMETRIC_HINT" ? "GEOMETRIC_HINT" : "PINPOINT";
      return { stage: "PINPOINT", ...(await pinpoint(run)) };
    case "challenges":
      run.help = "SPARRING";
      return { stage: "SPARRING", ...(await sparring(run)) };
    case "keep":
      if (!state.kept.includes(run.position)) state.kept.push(run.position);
      return {
        kept: true,
        itemId: `demo-item-${run.position}`,
        runId: run.runId,
      };
    default:
      return undefined;
  }
}

async function sparringAttempt(run: DemoRun, moves: string[]) {
  const spot = DEMO_POSITIONS[run.position];
  const { currentFen } = await sparring(run);
  const right = spot.lines.some((line) => line[2] === moves[0]);
  if (right) resolve(run, "ASSISTED_CORRECTION");
  return {
    challengeId: run.runId,
    attemptId: `${run.runId}-attempt`,
    runId: run.runId,
    legal: true,
    resultingFen: currentFen,
    repaired: right,
    resolved: right,
    message: "That is not the move you stopped before. Try again.",
  };
}

async function answer(
  method: string,
  path: string,
  query: URLSearchParams,
  body: Body,
): Promise<unknown> {
  const [, first = "", second = "", third = "", , fifth = ""] = path.split("/");
  const route = `${method} ${path}`;
  switch (route) {
    case "GET /session":
      return SESSION;
    case "POST /session/sign-out":
      leaveDemo();
      return { signedOut: true };
    case "GET /billing/entitlement":
      return entitlement();
    case "GET /billing/plans":
      return { plans: getFixturePlanData("signed").plans };
    case "GET /games":
      return games();
    case "GET /games/baselines":
      return { configVersion: "demo", baselines: baselines() };
    case "GET /personal":
      return {
        items: state.personal.map(({ position, attempted }) => ({
          exerciseVersionId: `demo-ev-${position}`,
          positionId: `demo-pos-${position}`,
          createdAt: ago(1),
          attempted,
        })),
      };
    case "GET /progression":
      return progression();
    case "GET /progress/summary":
      return progressSummary();
    case "GET /practice/queue":
      return { available: 5, reportedLimit: 50 };
    case "GET /practice/level":
      return state.practiceLevel ?? { level: "MEDIUM", source: null };
    case "PUT /practice/level":
      state.practiceLevel = { level: String(body.level), source: "PLAYER" };
      return state.practiceLevel;
    case "POST /practice/next":
      return begin("smothered", modeFrom(body), "REVIEW");
    case "GET /goals":
      return { goals: state.goals, consistency: state.consistency };
    case "PUT /goals/weekly-target":
      state.consistency = {
        ...state.consistency,
        enabled: Boolean(body.enabled),
        currentTargetDays: Number(body.targetDays),
      };
      return { consistency: state.consistency };
    case "GET /kept":
      return {
        keptPositions: state.kept.map((position, i) => ({
          itemId: `demo-item-${position}`,
          keptAt: ago(i + 2),
          available: true,
          exerciseVersionId: `demo-ev-${position}`,
          positionId: `demo-pos-${position}`,
          drill: "MIXED",
        })),
      };
    case "GET /lessons":
      return {
        lessons: LESSONS.map((lesson) => ({
          theme: lesson.theme,
          skill: lesson.skill ?? "TACTICS",
          title: lesson.title,
          lessonVersionId: lesson.lessonVersionId,
          boards: lesson.boards?.length ?? 0,
          practiceItems: lesson.practiceItems.length,
        })),
      };
    case "GET /benchmarks/status":
      return {
        ...getFixtureTrainData("signed", "w").benchmarkStatus,
        baselineExists: true,
      };
    case "GET /benchmarks/results":
      return { results: getFixtureTrainData("signed", "w").benchmarkResults };
    case "GET /repertoire":
      return { moves: repertoire(query.get("side") === "b" ? "b" : "w") };
    case "GET /repertoire/proposals":
      return { proposals: [], exposuresRecorded: 0 };
    case "GET /archive": {
      const items: ArchiveEntryView[] = state.archive.flatMap((runId) => {
        const run = state.runs[runId];
        return run?.outcome && run.resolvedAt
          ? [
              {
                runId,
                resolvedAt: run.resolvedAt,
                mode: run.mode,
                drill: run.drill,
                outcome: run.outcome,
              },
            ]
          : [];
      });
      return { items, nextCursor: null };
    }
    case "GET /runs":
      return { runs: [] };
    case "POST /runs":
      return begin(
        positionFrom(body.positionId),
        modeFrom(body),
        body.purpose === "REVIEW" ? "REVIEW" : "PRACTICE",
      );
    case "POST /plans":
      return plan(Number(body.minutes) || 25);
  }

  if (first === "runs") {
    const run = state.runs[second];
    return run ? runRoute(run, third, method, body) : undefined;
  }
  if (first === "jobs") {
    const run = state.runs[second.replace(/^job-/, "")];
    if (run) run.checking = false;
    return { kind: "AUDIT", state: "COMPLETE" };
  }
  if (first === "help") {
    return { eventId: second, acknowledgedAtMs: Date.now() };
  }
  if (first === "challenges") {
    const run = state.runs[second];
    return run ? sparringAttempt(run, body.moves as string[]) : undefined;
  }
  if (first === "plans" && third === "slots" && fifth === "runs") {
    const slot = PLAN_SLOTS[Number(path.split("/")[4])];
    return slot
      ? begin(slot.position, modeFrom(body), slot.purpose)
      : undefined;
  }
  if (first === "lessons") {
    const lesson = LESSONS.find(
      (l) => l.theme === second || l.lessonVersionId === second,
    );
    if (!lesson) return undefined;
    return third === "items"
      ? begin(
          positionFrom(lesson.practiceItems[0]!.positionId),
          modeFrom(body),
          "PRACTICE",
        )
      : lesson;
  }
  if (first === "games" && third === "measures") {
    return getFixtureGameMeasures(second);
  }
  if (first === "kept" && method === "DELETE") {
    state.kept = state.kept.filter((p) => `demo-item-${p}` !== second);
    return { removed: true, itemId: second };
  }
  if (first === "goals" && method === "DELETE") {
    state.goals = state.goals.filter((g) => g.goalId !== second);
    return { ended: true };
  }
  return undefined;
}

const reply = (status: number, data: unknown) =>
  new Response(JSON.stringify(data), {
    status,
    headers: { "Content-Type": "application/json" },
  });

function seedToday(): void {
  const finished = state.runs["demo-1"]!;
  saveRunStart(startView(finished));
  const queue: SessionQueueState = {
    sessionId: PLAN_ID,
    mode: "STANDARD",
    planId: PLAN_ID,
    minutes: 25,
    currentIndex: 1,
    startedAtMs: Date.now() - 6 * 60_000,
    entries: PLAN_SLOTS.map((slot, ordinal) => ({
      runId: ordinal === 0 ? finished.runId : null,
      positionId: null,
      exerciseVersionId: `demo-ev-${slot.position}`,
      drill: "MIXED",
      purpose: slot.purpose,
      label: `Position ${ordinal + 1}`,
      source: "plan",
      minutes: 6,
      planId: PLAN_ID,
      ordinal,
      ...(ordinal === 0
        ? {
            outcome: "ASSISTED_CORRECTION",
            initialFault: "OPTIMISTIC_STOPPING_SHORT",
          }
        : {}),
    })),
  };
  saveSessionQueue(queue);
}

/** Answers every API call in the browser, so demo data never reaches the server. */
export function installDemo(): void {
  setActivePrincipalScope(PRINCIPAL);
  const stored = window.localStorage.getItem(DEMO_STATE_KEY);
  if (stored) {
    state = JSON.parse(stored) as DemoState;
  } else {
    state = freshState();
    save();
    seedToday();
  }

  const realFetch = window.fetch.bind(window);
  window.fetch = async (input, init) => {
    const url = new URL(
      input instanceof Request ? input.url : String(input),
      window.location.href,
    );
    if (!url.pathname.startsWith("/api/")) return realFetch(input, init);
    const method = init?.method ?? "GET";
    const body =
      typeof init?.body === "string" ? (JSON.parse(init.body) as Body) : {};
    const data = await answer(
      method,
      decodeURIComponent(url.pathname.slice("/api".length)),
      url.searchParams,
      body,
    );
    if (isDemoOn()) save();
    return data === undefined
      ? reply(method === "GET" ? 404 : 503, {
          error: { code: "DEMO_ONLY", retryable: false },
        })
      : reply(200, data);
  };
}
