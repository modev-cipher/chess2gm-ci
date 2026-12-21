import {
  AnalyzeGamesRequestSchema,
  CheckpointResponseSchema,
  CommitSubmissionRequestSchema,
  CreateChallengeRequestSchema,
  CreateCheckoutRequestSchema,
  CreateGoalRequestSchema,
  CreatePlanRequestSchema,
  CreatePracticeSessionRequestSchema,
  DeclareCheckpointRequestSchema,
  EraseGuestRequestSchema,
  GiveUpRequestSchema,
  KeepPositionRequestSchema,
  NextPracticeSessionRunRequestSchema,
  OverridePlanRequestSchema,
  RequestHelpRequestSchema,
  SaveDraftRequestSchema,
  StartImportRequestSchema,
  StartPlayoutRequestSchema,
  StartRunRequestSchema,
  SubmitChallengeAttemptRequestSchema,
  TrainingSnapshotSchema,
  WeeklyTargetRequestSchema,
  getAssistancePolicy,
  parseSnapshotJson,
  type AccountExportStartResponse,
  type AccountExportStatus,
  type ActiveImportResponse,
  type AnalyzeGamesResponse,
  type ArchiveEntryView,
  type ArchiveListView,
  type AuditV2,
  type BillingEntitlement,
  type BillingPlansResponse,
  type BillingPortalResponse,
  type BlindCheckView,
  type CancelImportResponse,
  type CancelJobResult,
  type ChallengeAttemptResult,
  type ChallengeV2,
  type CheckpointResponse,
  type CommitSubmissionRequest,
  type CommitSubmissionResult,
  type ConfirmBlindCheckResult,
  type ConsistencySummaryView,
  type CreateChallengeRequest,
  type CreateCheckoutRequest,
  type CreateCheckoutResponse,
  type CreateGoalRequest,
  type CreateGoalResponse,
  type CreatePlanRequest,
  type CreatePracticeSessionRequest,
  type DeclareCheckpointRequest,
  type DeclaredDelta,
  type DeleteGoalResponse,
  type DueReviewView,
  type EraseGuestRequest,
  type ErasureStartResponse,
  type EvidenceMode,
  type ExerciseDrill,
  type GameBaselineView,
  type GameBaselinesResponse,
  type GameListItem,
  type GameMeasures,
  type GameMeasuresResponse,
  type GamesListResponse,
  type GiveUpResult,
  type GoalView,
  type GoalsListResponse,
  type GuestCreatedView,
  type HealthResponse,
  type HelpAckResult,
  type HomeResumableSession,
  type HomeView,
  type ImmediateReviewView,
  type ImportCounts,
  type ImportPlatform,
  type ImportProgressView,
  type ImportState,
  type JobProgressView,
  type JobState,
  type KeepPositionResponse,
  type KeptPositionsResponse,
  type LearnerReviewView,
  type LoadDraftResult,
  type NextPracticeSessionRunRequest,
  type OverridePlanRequest,
  type PersonalListItem,
  type PersonalListResponse,
  type PinpointTier,
  type PinpointView,
  type PlanSlotView,
  type PlanTier,
  type PlanView,
  type PlayoutResponse,
  type PositionHistory,
  type PracticeSessionKind,
  type PracticeSessionNextResult,
  type PracticeSessionSummary,
  type PracticeSessionView,
  type ProgressSummaryResponse,
  type ProgressionResponse,
  type ReceiptView,
  type RecoverJobResult,
  type RemoveKeptResponse,
  type RequestHelpRequest,
  type ResolutionOutcome,
  type RunPurpose,
  type RunStartView,
  type SaveDraftRequest,
  type SaveDraftResult,
  type SelfCheckView,
  type SessionIdentityView,
  type SessionSummaryRunView,
  type SparringView,
  type StartImportRequest,
  type StartImportResponse,
  type StartPlayoutRequest,
  type StartRunRequest,
  type SubmitChallengeAttemptRequest,
  type TrainingSnapshot,
  type WeeklyTargetRequest,
  type WeeklyTargetResponse,
} from "@chess2gm/contracts";
import type {
  ApiErrorEnvelope,
  ApiPort,
  ApiResult,
  ListArchiveParams,
  ListGamesParams,
} from "./api";

const DEFAULT_START_FEN =
  "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const FIXTURE_STORAGE_KEY = "c2gm.fixture.review.v1";

export type FixtureScenario =
  | "default"
  | "sound"
  | "flawed"
  | "give-up"
  | "recoverable-error"
  | "immediate";

function canonicalJsonValue(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(canonicalJsonValue);
  }
  if (value !== null && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const key of Object.keys(value as Record<string, unknown>).sort()) {
      out[key] = canonicalJsonValue((value as Record<string, unknown>)[key]);
    }
    return out;
  }
  return value;
}

function canonicalJsonString(value: unknown): string {
  return JSON.stringify(canonicalJsonValue(value));
}

export type FixtureOperation =
  | "health"
  | "getSession"
  | "createGuest"
  | "getHome"
  | "createPlan"
  | "overridePlan"
  | "createPracticeSession"
  | "getPracticeSession"
  | "nextPracticeSessionRun"
  | "endPracticeSession"
  | "getPracticeSessionSummary"
  | "listArchive"
  | "listGames"
  | "analyzeGames"
  | "getGameMeasures"
  | "getGameBaselines"
  | "startImport"
  | "getActiveImport"
  | "getImportProgress"
  | "cancelImport"
  | "listPersonal"
  | "listGoals"
  | "createGoal"
  | "deleteGoal"
  | "putWeeklyTarget"
  | "getProgressSummary"
  | "getProgression"
  | "getBillingPlans"
  | "getBillingEntitlement"
  | "createBillingCheckout"
  | "createBillingPortal"
  | "startExport"
  | "getExport"
  | "eraseAccount"
  | "eraseGuest"
  | "startRun"
  | "saveDraft"
  | "loadDraft"
  | "commitSubmission"
  | "declareCheckpoint"
  | "getReview"
  | "getReceipt"
  | "confirmBlindCheck"
  | "giveUp"
  | "getJobProgress"
  | "cancelJob"
  | "recoverSubmission"
  | "requestHelp"
  | "acknowledgeHelp"
  | "createChallenge"
  | "submitChallengeAttempt"
  | "keepRunPosition"
  | "listKeptItems"
  | "removeKeptItem"
  | "startPlayout";

export interface FixturePositionSeed {
  readonly rootFen: string;
  readonly history?: PositionHistory;
}

export interface FixtureFailureSpec {
  readonly error: ApiErrorEnvelope;
  readonly afterMutation?: boolean;
}

export interface FixtureApiOptions {
  readonly initialSession?: SessionIdentityView | null;
  readonly positions?: Readonly<Record<string, FixturePositionSeed>>;
  readonly scenario?: FixtureScenario;
  readonly resumableSession?: boolean;
  readonly billingTier?: PlanTier;
  readonly calibrationCompleted?: boolean;
  readonly hasBenchmarkBaseline?: boolean;
  readonly beforeRequest?: (
    operation: FixtureOperation,
  ) => ApiErrorEnvelope | null | undefined;
  readonly afterMutation?: (
    operation: FixtureOperation,
  ) => ApiErrorEnvelope | null | undefined;
}

interface StoredDraft {
  readonly draftId: string;
  revision: number;
  snapshot: string;
  readonly conflictOf: string | null;
  updatedAtSeq: number;
}

interface StoredSubmission {
  readonly submissionId: string;
  readonly idempotencyKey: string;
  readonly expectedPreviousSubmissionId: string | null;
  readonly snapshot: string;
  readonly jobId: string;
  readonly attemptIndex: number;
  readonly blindRevision: boolean;
}

interface StoredHelpCommand {
  readonly eventId: string;
  readonly submissionId: string;
  readonly tier: PinpointTier;
  acknowledgedAtMs: number | null;
}

interface StoredChallenge {
  readonly challengeId: string;
  readonly sourceAuditId: string;
  readonly faultIds: string[];
  readonly legalAncestorFen: string;
  readonly attempts: ChallengeV2["attempts"];
  readonly verifications: ChallengeV2["verifications"];
  repaired: boolean;
}

type ReviewStageName = LearnerReviewView["stage"];

interface StoredRun {
  readonly runId: string;
  readonly positionId: string;
  readonly rootFen: string;
  readonly history: PositionHistory;
  readonly mode: EvidenceMode;
  readonly drill: ExerciseDrill;
  readonly purpose: RunPurpose;
  resolved: boolean;
  stage: ReviewStageName;
  blindCheckConfirmed: boolean;
  recoverableErrorInjected: boolean;
  initialAudit: AuditV2 | null;
  finalAudit: AuditV2 | null;
  outcome: ResolutionOutcome | null;
  resolvedAtMs: number | null;
  keptItemId: string | null;
  readonly drafts: Map<string, StoredDraft>;
  readonly submissions: StoredSubmission[];
  readonly helpCommands: StoredHelpCommand[];
  readonly challenges: StoredChallenge[];
  readonly jobPolls: Map<string, number>;
}

interface PersistedRunState {
  readonly runId: string;
  readonly positionId: string;
  readonly rootFen: string;
  readonly history: PositionHistory;
  readonly mode: EvidenceMode;
  readonly drill: ExerciseDrill;
  readonly purpose: RunPurpose;
  readonly resolved: boolean;
  readonly stage: ReviewStageName;
  readonly blindCheckConfirmed: boolean;
  readonly recoverableErrorInjected: boolean;
  readonly initialAudit: AuditV2 | null;
  readonly finalAudit: AuditV2 | null;
  readonly outcome: ResolutionOutcome | null;
  readonly resolvedAtMs: number | null;
  readonly keptItemId: string | null;
  readonly submissions: StoredSubmission[];
  readonly helpCommands: StoredHelpCommand[];
  readonly challenges: StoredChallenge[];
}

interface PersistedFixtureState {
  readonly nextSeq: number;
  readonly scenario: FixtureScenario;
  readonly runs: PersistedRunState[];
}

interface CommandReceipt {
  readonly digest: string;
  readonly result: unknown;
}

function toRunStartHistory(
  history: PositionHistory,
): PracticeSessionNextResult["position"]["history"] {
  return {
    startFen: history.startFen,
    moves: [...history.moves],
    completeness: history.completeness === "COMPLETE" ? "COMPLETE" : "PARTIAL",
  };
}

function errorResult<T>(
  code: string,
  status: number,
  retryable = false,
): ApiResult<T> {
  return { ok: false, error: { code, status, retryable } };
}

function parseFenBoard(fen: string): Map<string, string> | null {
  const placement = fen.trim().split(/\s+/)[0];
  if (!placement) return null;
  const ranks = placement.split("/");
  if (ranks.length !== 8) return null;
  const files = "abcdefgh";
  const map = new Map<string, string>();
  for (let row = 0; row < 8; row++) {
    const rankStr = ranks[row];
    if (rankStr === undefined) return null;
    const rankNum = 8 - row;
    let fileIdx = 0;
    for (const ch of rankStr) {
      if (ch >= "1" && ch <= "8") {
        fileIdx += Number(ch);
      } else if ("PNBRQKpnbrqk".includes(ch)) {
        if (fileIdx >= 8) return null;
        map.set(`${files[fileIdx]!}${rankNum}`, ch);
        fileIdx += 1;
      } else {
        return null;
      }
    }
    if (fileIdx !== 8) return null;
  }
  return map;
}

function assessFixtureDelta(
  rootFen: string,
  targetFen: string,
  delta: DeclaredDelta,
): boolean {
  const root = parseFenBoard(rootFen);
  const target = parseFenBoard(targetFen);
  if (!root || !target) return false;

  const remainingVacated = new Map<string, string>();
  const remainingArrived = new Map<string, string>();
  const files = "abcdefgh";

  for (const file of files) {
    for (let rank = 1; rank <= 8; rank++) {
      const sq = `${file}${rank}`;
      const r = root.get(sq);
      const t = target.get(sq);
      if (r !== t) {
        if (r !== undefined) remainingVacated.set(sq, r);
        if (t !== undefined) remainingArrived.set(sq, t);
      }
    }
  }

  for (const moved of delta.movedPieces) {
    if (moved.from === moved.to) return false;
    const fromPiece = remainingVacated.get(moved.from);
    const toPiece = remainingArrived.get(moved.to);
    if (fromPiece === undefined || toPiece === undefined) return false;
    remainingVacated.delete(moved.from);
    remainingArrived.delete(moved.to);

    const samePiece = fromPiece === toPiece;
    const isWhitePromo =
      fromPiece === "P" && "NBRQ".includes(toPiece) && moved.to.endsWith("8");
    const isBlackPromo =
      fromPiece === "p" && "nbrq".includes(toPiece) && moved.to.endsWith("1");
    if (!samePiece && !isWhitePromo && !isBlackPromo) {
      return false;
    }
  }

  if (remainingArrived.size > 0) return false;

  const expectedRemoved = new Set(remainingVacated.keys());
  if (delta.removedSquares.length !== expectedRemoved.size) return false;
  for (const sq of delta.removedSquares) {
    if (!expectedRemoved.delete(sq)) return false;
  }
  if (expectedRemoved.size > 0) return false;

  const expectedFiles = new Set<string>();
  for (const file of files) {
    for (let rank = 1; rank <= 8; rank++) {
      const sq = `${file}${rank}`;
      const r = root.get(sq);
      const t = target.get(sq);
      const rp = r === "P" || r === "p" ? r : null;
      const tp = t === "P" || t === "p" ? t : null;
      if (rp !== tp) {
        expectedFiles.add(file);
        break;
      }
    }
  }
  if (delta.pawnFilesChanged.length !== expectedFiles.size) return false;
  for (const file of delta.pawnFilesChanged) {
    if (!expectedFiles.delete(file)) return false;
  }
  return expectedFiles.size === 0;
}

function extractMainLineFromSnapshot(snapshotJson: string): {
  readonly moves: string[];
  readonly nodeIds: string[];
  readonly firstMove: string | null;
  readonly breakdownNodeId: string;
  readonly breakdownFen: string | null;
  readonly ancestorFen: string | null;
} {
  const tree = TrainingSnapshotSchema.parse(parseSnapshotJson(snapshotJson));
  const root = tree.nodes.root;
  const startId =
    tree.committedNodeId && Object.hasOwn(tree.nodes, tree.committedNodeId)
      ? tree.committedNodeId
      : root?.children[0];
  const moves: string[] = [];
  const nodeIds: string[] = [];
  let cursor = startId;
  const visited = new Set<string>(["root"]);
  while (cursor && !visited.has(cursor) && Object.hasOwn(tree.nodes, cursor)) {
    visited.add(cursor);
    const node = tree.nodes[cursor]!;
    if (node.move) {
      moves.push(node.move);
      nodeIds.push(node.nodeId);
    }
    cursor = node.children[0];
  }
  const breakdownNodeId = nodeIds[0] ?? "root";
  const breakdownNode = tree.nodes[breakdownNodeId];
  const parentNode = breakdownNode?.parentId
    ? tree.nodes[breakdownNode.parentId]
    : undefined;
  return {
    moves,
    nodeIds,
    firstMove: moves[0] ?? null,
    breakdownNodeId,
    breakdownFen: breakdownNode?.strictFen ?? tree.rootFen,
    ancestorFen: parentNode?.strictFen ?? tree.rootFen,
  };
}

function makeFixtureAudit(input: {
  readonly auditId: string;
  readonly submissionId: string;
  readonly mode: EvidenceMode;
  readonly sequence: number;
  readonly flawed: boolean;
  readonly breakdownNodeId: string;
  readonly cp: number;
}): AuditV2 {
  const hexA = "a".repeat(64);
  const hexB = "b".repeat(64);
  const faultId = `fault-${input.auditId}`;
  return {
    schemaVersion: "2.0.0",
    auditId: input.auditId,
    submissionId: input.submissionId,
    mode: input.mode,
    inputSha256: hexA,
    evaluatorManifestSha256: hexB,
    auditPurpose: "INITIAL",
    sequence: input.sequence,
    createdAtMs: 1_700_000_000_000 + input.sequence * 1000,
    supersedesAuditId: null,
    status: "COMPLETE",
    primaryFault: input.flawed ? faultId : null,
    faults: input.flawed
      ? [
          {
            faultId,
            code: "MISSED_OPPONENT_INTERMEZZO",
            nodeId: input.breakdownNodeId,
          },
        ]
      : [],
    coverage: {
      required: [input.breakdownNodeId],
      assessed: [input.breakdownNodeId],
    },
    grade: {
      rubricId: "rubric-fixture",
      rubricVersion: "v1",
      maxBasePoints: 2,
      basePoints: input.flawed ? 0.5 : 2,
      bonusPoints: 0,
      coveredBranches: input.flawed ? 0 : 1,
      totalBranches: 1,
    },
    objectiveScore: {
      kind: "CP",
      cp: input.cp,
      perspective: "ROOT_SIDE",
      bound: "EXACT",
    },
    humanPolicy: null,
  };
}

function encodeBase64UrlUtf8(input: string): string {
  const bytes = new TextEncoder().encode(input);
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary)
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
}

function decodeBase64UrlUtf8(raw: string): string | null {
  if (!raw || raw.length > 512 || !/^[A-Za-z0-9_-]+$/.test(raw)) {
    return null;
  }
  try {
    const padded = raw.replace(/-/g, "+").replace(/_/g, "/");
    const mod = padded.length % 4;
    if (mod === 1) return null;
    const base64 = mod === 0 ? padded : padded + "=".repeat(4 - mod);
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return null;
  }
}

interface StoredPlanSlot {
  readonly ordinal: number;
  readonly itemId: string;
  readonly exerciseVersionId: string;
  readonly positionId: string;
  readonly skill: string;
  readonly depth: string;
  readonly difficultyBand: number;
  readonly purpose: string;
  readonly source: "DUE_REVIEW" | "UNSEEN_TRAINING" | "REDISTRIBUTED";
  readonly reasons: PlanSlotView["reasons"];
  readonly drill: ExerciseDrill;
}

interface StoredPlan {
  readonly planId: string;
  readonly parentPlanId: string | null;
  readonly settingsVersionId: string;
  readonly minutes: number;
  readonly allocation: PlanView["allocation"];
  readonly reasons: PlanView["reasons"];
  readonly slots: StoredPlanSlot[];
  readonly difficultySuggestion: PlanView["difficultySuggestion"];
  readonly recommendedLessons: PlanView["recommendedLessons"];
}

interface StoredPracticeSlot {
  readonly ordinal: number;
  readonly itemId: string | null;
  readonly exerciseVersionId: string | null;
  readonly positionId: string | null;
  readonly drill: ExerciseDrill | null;
  readonly purpose: string | null;
  runId: string | null;
  runState: string | null;
  resolved: boolean;
  skipped: boolean;
}

interface StoredPracticeSession {
  readonly sessionId: string;
  readonly kind: PracticeSessionKind;
  readonly mode: EvidenceMode;
  readonly planId: string | null;
  readonly startedAt: string;
  endedAt: string | null;
  readonly slots: StoredPracticeSlot[];
}

interface StoredImportJob {
  readonly importId: string;
  readonly platform: ImportPlatform;
  readonly username: string;
  readonly maxGames: number;
  readonly activeUserJob: boolean;
  state: ImportState;
  counts: ImportCounts;
  errorCode: string | null;
  polls: number;
}

interface StoredGame {
  readonly item: GameListItem;
  readonly measures: GameMeasures | null;
  readonly linkedPositionId: string | null;
}

interface StoredExportJob {
  readonly exportId: string;
  state: "READY" | "DOWNLOADED" | "EXPIRED";
  readonly expiresAt: string;
  downloadedAt: string | null;
  readonly manifest: Record<string, unknown>;
  archive: Record<string, unknown> | null;
}

const FIXTURE_POSITIONS: ReadonlyArray<
  readonly [string, string, PositionHistory]
> = [
  [
    "pos-1",
    DEFAULT_START_FEN,
    { startFen: DEFAULT_START_FEN, moves: [], completeness: "PARTIAL" },
  ],
  [
    "pos-fixture-2",
    "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
    {
      startFen: DEFAULT_START_FEN,
      moves: ["e2e4", "e7e5", "g1f3", "b8c6"],
      completeness: "COMPLETE",
    },
  ],
  [
    "pos-fixture-3",
    "8/5pk1/6p1/7p/3R4/5PKP/8/8 w - - 0 40",
    {
      startFen: "8/5pk1/6p1/7p/3R4/5PKP/8/8 w - - 0 40",
      moves: [],
      completeness: "PARTIAL",
    },
  ],
  [
    "pos-fixture-4",
    "r2q1rk1/ppp2ppp/2n1bn2/3pp3/4P3/1NN1BP2/PPPQ2PP/2KR1B1R w - - 4 10",
    {
      startFen:
        "r2q1rk1/ppp2ppp/2n1bn2/3pp3/4P3/1NN1BP2/PPPQ2PP/2KR1B1R w - - 4 10",
      moves: [],
      completeness: "PARTIAL",
    },
  ],
];

function makeSeededMeasures(
  configVersion: string,
  totalPlayerMoves: number,
  openingExact: number,
  middlegameExact: number,
  endgameExact: number,
  heldWin: boolean,
): GameMeasures {
  const opMoves = Math.min(10, totalPlayerMoves);
  const mgMoves = Math.max(0, Math.min(18, totalPlayerMoves - opMoves));
  const egMoves = Math.max(0, totalPlayerMoves - opMoves - mgMoves);
  return {
    schemaVersion: "1.0.0",
    configVersion,
    phaseRuleVersion: "material-v1",
    totalPlayerMoves,
    moveQualityByPhase: {
      opening: {
        moves: opMoves,
        exact: Math.min(opMoves, openingExact),
        smallLoss: Math.max(0, opMoves - openingExact),
        mistake: 0,
        blunder: 0,
        mateBandEvents: 0,
      },
      middlegame: {
        moves: mgMoves,
        exact: Math.min(mgMoves, middlegameExact),
        smallLoss: Math.max(0, Math.min(2, mgMoves - middlegameExact)),
        mistake: Math.max(0, mgMoves - middlegameExact - 2),
        blunder: 0,
        mateBandEvents: 0,
      },
      endgame: {
        moves: egMoves,
        exact: Math.min(egMoves, endgameExact),
        smallLoss: Math.max(0, egMoves - endgameExact),
        mistake: 0,
        blunder: 0,
        mateBandEvents: 0,
      },
    },
    timeUse: {
      avgSpentOpeningSec: 6.4,
      avgSpentMiddlegameSec: 18.2,
      avgSpentEndgameSec: 14.5,
      avgSpentOnLossSec: 9.8,
      lossMovesTimed: 4,
      lowClockErrors: 1,
    },
    conversion:
      totalPlayerMoves >= 12
        ? {
            winningThresholdCp: 200,
            heldWin,
            firstWinningPly: 28,
          }
        : null,
    depthBeforeDeparture: 6,
    judgedSituations: {
      validated: false,
      items: [],
    },
  };
}

export class FixtureApiAdapter implements ApiPort {
  private session: SessionIdentityView | null;
  private scenario: FixtureScenario;
  private resumableSessionEnabled: boolean;
  private billingTier: PlanTier;
  private calibrationCompleted: boolean;
  private hasBenchmarkBaseline: boolean;
  private readonly positions = new Map<string, FixturePositionSeed>();
  private readonly runs = new Map<string, StoredRun>();
  private readonly receipts = new Map<string, CommandReceipt>();
  private readonly submissionKeys = new Map<
    string,
    { readonly runId: string; readonly submission: StoredSubmission }
  >();
  private readonly plans = new Map<string, StoredPlan>();
  private readonly practiceSessions = new Map<string, StoredPracticeSession>();
  private readonly dueReviews: DueReviewView[] = [];
  private readonly keptItems = new Set<string>();
  private readonly imports = new Map<string, StoredImportJob>();
  private readonly games: StoredGame[] = [];
  private readonly personalItems: PersonalListItem[] = [];
  private readonly archiveSeed: ArchiveEntryView[] = [];
  private readonly goals: GoalView[] = [];
  private consistency: ConsistencySummaryView;
  private readonly exports = new Map<string, StoredExportJob>();
  private readonly beforeRequestHook:
    | ((operation: FixtureOperation) => ApiErrorEnvelope | null | undefined)
    | undefined;
  private readonly afterMutationHook:
    | ((operation: FixtureOperation) => ApiErrorEnvelope | null | undefined)
    | undefined;
  private readonly queuedFailures = new Map<
    FixtureOperation,
    FixtureFailureSpec[]
  >();
  private nextSeq = 1;

  constructor(options: FixtureApiOptions = {}) {
    this.session = options.initialSession ?? null;
    this.scenario = options.scenario ?? "default";
    this.resumableSessionEnabled = options.resumableSession ?? true;
    this.billingTier = options.billingTier ?? "PRO";
    this.calibrationCompleted = options.calibrationCompleted ?? true;
    this.hasBenchmarkBaseline = options.hasBenchmarkBaseline ?? true;
    this.beforeRequestHook = options.beforeRequest;
    this.afterMutationHook = options.afterMutation;
    for (const [id, rootFen, history] of FIXTURE_POSITIONS) {
      this.positions.set(id, { rootFen, history });
    }
    if (options.positions) {
      for (const [id, seed] of Object.entries(options.positions)) {
        this.positions.set(id, seed);
      }
    }
    this.consistency = this.createInitialConsistency();
    this.seedBatchBFixtures();
    this.restoreFromSessionStorage();
    if (options.scenario) {
      this.scenario = options.scenario;
    }
  }

  setScenario(scenario: FixtureScenario): void {
    this.scenario = scenario;
    this.persistToSessionStorage();
  }

  setResumableSessionEnabled(enabled: boolean): void {
    this.resumableSessionEnabled = enabled;
    const seeded = this.practiceSessions.get("sess-fixture-daily-1");
    if (seeded) {
      seeded.endedAt = enabled ? null : "2026-12-11T09:00:00.000000Z";
    }
  }

  setBillingTier(tier: PlanTier): void {
    this.billingTier = tier;
  }

  private createInitialConsistency(): ConsistencySummaryView {
    const recentWeeks = [
      {
        weekStart: "2026-12-07",
        targetDays: 4,
        activeDays: 2,
        met: false,
        inProgress: true,
      },
      {
        weekStart: "2026-11-30",
        targetDays: 4,
        activeDays: 4,
        met: true,
        inProgress: false,
      },
      {
        weekStart: "2026-11-23",
        targetDays: 4,
        activeDays: 5,
        met: true,
        inProgress: false,
      },
      {
        weekStart: "2026-11-16",
        targetDays: 3,
        activeDays: 3,
        met: true,
        inProgress: false,
      },
      {
        weekStart: "2026-11-09",
        targetDays: 3,
        activeDays: 1,
        met: false,
        inProgress: false,
      },
      {
        weekStart: "2026-11-02",
        targetDays: 3,
        activeDays: 3,
        met: true,
        inProgress: false,
      },
    ];
    return {
      enabled: true,
      timezone: "UTC",
      currentStreakWeeks: 3,
      currentWeekActiveDays: 2,
      currentTargetDays: 4,
      recentWeeks,
    };
  }

  private seedBatchBFixtures(): void {
    const cfgVersion = "ga-v1-sf18-d12";
    const defaultPlan = this.buildPlanData("plan-fixture-1", null, 12, {
      skills: null,
      depths: null,
      difficultyBand: null,
    });
    this.plans.set(defaultPlan.planId, defaultPlan);

    this.practiceSessions.set("sess-fixture-daily-1", {
      sessionId: "sess-fixture-daily-1",
      kind: "DAILY",
      mode: "STANDARD",
      planId: defaultPlan.planId,
      startedAt: "2026-12-11T08:30:00.000000Z",
      endedAt: this.resumableSessionEnabled
        ? null
        : "2026-12-11T09:00:00.000000Z",
      slots: defaultPlan.slots.map((slot, index) => ({
        ordinal: slot.ordinal,
        itemId: slot.itemId,
        exerciseVersionId: slot.exerciseVersionId,
        positionId: slot.positionId,
        drill: slot.drill,
        purpose: slot.purpose,
        runId: index === 0 ? "run-fixture-arch-1" : null,
        runState: index === 0 ? "RESOLVED" : null,
        resolved: index === 0,
        skipped: false,
      })),
    });

    // 15 due review items (> 12) to exercise Daily Review Cap overflow.
    const reviewSpecs: Array<
      readonly [string, "RETENTION" | "TRANSFER" | "MAINTENANCE", number]
    > = [
      ["item-rev-1", "RETENTION", 0],
      ["item-rev-2", "RETENTION", 1],
      ["item-rev-3", "RETENTION", 0],
      ["item-rev-4", "RETENTION", 1],
      ["item-rev-5", "RETENTION", 0],
      ["item-rev-6", "RETENTION", 1],
      ["item-rev-7", "RETENTION", 0],
      ["item-rev-8", "TRANSFER", 0],
      ["item-rev-9", "TRANSFER", 1],
      ["item-rev-10", "TRANSFER", 0],
      ["item-rev-11", "TRANSFER", 1],
      ["item-rev-12", "TRANSFER", 0],
      ["item-rev-13", "MAINTENANCE", 2],
      ["item-rev-14", "MAINTENANCE", 3],
      ["item-rev-15", "MAINTENANCE", 4],
    ];
    for (const [idx, [itemId, kind, intervalIndex]] of reviewSpecs.entries()) {
      this.dueReviews.push({
        itemId,
        kind,
        dueAt: `2026-12-${String(1 + (idx % 10)).padStart(2, "0")}T12:00:00Z`,
        intervalIndex,
        available: true,
        unavailableReason: null,
        settingsVersionId: "sv-fixture-1",
      });
      this.keptItems.add(itemId);
    }

    this.imports.set("imp-fixture-chesscom-complete", {
      importId: "imp-fixture-chesscom-complete",
      platform: "CHESS_COM",
      username: "club_improver",
      maxGames: 50,
      activeUserJob: false,
      state: "COMPLETE",
      counts: {
        fetched: 50,
        stored: 44,
        duplicates: 4,
        unsupported: 1,
        refused: 1,
      },
      errorCode: null,
      polls: 0,
    });
    this.imports.set("imp-fixture-lichess-ratelimited", {
      importId: "imp-fixture-lichess-ratelimited",
      platform: "LICHESS",
      username: "rate_limited",
      maxGames: 50,
      activeUserJob: false,
      state: "QUEUED",
      counts: {
        fetched: 18,
        stored: 16,
        duplicates: 2,
        unsupported: 0,
        refused: 0,
      },
      errorCode: "RATE_LIMITED",
      polls: 0,
    });
    this.imports.set("imp-fixture-chesscom-failed", {
      importId: "imp-fixture-chesscom-failed",
      platform: "CHESS_COM",
      username: "unknown_handle",
      maxGames: 50,
      activeUserJob: false,
      state: "FAILED",
      counts: {
        fetched: 0,
        stored: 0,
        duplicates: 0,
        unsupported: 0,
        refused: 0,
      },
      errorCode: "UNKNOWN_HANDLE",
      polls: 0,
    });
    this.imports.set("imp-fixture-lichess-cancelled", {
      importId: "imp-fixture-lichess-cancelled",
      platform: "LICHESS",
      username: "cancelled_user",
      maxGames: 50,
      activeUserJob: false,
      state: "CANCELLED",
      counts: {
        fetched: 10,
        stored: 8,
        duplicates: 1,
        unsupported: 1,
        refused: 0,
      },
      errorCode: null,
      polls: 0,
    });

    this.games.push(
      {
        item: {
          sourceGameId: "game-fixture-rapid-1",
          platform: "CHESS_COM",
          upstreamGameId: "cc-998811",
          playerColor: "w",
          playerRating: 1842,
          opponentRating: 1855,
          timeControl: "600+5",
          timeControlClass: "RAPID",
          gameResult: "1-0",
          playedAt: "2026-12-10T18:10:00Z",
          analysisState: "COMPLETE",
          pliesDone: 74,
          totalPlies: 74,
          measuresReady: true,
          configVersion: cfgVersion,
        },
        measures: makeSeededMeasures(cfgVersion, 37, 8, 13, 7, true),
        linkedPositionId: "pos-fixture-4",
      },
      {
        item: {
          sourceGameId: "game-fixture-classical-1",
          platform: "LICHESS",
          upstreamGameId: "li-774422",
          playerColor: "b",
          playerRating: 1910,
          opponentRating: 1890,
          timeControl: "1800+30",
          timeControlClass: "CLASSICAL",
          gameResult: "1/2-1/2",
          playedAt: "2026-12-09T14:20:00Z",
          analysisState: "COMPLETE",
          pliesDone: 88,
          totalPlies: 88,
          measuresReady: true,
          configVersion: cfgVersion,
        },
        measures: makeSeededMeasures(cfgVersion, 44, 9, 14, 11, false),
        linkedPositionId: "pos-fixture-3",
      },
      {
        item: {
          sourceGameId: "game-fixture-bullet-1",
          platform: "CHESS_COM",
          upstreamGameId: "cc-554433",
          playerColor: "w",
          playerRating: 1680,
          opponentRating: 1705,
          timeControl: "60+0",
          timeControlClass: "BULLET",
          gameResult: "0-1",
          playedAt: "2026-12-08T21:05:00Z",
          analysisState: "COMPLETE",
          pliesDone: 62,
          totalPlies: 62,
          measuresReady: true,
          configVersion: cfgVersion,
        },
        measures: makeSeededMeasures(cfgVersion, 31, 6, 9, 5, false),
        linkedPositionId: null,
      },
      {
        item: {
          sourceGameId: "game-fixture-abort-1",
          platform: "LICHESS",
          upstreamGameId: "li-112200",
          playerColor: "b",
          playerRating: 1790,
          opponentRating: 1802,
          timeControl: "180+0",
          timeControlClass: "BLITZ",
          gameResult: "*",
          playedAt: "2026-12-08T19:40:00Z",
          analysisState: "COMPLETE",
          pliesDone: 6,
          totalPlies: 6,
          measuresReady: true,
          configVersion: cfgVersion,
        },
        measures: makeSeededMeasures(cfgVersion, 3, 3, 0, 0, false),
        linkedPositionId: null,
      },
      {
        item: {
          sourceGameId: "game-fixture-rapid-2",
          platform: "LICHESS",
          upstreamGameId: "li-663399",
          playerColor: "w",
          playerRating: 1856,
          opponentRating: 1830,
          timeControl: "900+10",
          timeControlClass: "RAPID",
          gameResult: "1-0",
          playedAt: "2026-12-07T16:15:00Z",
          analysisState: "NOT_QUEUED",
          pliesDone: 0,
          totalPlies: 56,
          measuresReady: false,
          configVersion: cfgVersion,
        },
        measures: null,
        linkedPositionId: null,
      },
      {
        item: {
          sourceGameId: "game-fixture-bullet-2",
          platform: "CHESS_COM",
          upstreamGameId: "cc-221199",
          playerColor: "b",
          playerRating: 1692,
          opponentRating: 1675,
          timeControl: "120+1",
          timeControlClass: "BULLET",
          gameResult: "1-0",
          playedAt: "2026-12-06T20:00:00Z",
          analysisState: "QUEUED",
          pliesDone: 0,
          totalPlies: 48,
          measuresReady: false,
          configVersion: cfgVersion,
        },
        measures: null,
        linkedPositionId: null,
      },
    );

    this.personalItems.push(
      {
        exerciseVersionId: "ev-personal-1",
        positionId: "pos-fixture-4",
        createdAt: "2026-12-10T18:30:00Z",
        attempted: false,
      },
      {
        exerciseVersionId: "ev-personal-2",
        positionId: "pos-fixture-3",
        createdAt: "2026-12-09T15:00:00Z",
        attempted: true,
      },
      {
        exerciseVersionId: "ev-personal-3",
        positionId: "pos-fixture-2",
        createdAt: "2026-12-08T11:20:00Z",
        attempted: false,
      },
      {
        exerciseVersionId: "ev-personal-4",
        positionId: "pos-1",
        createdAt: "2026-12-07T09:45:00Z",
        attempted: true,
      },
    );

    this.archiveSeed.push(
      {
        runId: "run-fixture-arch-1",
        resolvedAt: "2026-12-11T08:42:15.000000Z",
        mode: "STANDARD",
        drill: "MIXED",
        outcome: "INITIAL_SUCCESS",
      },
      {
        runId: "run-fixture-arch-2",
        resolvedAt: "2026-12-10T20:14:00.000000Z",
        mode: "STANDARD",
        drill: "FIND_THE_WIN",
        outcome: "UNASSISTED_CORRECTION",
      },
      {
        runId: "run-fixture-arch-3",
        resolvedAt: "2026-12-10T17:05:30.000000Z",
        mode: "GUIDED",
        drill: "RESOURCE_HUNT",
        outcome: "ASSISTED_CORRECTION",
      },
      {
        runId: "run-fixture-arch-4",
        resolvedAt: "2026-12-09T19:30:00.000000Z",
        mode: "STRICT_OTB",
        drill: "NEXT_MOVE",
        outcome: "INITIAL_SUCCESS",
      },
      {
        runId: "run-fixture-arch-5",
        resolvedAt: "2026-12-08T14:12:45.000000Z",
        mode: "STANDARD",
        drill: "PLAY_OUT",
        outcome: "GIVEN_UP",
      },
      {
        runId: "run-fixture-arch-6",
        resolvedAt: "2026-12-07T11:00:10.000000Z",
        mode: "GUIDED",
        drill: "QUESTION",
        outcome: "CLOSED_WITHOUT_CORRECTION",
      },
    );

    for (const arch of this.archiveSeed) {
      const flawed =
        arch.outcome === "UNASSISTED_CORRECTION" ||
        arch.outcome === "ASSISTED_CORRECTION" ||
        arch.outcome === "GIVEN_UP" ||
        arch.outcome === "CLOSED_WITHOUT_CORRECTION";
      const initialAudit = makeFixtureAudit({
        auditId: `audit-arch-init-${arch.runId}`,
        submissionId: `sub-arch-init-${arch.runId}`,
        mode: arch.mode,
        sequence: 1,
        flawed,
        breakdownNodeId: "n1",
        cp: flawed ? -135 : 45,
      });
      const finalAudit =
        arch.outcome === "UNASSISTED_CORRECTION" ||
        arch.outcome === "ASSISTED_CORRECTION"
          ? makeFixtureAudit({
              auditId: `audit-arch-final-${arch.runId}`,
              submissionId: `sub-arch-final-${arch.runId}`,
              mode: arch.mode,
              sequence: 2,
              flawed: false,
              breakdownNodeId: "n1",
              cp: 52,
            })
          : initialAudit;
      this.runs.set(arch.runId, {
        runId: arch.runId,
        positionId: "pos-1",
        rootFen: DEFAULT_START_FEN,
        history: {
          startFen: DEFAULT_START_FEN,
          moves: [],
          completeness: "PARTIAL",
        },
        mode: arch.mode,
        drill: arch.drill,
        purpose: "PRACTICE",
        resolved: true,
        stage: "RECEIPT",
        blindCheckConfirmed: true,
        recoverableErrorInjected: false,
        initialAudit,
        finalAudit,
        outcome: arch.outcome,
        resolvedAtMs: Date.parse(arch.resolvedAt),
        keptItemId: null,
        drafts: new Map(),
        submissions: [],
        helpCommands: [],
        challenges: [],
        jobPolls: new Map(),
      });
    }

    this.goals.push(
      {
        goalId: "goal-fixture-1",
        kind: "ONLINE_RATING",
        detail: {
          platform: "CHESS_COM",
          timeControl: "RAPID",
          targetRating: 1950,
          skills: ["CALCULATION", "ENDGAME"],
        },
        weightingEnabled: true,
        label: null,
        latestOnlineRating: {
          platform: "CHESS_COM",
          timeControl: "600+5",
          rating: 1842,
          playedAt: "2026-12-10T18:10:00Z",
        },
        createdAt: "2026-11-15T10:00:00Z",
        endedAt: null,
      },
      {
        goalId: "goal-fixture-2",
        kind: "TRAINING_DAYS",
        detail: {
          targetDays: 4,
        },
        weightingEnabled: false,
        label: null,
        latestOnlineRating: null,
        createdAt: "2026-11-20T09:00:00Z",
        endedAt: null,
      },
    );
  }

  private buildPlanData(
    planId: string,
    parentPlanId: string | null,
    minutes: number,
    override: {
      readonly skills: string[] | null;
      readonly depths: string[] | null;
      readonly difficultyBand: number | null;
    },
  ): StoredPlan {
    const isOverride =
      override.skills !== null ||
      override.depths !== null ||
      override.difficultyBand !== null;
    const allSkills = [
      "TACTICS",
      "CALCULATION",
      "POSITIONAL",
      "STRATEGY",
      "ENDGAME",
      "OPENING",
    ];
    const allDepths = ["FLUENCY", "DECISION", "DEEP_ANALYSIS"];
    const activeSkills =
      override.skills && override.skills.length > 0
        ? override.skills
        : allSkills;
    const activeDepths =
      override.depths && override.depths.length > 0
        ? override.depths
        : allDepths;

    const slotCount = Math.max(1, Math.min(8, Math.floor(minutes / 3)));
    const templates: Array<{
      readonly itemId: string;
      readonly exerciseVersionId: string;
      readonly positionId: string;
      readonly skill: string;
      readonly depth: string;
      readonly difficultyBand: number;
      readonly purpose: string;
      readonly source: "DUE_REVIEW" | "UNSEEN_TRAINING" | "REDISTRIBUTED";
      readonly drill: ExerciseDrill;
    }> = [
      {
        itemId: "item-rev-1",
        exerciseVersionId: "ev-fixture-1",
        positionId: "pos-1",
        skill: "TACTICS",
        depth: "DECISION",
        difficultyBand: 2,
        purpose: "REVIEW",
        source: "DUE_REVIEW",
        drill: "NEXT_MOVE",
      },
      {
        itemId: "item-unseen-2",
        exerciseVersionId: "ev-fixture-2",
        positionId: "pos-fixture-2",
        skill: "CALCULATION",
        depth: "DEEP_ANALYSIS",
        difficultyBand: 3,
        purpose: "PRACTICE",
        source: "UNSEEN_TRAINING",
        drill: "MIXED",
      },
      {
        itemId: "item-unseen-3",
        exerciseVersionId: "ev-fixture-3",
        positionId: "pos-fixture-3",
        skill: "ENDGAME",
        depth: "DEEP_ANALYSIS",
        difficultyBand: 3,
        purpose: "PRACTICE",
        source: "UNSEEN_TRAINING",
        drill: "CLEAN_CONVERSION",
      },
      {
        itemId: "item-unseen-4",
        exerciseVersionId: "ev-fixture-4",
        positionId: "pos-fixture-4",
        skill: "POSITIONAL",
        depth: "DECISION",
        difficultyBand: 2,
        purpose: "PRACTICE",
        source: "UNSEEN_TRAINING",
        drill: "QUESTION",
      },
    ];

    const slots: StoredPlanSlot[] = [];
    for (let i = 0; i < slotCount; i++) {
      const tpl = templates[i % templates.length]!;
      const chosenSkill = activeSkills.includes(tpl.skill)
        ? tpl.skill
        : (activeSkills[i % activeSkills.length] ?? tpl.skill);
      const chosenDepth = activeDepths.includes(tpl.depth)
        ? tpl.depth
        : (activeDepths[i % activeDepths.length] ?? tpl.depth);
      const reasons: PlanSlotView["reasons"] =
        tpl.source === "DUE_REVIEW"
          ? isOverride
            ? ["DUE_REVIEW", "PLAYER_OVERRIDE"]
            : ["DUE_REVIEW"]
          : isOverride
            ? ["DEMONSTRATED_NEED", "GOAL", "PLAYER_OVERRIDE"]
            : ["DEMONSTRATED_NEED", "GOAL"];
      slots.push({
        ordinal: i + 1,
        itemId: `${tpl.itemId}-${i + 1}`,
        exerciseVersionId: tpl.exerciseVersionId,
        positionId: tpl.positionId,
        skill: chosenSkill,
        depth: chosenDepth,
        difficultyBand: override.difficultyBand ?? tpl.difficultyBand,
        purpose: tpl.purpose,
        source: tpl.source,
        reasons,
        drill: tpl.drill,
      });
    }

    const skillShares: PlanView["allocation"]["skillShares"] = {
      TACTICS: { share: 0.2, reasons: ["DEFAULT_SHARE", "DUE_REVIEW"] },
      CALCULATION: {
        share: 0.25,
        reasons: ["DEFAULT_SHARE", "DEMONSTRATED_NEED", "GOAL"],
      },
      POSITIONAL: { share: 0.15, reasons: ["DEFAULT_SHARE"] },
      STRATEGY: { share: 0.1, reasons: ["DEFAULT_SHARE", "COVERAGE"] },
      ENDGAME: {
        share: 0.2,
        reasons: ["DEFAULT_SHARE", "DEMONSTRATED_NEED", "GOAL"],
      },
      OPENING: { share: 0.1, reasons: ["DEFAULT_SHARE"] },
    };
    const depthShares: PlanView["allocation"]["depthShares"] = {
      FLUENCY: { share: 0.3, reasons: ["DEFAULT_SHARE"] },
      DECISION: {
        share: 0.4,
        reasons: ["DEFAULT_SHARE", "DEMONSTRATED_NEED"],
      },
      DEEP_ANALYSIS: {
        share: 0.3,
        reasons: ["DEFAULT_SHARE", "DEMONSTRATED_NEED"],
      },
    };
    const reasons: PlanView["reasons"] = {
      skills: Object.fromEntries(
        Object.entries(skillShares).map(([k, v]) => [k, [...v.reasons]]),
      ),
      depths: Object.fromEntries(
        Object.entries(depthShares).map(([k, v]) => [k, [...v.reasons]]),
      ),
      ...(isOverride
        ? {
            override: {
              skills: override.skills,
              depths: override.depths,
              difficultyBand: override.difficultyBand,
              reasonCode: "PLAYER_OVERRIDE" as const,
            },
          }
        : {}),
    };

    return {
      planId,
      parentPlanId,
      settingsVersionId: "sv-fixture-1",
      minutes,
      allocation: { skillShares, depthShares },
      reasons,
      slots,
      difficultySuggestion: isOverride
        ? null
        : {
            suggestedDifficultyDelta: 1,
            reason: "HIGH_RECENT_FIRST_EXPOSURE_ACCURACY",
            sampleSize: 14,
            accuracy: 0.86,
            requiresOverrideConfirmation: true,
          },
      recommendedLessons: [
        {
          lessonId: "lesson-fixture-1",
          lessonVersionId: "lv-fixture-1",
          theme: "rook_endgame_activity",
          skill: "ENDGAME",
          title: "Active King & Rook in 4th-Rank Endings",
          reason: "WEAK_THEME_FIRST_EXPOSURE",
          errorRate: 0.57,
          sampleSize: 7,
        },
      ],
    };
  }

  private toPlanView(plan: StoredPlan): PlanView {
    return {
      planId: plan.planId,
      parentPlanId: plan.parentPlanId,
      settingsVersionId: plan.settingsVersionId,
      minutes: plan.minutes,
      allocation: structuredClone(plan.allocation),
      reasons: structuredClone(plan.reasons),
      slots: plan.slots.map((slot) => ({
        ordinal: slot.ordinal,
        itemId: slot.itemId,
        exerciseVersionId: slot.exerciseVersionId,
        skill: slot.skill,
        depth: slot.depth,
        difficultyBand: slot.difficultyBand,
        purpose: slot.purpose,
        source: slot.source,
        reasons: [...slot.reasons],
      })),
      difficultySuggestion: structuredClone(plan.difficultySuggestion),
      recommendedLessons: structuredClone(plan.recommendedLessons),
    };
  }

  private syncPracticeSlotStates(sess: StoredPracticeSession): void {
    for (const slot of sess.slots) {
      if (!slot.runId) continue;
      const run = this.runs.get(slot.runId);
      if (run) {
        slot.resolved = run.resolved;
        slot.runState = run.resolved ? "RESOLVED" : run.stage;
      }
    }
  }

  private toPracticeSessionView(
    sess: StoredPracticeSession,
  ): PracticeSessionView {
    this.syncPracticeSlotStates(sess);
    const nextSlot =
      sess.endedAt !== null
        ? null
        : (sess.slots.find((s) => !s.resolved && !s.skipped)?.ordinal ?? null);
    return {
      sessionId: sess.sessionId,
      kind: sess.kind,
      mode: sess.mode,
      planId: sess.planId,
      startedAt: sess.startedAt,
      endedAt: sess.endedAt,
      slots: sess.slots.map((s) => ({
        ordinal: s.ordinal,
        itemId: s.itemId,
        exerciseVersionId: s.exerciseVersionId,
        purpose: s.purpose,
        runId: s.runId,
        runState: s.runState,
        resolved: s.resolved,
        skipped: s.skipped,
      })),
      nextSlotOrdinal: nextSlot,
    };
  }

  private getLatestOpenSession(): StoredPracticeSession | null {
    const open = Array.from(this.practiceSessions.values())
      .filter((s) => s.endedAt === null)
      .sort(
        (a, b) =>
          b.startedAt.localeCompare(a.startedAt) ||
          b.sessionId.localeCompare(a.sessionId),
      );
    return open[0] ?? null;
  }

  private getSessionStorage(): Storage | null {
    try {
      if (
        typeof globalThis !== "undefined" &&
        "sessionStorage" in globalThis &&
        globalThis.sessionStorage
      ) {
        return globalThis.sessionStorage;
      }
    } catch {
      return null;
    }
    return null;
  }

  private persistToSessionStorage(): void {
    const storage = this.getSessionStorage();
    if (!storage) return;
    try {
      const payload: PersistedFixtureState = {
        nextSeq: this.nextSeq,
        scenario: this.scenario,
        runs: Array.from(this.runs.values()).map((run) => ({
          runId: run.runId,
          positionId: run.positionId,
          rootFen: run.rootFen,
          history: run.history,
          mode: run.mode,
          drill: run.drill,
          purpose: run.purpose,
          resolved: run.resolved,
          stage: run.stage,
          blindCheckConfirmed: run.blindCheckConfirmed,
          recoverableErrorInjected: run.recoverableErrorInjected,
          initialAudit: run.initialAudit,
          finalAudit: run.finalAudit,
          outcome: run.outcome,
          resolvedAtMs: run.resolvedAtMs,
          keptItemId: run.keptItemId,
          submissions: run.submissions,
          helpCommands: run.helpCommands,
          challenges: run.challenges,
        })),
      };
      storage.setItem(FIXTURE_STORAGE_KEY, JSON.stringify(payload));
    } catch {
      // Ignore storage quota or sandbox restrictions in test harness.
    }
  }

  private restoreFromSessionStorage(): void {
    const storage = this.getSessionStorage();
    if (!storage) return;
    try {
      const raw = storage.getItem(FIXTURE_STORAGE_KEY);
      if (!raw) return;
      const parsed = JSON.parse(raw) as PersistedFixtureState;
      if (typeof parsed.nextSeq === "number" && parsed.nextSeq > this.nextSeq) {
        this.nextSeq = parsed.nextSeq;
      }
      if (parsed.scenario) {
        this.scenario = parsed.scenario;
      }
      for (const item of parsed.runs ?? []) {
        const stored: StoredRun = {
          runId: item.runId,
          positionId: item.positionId,
          rootFen: item.rootFen,
          history: item.history,
          mode: item.mode,
          drill: item.drill,
          purpose: item.purpose,
          resolved: item.resolved,
          stage: item.stage,
          blindCheckConfirmed: item.blindCheckConfirmed,
          recoverableErrorInjected: item.recoverableErrorInjected,
          initialAudit: item.initialAudit,
          finalAudit: item.finalAudit,
          outcome: item.outcome,
          resolvedAtMs: item.resolvedAtMs,
          keptItemId: item.keptItemId,
          drafts: new Map(),
          submissions: [...item.submissions],
          helpCommands: [...item.helpCommands],
          challenges: [...item.challenges],
          jobPolls: new Map(),
        };
        this.runs.set(stored.runId, stored);
        for (const sub of stored.submissions) {
          this.submissionKeys.set(sub.idempotencyKey, {
            runId: stored.runId,
            submission: sub,
          });
        }
      }
    } catch {
      // Ignore corrupt session storage.
    }
  }

  seedPosition(
    positionId: string,
    rootFen: string,
    history?: PositionHistory,
  ): void {
    this.positions.set(
      positionId,
      history !== undefined ? { rootFen, history } : { rootFen },
    );
  }

  resolveRun(runId: string): void {
    const run = this.runs.get(runId);
    if (run) {
      run.resolved = true;
      run.stage = "RECEIPT";
      this.persistToSessionStorage();
    }
  }

  hydrateRunFromLocal(
    snapshot: TrainingSnapshot,
    draft?: { readonly draftId: string | null; readonly revision: number },
  ): void {
    if (!this.session) {
      this.session = {
        kind: "GUEST",
        principalId: `guest-fixture-${this.nextSeq++}`,
      };
    }
    let run = this.runs.get(snapshot.runId);
    if (!run) {
      run = {
        runId: snapshot.runId,
        positionId: snapshot.positionId,
        rootFen: snapshot.rootFen,
        history: snapshot.history,
        mode: snapshot.mode as EvidenceMode,
        drill: snapshot.drill as ExerciseDrill,
        purpose: "PRACTICE",
        resolved: false,
        stage: "ANALYZING",
        blindCheckConfirmed: false,
        recoverableErrorInjected: false,
        initialAudit: null,
        finalAudit: null,
        outcome: null,
        resolvedAtMs: null,
        keptItemId: null,
        drafts: new Map(),
        submissions: [],
        helpCommands: [],
        challenges: [],
        jobPolls: new Map(),
      };
      this.runs.set(snapshot.runId, run);
    }
    if (draft && draft.revision > 0 && run.drafts.size === 0) {
      const draftId = draft.draftId ?? `draft-fixture-${this.nextSeq++}`;
      run.drafts.set(draftId, {
        draftId,
        revision: draft.revision,
        snapshot: JSON.stringify(snapshot),
        conflictOf: null,
        updatedAtSeq: this.nextSeq++,
      });
    }
    this.persistToSessionStorage();
  }

  failNext(
    operation: FixtureOperation,
    error: ApiErrorEnvelope,
    options?: { readonly afterMutation?: boolean },
  ): void {
    const queue = this.queuedFailures.get(operation) ?? [];
    queue.push(
      options?.afterMutation !== undefined
        ? { error, afterMutation: options.afterMutation }
        : { error },
    );
    this.queuedFailures.set(operation, queue);
  }

  private takeFailure(
    operation: FixtureOperation,
    phase: "before" | "after",
  ): ApiErrorEnvelope | null {
    const hooked =
      phase === "before"
        ? this.beforeRequestHook?.(operation)
        : this.afterMutationHook?.(operation);
    if (hooked) return hooked;

    const queue = this.queuedFailures.get(operation);
    if (!queue || queue.length === 0) return null;
    const head = queue[0]!;
    const matchesPhase =
      phase === "after" ? head.afterMutation === true : !head.afterMutation;
    if (!matchesPhase) return null;
    queue.shift();
    return head.error;
  }

  private receiptKey(operation: string, commandKey: string): string {
    return `${operation}:${commandKey}`;
  }

  private lookupReceipt<T>(
    operation: string,
    commandKey: string,
    digest: string,
  ):
    | { readonly hit: true; readonly value: ApiResult<T> }
    | { readonly hit: false } {
    const existing = this.receipts.get(this.receiptKey(operation, commandKey));
    if (!existing) return { hit: false };
    if (existing.digest !== digest) {
      return {
        hit: true,
        value: errorResult("IDEMPOTENCY_CONFLICT", 409),
      };
    }
    return {
      hit: true,
      value: { ok: true, data: structuredClone(existing.result) as T },
    };
  }

  private storeReceipt(
    operation: string,
    commandKey: string,
    digest: string,
    result: unknown,
  ): void {
    this.receipts.set(this.receiptKey(operation, commandKey), {
      digest,
      result: structuredClone(result),
    });
  }

  private evaluateSubmission(run: StoredRun, sub: StoredSubmission): void {
    const info = extractMainLineFromSnapshot(sub.snapshot);
    const firstSub = run.submissions[0];
    const firstInfo = firstSub
      ? extractMainLineFromSnapshot(firstSub.snapshot)
      : info;

    let flawed = false;
    if (this.scenario === "flawed") {
      if (sub.attemptIndex === 1) {
        flawed = true;
      } else {
        const lineChanged = info.moves.join(" ") !== firstInfo.moves.join(" ");
        flawed = !lineChanged;
      }
    }

    const audit = makeFixtureAudit({
      auditId: `audit-fixture-${sub.attemptIndex}-${run.runId}`,
      submissionId: sub.submissionId,
      mode: run.mode,
      sequence: sub.attemptIndex,
      flawed,
      breakdownNodeId: info.breakdownNodeId,
      cp: flawed ? -145 : 42,
    });

    if (!run.initialAudit) {
      run.initialAudit = audit;
    }
    run.finalAudit = audit;
  }

  private classifyRunAfterAudit(run: StoredRun): void {
    const latest = run.submissions[run.submissions.length - 1];
    if (!latest) return;

    if (!run.blindCheckConfirmed && latest.attemptIndex === 1) {
      run.stage = "BLIND_CHECK";
      return;
    }

    const latestAudit = run.finalAudit;
    const hasFaults = (latestAudit?.faults.length ?? 0) > 0;
    const hasHelp = run.helpCommands.length > 0;

    if (!hasFaults) {
      const initialFaults = (run.initialAudit?.faults.length ?? 0) > 0;
      let outcome: ResolutionOutcome;
      if (!initialFaults && !hasHelp) {
        outcome = "INITIAL_SUCCESS";
      } else if (!initialFaults && hasHelp) {
        outcome = "INITIAL_ASSISTED_SUCCESS";
      } else if (initialFaults && !hasHelp) {
        outcome = "UNASSISTED_CORRECTION";
      } else {
        outcome = "ASSISTED_CORRECTION";
      }
      run.outcome = outcome;
      run.resolved = true;
      run.resolvedAtMs = Date.now();
      run.stage = "RECEIPT";
      return;
    }

    const openChallenge = run.challenges.find((ch) => !ch.repaired);
    if (hasHelp && openChallenge) {
      run.stage = "SPARRING";
      return;
    }

    if (hasHelp) {
      run.stage = "PINPOINT";
      return;
    }

    run.stage = "SELF_CHECK";
  }

  private buildImmediateReview(
    run: StoredRun,
    snapshotJson: string,
  ): ImmediateReviewView & { readonly stage: "IMMEDIATE_REVIEW" } {
    const info = extractMainLineFromSnapshot(snapshotJson);
    const accepted = info.firstMove ? [info.firstMove] : ["e2e4"];
    return {
      stage: "IMMEDIATE_REVIEW",
      runId: run.runId,
      mode: run.mode,
      decision: "FULL",
      justification: "FULL",
      acceptedMoves: accepted,
      correctAnswer: null,
      keyReply: run.rootFen === DEFAULT_START_FEN ? "e7e5" : null,
      explanation:
        "Verified main continuation meets the tactical and structural requirement.",
      resolutionOutcome: "INITIAL_SUCCESS",
    };
  }

  private buildPinpointView(
    run: StoredRun,
    help: StoredHelpCommand,
  ): PinpointView & { readonly stage: "PINPOINT" } {
    const latest = run.submissions[run.submissions.length - 1]!;
    const info = extractMainLineFromSnapshot(latest.snapshot);
    const auditId =
      run.finalAudit?.auditId ?? `audit-fixture-${latest.attemptIndex}`;
    const move = info.firstMove;
    const highlightSquares =
      help.tier === "GEOMETRIC_HINT" && move && move.length >= 4
        ? Array.from(new Set([move.slice(0, 2), move.slice(2, 4)]))
        : [];
    const breakdownFaultIds =
      run.finalAudit?.faults.map((fault) => fault.faultId) ?? [];
    const breakdownFaultId =
      run.finalAudit?.primaryFault ?? breakdownFaultIds[0];
    return {
      schemaVersion: "2.0.0",
      stage: "PINPOINT",
      runId: run.runId,
      mode: run.mode,
      breakdownNodeId: info.breakdownNodeId,
      ...(breakdownFaultId ? { breakdownFaultId } : {}),
      ...(breakdownFaultIds.length > 0 ? { breakdownFaultIds } : {}),
      faultIds: breakdownFaultIds,
      currentFen: info.breakdownFen ?? run.rootFen,
      question:
        help.tier === "GEOMETRIC_HINT"
          ? "Inspect the highlighted squares for an opponent counter-resource."
          : "Check the opponent reply available at this branch.",
      highlightSquares,
      submissionId: latest.submissionId,
      auditId,
      assistanceEventId: help.eventId,
      assistanceTier: help.tier,
    };
  }

  private buildSparringView(
    run: StoredRun,
    challenge: StoredChallenge,
  ): SparringView & { readonly stage: "SPARRING" } {
    const latest = run.submissions[run.submissions.length - 1]!;
    const help =
      run.helpCommands[run.helpCommands.length - 1]?.eventId ??
      "help-fixture-1";
    return {
      schemaVersion: "2.0.0",
      stage: "SPARRING",
      runId: run.runId,
      mode: run.mode,
      challengeId: challenge.challengeId,
      submissionId: latest.submissionId,
      auditId: challenge.sourceAuditId,
      assistanceEventId: help,
      currentFen: challenge.legalAncestorFen,
      question: "Find the strongest continuation from this position.",
      actions: ["MOVE", "REQUEST_HINT", "LEAVE", "GIVE_UP"],
    };
  }

  private buildReceiptView(
    run: StoredRun,
  ): ReceiptView & { readonly stage: "RECEIPT" } {
    const firstSub = run.submissions[0] ?? null;
    const latestSub = run.submissions[run.submissions.length - 1] ?? null;
    const playerLines: string[][] = [];
    for (const sub of run.submissions) {
      const info = extractMainLineFromSnapshot(sub.snapshot);
      if (info.moves.length > 0) {
        playerLines.push(info.moves);
      }
    }
    const firstLine = playerLines[0] ?? null;
    const lastLine = playerLines[playerLines.length - 1] ?? null;
    const outcome = run.outcome ?? "INITIAL_SUCCESS";
    let bestLine: string[] | null = null;
    if (run.rootFen === DEFAULT_START_FEN) {
      if (outcome === "INITIAL_SUCCESS") {
        bestLine = firstLine ?? ["e2e4", "e7e5"];
      } else if (outcome === "GIVEN_UP") {
        bestLine = ["e2e4", "e7e5"];
      } else if (
        lastLine &&
        (outcome === "UNASSISTED_CORRECTION" ||
          outcome === "ASSISTED_CORRECTION")
      ) {
        bestLine = lastLine;
      } else {
        bestLine =
          firstLine?.[0] === "e2e4" ? ["g1f3", "d7d5"] : ["e2e4", "e7e5"];
      }
    } else {
      bestLine = lastLine ?? firstLine;
    }

    const challengeIds = run.challenges
      .filter((ch) => ch.repaired)
      .map((ch) => ch.challengeId);
    const verification =
      outcome === "GIVEN_UP"
        ? ({ kind: "GIVE_UP" } as const)
        : challengeIds.length > 0
          ? ({ kind: "CHALLENGES", challengeIds } as const)
          : latestSub && run.finalAudit
            ? ({
                kind: "SUBMISSION",
                submissionId: latestSub.submissionId,
                auditId: run.finalAudit.auditId,
              } as const)
            : ({
                kind: "REVIEW_POLICY",
                auditId: run.finalAudit?.auditId ?? null,
              } as const);

    const summaryMap: Readonly<Record<ResolutionOutcome, string>> = {
      INITIAL_SUCCESS: "Initial analysis verified sound without faults.",
      INITIAL_ASSISTED_SUCCESS:
        "Initial analysis verified sound after assistance.",
      UNASSISTED_CORRECTION:
        "Initial fault repaired unassisted on subsequent submission.",
      ASSISTED_CORRECTION: "Initial fault repaired with staged assistance.",
      GIVEN_UP: "Run ended by give-up; verified reference line disclosed.",
      CLOSED_WITHOUT_CORRECTION: "Run closed without full correction.",
      CLOSED_NOT_ASSESSED: "Run closed without complete engine verification.",
      ABANDONED: "Run abandoned before resolution.",
    };

    return {
      schemaVersion: "2.0.0",
      stage: "RECEIPT",
      runId: run.runId,
      mode: run.mode,
      rootFen: run.rootFen,
      resolution: {
        runId: run.runId,
        mode: run.mode,
        initialSubmissionId: firstSub?.submissionId ?? null,
        initialAuditId: run.initialAudit?.auditId ?? null,
        finalSubmissionId: latestSub?.submissionId ?? null,
        outcome,
        verification,
        resolvedAtMs: run.resolvedAtMs ?? Date.now(),
        assistanceEventIds: run.helpCommands.map((h) => h.eventId),
      },
      initialAudit: run.initialAudit,
      finalAudit: run.finalAudit,
      challenges: run.challenges.map((ch) => ({
        challengeId: ch.challengeId,
        runId: run.runId,
        sourceAuditId: ch.sourceAuditId,
        faultIds: ch.faultIds,
        attempts: ch.attempts,
        verifications: ch.verifications,
      })),
      playerLines,
      bestLine,
      alternatives:
        run.rootFen === DEFAULT_START_FEN
          ? [
              {
                moves: ["d2d4", "d7d5"],
                creditPoints: 1.5,
                label: "Solid central counter-claim",
              },
            ]
          : [],
      gradeBreakdown: run.finalAudit
        ? [
            {
              slotId: "main",
              nodeId: "n1",
              required: true,
              status: run.finalAudit.faults.length === 0 ? "MATCHED" : "MISSED",
              points: run.finalAudit.grade?.basePoints ?? 0,
              limitation: null,
            },
          ]
        : null,
      summary: summaryMap[outcome],
    };
  }

  async health(): Promise<ApiResult<HealthResponse>> {
    const before = this.takeFailure("health", "before");
    if (before) return { ok: false, error: before };
    return {
      ok: true,
      data: {
        status: "ok",
        service: "chess2gm-api",
        apiVersion: "1",
      },
    };
  }

  async getSession(): Promise<ApiResult<SessionIdentityView>> {
    const before = this.takeFailure("getSession", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) {
      return errorResult("UNAUTHORIZED", 401);
    }
    return { ok: true, data: structuredClone(this.session) };
  }

  async createGuest(): Promise<ApiResult<GuestCreatedView>> {
    const before = this.takeFailure("createGuest", "before");
    if (before) return { ok: false, error: before };
    if (this.session && this.session.kind === "ACCOUNT") {
      return errorResult("SESSION_ACTIVE", 409);
    }
    const principalId = `guest-fixture-${this.nextSeq++}`;
    this.session = { kind: "GUEST", principalId };
    const after = this.takeFailure("createGuest", "after");
    if (after) return { ok: false, error: after };
    this.persistToSessionStorage();
    return { ok: true, data: { principalId } };
  }

  async ensureSession(): Promise<ApiResult<SessionIdentityView>> {
    const existing = await this.getSession();
    if (existing.ok || existing.error.status !== 401) {
      return existing;
    }
    const guest = await this.createGuest();
    if (!guest.ok) return guest;
    return {
      ok: true,
      data: { kind: "GUEST", principalId: guest.data.principalId },
    };
  }

  async startRun(input: StartRunRequest): Promise<ApiResult<RunStartView>> {
    const before = this.takeFailure("startRun", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = StartRunRequestSchema.safeParse(input);
    if (!parsed.success) {
      return errorResult("INVALID_REQUEST", 400);
    }
    const req = parsed.data;
    const digest = JSON.stringify([
      req.positionId,
      req.exerciseVersionId,
      req.mode,
      req.drill,
      req.linkedRunId,
      req.purpose ?? "PRACTICE",
    ]);
    const cached = this.lookupReceipt<RunStartView>(
      "START_RUN",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    if (req.drill === "TIMED_MIXED_BLOCK") {
      return errorResult("TIMED_BLOCK_ROUTE_REQUIRED", 422);
    }
    const policy = getAssistancePolicy(req.mode);
    if (req.drill === "ASSISTED_EVAL_BAR" && !policy.validateLegality) {
      return errorResult("MODE_DRILL_MISMATCH", 422);
    }
    if (req.linkedRunId !== null && !this.runs.has(req.linkedRunId)) {
      return errorResult("NOT_FOUND", 404);
    }

    const seeded = this.positions.get(req.positionId) ?? {
      rootFen: DEFAULT_START_FEN,
    };
    const history: PositionHistory = seeded.history ?? {
      startFen: seeded.rootFen,
      moves: [],
      completeness: "PARTIAL",
    };
    const runId = `run-fixture-${this.nextSeq++}`;
    const purpose = req.purpose ?? "PRACTICE";
    const run: StoredRun = {
      runId,
      positionId: req.positionId,
      rootFen: seeded.rootFen,
      history,
      mode: req.mode,
      drill: req.drill,
      purpose,
      resolved: false,
      stage: "ANALYZING",
      blindCheckConfirmed: false,
      recoverableErrorInjected: false,
      initialAudit: null,
      finalAudit: null,
      outcome: null,
      resolvedAtMs: null,
      keptItemId: null,
      drafts: new Map(),
      submissions: [],
      helpCommands: [],
      challenges: [],
      jobPolls: new Map(),
    };
    this.runs.set(runId, run);
    this.persistToSessionStorage();

    const view: RunStartView = {
      runId,
      mode: run.mode,
      drill: run.drill,
      position: {
        positionId: run.positionId,
        rootFen: run.rootFen,
        history: run.history,
      },
      runContext: {
        purpose: run.purpose,
        effectiveReviewPolicy:
          this.scenario === "immediate" ? "IMMEDIATE" : "STAGED",
        countsTowardMastery: false,
      },
      exercise: null,
    };
    this.storeReceipt("START_RUN", req.commandKey, digest, view);
    const after = this.takeFailure("startRun", "after");
    if (after) return { ok: false, error: after };
    return { ok: true, data: view };
  }

  async saveDraft(
    runId: string,
    input: SaveDraftRequest,
  ): Promise<ApiResult<SaveDraftResult>> {
    const before = this.takeFailure("saveDraft", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = SaveDraftRequestSchema.safeParse(input);
    if (!parsed.success) {
      return errorResult("INVALID_REQUEST", 400);
    }
    const req = parsed.data;

    let tree: TrainingSnapshot;
    try {
      tree = TrainingSnapshotSchema.parse(parseSnapshotJson(req.snapshot));
    } catch {
      return errorResult("INVALID_SNAPSHOT_SHAPE", 422);
    }
    if (tree.lifecycle !== "DRAFT") {
      return errorResult("DRAFT_REQUIRED", 422);
    }

    const digest = JSON.stringify([
      runId,
      req.draftId,
      req.expectedRevision,
      canonicalJsonString(tree),
    ]);
    const cached = this.lookupReceipt<SaveDraftResult>(
      "SAVE_DRAFT",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);
    if (run.resolved) return errorResult("IDEMPOTENCY_CONFLICT", 409);
    if (
      tree.runId !== runId ||
      tree.mode !== run.mode ||
      tree.positionId !== run.positionId ||
      tree.drill !== run.drill ||
      tree.rootFen !== run.rootFen
    ) {
      return errorResult("RUN_CONTEXT_MISMATCH", 422);
    }
    const policy = getAssistancePolicy(run.mode);
    if (
      policy.validateLegality &&
      Object.values(tree.nodes).some((node) => !node.strictlyLegal)
    ) {
      return errorResult("ILLEGAL_ASSISTED_TREE", 422);
    }

    let result: SaveDraftResult;
    if (req.draftId !== null) {
      const existing = run.drafts.get(req.draftId);
      if (!existing) return errorResult("NOT_FOUND", 404);
      if (existing.revision === req.expectedRevision) {
        existing.revision += 1;
        existing.snapshot = req.snapshot;
        existing.updatedAtSeq = this.nextSeq++;
        result = {
          draftId: existing.draftId,
          revision: existing.revision,
          forked: false,
        };
      } else {
        const forkId = `draft-fixture-${this.nextSeq++}`;
        run.drafts.set(forkId, {
          draftId: forkId,
          revision: 1,
          snapshot: req.snapshot,
          conflictOf: req.draftId,
          updatedAtSeq: this.nextSeq++,
        });
        result = { draftId: forkId, revision: 1, forked: true };
      }
    } else {
      if (req.expectedRevision !== 0) {
        return errorResult("IDEMPOTENCY_CONFLICT", 409);
      }
      const draftId = `draft-fixture-${this.nextSeq++}`;
      run.drafts.set(draftId, {
        draftId,
        revision: 1,
        snapshot: req.snapshot,
        conflictOf: null,
        updatedAtSeq: this.nextSeq++,
      });
      result = { draftId, revision: 1, forked: false };
    }

    this.storeReceipt("SAVE_DRAFT", req.commandKey, digest, result);
    const after = this.takeFailure("saveDraft", "after");
    if (after) return { ok: false, error: after };
    return { ok: true, data: result };
  }

  async loadDraft(runId: string): Promise<ApiResult<LoadDraftResult>> {
    const before = this.takeFailure("loadDraft", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const run = this.runs.get(runId);
    if (!run || run.drafts.size === 0) return errorResult("NOT_FOUND", 404);

    const ordered = Array.from(run.drafts.values()).sort(
      (a, b) => b.updatedAtSeq - a.updatedAtSeq,
    );
    const latest = ordered[0]!;
    const forkedParents = new Set(
      ordered
        .map((d) => d.conflictOf)
        .filter((id): id is string => id !== null),
    );
    const conflicts = ordered
      .filter(
        (d) =>
          d.draftId !== latest.draftId &&
          (d.conflictOf !== null || forkedParents.has(d.draftId)),
      )
      .map((d) => ({ draftId: d.draftId, revision: d.revision }));

    return {
      ok: true,
      data: {
        draftId: latest.draftId,
        revision: latest.revision,
        snapshot: latest.snapshot,
        conflicts,
      },
    };
  }

  async commitSubmission(
    runId: string,
    input: CommitSubmissionRequest,
  ): Promise<ApiResult<CommitSubmissionResult>> {
    const before = this.takeFailure("commitSubmission", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = CommitSubmissionRequestSchema.safeParse(input);
    if (!parsed.success) {
      return errorResult("INVALID_REQUEST", 400);
    }
    const req = parsed.data;

    let tree: TrainingSnapshot;
    try {
      tree = TrainingSnapshotSchema.parse(parseSnapshotJson(req.snapshot));
    } catch {
      return errorResult("INVALID_SNAPSHOT_SHAPE", 422);
    }
    if (tree.lifecycle !== "SUBMITTED") {
      return errorResult("SUBMITTED_TREE_REQUIRED", 422);
    }
    if (tree.runId !== runId) {
      return errorResult("RUN_CONTEXT_MISMATCH", 422);
    }

    const prior = this.submissionKeys.get(req.idempotencyKey);
    if (prior) {
      if (
        prior.runId !== runId ||
        prior.submission.submissionId !== req.submissionId ||
        prior.submission.expectedPreviousSubmissionId !==
          req.expectedPreviousSubmissionId ||
        prior.submission.snapshot !== req.snapshot
      ) {
        return errorResult("IDEMPOTENCY_CONFLICT", 409);
      }
      return {
        ok: true,
        data: {
          submissionId: prior.submission.submissionId,
          jobId: prior.submission.jobId,
          attemptIndex: prior.submission.attemptIndex,
          duplicate: true,
        },
      };
    }

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);
    if (run.resolved) return errorResult("NOT_FOUND", 404);
    if (
      tree.mode !== run.mode ||
      tree.positionId !== run.positionId ||
      tree.drill !== run.drill ||
      tree.rootFen !== run.rootFen
    ) {
      return errorResult("RUN_CONTEXT_MISMATCH", 422);
    }
    const policy = getAssistancePolicy(run.mode);
    if (
      policy.validateLegality &&
      Object.values(tree.nodes).some((node) => !node.strictlyLegal)
    ) {
      return errorResult("ILLEGAL_ASSISTED_TREE", 422);
    }

    const latestSub =
      run.submissions.length > 0
        ? run.submissions[run.submissions.length - 1]!.submissionId
        : null;
    if (latestSub !== req.expectedPreviousSubmissionId) {
      return errorResult("STALE_SUBMISSION", 409);
    }

    const stored: StoredSubmission = {
      submissionId: req.submissionId,
      idempotencyKey: req.idempotencyKey,
      expectedPreviousSubmissionId: req.expectedPreviousSubmissionId,
      snapshot: req.snapshot,
      jobId: `job-fixture-${this.nextSeq++}`,
      attemptIndex: run.submissions.length + 1,
      blindRevision: Boolean(req.blindRevision),
    };
    run.submissions.push(stored);
    this.submissionKeys.set(req.idempotencyKey, { runId, submission: stored });

    if (this.scenario === "immediate") {
      run.resolved = true;
      run.outcome = "INITIAL_SUCCESS";
      run.resolvedAtMs = Date.now();
      run.stage = "IMMEDIATE_REVIEW";
      this.persistToSessionStorage();
      const immediate = this.buildImmediateReview(run, req.snapshot);
      const after = this.takeFailure("commitSubmission", "after");
      if (after) return { ok: false, error: after };
      return { ok: true, data: immediate };
    }

    if (stored.blindRevision) {
      run.blindCheckConfirmed = true;
    }

    run.stage =
      stored.attemptIndex === 1 && !stored.blindRevision
        ? "AUDITING"
        : "AUDITING";
    this.persistToSessionStorage();

    const after = this.takeFailure("commitSubmission", "after");
    if (after) return { ok: false, error: after };

    return {
      ok: true,
      data: {
        submissionId: stored.submissionId,
        jobId: stored.jobId,
        attemptIndex: stored.attemptIndex,
        duplicate: false,
      },
    };
  }

  async declareCheckpoint(
    runId: string,
    input: DeclareCheckpointRequest,
  ): Promise<ApiResult<CheckpointResponse>> {
    const before = this.takeFailure("declareCheckpoint", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = DeclareCheckpointRequestSchema.safeParse(input);
    if (!parsed.success) {
      return errorResult("INVALID_REQUEST", 400);
    }
    const req = parsed.data;
    const digest = JSON.stringify([
      runId,
      req.nodeId,
      req.draftRevision,
      req.declaredDelta,
    ]);
    const cached = this.lookupReceipt<CheckpointResponse>(
      "DECLARE_CHECKPOINT",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);
    if (run.resolved) return errorResult("IDEMPOTENCY_CONFLICT", 409);

    const matchingDraft = Array.from(run.drafts.values())
      .filter((d) => d.revision === req.draftRevision)
      .sort((a, b) => b.updatedAtSeq - a.updatedAtSeq)[0];
    if (!matchingDraft) {
      return errorResult("CHECKPOINT_DRAFT_NOT_FOUND", 422);
    }

    let tree: TrainingSnapshot;
    try {
      tree = TrainingSnapshotSchema.parse(
        parseSnapshotJson(matchingDraft.snapshot),
      );
    } catch {
      return errorResult("INVALID_SNAPSHOT_SHAPE", 422);
    }

    const node = Object.hasOwn(tree.nodes, req.nodeId)
      ? tree.nodes[req.nodeId]
      : undefined;
    if (!node) {
      return errorResult("CHECKPOINT_NODE_NOT_FOUND", 422);
    }

    const policy = getAssistancePolicy(run.mode);
    const checkpointId = `cp-fixture-${this.nextSeq++}`;

    let response: CheckpointResponse;
    if (policy.verifyCheckpoint) {
      if (!node.strictlyLegal || node.strictFen === null) {
        return errorResult("CHECKPOINT_UNASSESSABLE", 422);
      }
      const passed = assessFixtureDelta(
        run.rootFen,
        node.strictFen,
        req.declaredDelta,
      );
      response = CheckpointResponseSchema.parse({ checkpointId, passed });
    } else {
      response = CheckpointResponseSchema.parse({
        checkpointId,
        recorded: true,
      });
    }

    this.storeReceipt("DECLARE_CHECKPOINT", req.commandKey, digest, response);
    const after = this.takeFailure("declareCheckpoint", "after");
    if (after) return { ok: false, error: after };
    return { ok: true, data: response };
  }

  async getReview(runId: string): Promise<ApiResult<LearnerReviewView>> {
    const before = this.takeFailure("getReview", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);

    const latest = run.submissions[run.submissions.length - 1] ?? null;

    if (run.stage === "IMMEDIATE_REVIEW" && latest) {
      return {
        ok: true,
        data: this.buildImmediateReview(run, latest.snapshot),
      };
    }

    if (run.stage === "RECEIPT") {
      return { ok: true, data: this.buildReceiptView(run) };
    }

    if (run.stage === "ANALYZING" || !latest) {
      return {
        ok: true,
        data: {
          schemaVersion: "2.0.0",
          stage: "ANALYZING",
          runId: run.runId,
          mode: run.mode,
          latestSubmissionId: latest?.submissionId ?? null,
          attemptIndex: latest?.attemptIndex ?? null,
          jobId: latest?.jobId ?? null,
          retryAfterMs: null,
          actions: ["SUBMIT", "LEAVE", "GIVE_UP"],
        },
      };
    }

    if (run.stage === "AUDITING") {
      return {
        ok: true,
        data: {
          schemaVersion: "2.0.0",
          stage: "AUDITING",
          runId: run.runId,
          mode: run.mode,
          latestSubmissionId: latest.submissionId,
          attemptIndex: latest.attemptIndex,
          jobId: latest.jobId,
          retryAfterMs: this.scenario === "default" ? 1000 : 120,
          actions: ["LEAVE", "GIVE_UP"],
        },
      };
    }

    if (run.stage === "RECOVERABLE_ERROR") {
      return {
        ok: true,
        data: {
          schemaVersion: "2.0.0",
          stage: "RECOVERABLE_ERROR",
          runId: run.runId,
          mode: run.mode,
          latestSubmissionId: latest.submissionId,
          attemptIndex: latest.attemptIndex,
          jobId: latest.jobId,
          retryAfterMs: null,
          actions: ["RETRY", "LEAVE", "GIVE_UP"],
        },
      };
    }

    if (run.stage === "BLIND_CHECK") {
      const attempt1 = run.submissions[0]!;
      const view: BlindCheckView & { readonly stage: "BLIND_CHECK" } = {
        schemaVersion: "2.0.0",
        stage: "BLIND_CHECK",
        runId: run.runId,
        mode: run.mode,
        submissionId: attempt1.submissionId,
        attemptIndex: 1,
        prompt: "REVIEW_YOUR_ANALYSIS",
        actions: ["CONFIRM", "REVISE", "LEAVE", "GIVE_UP"],
      };
      return { ok: true, data: view };
    }

    if (run.stage === "SELF_CHECK") {
      const auditId =
        run.finalAudit?.auditId ?? `audit-fixture-${latest.attemptIndex}`;
      const view: SelfCheckView & { readonly stage: "SELF_CHECK" } = {
        schemaVersion: "2.0.0",
        stage: "SELF_CHECK",
        runId: run.runId,
        mode: run.mode,
        attemptIndex: latest.attemptIndex,
        submissionId: latest.submissionId,
        auditId,
        prompt:
          latest.attemptIndex === 1
            ? "RECHECK_YOUR_ANALYSIS"
            : "TRY_AGAIN_OR_REQUEST_HELP",
        actions: ["EDIT", "RETRY", "REQUEST_HELP", "LEAVE", "GIVE_UP"],
      };
      return { ok: true, data: view };
    }

    if (run.stage === "PINPOINT") {
      const help = run.helpCommands[run.helpCommands.length - 1];
      if (!help) return errorResult("CONFLICT", 409);
      return { ok: true, data: this.buildPinpointView(run, help) };
    }

    if (run.stage === "SPARRING") {
      const challenge =
        run.challenges.find((ch) => !ch.repaired) ??
        run.challenges[run.challenges.length - 1];
      if (!challenge) return errorResult("CONFLICT", 409);
      return { ok: true, data: this.buildSparringView(run, challenge) };
    }

    return errorResult("CONFLICT", 409);
  }

  async getReceipt(runId: string): Promise<ApiResult<ReceiptView>> {
    const before = this.takeFailure("getReceipt", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const run = this.runs.get(runId);
    if (!run || !run.resolved) return errorResult("NOT_FOUND", 404);
    return { ok: true, data: this.buildReceiptView(run) };
  }

  async confirmBlindCheck(
    runId: string,
    commandKey: string,
  ): Promise<ApiResult<ConfirmBlindCheckResult>> {
    const before = this.takeFailure("confirmBlindCheck", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const digest = JSON.stringify([runId, "CONFIRM"]);
    const cached = this.lookupReceipt<ConfirmBlindCheckResult>(
      "CONFIRM_BLIND_CHECK",
      commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);
    if (run.stage !== "BLIND_CHECK") {
      return errorResult("BLIND_CHECK_UNAVAILABLE", 409);
    }

    run.blindCheckConfirmed = true;
    const latest = run.submissions[run.submissions.length - 1];
    if (latest) {
      this.evaluateSubmission(run, latest);
      this.classifyRunAfterAudit(run);
    }
    this.persistToSessionStorage();

    const result: ConfirmBlindCheckResult = { runId, confirmed: true };
    this.storeReceipt("CONFIRM_BLIND_CHECK", commandKey, digest, result);
    return { ok: true, data: result };
  }

  async giveUp(
    runId: string,
    commandKey: string,
  ): Promise<ApiResult<GiveUpResult>> {
    const before = this.takeFailure("giveUp", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = GiveUpRequestSchema.safeParse({ commandKey });
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);

    const digest = JSON.stringify([runId, "GIVE_UP"]);
    const cached = this.lookupReceipt<GiveUpResult>(
      "GIVE_UP",
      commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);
    if (run.resolved) return errorResult("RUN_ALREADY_RESOLVED", 409);

    const eventId = `help-giveup-${this.nextSeq++}`;
    run.resolved = true;
    run.outcome = "GIVEN_UP";
    run.resolvedAtMs = Date.now();
    run.stage = "RECEIPT";
    this.persistToSessionStorage();

    const result: GiveUpResult = {
      runId,
      outcome: "GIVEN_UP",
      eventId,
    };
    this.storeReceipt("GIVE_UP", commandKey, digest, result);
    return { ok: true, data: result };
  }

  async getJobProgress(jobId: string): Promise<ApiResult<JobProgressView>> {
    const before = this.takeFailure("getJobProgress", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    for (const run of this.runs.values()) {
      const sub = run.submissions.find((s) => s.jobId === jobId);
      if (!sub) continue;

      if (run.stage === "BLIND_CHECK") {
        return {
          ok: true,
          data: { state: "QUEUED", retryAfterMs: 1000 },
        };
      }

      const polls = (run.jobPolls.get(jobId) ?? 0) + 1;
      run.jobPolls.set(jobId, polls);

      if (this.scenario === "default" && polls === 1) {
        return {
          ok: true,
          data: { state: "RUNNING", retryAfterMs: 1000 },
        };
      }

      if (
        this.scenario === "recoverable-error" &&
        !run.recoverableErrorInjected
      ) {
        run.recoverableErrorInjected = true;
        run.stage = "RECOVERABLE_ERROR";
        this.persistToSessionStorage();
        return {
          ok: true,
          data: { state: "FAILED", retryAfterMs: 120 },
        };
      }

      if (run.stage === "AUDITING") {
        this.evaluateSubmission(run, sub);
        this.classifyRunAfterAudit(run);
        this.persistToSessionStorage();
      }

      const terminalState: JobState =
        run.stage === "RECOVERABLE_ERROR" ? "FAILED" : "COMPLETE";
      return {
        ok: true,
        data: {
          state: terminalState,
          retryAfterMs: this.scenario === "default" ? 1000 : 120,
        },
      };
    }

    return errorResult("NOT_FOUND", 404);
  }

  async cancelJob(jobId: string): Promise<ApiResult<CancelJobResult>> {
    const before = this.takeFailure("cancelJob", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    for (const run of this.runs.values()) {
      const sub = run.submissions.find((s) => s.jobId === jobId);
      if (!sub) continue;
      if (run.stage === "BLIND_CHECK") {
        return errorResult("BLIND_CHECK_PENDING", 409);
      }
      run.stage = "RECOVERABLE_ERROR";
      this.persistToSessionStorage();
      return { ok: true, data: { state: "CANCELLED" } };
    }
    return errorResult("NOT_FOUND", 404);
  }

  async recoverSubmission(
    submissionId: string,
    commandKey: string,
  ): Promise<ApiResult<RecoverJobResult>> {
    const before = this.takeFailure("recoverSubmission", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const digest = JSON.stringify([submissionId, "RECOVER"]);
    const cached = this.lookupReceipt<RecoverJobResult>(
      "RECOVER_AUDIT",
      commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    for (const run of this.runs.values()) {
      const idx = run.submissions.findIndex(
        (s) => s.submissionId === submissionId,
      );
      if (idx === -1) continue;
      const oldSub = run.submissions[idx]!;
      const recoveryJobId = `job-recover-${this.nextSeq++}`;
      const recoveredSub: StoredSubmission = {
        ...oldSub,
        jobId: recoveryJobId,
      };
      run.submissions[idx] = recoveredSub;
      run.stage = "AUDITING";
      this.persistToSessionStorage();
      const result: RecoverJobResult = {
        jobId: recoveryJobId,
        state: "QUEUED",
      };
      this.storeReceipt("RECOVER_AUDIT", commandKey, digest, result);
      return { ok: true, data: result };
    }

    return errorResult("NOT_FOUND", 404);
  }

  async requestHelp(
    runId: string,
    input: RequestHelpRequest,
  ): Promise<ApiResult<PinpointView>> {
    const before = this.takeFailure("requestHelp", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = RequestHelpRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;

    const digest = JSON.stringify([runId, req.expectedSubmissionId, req.tier]);
    const cached = this.lookupReceipt<PinpointView>(
      "REQUEST_HELP",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);
    if (run.resolved) return errorResult("RUN_ALREADY_RESOLVED", 409);
    if (run.stage === "BLIND_CHECK") {
      return errorResult("BLIND_CHECK_PENDING", 409);
    }

    const latest = run.submissions[run.submissions.length - 1];
    if (!latest) return errorResult("HELP_UNAVAILABLE", 409);
    if (latest.submissionId !== req.expectedSubmissionId) {
      return errorResult("STALE_SUBMISSION", 409);
    }

    if (
      req.tier === "GEOMETRIC_HINT" &&
      !run.helpCommands.some(
        (h) => h.submissionId === latest.submissionId && h.tier === "PINPOINT",
      )
    ) {
      return errorResult("HELP_UNAVAILABLE", 409);
    }

    const help: StoredHelpCommand = {
      eventId: `help-fixture-${this.nextSeq++}`,
      submissionId: latest.submissionId,
      tier: req.tier,
      acknowledgedAtMs: null,
    };
    run.helpCommands.push(help);

    const hasOpenChallenge = run.challenges.some((ch) => !ch.repaired);
    if (!hasOpenChallenge) {
      run.stage = "PINPOINT";
    }
    this.persistToSessionStorage();

    const view = this.buildPinpointView(run, help);
    this.storeReceipt("REQUEST_HELP", req.commandKey, digest, view);
    return { ok: true, data: view };
  }

  async acknowledgeHelp(eventId: string): Promise<ApiResult<HelpAckResult>> {
    const before = this.takeFailure("acknowledgeHelp", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    for (const run of this.runs.values()) {
      const help = run.helpCommands.find((h) => h.eventId === eventId);
      if (help) {
        help.acknowledgedAtMs ??= Date.now();
        this.persistToSessionStorage();
        return {
          ok: true,
          data: {
            eventId: help.eventId,
            acknowledgedAtMs: help.acknowledgedAtMs,
          },
        };
      }
    }
    return errorResult("NOT_FOUND", 404);
  }

  async createChallenge(
    runId: string,
    input: CreateChallengeRequest,
  ): Promise<ApiResult<SparringView>> {
    const before = this.takeFailure("createChallenge", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = CreateChallengeRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;

    const digest = JSON.stringify([runId, req.helpEventId, req.faultIds]);
    const cached = this.lookupReceipt<SparringView>(
      "CREATE_CHALLENGE",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);
    if (run.resolved) return errorResult("RUN_ALREADY_RESOLVED", 409);

    const latest = run.submissions[run.submissions.length - 1];
    if (!latest || !run.finalAudit) return errorResult("AUDIT_REQUIRED", 409);

    const hasHelp = run.helpCommands.some(
      (h) =>
        h.eventId === req.helpEventId && h.submissionId === latest.submissionId,
    );
    if (!hasHelp) return errorResult("HELP_UNAVAILABLE", 409);

    const knownFaultIds = new Set(run.finalAudit.faults.map((f) => f.faultId));
    if (req.faultIds.some((id) => !knownFaultIds.has(id))) {
      return errorResult("INVALID_FAULT_IDS", 422);
    }

    const info = extractMainLineFromSnapshot(latest.snapshot);
    const challenge: StoredChallenge = {
      challengeId: `chal-fixture-${this.nextSeq++}`,
      sourceAuditId: run.finalAudit.auditId,
      faultIds: [...req.faultIds],
      legalAncestorFen: info.ancestorFen ?? run.rootFen,
      attempts: [],
      verifications: [],
      repaired: false,
    };
    run.challenges.push(challenge);
    run.stage = "SPARRING";
    this.persistToSessionStorage();

    const view = this.buildSparringView(run, challenge);
    this.storeReceipt("CREATE_CHALLENGE", req.commandKey, digest, view);
    return { ok: true, data: view };
  }

  async submitChallengeAttempt(
    challengeId: string,
    input: SubmitChallengeAttemptRequest,
  ): Promise<ApiResult<ChallengeAttemptResult>> {
    const before = this.takeFailure("submitChallengeAttempt", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = SubmitChallengeAttemptRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;

    const digest = JSON.stringify([challengeId, req.moves]);
    const cached = this.lookupReceipt<ChallengeAttemptResult>(
      "CHALLENGE_ATTEMPT",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    for (const run of this.runs.values()) {
      const challenge = run.challenges.find(
        (c) => c.challengeId === challengeId,
      );
      if (!challenge) continue;
      if (run.resolved) return errorResult("RUN_ALREADY_RESOLVED", 409);
      if (challenge.repaired) return errorResult("CHALLENGE_REPAIRED", 409);

      const attemptId = `ca-fixture-${this.nextSeq++}`;
      const now = Date.now();
      challenge.attempts.push({
        attemptId,
        moves: [...req.moves],
        enteredAtMs: now,
      });

      const firstMove = req.moves[0] ?? "";
      const isWrongTry =
        firstMove === "a2a3" || firstMove === "h2h3" || firstMove === "g2g4";
      const isSoundAlt = firstMove === "d2d4" || firstMove === "c2c4";
      const repaired = !isWrongTry && !isSoundAlt;

      const remainingFaultIds = repaired ? [] : [...challenge.faultIds];
      const verificationId = `cv-fixture-${this.nextSeq++}`;
      challenge.verifications.push({
        verificationId,
        acceptedAttemptId: attemptId,
        evaluatorManifestSha256: "b".repeat(64),
        completedAtMs: now,
        remainingFaultIds,
      });

      if (repaired) {
        challenge.repaired = true;
        const initialFaults = (run.initialAudit?.faults.length ?? 0) > 0;
        run.outcome = initialFaults
          ? "ASSISTED_CORRECTION"
          : "INITIAL_ASSISTED_SUCCESS";
        run.resolved = true;
        run.resolvedAtMs = now;
        run.stage = "RECEIPT";
      }

      this.persistToSessionStorage();

      const result: ChallengeAttemptResult = {
        challengeId,
        attemptId,
        runId: run.runId,
        legal: true,
        resultingFen: challenge.legalAncestorFen,
        verified: true,
        verificationStatus: "VERIFIED",
        verificationId,
        remainingFaultIds,
        repaired,
        resolved: run.resolved,
        runState: run.resolved ? "RESOLVED" : "SPARRING",
        ...(isSoundAlt ? { soundAlternative: true } : {}),
      };
      this.storeReceipt("CHALLENGE_ATTEMPT", req.commandKey, digest, result);
      return { ok: true, data: result };
    }

    return errorResult("NOT_FOUND", 404);
  }

  async keepRunPosition(
    runId: string,
    commandKey: string,
  ): Promise<ApiResult<KeepPositionResponse>> {
    const before = this.takeFailure("keepRunPosition", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = KeepPositionRequestSchema.safeParse({ commandKey });
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);

    const digest = JSON.stringify([runId, "KEEP"]);
    const cached = this.lookupReceipt<KeepPositionResponse>(
      "KEEP_POSITION",
      commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);
    if (!run.resolved) return errorResult("CONFLICT", 409);

    const itemId = run.keptItemId ?? `item-fixture-${this.nextSeq++}`;
    run.keptItemId = itemId;
    this.keptItems.add(itemId);
    this.persistToSessionStorage();

    const result: KeepPositionResponse = {
      kept: true,
      itemId,
      runId,
    };
    this.storeReceipt("KEEP_POSITION", commandKey, digest, result);
    return { ok: true, data: result };
  }

  async listKeptItems(): Promise<ApiResult<KeptPositionsResponse>> {
    const before = this.takeFailure("listKeptItems", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);
    const keptPositions = Array.from(this.keptItems).map((itemId) => ({
      itemId,
      keptAt: "2026-12-10T12:00:00Z",
      available: true,
    }));
    return { ok: true, data: { keptPositions } };
  }

  async removeKeptItem(itemId: string): Promise<ApiResult<RemoveKeptResponse>> {
    const before = this.takeFailure("removeKeptItem", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    if (!this.keptItems.has(itemId)) {
      return errorResult("NOT_FOUND", 404);
    }
    this.keptItems.delete(itemId);
    for (const run of this.runs.values()) {
      if (run.keptItemId === itemId) {
        run.keptItemId = null;
      }
    }
    const dueIdx = this.dueReviews.findIndex((item) => item.itemId === itemId);
    if (dueIdx !== -1) {
      this.dueReviews.splice(dueIdx, 1);
    }
    this.persistToSessionStorage();
    return { ok: true, data: { removed: true, itemId } };
  }

  async startPlayout(
    runId: string,
    input: StartPlayoutRequest,
  ): Promise<ApiResult<PlayoutResponse>> {
    const before = this.takeFailure("startPlayout", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = StartPlayoutRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;

    const digest = JSON.stringify([
      "START_PLAYOUT",
      runId,
      req.targetBand ?? "HOLD",
    ]);
    const cached = this.lookupReceipt<PlayoutResponse>(
      "PLAYOUT_START",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const run = this.runs.get(runId);
    if (!run) return errorResult("NOT_FOUND", 404);

    const response: PlayoutResponse = {
      attemptId: `po-fixture-${this.nextSeq++}`,
      runId,
      attemptNumber: 1,
      purpose: "PRACTICE",
      state: "ACTIVE",
      stopReason: null,
      currentFen: run.rootFen,
      targetBand: req.targetBand ?? "HOLD",
      currentPly: 0,
      playerTurn: true,
      finalBand: null,
      engineBanded: true,
      retriesRemaining: 2,
      moves: [],
    };
    this.storeReceipt("PLAYOUT_START", req.commandKey, digest, response);
    return { ok: true, data: response };
  }

  async getHome(): Promise<ApiResult<HomeView>> {
    const before = this.takeFailure("getHome", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    let resumableSession: HomeResumableSession | null = null;
    const openSession = this.getLatestOpenSession();
    if (openSession) {
      const view = this.toPracticeSessionView(openSession);
      const completedSlots = view.slots.filter(
        (s) => s.resolved || s.skipped,
      ).length;
      resumableSession = {
        sessionId: view.sessionId,
        kind: view.kind,
        planId: view.planId,
        startedAt: view.startedAt,
        completedSlots,
        totalSlots: view.slots.length,
        nextSlotOrdinal: view.nextSlotOrdinal,
      };
    }

    const retention = this.dueReviews.filter(
      (r) => r.kind === "RETENTION",
    ).length;
    const transfer = this.dueReviews.filter(
      (r) => r.kind === "TRANSFER",
    ).length;
    const maintenance = this.dueReviews.filter(
      (r) => r.kind === "MAINTENANCE",
    ).length;
    const pendingRuns = Array.from(this.runs.values()).filter(
      (r) => !r.resolved && r.submissions.length > 0,
    ).length;

    return {
      ok: true,
      data: {
        resumableSession,
        dueReviews: {
          total: this.dueReviews.length,
          retention,
          transfer,
          maintenance,
          items: this.dueReviews.map((r) => ({
            itemId: r.itemId,
            kind: r.kind,
          })),
        },
        consistency: structuredClone(this.consistency),
        goals: structuredClone(this.goals),
        calibrationCompleted: this.calibrationCompleted,
        hasBenchmarkBaseline: this.hasBenchmarkBaseline,
        pendingRuns,
      },
    };
  }

  async createPlan(input: CreatePlanRequest): Promise<ApiResult<PlanView>> {
    const before = this.takeFailure("createPlan", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = CreatePlanRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;
    if (this.billingTier !== "PRO") {
      return errorResult("PAYMENT_REQUIRED", 402);
    }

    const digest = JSON.stringify({ minutes: req.minutes });
    const cached = this.lookupReceipt<PlanView>(
      "CREATE_SESSION_PLAN",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const planId = `plan-fixture-${this.nextSeq++}`;
    const plan = this.buildPlanData(planId, null, req.minutes, {
      skills: null,
      depths: null,
      difficultyBand: null,
    });
    this.plans.set(planId, plan);
    const view = this.toPlanView(plan);
    this.storeReceipt("CREATE_SESSION_PLAN", req.commandKey, digest, view);
    return { ok: true, data: view };
  }

  async overridePlan(
    planId: string,
    input: OverridePlanRequest,
  ): Promise<ApiResult<PlanView>> {
    const before = this.takeFailure("overridePlan", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = OverridePlanRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;
    if (this.billingTier !== "PRO") {
      return errorResult("PAYMENT_REQUIRED", 402);
    }

    const skills = req.skills ?? null;
    const depths = req.depths ?? null;
    const difficultyBand = req.difficultyBand ?? null;
    if (skills === null && depths === null && difficultyBand === null) {
      return errorResult("EMPTY_PLAN_OVERRIDE", 422);
    }

    const digest = JSON.stringify({
      parentPlanId: planId,
      skills,
      depths,
      difficultyBand,
    });
    const cached = this.lookupReceipt<PlanView>(
      "OVERRIDE_SESSION_PLAN",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const parent = this.plans.get(planId);
    if (!parent) return errorResult("NOT_FOUND", 404);

    const childId = `plan-fixture-${this.nextSeq++}`;
    const child = this.buildPlanData(childId, planId, parent.minutes, {
      skills,
      depths,
      difficultyBand,
    });
    this.plans.set(childId, child);
    const view = this.toPlanView(child);
    this.storeReceipt("OVERRIDE_SESSION_PLAN", req.commandKey, digest, view);
    return { ok: true, data: view };
  }

  async createPracticeSession(
    input: CreatePracticeSessionRequest,
  ): Promise<ApiResult<PracticeSessionView>> {
    const before = this.takeFailure("createPracticeSession", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = CreatePracticeSessionRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;
    const planId = req.planId ?? null;
    if (req.kind === "AD_HOC_GROUP" && planId !== null) {
      return errorResult("INVALID_SESSION_PLAN", 422);
    }

    const digest = JSON.stringify({
      kind: req.kind,
      mode: req.mode,
      planId,
    });
    const cached = this.lookupReceipt<PracticeSessionView>(
      "CREATE_PRACTICE_SESSION",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    let slots: StoredPracticeSlot[] = [];
    if (planId !== null) {
      const plan = this.plans.get(planId);
      if (!plan) return errorResult("NOT_FOUND", 404);
      slots = plan.slots.map((s) => ({
        ordinal: s.ordinal,
        itemId: s.itemId,
        exerciseVersionId: s.exerciseVersionId,
        positionId: s.positionId,
        drill: s.drill,
        purpose: s.purpose,
        runId: null,
        runState: null,
        resolved: false,
        skipped: false,
      }));
    }

    const sessionId = `sess-fixture-${this.nextSeq++}`;
    const stored: StoredPracticeSession = {
      sessionId,
      kind: req.kind,
      mode: req.mode,
      planId,
      startedAt: new Date(
        Date.UTC(2026, 11, 11, 10, 0, this.nextSeq),
      ).toISOString(),
      endedAt: null,
      slots,
    };
    this.practiceSessions.set(sessionId, stored);
    const view = this.toPracticeSessionView(stored);
    this.storeReceipt("CREATE_PRACTICE_SESSION", req.commandKey, digest, view);
    return { ok: true, data: view };
  }

  async getPracticeSession(
    sessionId: string,
  ): Promise<ApiResult<PracticeSessionView>> {
    const before = this.takeFailure("getPracticeSession", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const stored = this.practiceSessions.get(sessionId);
    if (!stored) return errorResult("NOT_FOUND", 404);
    return { ok: true, data: this.toPracticeSessionView(stored) };
  }

  async nextPracticeSessionRun(
    sessionId: string,
    input: NextPracticeSessionRunRequest,
  ): Promise<ApiResult<PracticeSessionNextResult>> {
    const before = this.takeFailure("nextPracticeSessionRun", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = NextPracticeSessionRunRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;

    const digest = JSON.stringify({
      sessionId,
      positionId: req.positionId ?? null,
      exerciseVersionId: req.exerciseVersionId ?? null,
      drill: req.drill ?? null,
      purpose: req.purpose ?? null,
    });
    const cached = this.lookupReceipt<PracticeSessionNextResult>(
      "NEXT_PRACTICE_SESSION_RUN",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const sess = this.practiceSessions.get(sessionId);
    if (!sess) return errorResult("NOT_FOUND", 404);
    if (sess.endedAt !== null) return errorResult("SESSION_ENDED", 409);

    this.syncPracticeSlotStates(sess);

    if (sess.planId !== null) {
      const nextSlot = sess.slots.find((s) => !s.resolved && !s.skipped);
      if (!nextSlot) return errorResult("SESSION_COMPLETE", 409);

      if (nextSlot.runId && this.runs.has(nextSlot.runId)) {
        const existingRun = this.runs.get(nextSlot.runId)!;
        const view: PracticeSessionNextResult = {
          runId: existingRun.runId,
          mode: existingRun.mode,
          drill: existingRun.drill,
          position: {
            positionId: existingRun.positionId,
            rootFen: existingRun.rootFen,
            history: toRunStartHistory(existingRun.history),
          },
          runContext: {
            purpose: existingRun.purpose,
            effectiveReviewPolicy:
              this.scenario === "immediate" ? "IMMEDIATE" : "STAGED",
            countsTowardMastery: existingRun.purpose !== "CALIBRATION",
          },
          exercise: null,
        };
        this.storeReceipt(
          "NEXT_PRACTICE_SESSION_RUN",
          req.commandKey,
          digest,
          view,
        );
        return { ok: true, data: view };
      }

      const positionId = nextSlot.positionId ?? "pos-1";
      const seeded = this.positions.get(positionId) ?? {
        rootFen: DEFAULT_START_FEN,
      };
      const history: PracticeSessionNextResult["position"]["history"] =
        seeded.history
          ? toRunStartHistory(seeded.history)
          : {
              startFen: seeded.rootFen,
              moves: [],
              completeness: "PARTIAL",
            };
      const runId = `run-fixture-${this.nextSeq++}`;
      const purpose: RunPurpose =
        sess.kind === "CALIBRATION"
          ? "CALIBRATION"
          : nextSlot.purpose === "REVIEW"
            ? "REVIEW"
            : "PRACTICE";
      const drill = nextSlot.drill ?? "MIXED";
      const run: StoredRun = {
        runId,
        positionId,
        rootFen: seeded.rootFen,
        history,
        mode: sess.mode,
        drill,
        purpose,
        resolved: false,
        stage: "ANALYZING",
        blindCheckConfirmed: false,
        recoverableErrorInjected: false,
        initialAudit: null,
        finalAudit: null,
        outcome: null,
        resolvedAtMs: null,
        keptItemId: null,
        drafts: new Map(),
        submissions: [],
        helpCommands: [],
        challenges: [],
        jobPolls: new Map(),
      };
      this.runs.set(runId, run);
      nextSlot.runId = runId;
      nextSlot.runState = "ANALYZING";
      this.persistToSessionStorage();

      const view: PracticeSessionNextResult = {
        runId,
        mode: run.mode,
        drill: run.drill,
        position: {
          positionId: run.positionId,
          rootFen: run.rootFen,
          history,
        },
        runContext: {
          purpose: run.purpose,
          effectiveReviewPolicy:
            this.scenario === "immediate" ? "IMMEDIATE" : "STAGED",
          countsTowardMastery: run.purpose !== "CALIBRATION",
        },
        exercise: null,
      };
      this.storeReceipt(
        "NEXT_PRACTICE_SESSION_RUN",
        req.commandKey,
        digest,
        view,
      );
      return { ok: true, data: view };
    }

    const positionId = req.positionId ?? null;
    const drill = req.drill ?? null;
    if (!positionId || !drill) {
      return errorResult("POSITION_AND_DRILL_REQUIRED", 422);
    }
    const seeded = this.positions.get(positionId) ?? {
      rootFen: DEFAULT_START_FEN,
    };
    const history: PracticeSessionNextResult["position"]["history"] =
      seeded.history
        ? toRunStartHistory(seeded.history)
        : {
            startFen: seeded.rootFen,
            moves: [],
            completeness: "PARTIAL",
          };
    const nextOrdinal =
      sess.slots.length === 0
        ? 0
        : Math.max(...sess.slots.map((s) => s.ordinal)) + 1;
    const runId = `run-fixture-${this.nextSeq++}`;
    const purpose: RunPurpose =
      req.purpose ?? (sess.kind === "CALIBRATION" ? "CALIBRATION" : "PRACTICE");
    const run: StoredRun = {
      runId,
      positionId,
      rootFen: seeded.rootFen,
      history,
      mode: sess.mode,
      drill,
      purpose,
      resolved: false,
      stage: "ANALYZING",
      blindCheckConfirmed: false,
      recoverableErrorInjected: false,
      initialAudit: null,
      finalAudit: null,
      outcome: null,
      resolvedAtMs: null,
      keptItemId: null,
      drafts: new Map(),
      submissions: [],
      helpCommands: [],
      challenges: [],
      jobPolls: new Map(),
    };
    this.runs.set(runId, run);
    sess.slots.push({
      ordinal: nextOrdinal,
      itemId: null,
      exerciseVersionId: req.exerciseVersionId ?? null,
      positionId,
      drill,
      purpose,
      runId,
      runState: "ANALYZING",
      resolved: false,
      skipped: false,
    });
    this.persistToSessionStorage();

    const view: PracticeSessionNextResult = {
      runId,
      mode: run.mode,
      drill: run.drill,
      position: {
        positionId: run.positionId,
        rootFen: run.rootFen,
        history,
      },
      runContext: {
        purpose: run.purpose,
        effectiveReviewPolicy:
          this.scenario === "immediate" ? "IMMEDIATE" : "STAGED",
        countsTowardMastery: run.purpose !== "CALIBRATION",
      },
      exercise: null,
    };
    this.storeReceipt(
      "NEXT_PRACTICE_SESSION_RUN",
      req.commandKey,
      digest,
      view,
    );
    return { ok: true, data: view };
  }

  async endPracticeSession(
    sessionId: string,
    commandKey: string,
  ): Promise<ApiResult<PracticeSessionView>> {
    const before = this.takeFailure("endPracticeSession", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const digest = JSON.stringify({ sessionId });
    const cached = this.lookupReceipt<PracticeSessionView>(
      "END_PRACTICE_SESSION",
      commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const sess = this.practiceSessions.get(sessionId);
    if (!sess) return errorResult("NOT_FOUND", 404);
    sess.endedAt ??= new Date().toISOString();
    if (sess.kind === "CALIBRATION") {
      this.calibrationCompleted = true;
    }
    const view = this.toPracticeSessionView(sess);
    this.storeReceipt("END_PRACTICE_SESSION", commandKey, digest, view);
    return { ok: true, data: view };
  }

  async getPracticeSessionSummary(
    sessionId: string,
  ): Promise<ApiResult<PracticeSessionSummary>> {
    const before = this.takeFailure("getPracticeSessionSummary", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const sess = this.practiceSessions.get(sessionId);
    if (!sess) return errorResult("NOT_FOUND", 404);
    this.syncPracticeSlotStates(sess);

    const runs: SessionSummaryRunView[] = sess.slots
      .filter((s) => s.runId !== null)
      .map((s) => {
        const runId = s.runId!;
        if (!s.resolved) {
          return {
            ordinal: s.ordinal,
            runId,
            state: "UNFINISHED" as const,
          };
        }
        const liveRun = this.runs.get(runId);
        const archived = this.archiveSeed.find((a) => a.runId === runId);
        const resolutionOutcome =
          liveRun?.outcome ?? archived?.outcome ?? "INITIAL_SUCCESS";
        const decisionLevel =
          resolutionOutcome === "GIVEN_UP"
            ? ("NOT_YET" as const)
            : ("FULL" as const);
        return {
          ordinal: s.ordinal,
          runId,
          state: "RESOLVED" as const,
          resolutionOutcome,
          decisionLevel,
          receiptPath: `/api/runs/${runId}/receipt`,
        };
      });

    return {
      ok: true,
      data: {
        sessionId: sess.sessionId,
        kind: sess.kind,
        mode: sess.mode,
        startedAt: sess.startedAt,
        endedAt: sess.endedAt,
        runs,
      },
    };
  }

  async listArchive(
    params?: ListArchiveParams,
  ): Promise<ApiResult<ArchiveListView>> {
    const before = this.takeFailure("listArchive", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const limit = params?.limit ?? 20;
    if (!Number.isInteger(limit) || limit < 1 || limit > 50) {
      return errorResult("INVALID_REQUEST", 400);
    }

    let cursorTuple: { readonly t: string; readonly r: string } | null = null;
    if (params?.cursor !== undefined && params.cursor !== null) {
      const decoded = decodeBase64UrlUtf8(params.cursor);
      if (decoded === null) return errorResult("INVALID_REQUEST", 400);
      try {
        const obj = JSON.parse(decoded) as Record<string, unknown>;
        const keys = Object.keys(obj);
        if (
          keys.length !== 2 ||
          typeof obj.t !== "string" ||
          typeof obj.r !== "string" ||
          !obj.r ||
          Number.isNaN(Date.parse(obj.t))
        ) {
          return errorResult("INVALID_REQUEST", 400);
        }
        cursorTuple = { t: obj.t, r: obj.r };
      } catch {
        return errorResult("INVALID_REQUEST", 400);
      }
    }

    const entriesMap = new Map<string, ArchiveEntryView>();
    for (const entry of this.archiveSeed) {
      entriesMap.set(entry.runId, entry);
    }
    for (const run of this.runs.values()) {
      if (!run.resolved) continue;
      entriesMap.set(run.runId, {
        runId: run.runId,
        resolvedAt: new Date(run.resolvedAtMs ?? Date.now()).toISOString(),
        mode: run.mode,
        drill: run.drill,
        outcome: run.outcome ?? "INITIAL_SUCCESS",
      });
    }

    const sorted = Array.from(entriesMap.values()).sort(
      (a, b) =>
        b.resolvedAt.localeCompare(a.resolvedAt) ||
        b.runId.localeCompare(a.runId),
    );
    const filtered = cursorTuple
      ? sorted.filter(
          (entry) =>
            entry.resolvedAt < cursorTuple.t ||
            (entry.resolvedAt === cursorTuple.t && entry.runId < cursorTuple.r),
        )
      : sorted;

    const items = filtered.slice(0, limit);
    const hasMore = filtered.length > limit;
    const last = items[items.length - 1];
    const nextCursor =
      hasMore && last
        ? encodeBase64UrlUtf8(
            JSON.stringify({ t: last.resolvedAt, r: last.runId }),
          )
        : null;

    return {
      ok: true,
      data: {
        items,
        nextCursor,
      },
    };
  }

  async listGames(
    params?: ListGamesParams,
  ): Promise<ApiResult<GamesListResponse>> {
    const before = this.takeFailure("listGames", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const limit = Math.max(1, Math.min(50, params?.limit ?? 20));
    const offset = Math.max(0, Math.min(10_000, params?.offset ?? 0));
    const ordered = [...this.games]
      .sort(
        (a, b) =>
          (b.item.playedAt ?? "").localeCompare(a.item.playedAt ?? "") ||
          b.item.sourceGameId.localeCompare(a.item.sourceGameId),
      )
      .slice(offset, offset + limit)
      .map((g) => structuredClone(g.item));

    return {
      ok: true,
      data: {
        games: ordered,
        limit,
        offset,
        configVersion: "ga-v1-sf18-d12",
      },
    };
  }

  async analyzeGames(
    sourceGameIds: readonly string[],
  ): Promise<ApiResult<AnalyzeGamesResponse>> {
    const before = this.takeFailure("analyzeGames", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = AnalyzeGamesRequestSchema.safeParse({ sourceGameIds });
    if (!parsed.success) return errorResult("INVALID_GAME_BATCH", 422);

    const jobs: AnalyzeGamesResponse["jobs"] = [];
    for (const id of parsed.data.sourceGameIds) {
      const idx = this.games.findIndex((g) => g.item.sourceGameId === id);
      if (idx === -1) return errorResult("NOT_FOUND", 404);
      const existing = this.games[idx]!;
      const nextMeasures =
        existing.measures ??
        makeSeededMeasures("ga-v1-sf18-d12", 28, 7, 10, 6, true);
      this.games[idx] = {
        item: {
          ...existing.item,
          analysisState: "COMPLETE",
          pliesDone: existing.item.pliesDone || 56,
          measuresReady: true,
        },
        measures: nextMeasures,
        linkedPositionId: existing.linkedPositionId,
      };
      jobs.push({
        jobId: `gaj-fixture-${this.nextSeq++}`,
        sourceGameId: id,
        configVersion: "ga-v1-sf18-d12",
        state: "COMPLETE",
      });
    }

    return { ok: true, data: { jobs } };
  }

  async getGameMeasures(
    gameId: string,
  ): Promise<ApiResult<GameMeasuresResponse>> {
    const before = this.takeFailure("getGameMeasures", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const entry = this.games.find((g) => g.item.sourceGameId === gameId);
    if (!entry) return errorResult("NOT_FOUND", 404);

    const hasUnresolved =
      entry.linkedPositionId !== null &&
      Array.from(this.runs.values()).some(
        (r) => !r.resolved && r.positionId === entry.linkedPositionId,
      );

    return {
      ok: true,
      data: {
        sourceGameId: entry.item.sourceGameId,
        platform: entry.item.platform,
        timeControl: entry.item.timeControl,
        timeControlClass: entry.item.timeControlClass,
        playedAt: entry.item.playedAt,
        analysisState: entry.item.analysisState,
        configVersion: entry.item.configVersion,
        sample: { games: 1 },
        withheldDueToUnresolvedExercise: hasUnresolved,
        measures: hasUnresolved ? null : structuredClone(entry.measures),
      },
    };
  }

  async getGameBaselines(): Promise<ApiResult<GameBaselinesResponse>> {
    const before = this.takeFailure("getGameBaselines", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const baselines: GameBaselineView[] = [
      {
        baselineId: "gbl-fixture-cc-rapid",
        platform: "CHESS_COM",
        handle: "club_improver",
        timeControlClass: "RAPID",
        ruleVersion: "baseline-v1",
        periodStart: "2026-09-15T10:00:00Z",
        periodEnd: "2026-11-15T18:00:00Z",
        gameCount: 24,
        configVersion: "ga-v1-sf18-d12",
        status: "READY",
        figures: {
          totalPlayerMoves: 840,
          openingExactRate: 0.76,
          openingMoves: 240,
          middlegameExactRate: 0.58,
          middlegameMoves: 410,
          endgameExactRate: 0.63,
          endgameMoves: 190,
          conversionOpportunities: 14,
          conversionsHeld: 9,
          latestRating: 1760,
          earliestRatingInPeriod: 1735,
        },
        recomputingConfigVersion: false,
      },
      {
        baselineId: null,
        platform: "LICHESS",
        handle: "club_improver",
        timeControlClass: "CLASSICAL",
        ruleVersion: "baseline-v1",
        periodStart: "2026-11-20T12:00:00Z",
        periodEnd: "2026-12-09T14:20:00Z",
        gameCount: 3,
        configVersion: "ga-v1-sf18-d12",
        status: "NOT_ENOUGH_DATA",
        figures: null,
        recomputingConfigVersion: false,
      },
    ];

    return {
      ok: true,
      data: {
        configVersion: "ga-v1-sf18-d12",
        baselines,
      },
    };
  }

  async startImport(
    input: StartImportRequest,
  ): Promise<ApiResult<StartImportResponse>> {
    const before = this.takeFailure("startImport", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = StartImportRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;
    const normalizedUser = req.username.toLowerCase();
    const maxGames = req.maxGames ?? (this.billingTier === "PRO" ? 2000 : 100);

    const digest = JSON.stringify({
      platform: req.platform,
      username: normalizedUser,
      maxGames,
    });
    const cached = this.lookupReceipt<StartImportResponse>(
      "START_IMPORT",
      req.commandKey,
      digest,
    );
    if (cached.hit) return cached.value;

    const activeUserImport = Array.from(this.imports.values()).some(
      (j) => j.activeUserJob && (j.state === "QUEUED" || j.state === "RUNNING"),
    );
    if (activeUserImport) {
      return errorResult("IMPORT_ALREADY_ACTIVE", 409);
    }

    const importId = `imp-fixture-${this.nextSeq++}`;
    this.imports.set(importId, {
      importId,
      platform: req.platform,
      username: normalizedUser,
      maxGames,
      activeUserJob: true,
      state: "QUEUED",
      counts: {
        fetched: 0,
        stored: 0,
        duplicates: 0,
        unsupported: 0,
        refused: 0,
      },
      errorCode: null,
      polls: 0,
    });

    const res: StartImportResponse = { importId, state: "QUEUED" };
    this.storeReceipt("START_IMPORT", req.commandKey, digest, res);
    return { ok: true, data: res };
  }

  async getActiveImport(): Promise<ApiResult<ActiveImportResponse>> {
    const before = this.takeFailure("getActiveImport", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);
    const active = Array.from(this.imports.values()).find(
      (job) =>
        job.activeUserJob &&
        (job.state === "QUEUED" || job.state === "RUNNING"),
    );
    return {
      ok: true,
      data: {
        activeImport: active
          ? {
              importId: active.importId,
              platform: active.platform,
              username: active.username,
              state: active.state,
              counts: { ...active.counts },
              errorCode: active.errorCode,
            }
          : null,
      },
    };
  }

  async getImportProgress(
    importId: string,
  ): Promise<ApiResult<ImportProgressView>> {
    const before = this.takeFailure("getImportProgress", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const job = this.imports.get(importId);
    if (!job) return errorResult("NOT_FOUND", 404);

    if (
      job.activeUserJob &&
      (job.state === "QUEUED" || job.state === "RUNNING")
    ) {
      job.polls += 1;
      if (job.username === "unknown_handle" || job.username === "fail_user") {
        job.state = "FAILED";
        job.errorCode = "UNKNOWN_HANDLE";
      } else if (job.username === "rate_limited") {
        if (job.polls === 1) {
          job.state = "QUEUED";
          job.errorCode = "RATE_LIMITED";
          job.counts = {
            fetched: 12,
            stored: 10,
            duplicates: 2,
            unsupported: 0,
            refused: 0,
          };
        } else if (job.polls === 2) {
          job.state = "RUNNING";
          job.errorCode = null;
          job.counts = {
            fetched: 24,
            stored: 21,
            duplicates: 3,
            unsupported: 0,
            refused: 0,
          };
        } else {
          job.state = "COMPLETE";
          job.errorCode = null;
          job.counts = {
            fetched: 30,
            stored: 26,
            duplicates: 3,
            unsupported: 1,
            refused: 0,
          };
        }
      } else if (job.polls === 1) {
        job.state = "RUNNING";
        job.counts = {
          fetched: 15,
          stored: 13,
          duplicates: 1,
          unsupported: 1,
          refused: 0,
        };
      } else {
        job.state = "COMPLETE";
        job.errorCode = null;
        job.counts = {
          fetched: Math.min(job.maxGames, 32),
          stored: Math.min(job.maxGames, 28),
          duplicates: 2,
          unsupported: 1,
          refused: 1,
        };
      }
    }

    return {
      ok: true,
      data: {
        state: job.state,
        counts: { ...job.counts },
        errorCode: job.errorCode,
      },
    };
  }

  async cancelImport(
    importId: string,
  ): Promise<ApiResult<CancelImportResponse>> {
    const before = this.takeFailure("cancelImport", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const job = this.imports.get(importId);
    if (!job) return errorResult("NOT_FOUND", 404);
    if (job.state === "QUEUED" || job.state === "RUNNING") {
      job.state = "CANCELLED";
      job.errorCode = null;
    }
    return { ok: true, data: { state: job.state } };
  }

  async listPersonal(): Promise<ApiResult<PersonalListResponse>> {
    const before = this.takeFailure("listPersonal", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const attemptedPositions = new Set(
      Array.from(this.runs.values()).map((r) => r.positionId),
    );
    const items = this.personalItems.map((item) => ({
      ...item,
      attempted: item.attempted || attemptedPositions.has(item.positionId),
    }));
    return { ok: true, data: { items } };
  }

  async listGoals(): Promise<ApiResult<GoalsListResponse>> {
    const before = this.takeFailure("listGoals", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    return {
      ok: true,
      data: {
        goals: structuredClone(this.goals),
        consistency: structuredClone(this.consistency),
      },
    };
  }

  async createGoal(
    input: CreateGoalRequest,
  ): Promise<ApiResult<CreateGoalResponse>> {
    const before = this.takeFailure("createGoal", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = CreateGoalRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;
    const goalId = `goal-fixture-${this.nextSeq++}`;
    const label = req.kind === "FIDE_SELF_REPORTED" ? "SELF_REPORTED" : null;
    const latestOnlineRating =
      req.kind === "ONLINE_RATING" &&
      typeof req.detail.platform === "string" &&
      typeof req.detail.timeControl === "string"
        ? {
            platform: req.detail.platform,
            timeControl: req.detail.timeControl,
            rating: 1842,
            playedAt: "2026-12-10T18:10:00Z",
          }
        : null;

    this.goals.unshift({
      goalId,
      kind: req.kind,
      detail: structuredClone(req.detail),
      weightingEnabled: req.weightingEnabled ?? true,
      label,
      latestOnlineRating,
      createdAt: new Date().toISOString(),
      endedAt: null,
    });
    return { ok: true, data: { goalId } };
  }

  async deleteGoal(goalId: string): Promise<ApiResult<DeleteGoalResponse>> {
    const before = this.takeFailure("deleteGoal", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const goal = this.goals.find((g) => g.goalId === goalId && !g.endedAt);
    if (!goal) return errorResult("NOT_FOUND", 404);
    goal.endedAt = new Date().toISOString();
    return { ok: true, data: { ended: true } };
  }

  async putWeeklyTarget(
    input: WeeklyTargetRequest,
  ): Promise<ApiResult<WeeklyTargetResponse>> {
    const before = this.takeFailure("putWeeklyTarget", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const parsed = WeeklyTargetRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;
    const enabled = req.enabled ?? true;
    const timezone = req.timezone ?? this.consistency.timezone;

    if (!enabled) {
      this.consistency = {
        enabled: false,
        timezone,
        currentStreakWeeks: 0,
        currentWeekActiveDays: 0,
        currentTargetDays: null,
        recentWeeks: [],
      };
    } else {
      const base =
        this.consistency.recentWeeks.length > 0
          ? this.consistency.recentWeeks
          : this.createInitialConsistency().recentWeeks;
      const updatedWeeks = base.map((wk, index) => {
        if (index !== 0) return wk;
        return {
          ...wk,
          targetDays: req.targetDays,
          met: wk.activeDays >= req.targetDays,
        };
      });
      let streak = 0;
      for (const wk of updatedWeeks) {
        if (wk.inProgress) {
          if (wk.met) streak += 1;
          continue;
        }
        if (wk.met) streak += 1;
        else break;
      }
      this.consistency = {
        enabled: true,
        timezone,
        currentStreakWeeks: streak,
        currentWeekActiveDays: updatedWeeks[0]?.activeDays ?? 0,
        currentTargetDays: req.targetDays,
        recentWeeks: updatedWeeks,
      };
    }

    return {
      ok: true,
      data: { consistency: structuredClone(this.consistency) },
    };
  }

  async getProgressSummary(): Promise<ApiResult<ProgressSummaryResponse>> {
    const before = this.takeFailure("getProgressSummary", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    return {
      ok: true,
      data: {
        projectionVersion: "proj-v1",
        reliableChangeVersion: "rc-v1-provisional",
        realGames: [
          {
            platform: "CHESS_COM",
            timeControlClass: "RAPID",
            area: "RATING",
            valueKind: "RATING",
            kindOfResult: "REAL_GAMES",
            configVersion: "ga-v1-sf18-d12",
            recomputingConfigVersion: false,
            verdict: "IMPROVED",
            reason: null,
            criteriaName: "rc-v1-provisional",
            baselinePeriodStart: "2026-09-15T10:00:00Z",
            baselinePeriodEnd: "2026-11-15T18:00:00Z",
            before: {
              value: 1760,
              intervalLow: 1715,
              intervalHigh: 1805,
              sampleSize: 24,
              periodStart: "2026-09-15T10:00:00Z",
              periodEnd: "2026-11-15T18:00:00Z",
            },
            after: {
              value: 1842,
              intervalLow: 1797,
              intervalHigh: 1887,
              sampleSize: 20,
              periodStart: "2026-11-18T12:00:00Z",
              periodEnd: "2026-12-10T18:10:00Z",
            },
            change: {
              percentagePoints: null,
              ratingPoints: 82,
              relativePercent: null,
            },
          },
          {
            platform: "CHESS_COM",
            timeControlClass: "RAPID",
            area: "MIDDLEGAME_EXACT",
            valueKind: "RATE",
            kindOfResult: "REAL_GAMES",
            configVersion: "ga-v1-sf18-d12",
            recomputingConfigVersion: false,
            verdict: "IMPROVED",
            reason: null,
            criteriaName: "rc-v1-provisional",
            baselinePeriodStart: "2026-09-15T10:00:00Z",
            baselinePeriodEnd: "2026-11-15T18:00:00Z",
            before: {
              value: 0.58,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 120,
              periodStart: "2026-09-15T10:00:00Z",
              periodEnd: "2026-11-15T18:00:00Z",
            },
            after: {
              value: 0.71,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 115,
              periodStart: "2026-11-18T12:00:00Z",
              periodEnd: "2026-12-10T18:10:00Z",
            },
            change: {
              percentagePoints: 13.0,
              ratingPoints: null,
              relativePercent: 22.41,
            },
          },
          {
            platform: "CHESS_COM",
            timeControlClass: "RAPID",
            area: "OPENING_EXACT",
            valueKind: "RATE",
            kindOfResult: "REAL_GAMES",
            configVersion: "ga-v1-sf18-d12",
            recomputingConfigVersion: false,
            verdict: "NO_RELIABLE_CHANGE",
            reason: "WITHIN_MEASUREMENT_ERROR",
            criteriaName: "rc-v1-provisional",
            baselinePeriodStart: "2026-09-15T10:00:00Z",
            baselinePeriodEnd: "2026-11-15T18:00:00Z",
            before: {
              value: 0.76,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 85,
              periodStart: "2026-09-15T10:00:00Z",
              periodEnd: "2026-11-15T18:00:00Z",
            },
            after: {
              value: 0.78,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 82,
              periodStart: "2026-11-18T12:00:00Z",
              periodEnd: "2026-12-10T18:10:00Z",
            },
            change: null,
          },
          {
            platform: "LICHESS",
            timeControlClass: "CLASSICAL",
            area: "CONVERSION",
            valueKind: "RATE",
            kindOfResult: "REAL_GAMES",
            configVersion: "ga-v1-sf18-d12",
            recomputingConfigVersion: false,
            verdict: "NOT_ENOUGH_DATA",
            reason: "BELOW_MIN_SAMPLE",
            criteriaName: "rc-v1-provisional",
            baselinePeriodStart: "2026-11-20T12:00:00Z",
            baselinePeriodEnd: "2026-12-09T14:20:00Z",
            before: {
              value: 0.5,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 4,
              periodStart: "2026-11-20T12:00:00Z",
              periodEnd: "2026-12-09T14:20:00Z",
            },
            after: {
              value: 0.75,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 4,
              periodStart: "2026-12-10T10:00:00Z",
              periodEnd: "2026-12-11T10:00:00Z",
            },
            change: null,
          },
        ],
        benchmarks: [
          {
            conditions: {
              mode: "STANDARD",
              deviceClass: "DESKTOP",
              timeLimits: "UNTIMED",
            },
            area: "OVERALL",
            kindOfResult: "BENCHMARK_TESTS",
            verdict: "IMPROVED",
            reason: null,
            criteriaName: "rc-v1-provisional",
            labels: ["positions not shown before on chess2gm"],
            before: {
              value: 0.55,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 24,
              periodStart: "2026-10-15T12:00:00.000000Z",
              periodEnd: "2026-10-15T12:00:00.000000Z",
            },
            after: {
              value: 0.79,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 24,
              periodStart: "2026-12-05T12:00:00.000000Z",
              periodEnd: "2026-12-05T12:00:00.000000Z",
            },
            change: {
              percentagePoints: 24.0,
              ratingPoints: null,
              relativePercent: 43.64,
            },
          },
          {
            conditions: {
              mode: "STANDARD",
              deviceClass: "DESKTOP",
              timeLimits: "UNTIMED",
            },
            area: "TACTICS",
            kindOfResult: "BENCHMARK_TESTS",
            verdict: "NO_RELIABLE_CHANGE",
            reason: "WITHIN_MEASUREMENT_ERROR",
            criteriaName: "rc-v1-provisional",
            labels: ["positions not shown before on chess2gm"],
            before: {
              value: 0.65,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 20,
              periodStart: "2026-10-15T12:00:00.000000Z",
              periodEnd: "2026-10-15T12:00:00.000000Z",
            },
            after: {
              value: 0.7,
              intervalLow: null,
              intervalHigh: null,
              sampleSize: 20,
              periodStart: "2026-12-05T12:00:00.000000Z",
              periodEnd: "2026-12-05T12:00:00.000000Z",
            },
            change: null,
          },
        ],
        training: [
          {
            mode: "GUIDED",
            kindOfResult: "TRAINING_PRACTICE",
            practiceLabel: "Practice activity and short-term performance only",
            pendingRuns: 0,
            abandonedRuns: 0,
            areas: [
              {
                skill: "TACTICS",
                purpose: "PRACTICE",
                verdict: "NOT_ENOUGH_DATA",
                reason: "PRACTICE_ACTIVITY_ONLY",
                kindOfResult: "TRAINING_PRACTICE",
                practiceLabel:
                  "Practice activity and short-term performance only",
                sampleSize: 12,
                firstExposureSample: 10,
                fullRate: 0.8,
                periodStart: "2026-11-20T10:00:00Z",
                periodEnd: "2026-12-10T10:00:00Z",
              },
            ],
          },
          {
            mode: "STANDARD",
            kindOfResult: "TRAINING_PRACTICE",
            practiceLabel: "Practice activity and short-term performance only",
            pendingRuns: Array.from(this.runs.values()).filter(
              (r) => !r.resolved && r.submissions.length > 0,
            ).length,
            abandonedRuns: 1,
            areas: [
              {
                skill: "CALCULATION",
                purpose: "PRACTICE",
                verdict: "NOT_ENOUGH_DATA",
                reason: "PRACTICE_ACTIVITY_ONLY",
                kindOfResult: "TRAINING_PRACTICE",
                practiceLabel:
                  "Practice activity and short-term performance only",
                sampleSize: 24,
                firstExposureSample: 18,
                fullRate: 0.72,
                periodStart: "2026-11-18T10:00:00Z",
                periodEnd: "2026-12-11T08:42:15Z",
              },
              {
                skill: "ENDGAME",
                purpose: "PRACTICE",
                verdict: "NOT_ENOUGH_DATA",
                reason: "PRACTICE_ACTIVITY_ONLY",
                kindOfResult: "TRAINING_PRACTICE",
                practiceLabel:
                  "Practice activity and short-term performance only",
                sampleSize: 14,
                firstExposureSample: 12,
                fullRate: 0.58,
                periodStart: "2026-11-22T10:00:00Z",
                periodEnd: "2026-12-10T19:00:00Z",
              },
            ],
          },
          {
            mode: "STRICT_OTB",
            kindOfResult: "TRAINING_PRACTICE",
            practiceLabel: "Practice activity and short-term performance only",
            pendingRuns: 0,
            abandonedRuns: 0,
            areas: [
              {
                skill: "TACTICS",
                purpose: "PRACTICE",
                verdict: "NOT_ENOUGH_DATA",
                reason: "PRACTICE_ACTIVITY_ONLY",
                kindOfResult: "TRAINING_PRACTICE",
                practiceLabel:
                  "Practice activity and short-term performance only",
                sampleSize: 4,
                firstExposureSample: 4,
                fullRate: null,
                periodStart: "2026-12-09T19:30:00Z",
                periodEnd: "2026-12-09T19:30:00Z",
              },
            ],
          },
        ],
        timeSpent: [
          {
            skill: "CALCULATION",
            depth: "DEEP_ANALYSIS",
            totalMs: 4_860_000,
            eventCount: 24,
          },
          {
            skill: "ENDGAME",
            depth: "DEEP_ANALYSIS",
            totalMs: 2_340_000,
            eventCount: 14,
          },
          {
            skill: "TACTICS",
            depth: "DECISION",
            totalMs: 1_620_000,
            eventCount: 18,
          },
        ],
      },
    };
  }

  async getProgression(): Promise<ApiResult<ProgressionResponse>> {
    const before = this.takeFailure("getProgression", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const pendingStandard = Array.from(this.runs.values()).filter(
      (r) => !r.resolved && r.submissions.length > 0 && r.mode === "STANDARD",
    ).length;

    return {
      ok: true,
      data: {
        projectionVersion: "proj-v1",
        modes: [
          {
            mode: "GUIDED",
            projectionVersion: "proj-v1",
            pendingRuns: 0,
            abandonedRuns: 0,
            evidence: [
              {
                skill: "TACTICS",
                theme: "fork",
                depth: "DECISION",
                purpose: "PRACTICE",
                truthSourceType: "PREPARED_SOLUTION",
                exposure: "FIRST_EXPOSURE",
                difficultyBand: 2,
                projectionVersion: "proj-v1",
                n: 10,
                notAssessedN: 0,
                decisionCounts: { FULL: 8, PARTIAL: 1, NOT_YET: 1 },
                justificationCounts: { FULL: 0, PARTIAL: 0, NOT_YET: 0 },
                lastOutcomeAt: "2026-12-10T10:00:00Z",
              },
            ],
            resolutions: [
              {
                drill: "NEXT_MOVE",
                projectionVersion: "proj-v1",
                assessedFirstAttempts: 10,
                initiallyFlawed: 2,
                initialSoundRate: {
                  numerator: 8,
                  denominator: 10,
                  rate: 0.8,
                  projectionVersion: "proj-v1",
                  belowMinSample: false,
                },
                unassistedCorrections: 1,
                correctedAtBlindCheck: 0,
                assistedCorrections: 1,
                closedWithoutCorrection: 0,
                givenUp: 0,
                abandoned: 0,
                unresolved: 0,
                assessmentPending: 0,
                skipped: 0,
              },
            ],
            faultFamilies: [],
            estimate: {
              pendingRuns: 0,
              abandonedRuns: 0,
              decision: {
                status: "PROVISIONAL",
                algorithmVersion: "difficulty-weighted-v1",
                estimate: 0.82,
                intervalLow: 0.67,
                intervalHigh: 0.97,
                assessedSample: 10,
                minSample: 8,
              },
              justification: {
                status: "NOT_ENOUGH_DATA",
                algorithmVersion: "difficulty-weighted-v1",
                estimate: null,
                intervalLow: null,
                intervalHigh: null,
                assessedSample: 0,
                minSample: 8,
              },
              perSkill: [
                {
                  skill: "TACTICS",
                  assessedSample: 10,
                  fullCount: 8,
                  band: "SIMILAR",
                },
              ],
            },
          },
          {
            mode: "STANDARD",
            projectionVersion: "proj-v1",
            pendingRuns: pendingStandard,
            abandonedRuns: 1,
            evidence: [
              {
                skill: "CALCULATION",
                theme: "intermezzo",
                depth: "DEEP_ANALYSIS",
                purpose: "PRACTICE",
                truthSourceType: "RUBRIC",
                exposure: "FIRST_EXPOSURE",
                difficultyBand: 3,
                projectionVersion: "proj-v1",
                n: 18,
                notAssessedN: 0,
                decisionCounts: { FULL: 13, PARTIAL: 3, NOT_YET: 2 },
                justificationCounts: { FULL: 11, PARTIAL: 4, NOT_YET: 3 },
                lastOutcomeAt: "2026-12-11T08:42:15Z",
              },
              {
                skill: "ENDGAME",
                theme: "rook_endgame_activity",
                depth: "DEEP_ANALYSIS",
                purpose: "PRACTICE",
                truthSourceType: "TABLEBASE",
                exposure: "FIRST_EXPOSURE",
                difficultyBand: 3,
                projectionVersion: "proj-v1",
                n: 12,
                notAssessedN: 0,
                decisionCounts: { FULL: 7, PARTIAL: 2, NOT_YET: 3 },
                justificationCounts: { FULL: 6, PARTIAL: 3, NOT_YET: 3 },
                lastOutcomeAt: "2026-12-10T19:00:00Z",
              },
            ],
            resolutions: [
              {
                drill: "MIXED",
                projectionVersion: "proj-v1",
                assessedFirstAttempts: 30,
                initiallyFlawed: 10,
                initialSoundRate: {
                  numerator: 20,
                  denominator: 30,
                  rate: 0.6667,
                  projectionVersion: "proj-v1",
                  belowMinSample: false,
                },
                unassistedCorrections: 6,
                correctedAtBlindCheck: 2,
                assistedCorrections: 3,
                closedWithoutCorrection: 0,
                givenUp: 1,
                abandoned: 1,
                unresolved: pendingStandard,
                assessmentPending: 0,
                skipped: 0,
              },
            ],
            faultFamilies: [
              {
                drill: "MIXED",
                family: "MISSED_OPPONENT_RESOURCE",
                exposure: "FIRST_EXPOSURE",
                difficultyBand: 3,
                projectionVersion: "proj-v1",
                assessedN: 30,
                presentN: 7,
                faultRate: {
                  numerator: 7,
                  denominator: 30,
                  rate: 0.2333,
                  projectionVersion: "proj-v1",
                  belowMinSample: false,
                },
              },
            ],
            estimate: {
              pendingRuns: pendingStandard,
              abandonedRuns: 1,
              decision: {
                status: "PROVISIONAL",
                algorithmVersion: "difficulty-weighted-v1",
                estimate: 0.74,
                intervalLow: 0.65,
                intervalHigh: 0.83,
                assessedSample: 30,
                minSample: 8,
              },
              justification: {
                status: "PROVISIONAL",
                algorithmVersion: "difficulty-weighted-v1",
                estimate: 0.68,
                intervalLow: 0.59,
                intervalHigh: 0.77,
                assessedSample: 30,
                minSample: 8,
              },
              perSkill: [
                {
                  skill: "CALCULATION",
                  assessedSample: 18,
                  fullCount: 13,
                  band: "STRONGER",
                },
                {
                  skill: "ENDGAME",
                  assessedSample: 12,
                  fullCount: 7,
                  band: "WEAKER",
                },
              ],
            },
          },
          {
            mode: "STRICT_OTB",
            projectionVersion: "proj-v1",
            pendingRuns: 0,
            abandonedRuns: 0,
            evidence: [
              {
                skill: "TACTICS",
                theme: "pin",
                depth: "DECISION",
                purpose: "PRACTICE",
                truthSourceType: "PREPARED_SOLUTION",
                exposure: "FIRST_EXPOSURE",
                difficultyBand: 3,
                projectionVersion: "proj-v1",
                n: 4,
                notAssessedN: 0,
                decisionCounts: { FULL: 3, PARTIAL: 0, NOT_YET: 1 },
                justificationCounts: { FULL: 0, PARTIAL: 0, NOT_YET: 0 },
                lastOutcomeAt: "2026-12-09T19:30:00Z",
              },
            ],
            resolutions: [
              {
                drill: "NEXT_MOVE",
                projectionVersion: "proj-v1",
                assessedFirstAttempts: 4,
                initiallyFlawed: 1,
                initialSoundRate: {
                  numerator: 3,
                  denominator: 4,
                  rate: null,
                  projectionVersion: "proj-v1",
                  belowMinSample: true,
                },
                unassistedCorrections: 1,
                correctedAtBlindCheck: 0,
                assistedCorrections: 0,
                closedWithoutCorrection: 0,
                givenUp: 0,
                abandoned: 0,
                unresolved: 0,
                assessmentPending: 0,
                skipped: 0,
              },
            ],
            faultFamilies: [],
            estimate: {
              pendingRuns: 0,
              abandonedRuns: 0,
              decision: {
                status: "NOT_ENOUGH_DATA",
                algorithmVersion: "difficulty-weighted-v1",
                estimate: null,
                intervalLow: null,
                intervalHigh: null,
                assessedSample: 4,
                minSample: 8,
              },
              justification: {
                status: "NOT_ENOUGH_DATA",
                algorithmVersion: "difficulty-weighted-v1",
                estimate: null,
                intervalLow: null,
                intervalHigh: null,
                assessedSample: 0,
                minSample: 8,
              },
              perSkill: [
                {
                  skill: "TACTICS",
                  assessedSample: 4,
                  fullCount: 3,
                  band: "NOT_ENOUGH_EVIDENCE",
                },
              ],
            },
          },
        ],
        dueReviews: {
          retention: structuredClone(
            this.dueReviews.filter((r) => r.kind === "RETENTION"),
          ),
          transfer: structuredClone(
            this.dueReviews.filter((r) => r.kind === "TRANSFER"),
          ),
          maintenance: structuredClone(
            this.dueReviews.filter((r) => r.kind === "MAINTENANCE"),
          ),
        },
        goals: structuredClone(this.goals),
        consistency: structuredClone(this.consistency),
      },
    };
  }

  async getBillingPlans(): Promise<ApiResult<BillingPlansResponse>> {
    const before = this.takeFailure("getBillingPlans", "before");
    if (before) return { ok: false, error: before };

    return {
      ok: true,
      data: {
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
      },
    };
  }

  async getBillingEntitlement(): Promise<ApiResult<BillingEntitlement>> {
    const before = this.takeFailure("getBillingEntitlement", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const isPro = this.billingTier === "PRO";
    const dailyAuditsUsed = Array.from(this.runs.values()).reduce(
      (sum, r) => sum + r.submissions.length,
      0,
    );
    const dailyImportsUsed = Array.from(this.imports.values()).filter(
      (j) => j.activeUserJob,
    ).length;

    return {
      ok: true,
      data: {
        tier: this.billingTier,
        source: isPro ? "SUBSCRIPTION" : "FREE_DEFAULT",
        validUntil: isPro ? "2027-01-11T00:00:00Z" : null,
        subscriptionStatus: isPro ? "ACTIVE" : null,
        cancelAtPeriodEnd: false,
        currentPeriodEnd: isPro ? "2027-01-11T00:00:00Z" : null,
        graceUntil: null,
        features: {
          dailyAuditLimit: isPro ? 50 : 5,
          dailyAuditsUsed,
          dailyImmediateLimit: isPro ? 200 : 15,
          dailyImportsLimit: isPro ? 10 : 2,
          dailyImportsUsed,
          maxImportGames: isPro ? 2000 : 100,
          gameAnalysisMonthlyLimit: isPro ? 4_294_967_295 : 10,
          benchmarks: isPro,
          adaptiveQueues: isPro,
          playOut: isPro,
          recall: isPro,
        },
      },
    };
  }

  async createBillingCheckout(
    input: CreateCheckoutRequest,
  ): Promise<ApiResult<CreateCheckoutResponse>> {
    const before = this.takeFailure("createBillingCheckout", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);
    if (this.session.kind === "GUEST") {
      return errorResult("ACCOUNT_REQUIRED", 403);
    }

    const parsed = CreateCheckoutRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    const req = parsed.data;

    const digest = JSON.stringify({ planKey: req.planKey });
    const cached = this.lookupReceipt<CreateCheckoutResponse>(
      "BILLING_CHECKOUT",
      req.idempotencyKey,
      digest,
    );
    if (cached.hit) {
      return cached.value.ok
        ? { ok: true, data: { ...cached.value.data, replayed: true } }
        : cached.value;
    }

    const checkoutId = `chk-fixture-${this.nextSeq++}`;
    const polarCheckoutId = `polar-chk-${this.nextSeq++}`;
    const response: CreateCheckoutResponse = {
      checkoutId,
      polarCheckoutId,
      checkoutUrl: `https://sandbox.polar.sh/checkout/${polarCheckoutId}?plan=${req.planKey}`,
      state: "OPEN",
      expiresAt: "2026-12-11T22:06:00Z",
      replayed: false,
    };
    this.storeReceipt("BILLING_CHECKOUT", req.idempotencyKey, digest, response);
    return { ok: true, data: response };
  }

  async createBillingPortal(): Promise<ApiResult<BillingPortalResponse>> {
    const before = this.takeFailure("createBillingPortal", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);
    if (this.session.kind === "GUEST") {
      return errorResult("ACCOUNT_REQUIRED", 403);
    }

    return {
      ok: true,
      data: {
        portalUrl: "https://sandbox.polar.sh/portal/fixture-customer",
      },
    };
  }

  async startExport(): Promise<ApiResult<AccountExportStartResponse>> {
    const before = this.takeFailure("startExport", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const exportId = `exp-fixture-${this.nextSeq++}`;
    const principalId = this.session.principalId ?? "guest-fixture";
    const ownerKind = this.session.kind;
    const ownerId =
      this.session.kind === "ACCOUNT" ? this.session.accountId : principalId;

    const runsRecords = Array.from(this.runs.values()).map((r) => ({
      runId: r.runId,
      positionId: r.positionId,
      mode: r.mode,
      drill: r.drill,
      purpose: r.purpose,
      resolved: r.resolved,
      outcome: r.outcome,
    }));
    const sessionsRecords = Array.from(this.practiceSessions.values()).map(
      (s) => ({
        sessionId: s.sessionId,
        kind: s.kind,
        mode: s.mode,
        planId: s.planId,
        startedAt: s.startedAt,
        endedAt: s.endedAt,
      }),
    );
    const gamesRecords = this.games.map((g) => g.item);
    const goalsRecords = this.goals;

    const manifest: Record<string, unknown> = {
      schemaVersion: "1.0.0",
      ownerKind,
      ownerId,
      principalIds: [principalId],
      counts: {
        runs: runsRecords.length,
        practiceSessions: sessionsRecords.length,
        sourceGames: gamesRecords.length,
        goals: goalsRecords.length,
      },
      digests: {
        runs: "fixture-sha256-runs",
        practiceSessions: "fixture-sha256-sessions",
        sourceGames: "fixture-sha256-games",
        goals: "fixture-sha256-goals",
      },
      withheld: [],
    };
    const archive: Record<string, unknown> = {
      schemaVersion: "1.0.0",
      manifest,
      records: {
        runs: runsRecords,
        practiceSessions: sessionsRecords,
        sourceGames: gamesRecords,
        goals: goalsRecords,
      },
    };
    const expiresAt = "2026-12-12T21:06:00Z";
    this.exports.set(exportId, {
      exportId,
      state: "READY",
      expiresAt,
      downloadedAt: null,
      manifest,
      archive,
    });

    return {
      ok: true,
      data: {
        exportId,
        state: "READY",
        expiresAt,
        manifest: structuredClone(manifest),
      },
    };
  }

  async getExport(exportId: string): Promise<ApiResult<AccountExportStatus>> {
    const before = this.takeFailure("getExport", "before");
    if (before) return { ok: false, error: before };
    if (!this.session) return errorResult("UNAUTHORIZED", 401);

    const job = this.exports.get(exportId);
    if (!job) return errorResult("NOT_FOUND", 404);

    if (job.state === "READY") {
      const archive = job.archive;
      job.state = "DOWNLOADED";
      job.downloadedAt = new Date().toISOString();
      job.archive = null;
      return {
        ok: true,
        data: {
          exportId: job.exportId,
          state: job.state,
          expiresAt: job.expiresAt,
          downloadedAt: job.downloadedAt,
          manifest: structuredClone(job.manifest),
          ...(archive ? { archive: structuredClone(archive) } : {}),
        },
      };
    }

    return {
      ok: true,
      data: {
        exportId: job.exportId,
        state: job.state,
        expiresAt: job.expiresAt,
        ...(job.downloadedAt !== null
          ? { downloadedAt: job.downloadedAt }
          : {}),
        manifest: structuredClone(job.manifest),
      },
    };
  }

  async eraseAccount(
    confirmation: string,
  ): Promise<ApiResult<ErasureStartResponse>> {
    const before = this.takeFailure("eraseAccount", "before");
    if (before) return { ok: false, error: before };
    if (!this.session || this.session.kind !== "ACCOUNT") {
      return errorResult("UNAUTHORIZED", 401);
    }
    if (confirmation !== "ERASE MY DATA") {
      return errorResult("INVALID_CONFIRMATION", 422);
    }

    const targets = [...this.session.linkedPrincipalIds];
    if (
      this.session.principalId &&
      !targets.includes(this.session.principalId)
    ) {
      targets.push(this.session.principalId);
    }
    this.session = null;
    this.runs.clear();
    this.practiceSessions.clear();
    this.plans.clear();
    this.exports.clear();
    this.persistToSessionStorage();

    return {
      ok: true,
      data: {
        erasureId: `erase-fixture-${this.nextSeq++}`,
        state: "PENDING_DELETE",
        targetPrincipals: targets,
      },
    };
  }

  async eraseGuest(
    input: EraseGuestRequest,
  ): Promise<ApiResult<ErasureStartResponse>> {
    const before = this.takeFailure("eraseGuest", "before");
    if (before) return { ok: false, error: before };

    const parsed = EraseGuestRequestSchema.safeParse(input);
    if (!parsed.success) return errorResult("INVALID_REQUEST", 400);
    if (parsed.data.confirmation !== "ERASE MY DATA") {
      return errorResult("INVALID_CONFIRMATION", 422);
    }
    if (!this.session || this.session.kind !== "GUEST") {
      return errorResult("UNAUTHORIZED", 401);
    }

    const principalId = this.session.principalId ?? "guest-fixture";
    this.session = null;
    this.runs.clear();
    this.practiceSessions.clear();
    this.plans.clear();
    this.exports.clear();
    this.persistToSessionStorage();

    return {
      ok: true,
      data: {
        erasureId: `erase-fixture-${this.nextSeq++}`,
        state: "PENDING_DELETE",
        targetPrincipals: [principalId],
      },
    };
  }
}
