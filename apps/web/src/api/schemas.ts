import { z } from "zod";

export const ApiErrorEnvelopeSchema = z.object({
  error: z.object({
    code: z.string(),
    retryable: z.boolean(),
  }),
});

const GuestHandoffSchema = z.object({
  handoffId: z.string(),
  kind: z.string(),
  committed: z.boolean(),
  hasReplay: z.boolean(),
});

export const AccountSessionSchema = z.object({
  kind: z.literal("ACCOUNT"),
  accountId: z.string(),
  principalId: z.string().nullable(),
  linkedPrincipalIds: z.array(z.string()),
  expiresAt: z.string(),
  guestDecisionPending: z.boolean(),
  guestSetAside: z.boolean(),
  tier: z.enum(["FREE", "PRO"]).optional(),
  guestSetAsideExpired: z.boolean().optional(),
  guestPrincipalId: z.string().optional(),
  guestHandoffPending: GuestHandoffSchema.optional(),
});

export const GuestSessionSchema = z.object({
  kind: z.literal("GUEST"),
  principalId: z.string().optional(),
  guestHandoffPending: GuestHandoffSchema.optional(),
});

export const SessionResponseSchema = z.discriminatedUnion("kind", [
  AccountSessionSchema,
  GuestSessionSchema,
]);

export const GuestCreateResponseSchema = z.object({
  principalId: z.string(),
});

export const AuthStartResponseSchema = z.object({
  accepted: z.boolean(),
  state: z.string(),
  authorizationUrl: z.string().optional(),
});

export const BillingPlanSchema = z.object({
  planKey: z.string(),
  tier: z.string(),
  cadence: z.string(),
  amountCents: z.number().int(),
  currency: z.string(),
});

export const BillingPlansResponseSchema = z.object({
  plans: z.array(BillingPlanSchema),
});

export const EntitlementViewSchema = z.object({
  tier: z.enum(["FREE", "PRO"]),
  source: z.string(),
  validUntil: z.string().nullable(),
  subscriptionStatus: z.string().nullable(),
  cancelAtPeriodEnd: z.boolean(),
  currentPeriodEnd: z.string().nullable(),
  graceUntil: z.string().nullable(),
  features: z.object({
    dailyAuditLimit: z.number(),
    dailyAuditsUsed: z.number(),
    dailyImmediateLimit: z.number(),
    dailyImportsLimit: z.number(),
    dailyImportsUsed: z.number(),
    maxImportGames: z.number(),
    gameAnalysisMonthlyLimit: z.number(),
    benchmarks: z.boolean(),
    adaptiveQueues: z.boolean(),
    playOut: z.boolean(),
    recall: z.boolean(),
  }),
});

export const ReliableChangeVerdictSchema = z.enum([
  "IMPROVED",
  "DECLINED",
  "NO_RELIABLE_CHANGE",
  "NOT_ENOUGH_DATA",
]);

export const ProgressMeasureValueSchema = z.object({
  value: z.number().nullable(),
  intervalLow: z.number().nullable(),
  intervalHigh: z.number().nullable(),
  sampleSize: z.number(),
  periodStart: z.string().nullable(),
  periodEnd: z.string().nullable(),
});

export const ProgressAreaDeltaSchema = z.object({
  percentagePoints: z.number().nullable(),
  ratingPoints: z.number().nullable(),
  relativePercent: z.number().nullable(),
});

export const RealGameProgressAreaSchema = z.object({
  platform: z.string(),
  timeControlClass: z.string(),
  area: z.string(),
  valueKind: z.enum(["RATE", "RATING"]),
  kindOfResult: z.literal("REAL_GAMES"),
  configVersion: z.string(),
  recomputingConfigVersion: z.boolean(),
  verdict: ReliableChangeVerdictSchema,
  reason: z.string().nullable(),
  criteriaName: z.string(),
  baselinePeriodStart: z.string().nullable(),
  baselinePeriodEnd: z.string().nullable(),
  before: ProgressMeasureValueSchema.nullable(),
  after: ProgressMeasureValueSchema.nullable(),
  change: ProgressAreaDeltaSchema.nullable(),
});

export const BenchmarkProgressAreaSchema = z.object({
  conditions: z.unknown(),
  area: z.string(),
  kindOfResult: z.literal("BENCHMARK_TESTS"),
  verdict: ReliableChangeVerdictSchema,
  reason: z.string().nullable(),
  criteriaName: z.string(),
  labels: z.array(z.string()),
  before: ProgressMeasureValueSchema.nullable(),
  after: ProgressMeasureValueSchema.nullable(),
  change: ProgressAreaDeltaSchema.nullable(),
});

export const TrainingPracticeAreaSchema = z.object({
  skill: z.string(),
  purpose: z.string(),
  verdict: ReliableChangeVerdictSchema,
  reason: z.string(),
  kindOfResult: z.literal("TRAINING_PRACTICE"),
  practiceLabel: z.string(),
  sampleSize: z.number(),
  firstExposureSample: z.number(),
  fullRate: z.number().nullable(),
  periodStart: z.string().nullable(),
  periodEnd: z.string().nullable(),
});

export const TrainingModeSummarySchema = z.object({
  mode: z.string(),
  kindOfResult: z.literal("TRAINING_PRACTICE"),
  practiceLabel: z.string(),
  pendingRuns: z.number(),
  abandonedRuns: z.number(),
  areas: z.array(TrainingPracticeAreaSchema),
});

export const ProgressSummaryResponseSchema = z.object({
  projectionVersion: z.string(),
  reliableChangeVersion: z.string(),
  realGames: z.array(RealGameProgressAreaSchema),
  benchmarks: z.array(BenchmarkProgressAreaSchema),
  training: z.array(TrainingModeSummarySchema),
  timeSpent: z.array(
    z.object({
      skill: z.string(),
      depth: z.string(),
      totalMs: z.number(),
      eventCount: z.number(),
    }),
  ),
});

const BoundedRateSchema = z.object({
  numerator: z.number(),
  denominator: z.number(),
  rate: z.number().nullable(),
  projectionVersion: z.string(),
  belowMinSample: z.boolean(),
});

const OutcomeCountsSchema = z.object({
  FULL: z.number().optional(),
  PARTIAL: z.number().optional(),
  NOT_YET: z.number().optional(),
});

export const EvidenceRowSchema = z.object({
  skill: z.string(),
  theme: z.string(),
  depth: z.string(),
  purpose: z.string(),
  truthSourceType: z.string(),
  exposure: z.string(),
  difficultyBand: z.number(),
  projectionVersion: z.string(),
  n: z.number(),
  notAssessedN: z.number(),
  decisionCounts: OutcomeCountsSchema,
  justificationCounts: OutcomeCountsSchema,
  lastOutcomeAt: z.string().nullable(),
});

export const ResolutionMetricsSchema = z.object({
  drill: z.string(),
  projectionVersion: z.string(),
  assessedFirstAttempts: z.number(),
  initiallyFlawed: z.number(),
  initialSoundRate: BoundedRateSchema.nullable(),
  unassistedCorrections: z.number(),
  correctedAtBlindCheck: z.number(),
  assistedCorrections: z.number(),
  closedWithoutCorrection: z.number(),
  givenUp: z.number(),
  abandoned: z.number(),
  unresolved: z.number(),
  assessmentPending: z.number(),
  skipped: z.number(),
});

export const FaultFamilyMetricSchema = z.object({
  drill: z.string(),
  family: z.string(),
  exposure: z.string(),
  difficultyBand: z.number(),
  projectionVersion: z.string(),
  assessedN: z.number(),
  presentN: z.number(),
  faultRate: BoundedRateSchema.nullable(),
});

const EstimateSeriesSchema = z.object({
  status: z.string(),
  algorithmVersion: z.string(),
  estimate: z.number().nullable(),
  intervalLow: z.number().nullable(),
  intervalHigh: z.number().nullable(),
  assessedSample: z.number(),
  minSample: z.number(),
});

export const ModeProgressionSchema = z.object({
  mode: z.string(),
  projectionVersion: z.string(),
  pendingRuns: z.number(),
  abandonedRuns: z.number(),
  evidence: z.array(EvidenceRowSchema),
  resolutions: z.array(ResolutionMetricsSchema),
  faultFamilies: z.array(FaultFamilyMetricSchema),
  estimate: z.object({
    pendingRuns: z.number(),
    abandonedRuns: z.number(),
    decision: EstimateSeriesSchema,
    justification: EstimateSeriesSchema,
    perSkill: z.array(
      z.object({
        skill: z.string(),
        assessedSample: z.number(),
        fullCount: z.number(),
        band: z.enum(["STRONGER", "SIMILAR", "WEAKER", "NOT_ENOUGH_EVIDENCE"]),
      }),
    ),
  }),
});

export const DueReviewSchema = z.object({
  itemId: z.string().nullable(),
  kind: z.string(),
  dueAt: z.string(),
  intervalIndex: z.number(),
  available: z.boolean(),
  unavailableReason: z.string().nullable(),
  settingsVersionId: z.string(),
});

export const ConsistencyWeekSchema = z.object({
  weekStart: z.string(),
  targetDays: z.number(),
  activeDays: z.number(),
  met: z.boolean(),
  inProgress: z.boolean(),
});

export const ConsistencySummarySchema = z.object({
  enabled: z.boolean(),
  timezone: z.string(),
  currentStreakWeeks: z.number(),
  currentWeekActiveDays: z.number(),
  currentTargetDays: z.number().nullable(),
  recentWeeks: z.array(ConsistencyWeekSchema),
});

export const GoalViewSchema = z.object({
  goalId: z.string(),
  kind: z.string(),
  detail: z.record(z.unknown()),
  weightingEnabled: z.boolean(),
  label: z.string().nullable(),
  latestOnlineRating: z
    .object({
      platform: z.string(),
      timeControl: z.string(),
      rating: z.number(),
      playedAt: z.string(),
    })
    .nullable(),
  createdAt: z.string(),
  endedAt: z.string().nullable(),
});

export const ProgressionResponseSchema = z.object({
  projectionVersion: z.string(),
  modes: z.array(ModeProgressionSchema),
  dueReviews: z.object({
    retention: z.array(DueReviewSchema),
    transfer: z.array(DueReviewSchema),
    maintenance: z.array(DueReviewSchema),
  }),
  goals: z.array(GoalViewSchema),
  consistency: ConsistencySummarySchema,
});

export const GamesListResponseSchema = z.object({
  games: z.array(
    z.object({
      sourceGameId: z.string(),
      platform: z.string(),
      upstreamGameId: z.string(),
      playerColor: z.string(),
      playerRating: z.number().nullable(),
      opponentRating: z.number().nullable(),
      timeControl: z.string().nullable(),
      timeControlClass: z.string(),
      gameResult: z.string(),
      playedAt: z.string().nullable(),
      analysisState: z.string(),
      pliesDone: z.number(),
      totalPlies: z.number().optional(),
      measuresReady: z.boolean(),
      configVersion: z.string(),
    }),
  ),
  limit: z.number(),
  offset: z.number(),
  configVersion: z.string(),
});

export const PersonalListResponseSchema = z.object({
  items: z.array(
    z.object({
      exerciseVersionId: z.string(),
      positionId: z.string(),
      createdAt: z.string(),
      attempted: z.boolean(),
    }),
  ),
});

export const ImportStartResponseSchema = z.object({
  importId: z.string(),
  state: z.string(),
});

export type AccountSession = z.infer<typeof AccountSessionSchema>;
export type GuestSession = z.infer<typeof GuestSessionSchema>;
export type SessionState =
  { kind: "SIGNED_OUT" } | AccountSession | GuestSession;
export type BillingPlan = z.infer<typeof BillingPlanSchema>;
export type ProgressSummaryResponse = z.infer<
  typeof ProgressSummaryResponseSchema
>;
export type ProgressionResponse = z.infer<typeof ProgressionResponseSchema>;
export type GamesListResponse = z.infer<typeof GamesListResponseSchema>;
export type PersonalListResponse = z.infer<typeof PersonalListResponseSchema>;
export type ReliableChangeVerdict = z.infer<typeof ReliableChangeVerdictSchema>;
export type RealGameProgressArea = z.infer<typeof RealGameProgressAreaSchema>;
export type BenchmarkProgressArea = z.infer<typeof BenchmarkProgressAreaSchema>;
export type GoalView = z.infer<typeof GoalViewSchema>;
export type ConsistencySummary = z.infer<typeof ConsistencySummarySchema>;
export type EntitlementView = z.infer<typeof EntitlementViewSchema>;

export const EvidenceModeSchema = z.enum(["GUIDED", "STANDARD", "STRICT_OTB"]);
export type ApiAssistanceMode = z.infer<typeof EvidenceModeSchema>;

export const PlanSlotSchema = z.object({
  ordinal: z.number().int(),
  itemId: z.string(),
  exerciseVersionId: z.string(),
  skill: z.string(),
  depth: z.string(),
  difficultyBand: z.number(),
  purpose: z.string(),
  source: z.string(),
  reasons: z.array(z.string()),
});

export const PlanResponseSchema = z.object({
  planId: z.string(),
  parentPlanId: z.string().nullable(),
  settingsVersionId: z.string(),
  minutes: z.number().int(),
  allocation: z.record(z.unknown()),
  reasons: z.union([z.array(z.string()), z.record(z.unknown())]),
  slots: z.array(PlanSlotSchema),
  difficultySuggestion: z.unknown(),
  recommendedLessons: z.array(
    z.object({
      lessonId: z.string().optional(),
      lessonVersionId: z.string(),
      theme: z.string(),
      skill: z.string().optional(),
      title: z.string(),
      summary: z.string().optional(),
      durationMs: z.number().nullable().optional(),
      reason: z.string().optional(),
      errorRate: z.number().optional(),
      sampleSize: z.number().optional(),
    }),
  ),
});

export const KeptListResponseSchema = z.object({
  keptPositions: z.array(
    z.object({
      itemId: z.string(),
      keptAt: z.string(),
      available: z.boolean(),
      exerciseVersionId: z.string().nullable(),
      positionId: z.string().nullable(),
      drill: z.string().nullable(),
    }),
  ),
});

export const PracticeQueueResponseSchema = z
  .object({
    available: z.number().int().min(0),
    reportedLimit: z.number().int().positive(),
  })
  .refine((queue) => queue.available <= queue.reportedLimit);

export const PracticeLevelSchema = z.enum(["EASY", "MEDIUM", "HARD"]);
export const PracticeLevelResponseSchema = z.object({
  level: PracticeLevelSchema,
  source: z.enum(["PLAYER", "ACCEPTED_SUGGESTION"]).nullable(),
});

export const OpenRunSummarySchema = z.object({
  runId: z.string(),
  mode: EvidenceModeSchema,
  drill: z.string(),
  state: z.string(),
  startedAt: z.string(),
});

export const OpenRunsListResponseSchema = z.object({
  runs: z.array(OpenRunSummarySchema),
});

export const LessonCatalogItemSchema = z.object({
  theme: z.string(),
  skill: z.string(),
  title: z.string(),
  lessonVersionId: z.string(),
  boards: z.number().int(),
  practiceItems: z.number().int(),
});

export const LessonsListResponseSchema = z.object({
  lessons: z.array(LessonCatalogItemSchema),
});

export const KeepPositionResponseSchema = z.object({
  kept: z.boolean(),
  itemId: z.string(),
  runId: z.string(),
});

export const KeptRemoveResponseSchema = z.object({
  removed: z.boolean(),
  itemId: z.string(),
});

export const LessonViewSchema = z.object({
  lessonId: z.string().optional(),
  lessonVersionId: z.string(),
  versionNumber: z.number().optional(),
  theme: z.string(),
  skill: z.string().optional(),
  title: z.string(),
  summary: z.string().optional(),
  durationMs: z.number().nullable().optional(),
  sections: z
    .array(
      z.object({
        heading: z.string(),
        body: z.string(),
      }),
    )
    .optional(),
  boards: z
    .array(
      z.object({
        ordinal: z.number().int(),
        rootFen: z.string(),
        lines: z.array(z.array(z.string())),
        caption: z.string().nullable().optional(),
      }),
    )
    .optional(),
  practiceItems: z.array(
    z.object({
      ordinal: z.number().int(),
      exerciseVersionId: z.string(),
      label: z.string().nullable(),
      positionId: z.string(),
      drill: z.string(),
    }),
  ),
  exposuresRecorded: z.number().optional(),
});

const PromptOptionSchema = z.object({
  id: z.string(),
  text: z.string(),
});

export const RunStartViewSchema = z.object({
  runId: z.string(),
  mode: EvidenceModeSchema,
  drill: z.enum([
    "MIXED",
    "NEXT_MOVE",
    "FIND_THE_WIN",
    "QUESTION",
    "RESOURCE_HUNT",
    "CLEAN_CONVERSION",
    "CHECKPOINT_369",
    "TIMED_MIXED_BLOCK",
    "ASSISTED_EVAL_BAR",
    "PLAY_OUT",
  ]),
  position: z.object({
    positionId: z.string(),
    rootFen: z.string(),
    history: z.object({
      startFen: z.string(),
      moves: z.array(z.string()),
      completeness: z.enum(["COMPLETE", "PARTIAL"]),
    }),
  }),
  runContext: z.object({
    purpose: z.enum([
      "PRACTICE",
      "LESSON_ATTEMPT",
      "REVIEW",
      "MASTERY_CHECK",
      "BENCHMARK",
      "CALIBRATION",
    ]),
    effectiveReviewPolicy: z.enum(["STAGED", "DEFERRED", "IMMEDIATE"]),
    countsTowardMastery: z.boolean(),
  }),
  exercise: z
    .object({
      interaction: z.enum(["SINGLE", "PLAY_OUT"]),
      answerKind: z.enum([
        "TREE",
        "ONE_PLY",
        "MOVE_AND_REPLY",
        "CLOSED_ANSWER",
        "MOVE_SEQUENCE",
      ]),
      prompt: z
        .object({
          question: z.string().nullable(),
          closedAnswer: z
            .object({
              type: z.enum(["BAND", "SQUARE", "PIECE", "PAWN_MOVE", "PLAN"]),
              options: z.array(PromptOptionSchema),
            })
            .nullable(),
          reasons: z.array(PromptOptionSchema),
          freeTextReason: z.boolean(),
        })
        .nullable(),
    })
    .nullable(),
});

export const DraftLoadResponseSchema = z.object({
  draftId: z.string(),
  revision: z.number().int(),
  snapshot: z.string(),
  conflicts: z.array(z.string()),
});

export const DraftSaveResponseSchema = z.object({
  draftId: z.string(),
  revision: z.number().int(),
  forked: z.boolean(),
});

export const SubmissionAcceptedSchema = z.object({
  submissionId: z.string(),
  jobId: z.string().nullable(),
  attemptIndex: z.number().int(),
  duplicate: z.boolean(),
});

export const AuditJobProgressSchema = z.object({
  kind: z.literal("AUDIT"),
  state: z.enum([
    "QUEUED",
    "RUNNING",
    "COMPLETE",
    "PARTIAL",
    "FAILED",
    "CANCELLED",
  ]),
  retryAfterMs: z.number().int().optional(),
});

export const GameAnalysisJobProgressSchema = z.object({
  kind: z.literal("GAME_ANALYSIS"),
  state: z.enum([
    "QUEUED",
    "WAITING_FOR_BUDGET",
    "RUNNING",
    "COMPLETE",
    "CANCELLED",
    "FAILED",
  ]),
  pliesDone: z.number().int(),
  totalPlies: z.number().int().optional(),
  retryAfterMs: z.number().int().optional(),
});

export const JobProgressResponseSchema = z.discriminatedUnion("kind", [
  AuditJobProgressSchema,
  GameAnalysisJobProgressSchema,
]);

export const JobCancelResponseSchema = z.object({
  state: z.string(),
});

export const SubmissionRecoverResponseSchema = z.object({
  submissionId: z.string(),
  jobId: z.string().nullable(),
  state: z.string(),
});

export const BlindCheckConfirmResponseSchema = z.object({
  runId: z.string(),
  confirmed: z.boolean(),
});

export const GiveUpResponseSchema = z.object({
  runId: z.string(),
  outcome: z.literal("GIVEN_UP"),
  eventId: z.string(),
});

export const HelpAckResponseSchema = z.object({
  eventId: z.string(),
  acknowledgedAtMs: z.number(),
});

export const ChallengeAttemptResponseSchema = z.object({
  challengeId: z.string(),
  attemptId: z.string(),
  runId: z.string(),
  legal: z.boolean(),
  resultingFen: z.string(),
  verified: z.boolean().optional(),
  verificationStatus: z.string().optional(),
  verificationId: z.string().optional(),
  remainingFaultIds: z.array(z.string()).optional(),
  repaired: z.boolean().optional(),
  resolved: z.boolean().optional(),
  runState: z.string().optional(),
  retryable: z.boolean().optional(),
  message: z.string().optional(),
});

export const PlayOutAttemptViewSchema = z.object({
  attemptId: z.string(),
  runId: z.string(),
  mode: EvidenceModeSchema,
  targetBand: z.enum(["WIN", "HOLD"]),
  state: z.string(),
  rootFen: z.string(),
  currentFen: z.string(),
  lastMove: z.string().nullable(),
  playerMoves: z.array(z.string()),
  engineMoves: z.array(z.string()),
  ply: z.number().int(),
  startedAtMs: z.number(),
  endedAtMs: z.number().nullable(),
  outcome: z.string().nullable(),
  outcomeSummary: z.string().nullable(),
  movesToOutcome: z.number().int().nullable(),
  sourceGame: z
    .object({
      sourceGameId: z.string(),
      ply: z.number().int(),
    })
    .nullable(),
  engineVerificationPending: z.boolean(),
});

export type PlanResponse = z.infer<typeof PlanResponseSchema>;
export type PlanSlot = z.infer<typeof PlanSlotSchema>;
export type KeptListResponse = z.infer<typeof KeptListResponseSchema>;
export type PracticeQueueResponse = z.infer<typeof PracticeQueueResponseSchema>;
export type PracticeLevel = z.infer<typeof PracticeLevelSchema>;
export type PracticeLevelResponse = z.infer<typeof PracticeLevelResponseSchema>;
export type OpenRunSummary = z.infer<typeof OpenRunSummarySchema>;
export type OpenRunsListResponse = z.infer<typeof OpenRunsListResponseSchema>;
export type LessonCatalogItem = z.infer<typeof LessonCatalogItemSchema>;
export type LessonsListResponse = z.infer<typeof LessonsListResponseSchema>;
export type LessonView = z.infer<typeof LessonViewSchema>;
export type DraftLoadResponse = z.infer<typeof DraftLoadResponseSchema>;
export type DraftSaveResponse = z.infer<typeof DraftSaveResponseSchema>;
export type SubmissionAccepted = z.infer<typeof SubmissionAcceptedSchema>;
export type JobProgressResponse = z.infer<typeof JobProgressResponseSchema>;
export type ChallengeAttemptResponse = z.infer<
  typeof ChallengeAttemptResponseSchema
>;
export type PlayOutAttemptView = z.infer<typeof PlayOutAttemptViewSchema>;

export const ImportProgressResponseSchema = z.object({
  state: z.string(),
  counts: z.object({
    fetched: z.number(),
    stored: z.number(),
    duplicates: z.number(),
    unsupported: z.number(),
    refused: z.number(),
  }),
  errorCode: z.string().nullable(),
});

export const ImportCancelResponseSchema = z.object({
  state: z.string(),
});

export const GameAnalyzeResponseSchema = z.object({
  jobs: z.array(
    z.object({
      jobId: z.string(),
      sourceGameId: z.string(),
      configVersion: z.string(),
      state: z.string(),
    }),
  ),
});

const PhaseMoveQualitySchema = z.object({
  moves: z.number(),
  exact: z.number(),
  smallLoss: z.number(),
  mistake: z.number(),
  blunder: z.number(),
  mateBandEvents: z.number(),
});

export const GameMeasuresSchema = z.object({
  schemaVersion: z.string(),
  configVersion: z.string(),
  phaseRuleVersion: z.string(),
  totalPlayerMoves: z.number(),
  moveQualityByPhase: z.object({
    opening: PhaseMoveQualitySchema,
    middlegame: PhaseMoveQualitySchema,
    endgame: PhaseMoveQualitySchema,
  }),
  timeUse: z
    .object({
      avgSpentOpeningSec: z.number().nullable(),
      avgSpentMiddlegameSec: z.number().nullable(),
      avgSpentEndgameSec: z.number().nullable(),
      avgSpentOnLossSec: z.number().nullable(),
      lossMovesTimed: z.number(),
      lowClockErrors: z.number(),
    })
    .nullable(),
  conversion: z
    .object({
      winningThresholdCp: z.number(),
      heldWin: z.boolean(),
      firstWinningPly: z.number(),
    })
    .nullable(),
  depthBeforeDeparture: z.number().nullable().optional(),
  judgedSituations: z.unknown(),
});

export const GameMeasuresResponseSchema = z.object({
  sourceGameId: z.string(),
  platform: z.string(),
  timeControl: z.string().nullable(),
  timeControlClass: z.string(),
  playedAt: z.string().nullable(),
  analysisState: z.string(),
  configVersion: z.string(),
  sample: z.object({ games: z.number() }),
  withheldDueToUnresolvedExercise: z.boolean(),
  measures: GameMeasuresSchema.nullable(),
});

export const GameBaselineViewSchema = z.object({
  baselineId: z.string().nullable(),
  platform: z.string(),
  handle: z.string(),
  timeControlClass: z.string(),
  ruleVersion: z.string(),
  periodStart: z.string().nullable(),
  periodEnd: z.string().nullable(),
  gameCount: z.number(),
  configVersion: z.string(),
  status: z.enum([
    "READY",
    "NOT_ENOUGH_DATA",
    "PERIOD_INCOMPLETE",
    "ANALYSIS_PENDING",
  ]),
  figures: z
    .object({
      totalPlayerMoves: z.number(),
      openingExactRate: z.number().nullable(),
      openingMoves: z.number(),
      middlegameExactRate: z.number().nullable(),
      middlegameMoves: z.number(),
      endgameExactRate: z.number().nullable(),
      endgameMoves: z.number(),
      conversionOpportunities: z.number(),
      conversionsHeld: z.number(),
      latestRating: z.number().nullable(),
      earliestRatingInPeriod: z.number().nullable(),
    })
    .nullable(),
  recomputingConfigVersion: z.boolean(),
});

export const BaselinesResponseSchema = z.object({
  configVersion: z.string(),
  baselines: z.array(GameBaselineViewSchema),
});

export const BenchmarkStatusSchema = z.object({
  baselineExists: z.boolean(),
  openSessionBlockId: z.string().nullable(),
  nextEligibleAt: z.string().nullable(),
  retestAllowedNow: z.boolean(),
  unseenFormAvailable: z.boolean(),
  unseenFormCount: z.number(),
  minIntervalDays: z.number(),
  labelKey: z.string(),
});

export const BenchmarkResultViewSchema = z.object({
  resultId: z.string(),
  blockId: z.string(),
  formId: z.string(),
  formFamily: z.string(),
  kind: z.enum(["BASELINE", "RETEST", "INCOMPLETE"]),
  conditions: z.record(z.unknown()),
  figures: z
    .object({
      totalItems: z.number(),
      assessed: z.number(),
      unassessed: z.number(),
      repeatExposure: z.number(),
      score: z.number(),
      maxScore: z.number(),
      accuracy: z.number().nullable(),
      perSkill: z.record(z.unknown()).optional(),
    })
    .nullable(),
  servedMembers: z.number(),
  comparableWith: z.array(z.string()),
  labels: z.array(z.string()),
  labelNote: z.string().nullable(),
  createdAt: z.string(),
});

export const BenchmarkResultsResponseSchema = z.object({
  results: z.array(BenchmarkResultViewSchema),
});

export const BenchmarkStartResponseSchema = z.object({
  session: z.object({
    blockId: z.string(),
    formId: z.string(),
    formFamily: z.string(),
    conditions: z.record(z.unknown()),
    totalItems: z.number(),
    currentOrdinal: z.number(),
    closed: z.boolean(),
    abandoned: z.boolean(),
  }),
  done: z.boolean(),
  run: RunStartViewSchema,
});

export const BenchmarkNextResponseSchema = z.object({
  done: z.boolean(),
  currentOrdinal: z.number(),
  totalItems: z.number(),
  run: RunStartViewSchema.nullable(),
});

export const BenchmarkCloseResponseSchema = z.object({
  blockId: z.string(),
  state: z.string(),
  result: BenchmarkResultViewSchema.nullable(),
});

export const RepertoireMoveSchema = z.object({
  moveId: z.string(),
  side: z.enum(["w", "b"]),
  positionKey: z.string(),
  rootFen: z.string(),
  moveUci: z.string(),
  source: z.string(),
  createdAt: z.string(),
});

export const RepertoireListResponseSchema = z.object({
  moves: z.array(RepertoireMoveSchema),
});

export const RepertoireImportResponseSchema = z.object({
  side: z.string(),
  imported: z.number(),
  alreadyActive: z.number(),
  totalExtracted: z.number(),
  exposuresRecorded: z.number(),
});

export const RepertoireProposalSchema = z.object({
  side: z.enum(["w", "b"]),
  positionKey: z.string(),
  rootFen: z.string(),
  moves: z.array(z.string()),
});

export const RepertoireProposalsResponseSchema = z.object({
  proposals: z.array(RepertoireProposalSchema),
  exposuresRecorded: z.number(),
});

export const GoalsListResponseSchema = z.object({
  goals: z.array(GoalViewSchema),
  consistency: ConsistencySummarySchema,
});

export const GoalCreateResponseSchema = z.object({
  goalId: z.string(),
});

export const GoalDeleteResponseSchema = z.object({
  ended: z.boolean(),
});

export const WeeklyTargetResponseSchema = z.object({
  consistency: ConsistencySummarySchema,
});

export const CheckoutResponseSchema = z.object({
  checkoutId: z.string(),
  polarCheckoutId: z.string().nullable(),
  checkoutUrl: z.string().nullable(),
  state: z.string(),
  expiresAt: z.string(),
  replayed: z.boolean(),
});

export const PortalResponseSchema = z.object({
  portalUrl: z.string(),
});

export const CompleteSignInResponseSchema = z.object({
  kind: z.literal("ACCOUNT"),
  accountId: z.string(),
  principalId: z.string().nullable(),
  expiresAt: z.string(),
  guestDecisionPending: z.boolean(),
});

export const SignOutResponseSchema = z.object({
  signedOut: z.boolean(),
  restoredPrincipalId: z.string().optional(),
  expiresAt: z.string().optional(),
  replayed: z.boolean().optional(),
});

export const HandoffPrepareSchema = z.object({
  handoffId: z.string(),
  kind: z.string(),
  expiresAt: z.string(),
  committed: z.boolean(),
});

export const HandoffCommitSchema = z.object({
  handoffId: z.string(),
  principalId: z.string(),
  expiresAt: z.string(),
  replayed: z.boolean(),
});

export const HandoffAckSchema = z.object({
  acknowledged: z.boolean(),
});

export const ClaimOutcomeSchema = z.object({
  action: z.enum(["PROMOTED", "CLAIMED"]),
  principalId: z.string(),
  readOnlyUnresolvedRuns: z.number(),
  replayed: z.boolean(),
});

export const RevokeAllResponseSchema = z.object({
  revokedSessions: z.number(),
});

export const ExportJobViewSchema = z.object({
  exportId: z.string(),
  state: z.string(),
  expiresAt: z.string(),
  downloadedAt: z.string().nullable().optional(),
  manifest: z.unknown().nullable().optional(),
  archive: z.unknown().nullable().optional(),
});

export const ErasureStartResponseSchema = z.object({
  erasureId: z.string(),
  state: z.string(),
  targetPrincipals: z.array(z.string()),
});

export type ImportProgressResponse = z.infer<
  typeof ImportProgressResponseSchema
>;
export type GameAnalyzeResponse = z.infer<typeof GameAnalyzeResponseSchema>;
export type GameMeasuresResponse = z.infer<typeof GameMeasuresResponseSchema>;
export type GameBaselineView = z.infer<typeof GameBaselineViewSchema>;
export type BaselinesResponse = z.infer<typeof BaselinesResponseSchema>;
export type BenchmarkStatus = z.infer<typeof BenchmarkStatusSchema>;
export type BenchmarkResultView = z.infer<typeof BenchmarkResultViewSchema>;
export type BenchmarkStartResponse = z.infer<
  typeof BenchmarkStartResponseSchema
>;
export type BenchmarkNextResponse = z.infer<typeof BenchmarkNextResponseSchema>;
export type BenchmarkCloseResponse = z.infer<
  typeof BenchmarkCloseResponseSchema
>;
export type RepertoireMove = z.infer<typeof RepertoireMoveSchema>;
export type RepertoireProposal = z.infer<typeof RepertoireProposalSchema>;
export type RepertoireImportResponse = z.infer<
  typeof RepertoireImportResponseSchema
>;
export type ExportJobView = z.infer<typeof ExportJobViewSchema>;
export type ClaimOutcome = z.infer<typeof ClaimOutcomeSchema>;
export type CheckoutResponse = z.infer<typeof CheckoutResponseSchema>;
