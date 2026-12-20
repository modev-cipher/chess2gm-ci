import type {
  LearnerReviewView,
  ReceiptView,
  RunStartView,
} from "@chess2gm/contracts";
import type {
  BenchmarkResultView,
  BenchmarkStatus,
  BillingPlan,
  ConsistencySummary,
  EntitlementView,
  GameBaselineView,
  GameMeasuresResponse,
  GamesListResponse,
  GoalView,
  KeptListResponse,
  LessonCatalogItem,
  LessonView,
  PersonalListResponse,
  PlanResponse,
  PlayOutAttemptView,
  RepertoireMove,
  RepertoireProposal,
  SessionState,
} from "../api/schemas";
import type { SessionQueueState } from "../features/capture/localStore";
import type { LedgerRowData } from "../components/Ledger";
import type { AssistanceMode, FixturePreset } from "../lib/router";

export type Status = "up" | "flat" | "down" | "none";
export type Fraction = { n: number; of: number };

export type ProgressHero =
  | {
      kind: "rating";
      source: string;
      now: number;
      was: number;
      delta: number;
      status: Status;
      word: string;
      tip: string;
      periodLabel: string | null;
      goal: number | null;
      nowRange: [number, number] | null;
      wasRange: [number, number] | null;
    }
  | {
      kind: "rate";
      source: string;
      nowPct: number;
      wasPct: number;
      status: Status;
      word: string;
      tip: string;
      periodLabel: string | null;
      sample: { before: number; after: number };
    }
  | {
      kind: "forming";
      modeLabel: string;
      n: number;
      of: number;
      tip: string;
      realGames: {
        label: string;
        action: { label: string; href: string } | null;
      };
    };

export interface TrainingView {
  tests:
    | { kind: "none" }
    | { kind: "baseline"; was: Fraction }
    | {
        kind: "compare";
        now: Fraction;
        was: Fraction;
        word: string;
        tip: string;
      };
  practice:
    | { kind: "none" }
    | { kind: "forming"; n: number; of: number }
    | {
        kind: "rates";
        decisions: Fraction;
        lines: Fraction | null;
        tip: string;
      };
  misses: Array<{ title: string } & Fraction> | null;
  stick: Array<{ title: string } & Fraction> | null;
  skills?: Array<{
    skill: string;
    label: string;
    assessedSample: number;
    fullCount: number;
    band: string;
    provisional: boolean;
  }> | null;
  trees: {
    was: number[][];
    now: number[][] | null;
    depth: [number, number | null];
    cand: [number, number | null];
  } | null;
}

export interface TodayQueueItem {
  kind: "New" | "Review" | null;
  finished?: boolean | undefined;
  runId?: string | null | undefined;
}

export interface TodayGame {
  id: string;
  platform: string;
  timeControlClass: string;
  playerColor: string;
  gameResult: string;
  playedAt: string | null;
}

export interface TodayViewModel {
  dateLabel: string;
  isGuest: boolean;
  tiles: TodayQueueItem[];
  minutes: number | null;
  dueReviews: {
    retention: number;
    transfer: number;
    maintenance: number;
  };
  startLabel: string;
  openRun: { runId: string; startedAt: string; mode: AssistanceMode } | null;
  keptReady: number;
  momentsWaiting: number;
  games: TodayGame[];
}

export interface ProgressViewModel {
  subtitle: string;
  hero: ProgressHero;
  next: {
    title: string;
    miss: Fraction | null;
    sub: string | null;
    actionLabel: string;
    href: string;
    also: string | null;
  };
  defaultMode: AssistanceMode;
  training: Record<AssistanceMode, TrainingView>;
  consistency: {
    enabled: boolean;
    streakWeeks: number;
    currentDays: number;
    targetDays: number;
    weeks: Array<{
      label: string;
      activeDays: number;
      targetDays: number;
      now: boolean;
      beforeStart: boolean;
    }>;
  };
}

export const LANDING_EXAMPLE_LEDGER: LedgerRowData[] = [
  {
    kind: "strip",
    title: "Real games",
    sub: "Lichess rapid",
    scale: [1440, 1720],
    then: { v: 1512, lo: 1486, hi: 1538 },
    now: { v: 1576, lo: 1555, hi: 1597 },
    goal: { v: 1700, tag: "Goal 1700" },
    verdict: {
      kind: "up",
      word: "Improved",
      note: "+64 points",
      tip: "The ranges no longer overlap. 84 games before your baseline, 96 since. Fetched 16 Nov.",
    },
  },
  {
    kind: "strip",
    title: "Unseen tests",
    sub: "Calculation, 20 positions",
    scale: [0, 20],
    then: { v: 13, lo: 9, hi: 17 },
    now: { v: 15, lo: 11, hi: 18 },
    unit: "of 20",
    verdict: {
      kind: "flat",
      word: "No reliable change yet",
      note: "Ranges overlap",
      tip: "Positions you have never seen, in Standard. Next test opens 13 Dec.",
    },
  },
  {
    kind: "shares",
    title: "Practice",
    sub: "First attempts",
    shares: [
      { n: 31, of: 48, nm: "Decisions" },
      { n: 26, of: 43, nm: "Lines held" },
    ],
    verdict: {
      kind: "practice",
      word: "Practice",
      note: "Not proof of improvement",
      tip: "Positions get harder as you improve, so practice rates can fall while you get better.",
    },
  },
];

const TREES_WAS: number[][] = [
  [3],
  [2],
  [3],
  [2, 1],
  [3],
  [2],
  [4],
  [3],
  [2],
  [3],
];

const TREES_NOW: number[][] = [
  [5, 3],
  [4, 4],
  [5],
  [5, 2, 3],
  [4, 3],
  [5, 4],
  [3, 3],
  [5, 3],
  [6, 2],
  [5, 3],
];

const WEEK_LABELS = [
  "6 Oct",
  "13 Oct",
  "20 Oct",
  "27 Oct",
  "3 Nov",
  "10 Nov",
  "17 Nov",
  "This week",
];

function makeProgressWeeks(
  days: number[],
  joinedIndex = 0,
): ProgressViewModel["consistency"]["weeks"] {
  const last = days.length - 1;
  return days.map((activeDays, i) => ({
    label: WEEK_LABELS[i] ?? `W${i + 1}`,
    activeDays,
    targetDays: 3,
    now: i === last,
    beforeStart: i < joinedIndex,
  }));
}

export const FIXTURE_DATE = "Thursday, 26 November";

export const FIXTURE_CONSISTENCY: ConsistencySummary = {
  enabled: true,
  timezone: "UTC",
  currentStreakWeeks: 1,
  currentWeekActiveDays: 2,
  currentTargetDays: 3,
  recentWeeks: [],
};

export function getFixtureSession(preset: FixturePreset): SessionState {
  if (preset === "signedout") return { kind: "SIGNED_OUT" };
  if (preset === "guest" || preset === "start")
    return { kind: "GUEST", principalId: "guest-fixture" };
  return {
    kind: "ACCOUNT",
    accountId: "acct-fixture",
    principalId: "prin-fixture",
    linkedPrincipalIds: ["prin-fixture"],
    expiresAt: "2027-01-01T00:00:00Z",
    guestDecisionPending: preset === "guest-decision",
    guestSetAside: preset === "parked",
    tier: preset === "plan" ? "FREE" : "PRO",
  };
}

export function getFixtureToday(preset: FixturePreset): TodayViewModel {
  const guest = preset === "guest";
  const tiles: TodayQueueItem[] = guest
    ? [{ kind: "New" }, { kind: "New" }, { kind: "New" }]
    : [
        { kind: "New", finished: true, runId: "fx-run-finished" },
        { kind: "New" },
        { kind: "Review" },
        { kind: "New" },
      ];
  return {
    dateLabel: FIXTURE_DATE,
    isGuest: guest,
    tiles,
    minutes: null,
    dueReviews: guest
      ? { retention: 0, transfer: 0, maintenance: 0 }
      : { retention: 1, transfer: 0, maintenance: 0 },
    startLabel: guest ? "Start session" : "Continue session",
    openRun: null,
    keptReady: guest ? 0 : 1,
    momentsWaiting: guest ? 0 : 2,
    games: guest
      ? []
      : [
          {
            id: "fx-game-1",
            platform: "LICHESS",
            timeControlClass: "RAPID",
            playerColor: "w",
            gameResult: "1-0",
            playedAt: "2026-11-24T18:00:00Z",
          },
          {
            id: "fx-game-2",
            platform: "CHESS_COM",
            timeControlClass: "BLITZ",
            playerColor: "b",
            gameResult: "1/2-1/2",
            playedAt: "2026-11-23T18:00:00Z",
          },
        ],
  };
}

export function getFixtureProgress(preset: FixturePreset): ProgressViewModel {
  if (preset === "forming") {
    const emptyTraining: TrainingView = {
      tests: { kind: "none" },
      practice: { kind: "none" },
      misses: null,
      stick: null,
      trees: {
        was: TREES_WAS.slice(0, 7),
        now: null,
        depth: [3, null],
        cand: [1, null],
      },
    };
    return {
      subtitle: "Your baseline is forming",
      hero: {
        kind: "forming",
        modeLabel: "Standard",
        n: 7,
        of: 20,
        tip: "Each mode keeps its own baseline. This one is for your default mode, set in Settings. Only first attempts on new positions count.",
        realGames: {
          label: "Real games: not imported yet",
          action: { label: "Import games", href: "/games" },
        },
      },
      next: {
        title: "Today's session",
        miss: null,
        sub: "Continue your daily practice",
        actionLabel: "Continue",
        href: "/today",
        also: null,
      },
      defaultMode: "STANDARD",
      training: {
        GUIDED: { ...emptyTraining, trees: null },
        STANDARD: emptyTraining,
        STRICT_OTB: { ...emptyTraining, trees: null },
      },
      consistency: {
        enabled: true,
        streakWeeks: 0,
        currentDays: 2,
        targetDays: 3,
        weeks: makeProgressWeeks([0, 0, 0, 0, 0, 0, 0, 2], 7),
      },
    };
  }

  return {
    subtitle: "Against your baseline from Aug–Sep",
    hero: {
      kind: "rating",
      source: "Your Lichess rapid rating",
      now: 1576,
      was: 1512,
      delta: 64,
      status: "up",
      word: "Improving",
      tip: "84 games in your baseline, 96 since. The ranges no longer overlap, so this is more than normal variation.",
      periodLabel: "Aug–Sep",
      goal: 1700,
      nowRange: [1555, 1597],
      wasRange: [1486, 1538],
    },
    next: {
      title: "Check forcing replies",
      miss: { n: 6, of: 14 },
      sub: null,
      actionLabel: "Practise",
      href: "/session?mode=STANDARD",
      also: "2 reviews due too",
    },
    defaultMode: "STANDARD",
    training: {
      GUIDED: {
        tests: { kind: "baseline", was: { n: 14, of: 20 } },
        practice: {
          kind: "rates",
          decisions: { n: 18, of: 24 },
          lines: { n: 15, of: 22 },
          tip: "Practice isn't proof of improvement: positions get harder as you improve, so these can fall while you get better. Not counted: 1 open, 0 abandoned.",
        },
        misses: [
          { title: "Checks", n: 2, of: 8 },
          { title: "Captures back", n: 1, of: 6 },
        ],
        stick: [
          { title: "Same positions", n: 4, of: 6 },
          { title: "Related positions", n: 2, of: 4 },
        ],
        trees: {
          was: TREES_WAS.slice(0, 8),
          now: null,
          depth: [3, null],
          cand: [1, null],
        },
      },
      STANDARD: {
        tests: {
          kind: "compare",
          now: { n: 15, of: 20 },
          was: { n: 13, of: 20 },
          word: "No reliable change yet",
          tip: "Baseline likely 9 to 17 of 20. Now likely 11 to 18 of 20. Positions you have never seen and never train on.",
        },
        practice: {
          kind: "rates",
          decisions: { n: 31, of: 48 },
          lines: { n: 26, of: 43 },
          tip: "Practice isn't proof of improvement: positions get harder as you improve, so these can fall while you get better. Not counted: 2 open, 1 abandoned.",
        },
        misses: [
          { title: "Checks", n: 6, of: 14 },
          { title: "Captures back", n: 3, of: 11 },
          { title: "Quiet moves", n: 2, of: 9 },
          { title: "Defensive saves", n: 1, of: 6 },
        ],
        stick: [
          { title: "Same positions", n: 6, of: 15 },
          { title: "Related positions", n: 3, of: 5 },
        ],
        skills: [
          {
            skill: "CALCULATION",
            label: "Calculation",
            assessedSample: 18,
            fullCount: 12,
            band: "SIMILAR",
            provisional: false,
          },
          {
            skill: "TACTICS",
            label: "Tactics",
            assessedSample: 16,
            fullCount: 13,
            band: "STRONGER",
            provisional: false,
          },
          {
            skill: "DEFENSE",
            label: "Defense",
            assessedSample: 11,
            fullCount: 4,
            band: "WEAKER",
            provisional: false,
          },
          {
            skill: "ENDGAME",
            label: "Endgame",
            assessedSample: 4,
            fullCount: 3,
            band: "NOT_ENOUGH_EVIDENCE",
            provisional: true,
          },
          {
            skill: "EVALUATION",
            label: "Evaluation",
            assessedSample: 5,
            fullCount: 3,
            band: "NOT_ENOUGH_EVIDENCE",
            provisional: true,
          },
          {
            skill: "STRATEGY",
            label: "Strategy",
            assessedSample: 3,
            fullCount: 2,
            band: "NOT_ENOUGH_EVIDENCE",
            provisional: true,
          },
        ],
        trees: {
          was: TREES_WAS,
          now: TREES_NOW,
          depth: [3, 5],
          cand: [1, 2],
        },
      },
      STRICT_OTB: {
        tests: { kind: "none" },
        practice: { kind: "forming", n: 6, of: 10 },
        misses: null,
        stick: null,
        trees: {
          was: TREES_WAS.slice(0, 6),
          now: null,
          depth: [2, null],
          cand: [1, null],
        },
      },
    },
    consistency: {
      enabled: true,
      streakWeeks: 4,
      currentDays: 2,
      targetDays: 3,
      weeks: makeProgressWeeks([3, 3, 1, 3, 4, 3, 3, 2], 0),
    },
  };
}

const FX_START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const FX_AFTER_E4_FEN =
  "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
const FX_ITALIAN_FEN =
  "r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/3P1N2/PPP2PPP/RNBQK2R w KQkq - 1 5";

export interface FixtureWorkbenchState {
  runStart: RunStartView;
  review: LearnerReviewView;
  receipt?: ReceiptView;
  playOut?: PlayOutAttemptView;
  entitlement?: EntitlementView;
  draftSnapshot?: string;
}

const FX_PRO_ENTITLEMENT: EntitlementView = {
  tier: "PRO",
  source: "STRIPE",
  validUntil: null,
  subscriptionStatus: "ACTIVE",
  cancelAtPeriodEnd: false,
  currentPeriodEnd: null,
  graceUntil: null,
  features: {
    dailyAuditLimit: 100,
    dailyAuditsUsed: 2,
    dailyImmediateLimit: 100,
    dailyImportsLimit: 20,
    dailyImportsUsed: 1,
    maxImportGames: 1000,
    gameAnalysisMonthlyLimit: 100,
    benchmarks: true,
    adaptiveQueues: true,
    playOut: true,
    recall: true,
  },
};

export function getFixtureWorkbench(
  preset: FixturePreset,
): FixtureWorkbenchState | null {
  const mkStart = (
    mode: "GUIDED" | "STANDARD" | "STRICT_OTB",
    rootFen = FX_ITALIAN_FEN,
  ): RunStartView => ({
    runId: `fx-run-${preset}`,
    mode,
    drill: "MIXED",
    position: {
      positionId: "fx-pos-1",
      rootFen,
      history: { startFen: rootFen, moves: [], completeness: "COMPLETE" },
    },
    runContext: {
      purpose: "PRACTICE",
      effectiveReviewPolicy: "STAGED",
      countsTowardMastery: true,
    },
    exercise: null,
  });

  if (
    preset === "workbench-guided" ||
    preset === "workbench-standard" ||
    preset === "workbench-strict" ||
    preset === "workbench-closed"
  ) {
    const mode =
      preset === "workbench-guided"
        ? "GUIDED"
        : preset === "workbench-strict"
          ? "STRICT_OTB"
          : "STANDARD";
    const base = mkStart(mode);
    const runStart: RunStartView =
      preset === "workbench-closed"
        ? {
            ...base,
            exercise: {
              interaction: "SINGLE",
              answerKind: "CLOSED_ANSWER",
              prompt: {
                question: "Assess the static balance of this endgame.",
                closedAnswer: { type: "BAND", options: [] },
                reasons: [],
                freeTextReason: false,
              },
            },
          }
        : base;
    return {
      runStart,
      review: {
        schemaVersion: "2.0.0",
        stage: "ANALYZING",
        runId: `fx-run-${preset}`,
        mode,
        latestSubmissionId: null,
        attemptIndex: null,
        jobId: null,
        retryAfterMs: null,
        actions: ["SUBMIT", "LEAVE", "GIVE_UP"],
      },
      entitlement: FX_PRO_ENTITLEMENT,
    };
  }

  if (preset === "auditing") {
    return {
      runStart: mkStart("STANDARD", FX_START_FEN),
      review: {
        schemaVersion: "2.0.0",
        stage: "AUDITING",
        runId: "fx-run-auditing",
        mode: "STANDARD",
        latestSubmissionId: "fx-sub-1",
        attemptIndex: 1,
        jobId: "fx-job-1",
        retryAfterMs: 1200,
        actions: ["LEAVE", "GIVE_UP"],
      },
    };
  }

  if (preset === "blind-check") {
    return {
      runStart: mkStart("STANDARD", FX_START_FEN),
      review: {
        schemaVersion: "2.0.0",
        stage: "BLIND_CHECK",
        runId: "fx-run-blind",
        mode: "STANDARD",
        submissionId: "fx-sub-1",
        attemptIndex: 1,
        prompt: "REVIEW_YOUR_ANALYSIS",
        actions: ["CONFIRM", "REVISE", "LEAVE", "GIVE_UP"],
      },
    };
  }

  if (preset === "self-check") {
    return {
      runStart: mkStart("STANDARD", FX_START_FEN),
      review: {
        schemaVersion: "2.0.0",
        stage: "SELF_CHECK",
        runId: "fx-run-self",
        mode: "STANDARD",
        attemptIndex: 1,
        submissionId: "fx-sub-1",
        auditId: "fx-audit-1",
        prompt: "RECHECK_YOUR_ANALYSIS",
        actions: ["EDIT", "RETRY", "REQUEST_HELP", "LEAVE", "GIVE_UP"],
      },
    };
  }

  if (preset === "pinpoint") {
    return {
      runStart: mkStart("STANDARD", FX_START_FEN),
      review: {
        schemaVersion: "2.0.0",
        stage: "PINPOINT",
        runId: "fx-run-pinpoint",
        mode: "STANDARD",
        breakdownNodeId: "n1",
        faultIds: ["fx-fault-1"],
        currentFen: FX_AFTER_E4_FEN,
        question: "Check Black's central break from this position.",
        highlightSquares: ["e4", "d5"],
        submissionId: "fx-sub-1",
        auditId: "fx-audit-1",
        assistanceEventId: "fx-help-1",
        assistanceTier: "GEOMETRIC_HINT",
      },
    };
  }

  if (preset === "sparring") {
    return {
      runStart: mkStart("STANDARD", FX_START_FEN),
      review: {
        schemaVersion: "2.0.0",
        stage: "SPARRING",
        runId: "fx-run-sparring",
        mode: "STANDARD",
        challengeId: "fx-chal-1",
        submissionId: "fx-sub-1",
        auditId: "fx-audit-1",
        assistanceEventId: "fx-help-1",
        currentFen: FX_AFTER_E4_FEN,
        question: "Play the strongest reply against 1.e4.",
        actions: ["MOVE", "REQUEST_HINT", "LEAVE", "GIVE_UP"],
      },
    };
  }

  if (preset === "receipt") {
    const receipt: ReceiptView = {
      schemaVersion: "2.0.0",
      runId: "fx-run-receipt",
      mode: "STANDARD",
      rootFen: FX_START_FEN,
      resolution: {
        runId: "fx-run-receipt",
        mode: "STANDARD",
        initialSubmissionId: "fx-sub-1",
        initialAuditId: "fx-audit-1",
        finalSubmissionId: "fx-sub-1",
        outcome: "INITIAL_SUCCESS",
        verification: {
          kind: "SUBMISSION",
          submissionId: "fx-sub-1",
          auditId: "fx-audit-1",
        },
        resolvedAtMs: 2500,
        assistanceEventIds: [],
      },
      initialAudit: {
        schemaVersion: "2.0.0",
        auditId: "fx-audit-1",
        submissionId: "fx-sub-1",
        mode: "STANDARD",
        inputSha256:
          "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        evaluatorManifestSha256:
          "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        auditPurpose: "INITIAL",
        sequence: 1,
        createdAtMs: 1500,
        supersedesAuditId: null,
        status: "COMPLETE",
        primaryFault: null,
        faults: [],
        coverage: { required: ["n1"], assessed: ["n1"] },
        grade: null,
        objectiveScore: {
          kind: "CP",
          cp: 30,
          perspective: "ROOT_SIDE",
          bound: "EXACT",
        },
        humanPolicy: null,
      },
      finalAudit: null,
      challenges: [],
      playerLines: [["e2e4", "e7e5"]],
      bestLine: ["e2e4", "c7c5", "g1f3"],
      alternatives: [
        {
          moves: ["d2d4", "d7d5"],
          creditPoints: 1.5,
          label: "Sound queen pawn alternative",
        },
      ],
      gradeBreakdown: [
        {
          slotId: "main",
          nodeId: "n1",
          required: true,
          status: "MATCHED",
          points: 2,
          limitation: null,
        },
      ],
      summary:
        "Your Attempt 1 main line held up against Black's critical tries.",
    };
    return {
      runStart: mkStart("STANDARD", FX_START_FEN),
      review: { ...receipt, stage: "RECEIPT" },
      receipt,
      entitlement: FX_PRO_ENTITLEMENT,
    };
  }

  if (preset === "immediate") {
    return {
      runStart: mkStart("GUIDED", FX_START_FEN),
      review: {
        stage: "IMMEDIATE_REVIEW",
        runId: "fx-run-imm",
        mode: "GUIDED",
        decision: "FULL",
        justification: "FULL",
        acceptedMoves: ["e2e4", "d2d4"],
        correctAnswer: null,
        keyReply: "c7c5",
        explanation: "White claims the center cleanly.",
        resolutionOutcome: "INITIAL_SUCCESS",
      },
    };
  }

  if (preset === "playout") {
    return {
      runStart: mkStart("STANDARD", FX_START_FEN),
      review: {
        schemaVersion: "2.0.0",
        stage: "RECEIPT",
        runId: "fx-run-playout",
        mode: "STANDARD",
        rootFen: FX_START_FEN,
        resolution: {
          runId: "fx-run-playout",
          mode: "STANDARD",
          initialSubmissionId: "fx-sub-1",
          initialAuditId: "fx-audit-1",
          finalSubmissionId: "fx-sub-1",
          outcome: "INITIAL_SUCCESS",
          verification: {
            kind: "SUBMISSION",
            submissionId: "fx-sub-1",
            auditId: "fx-audit-1",
          },
          resolvedAtMs: 2500,
          assistanceEventIds: [],
        },
        initialAudit: null,
        finalAudit: null,
        challenges: [],
        playerLines: [],
        bestLine: ["e2e4", "e7e5"],
        alternatives: [],
        gradeBreakdown: null,
        summary: "Play out active.",
      },
      playOut: {
        attemptId: "fx-po-1",
        runId: "fx-run-playout",
        mode: "STANDARD",
        targetBand: "WIN",
        state: "ACTIVE",
        rootFen: FX_START_FEN,
        currentFen: FX_AFTER_E4_FEN,
        lastMove: "e2e4",
        playerMoves: ["e2e4"],
        engineMoves: [],
        ply: 1,
        startedAtMs: 1000,
        endedAtMs: null,
        outcome: null,
        outcomeSummary: null,
        movesToOutcome: null,
        sourceGame: null,
        engineVerificationPending: false,
      },
      entitlement: FX_PRO_ENTITLEMENT,
    };
  }

  return null;
}

export function getFixtureSessionSummary(preset: FixturePreset): {
  queue: SessionQueueState;
  consistency: ConsistencySummary;
} | null {
  if (preset !== "summary") return null;
  return {
    queue: {
      sessionId: "fx-ses-1",
      mode: "STANDARD",
      planId: "fx-plan-1",
      minutes: 25,
      currentIndex: 2,
      startedAtMs: Date.now() - 18 * 60000,
      entries: [
        {
          runId: "fx-run-receipt",
          positionId: "fx-pos-1",
          exerciseVersionId: "ev-1",
          drill: "MIXED",
          purpose: "PRACTICE",
          label: "Position 1",
          source: "plan",
          minutes: 10,
          outcome: "INITIAL_SUCCESS",
          initialFault: null,
        },
        {
          runId: "fx-run-2",
          positionId: "fx-pos-2",
          exerciseVersionId: "ev-2",
          drill: "MIXED",
          purpose: "REVIEW",
          label: "Position 2",
          source: "plan",
          minutes: 10,
          outcome: "ASSISTED_CORRECTION",
          initialFault: "MISSED_OPPONENT_INTERMEZZO",
        },
      ],
    },
    consistency: FIXTURE_CONSISTENCY,
  };
}

export function getFixtureTrainData(
  _preset: FixturePreset,
  side: "w" | "b",
): {
  entitlement: EntitlementView;
  plan: PlanResponse;
  personal: PersonalListResponse;
  kept: KeptListResponse;
  lessons: LessonCatalogItem[];
  lesson: LessonView;
  benchmarkStatus: BenchmarkStatus;
  benchmarkResults: BenchmarkResultView[];
  repertoireMoves: RepertoireMove[];
  repertoireProposals: RepertoireProposal[];
} {
  return {
    entitlement: FX_PRO_ENTITLEMENT,
    plan: {
      planId: "fx-plan-train",
      parentPlanId: null,
      settingsVersionId: "sv-1",
      minutes: 25,
      allocation: { PRACTICE: 2, REVIEW: 1 },
      reasons: { skills: { CALCULATION: ["WEAK_FIRST_EXPOSURE"] } },
      slots: [],
      difficultySuggestion: null,
      recommendedLessons: [
        {
          lessonId: "les-fork",
          lessonVersionId: "lv-fork-1",
          theme: "fork",
          skill: "TACTICS",
          title: "Knight Forks on Key Squares",
          reason: "WEAK_THEME_FIRST_EXPOSURE",
          errorRate: 0.45,
          sampleSize: 11,
        },
      ],
    },
    personal: {
      items: [
        {
          exerciseVersionId: "ev-fx-1",
          positionId: "pos-fx-1",
          createdAt: "2026-11-25T10:00:00Z",
          attempted: false,
        },
      ],
    },
    kept: {
      keptPositions: [
        {
          itemId: "fx-item-kept",
          keptAt: "2026-11-24T10:00:00Z",
          available: true,
          exerciseVersionId: "ev-fx-kept",
          positionId: "pos-fx-kept",
          drill: "MIXED",
        },
      ],
    },
    lessons: [
      {
        theme: "fork",
        skill: "TACTICS",
        title: "Knight Forks on Key Squares",
        lessonVersionId: "lv-fork-1",
        boards: 1,
        practiceItems: 1,
      },
    ],
    lesson: {
      lessonId: "les-fork",
      lessonVersionId: "lv-fork-1",
      versionNumber: 1,
      theme: "fork",
      skill: "TACTICS",
      title: "Knight Forks on Key Squares",
      sections: [
        {
          heading: "Double Attack Geometry",
          body: "Look for squares where a knight simultaneously attacks king and undefended heavy pieces.",
        },
      ],
      boards: [
        {
          ordinal: 0,
          rootFen: "r3k3/8/8/3N4/8/8/8/6K1 w - - 0 1",
          lines: [["d5c7", "e8d7", "c7a8"]],
          caption: "Nc7+ forks the king and rook on a8.",
        },
      ],
      practiceItems: [
        {
          ordinal: 0,
          exerciseVersionId: "ev-fork-1",
          label: "Fork practice 1",
          positionId: "pos-fork-1",
          drill: "FIND_THE_WIN",
        },
      ],
      exposuresRecorded: 0,
    },
    benchmarkStatus: {
      baselineExists: false,
      openSessionBlockId: null,
      nextEligibleAt: null,
      retestAllowedNow: false,
      unseenFormAvailable: true,
      unseenFormCount: 2,
      minIntervalDays: 28,
      labelKey: "UNSEEN_BENCHMARK",
    },
    benchmarkResults: [
      {
        resultId: "fx-br-1",
        blockId: "fx-blk-1",
        formId: "fx-form-1",
        formFamily: "STANDARD",
        kind: "BASELINE",
        conditions: { mode: "STANDARD" },
        figures: {
          totalItems: 20,
          assessed: 20,
          unassessed: 0,
          repeatExposure: 0,
          score: 14,
          maxScore: 20,
          accuracy: 0.7,
        },
        servedMembers: 20,
        comparableWith: [],
        labels: ["UNSEEN_BENCHMARK"],
        labelNote: null,
        createdAt: "2026-11-18T10:00:00Z",
      },
    ],
    repertoireMoves: [
      {
        moveId: "fx-rm-1",
        side,
        positionKey: "fx-pk-1",
        rootFen: FX_START_FEN,
        moveUci: side === "w" ? "e2e4" : "c7c5",
        source: "MANUAL",
        createdAt: "2026-11-20T10:00:00Z",
      },
    ],
    repertoireProposals: [
      {
        side,
        positionKey: "fx-pk-prop",
        rootFen: FX_AFTER_E4_FEN,
        moves: [side === "w" ? "g1f3" : "e7e5"],
      },
    ],
  };
}

export function getFixtureGamesData(_preset: FixturePreset): {
  gamesPage: GamesListResponse;
  baselines: GameBaselineView[];
  personal: PersonalListResponse;
  entitlement: EntitlementView;
} {
  return {
    gamesPage: {
      games: [
        {
          sourceGameId: "fx-sg-1",
          platform: "LICHESS",
          upstreamGameId: "fx-ug-1",
          playerColor: "w",
          playerRating: 1620,
          opponentRating: 1635,
          timeControl: "600+0",
          timeControlClass: "RAPID",
          gameResult: "1-0",
          playedAt: "2026-11-24T19:00:00Z",
          analysisState: "COMPLETE",
          pliesDone: 48,
          measuresReady: true,
          configVersion: "fx-ga-v1",
        },
        {
          sourceGameId: "fx-sg-2",
          platform: "CHESS_COM",
          upstreamGameId: "fx-ug-2",
          playerColor: "b",
          playerRating: 1580,
          opponentRating: 1590,
          timeControl: "300+0",
          timeControlClass: "BLITZ",
          gameResult: "0-1",
          playedAt: "2026-11-23T18:00:00Z",
          analysisState: "NOT_QUEUED",
          pliesDone: 0,
          measuresReady: false,
          configVersion: "fx-ga-v1",
        },
      ],
      limit: 20,
      offset: 0,
      configVersion: "fx-ga-v1",
    },
    baselines: [
      {
        baselineId: "fx-bl-1",
        platform: "LICHESS",
        handle: "fixture_player",
        timeControlClass: "RAPID",
        ruleVersion: "v1",
        periodStart: "2026-10-01T00:00:00Z",
        periodEnd: "2026-11-20T00:00:00Z",
        gameCount: 24,
        configVersion: "fx-ga-v1",
        status: "READY",
        figures: {
          totalPlayerMoves: 720,
          openingExactRate: 0.78,
          openingMoves: 200,
          middlegameExactRate: 0.65,
          middlegameMoves: 340,
          endgameExactRate: 0.7,
          endgameMoves: 180,
          conversionOpportunities: 6,
          conversionsHeld: 5,
          latestRating: 1620,
          earliestRatingInPeriod: 1575,
        },
        recomputingConfigVersion: false,
      },
    ],
    personal: {
      items: [
        {
          exerciseVersionId: "ev-fx-1",
          positionId: "pos-fx-1",
          createdAt: "2026-11-24T19:05:00Z",
          attempted: false,
        },
      ],
    },
    entitlement: FX_PRO_ENTITLEMENT,
  };
}

export function getFixtureGameMeasures(gameId: string): GameMeasuresResponse {
  return {
    sourceGameId: gameId,
    platform: "LICHESS",
    timeControl: "600+0",
    timeControlClass: "RAPID",
    playedAt: "2026-11-24T19:00:00Z",
    analysisState: "COMPLETE",
    configVersion: "fx-ga-v1",
    sample: { games: 1 },
    withheldDueToUnresolvedExercise: false,
    measures: {
      schemaVersion: "v1",
      configVersion: "fx-ga-v1",
      phaseRuleVersion: "material-v1",
      totalPlayerMoves: 34,
      moveQualityByPhase: {
        opening: {
          moves: 10,
          exact: 8,
          smallLoss: 2,
          mistake: 0,
          blunder: 0,
          mateBandEvents: 0,
        },
        middlegame: {
          moves: 16,
          exact: 11,
          smallLoss: 3,
          mistake: 2,
          blunder: 0,
          mateBandEvents: 0,
        },
        endgame: {
          moves: 8,
          exact: 6,
          smallLoss: 1,
          mistake: 1,
          blunder: 0,
          mateBandEvents: 0,
        },
      },
      timeUse: {
        avgSpentOpeningSec: 7.5,
        avgSpentMiddlegameSec: 18.2,
        avgSpentEndgameSec: 12.1,
        avgSpentOnLossSec: 6.4,
        lossMovesTimed: 3,
        lowClockErrors: 1,
      },
      conversion: {
        winningThresholdCp: 200,
        heldWin: true,
        firstWinningPly: 31,
      },
      depthBeforeDeparture: 10,
      judgedSituations: [],
    },
  };
}

export function getFixtureSettingsData(_preset: FixturePreset): {
  goals: GoalView[];
  consistency: ConsistencySummary;
} {
  return {
    goals: [
      {
        goalId: "fx-goal-1",
        kind: "ONLINE_RATING",
        detail: {
          platform: "LICHESS",
          timeControl: "RAPID",
          targetRating: 1800,
        },
        weightingEnabled: true,
        label: null,
        latestOnlineRating: {
          platform: "LICHESS",
          timeControl: "600+0",
          rating: 1620,
          playedAt: "2026-11-24T19:00:00Z",
        },
        createdAt: "2026-11-01T10:00:00Z",
        endedAt: null,
      },
    ],
    consistency: FIXTURE_CONSISTENCY,
  };
}

export function getFixturePlanData(preset: FixturePreset): {
  plans: BillingPlan[];
  entitlement: EntitlementView;
} {
  return {
    plans: [
      {
        planKey: "pro_monthly",
        tier: "PRO",
        cadence: "MONTHLY",
        amountCents: 1200,
        currency: "USD",
      },
      {
        planKey: "pro_annual",
        tier: "PRO",
        cadence: "ANNUAL",
        amountCents: 9600,
        currency: "USD",
      },
    ],
    entitlement:
      preset === "plan"
        ? {
            tier: "FREE",
            source: "FREE",
            validUntil: null,
            subscriptionStatus: null,
            cancelAtPeriodEnd: false,
            currentPeriodEnd: null,
            graceUntil: null,
            features: {
              dailyAuditLimit: 5,
              dailyAuditsUsed: 1,
              dailyImmediateLimit: 2,
              dailyImportsLimit: 3,
              dailyImportsUsed: 0,
              maxImportGames: 20,
              gameAnalysisMonthlyLimit: 10,
              benchmarks: false,
              adaptiveQueues: false,
              playOut: false,
              recall: false,
            },
          }
        : FX_PRO_ENTITLEMENT,
  };
}
