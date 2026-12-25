import { z } from "zod";
import type {
  ArchiveEntryView,
  ArchiveListView,
  AssistancePolicyEntry,
  EvidenceMode,
  HealthResponse,
  LearnerReviewView,
  RunStartView,
  TrainingSnapshot,
  VisualAssistance,
} from "./generated";
export type {
  AssistancePolicyEntry,
  HealthResponse,
  HealthStatus,
  VisualAssistance,
} from "./generated";
// Runtime parsing remains explicit; generated declarations are compile-time only.
export const HealthResponseSchema = z
  .object({
    status: z.enum(["ok", "unavailable"]),
    service: z.literal("chess2gm-api"),
    apiVersion: z.literal("1"),
  })
  .strict() satisfies z.ZodType<HealthResponse>;
export type {
  AppliedMove,
  ApplyMoveRequest,
  ClassifyIllegalRequest,
  ClassifyIllegalResult,
  DeriveLegalityRequest,
  EvidenceDrill,
  ExerciseDrill,
  LegalMovesRequest,
  LegalMovesResult,
  PositionHistory,
  ReplayRequest,
  ReplayResult,
  Terminal,
} from "./generated";
export const ReplayResultSchema = z
  .object({
    firstIllegalPly: z.number().int().positive().max(256).nullable(),
    legalFens: z.array(z.string()).min(1).max(257),
    lastLegalFen: z.string(),
    terminal: z.enum(["CHECKMATE", "STALEMATE", "DRAW", "NONE"]),
    drawState: z
      .object({
        reason: z.string().nullable(),
        repetitionCount: z.number().int().nonnegative(),
        threefoldClaimAvailable: z.boolean(),
        fiftyMoveClaimAvailable: z.boolean(),
        historyComplete: z.boolean(),
        deadPositionAssessment: z.enum(["PROVEN_DRAW", "NOT_ASSESSED"]),
      })
      .strict(),
    pieces: z.record(
      z.string().regex(/^[a-h][1-8]$/),
      z.string().regex(/^[wb][pnbrqk]$/),
    ),
  })
  .strict() satisfies z.ZodType<import("./generated").ReplayResult>;

export type {
  ArchiveEntryView,
  ArchiveListView,
  AuditCoverage,
  AuditFault,
  AuditPurpose,
  AuditStatus,
  AuditV2,
  BlindCheckAction,
  BlindCheckPrompt,
  BlindCheckView,
  ChallengeAttemptV2,
  ChallengeV2,
  ChallengeVerificationV2,
  EvidenceMode,
  EvidenceVersion,
  FaultCode,
  GradeV2,
  HumanPolicyV2,
  ImmediateReviewView,
  LearnerReviewView,
  LineMoveVerdict,
  LinePlayedMove,
  LineReview,
  LineSolutionStep,
  MoveCorruption,
  NodeLegality,
  ObjectiveScoreV2,
  OperationalAction,
  OperationalView,
  OutcomeLevel,
  PinpointTier,
  PinpointView,
  PolicyCoverage,
  PolicyMove,
  ReceiptAlternative,
  ReceiptSlotBreakdown,
  ReceiptSourceGame,
  ReceiptView,
  RecallSoundness,
  RecallSoundnessStatus,
  ResolutionOutcome,
  ResolutionV2,
  ResolutionVerificationV2,
  RunContext,
  RunMoveEntry,
  RunMoveProgressView,
  RunMoveView,
  RunPurpose,
  RunStartView,
  SelfCheckAction,
  SelfCheckPrompt,
  SelfCheckView,
  SequenceActor,
  SequenceMark,
  SnapshotAnswer,
  SnapshotBand,
  SnapshotMoveMark,
  SnapshotResponse,
  SparringAction,
  SparringView,
  TrainingHistory,
  TrainingNode,
  TrainingQuestion,
  TrainingSnapshot,
} from "./generated";

const captureId = z.string().min(1).max(128);
const mode = z.enum(["GUIDED", "STANDARD", "STRICT_OTB"]);
export const EvidenceModeSchema = mode;
export const VisualAssistanceSchema = z.enum([
  "LEARNING_AIDS",
  "TRANSIENT_TRACE",
  "REGISTRATION_ONLY",
]) satisfies z.ZodType<VisualAssistance>;
export const AssistancePolicyEntrySchema = z
  .object({
    validateLegality: z.boolean(),
    destinationAuto: z.boolean(),
    legalMenu: z.boolean(),
    verifyCheckpoint: z.boolean(),
    preCommitReminder: z.boolean(),
    visualAssistance: VisualAssistanceSchema,
  })
  .strict() satisfies z.ZodType<AssistancePolicyEntry>;
export const AssistancePolicySchema = z
  .object({
    GUIDED: AssistancePolicyEntrySchema,
    STANDARD: AssistancePolicyEntrySchema,
    STRICT_OTB: AssistancePolicyEntrySchema,
  })
  .strict();
export const ASSISTANCE_POLICY: Readonly<
  Record<EvidenceMode, AssistancePolicyEntry>
> = {
  GUIDED: {
    validateLegality: true,
    destinationAuto: true,
    legalMenu: true,
    verifyCheckpoint: true,
    preCommitReminder: true,
    visualAssistance: "LEARNING_AIDS",
  },
  STANDARD: {
    validateLegality: true,
    destinationAuto: true,
    legalMenu: true,
    verifyCheckpoint: false,
    preCommitReminder: true,
    visualAssistance: "TRANSIENT_TRACE",
  },
  STRICT_OTB: {
    validateLegality: false,
    destinationAuto: false,
    legalMenu: false,
    verifyCheckpoint: false,
    preCommitReminder: false,
    visualAssistance: "REGISTRATION_ONLY",
  },
};

export function getAssistancePolicy(rawMode: string): AssistancePolicyEntry {
  if (!Object.hasOwn(ASSISTANCE_POLICY, rawMode)) {
    throw new Error(`Unsupported evidence mode: ${rawMode}`);
  }
  return ASSISTANCE_POLICY[rawMode as EvidenceMode];
}
const drill = z.enum([
  "MIXED",
  "NEXT_MOVE",
  "FIND_THE_WIN",
  "QUESTION",
  "RESOURCE_HUNT",
  "CLEAN_CONVERSION",
  "CHECKPOINT_369",
  "TIMED_MIXED_BLOCK",
  "ASSISTED_EVAL_BAR",
]);
const safeInteger = z.number().int().min(0).max(Number.MAX_SAFE_INTEGER);
const uci = z.string().regex(/^[a-h][1-8][a-h][1-8][qrbn]?$/);
const fen = z
  .string()
  .max(160)
  .regex(
    /^(?:[prnbqkPRNBQK1-8]+\/){7}[prnbqkPRNBQK1-8]+ [wb] (?:-|[KQkq]+) (?:-|[a-h][36]) \d+ [1-9]\d*$/,
  );
const corruption = z.enum([
  "GHOST_ORIGIN",
  "PIN_BREACH",
  "BLOCKED_RAY",
  "UNRESOLVED_CHECK",
  "ILLEGAL_GEOMETRY",
  "INHERITED",
]);

const captureNode = z
  .object({
    nodeId: captureId,
    parentId: captureId.nullable(),
    ply: safeInteger.max(256),
    mode,
    move: uci.nullable(),
    declaredEval: z.enum(["+-", "+/-", "=", "-/+", "-+", "UNCLEAR"]).nullable(),
    strictlyLegal: z.boolean(),
    strictFen: fen.nullable(),
    firstCorruptionPly: safeInteger.min(1).nullable(),
    corruption: corruption.nullable(),
    children: z.array(captureId),
    enteredAtMs: safeInteger,
    input: z.enum([
      "ROOT",
      "DRAG",
      "ORIGIN_TARGET_TAP",
      "DESTINATION_TAP",
      "VOICE",
    ]),
  })
  .strict()
  .superRefine((node, context) => {
    if (node.ply === 0) {
      if (
        node.parentId !== null ||
        node.move !== null ||
        !node.strictlyLegal ||
        node.input !== "ROOT"
      ) {
        context.addIssue({ code: "custom", message: "Invalid root node" });
      }
    } else if (
      node.parentId === null ||
      node.move === null ||
      node.input === "ROOT"
    ) {
      context.addIssue({
        code: "custom",
        message: "A move node requires its parent and coordinates",
      });
    }
    if (node.strictlyLegal) {
      if (
        node.strictFen === null ||
        node.firstCorruptionPly !== null ||
        node.corruption !== null
      ) {
        context.addIssue({
          code: "custom",
          message: "Invalid legal node evidence",
        });
      }
    } else if (
      node.mode !== "STRICT_OTB" ||
      node.strictFen !== null ||
      node.corruption === null ||
      node.firstCorruptionPly === null ||
      node.firstCorruptionPly > node.ply
    ) {
      context.addIssue({
        code: "custom",
        message: "Invalid relaxed node evidence",
      });
    }
    if (node.mode === "STRICT_OTB" && node.input === "DESTINATION_TAP") {
      context.addIssue({
        code: "custom",
        message: "Strict capture requires explicit coordinates",
      });
    }
  });

const trainingSnapshotShape = z
  .object({
    schemaVersion: z.literal("2.0.0"),
    treeId: captureId,
    runId: captureId,
    positionId: captureId,
    mode,
    lifecycle: z.enum(["DRAFT", "SUBMITTED"]),
    rootFen: fen,
    drill,
    nodes: z.record(captureId, captureNode),
    candidateIds: z.array(captureId),
    committedNodeId: captureId.nullable(),
    question: z
      .object({
        option: z.enum(["YES", "NO", "A", "B"]),
        justificationNodeId: captureId,
      })
      .strict()
      .nullable(),
    elapsedMs: safeInteger,
    history: z
      .object({
        startFen: fen,
        moves: z.array(uci).max(4096),
        completeness: z.enum(["COMPLETE", "PARTIAL"]),
      })
      .strict(),
  })
  .strict();

const trainingSnapshotV20Schema = trainingSnapshotShape.superRefine(
  (snapshot, context) => {
    const { nodes, mode, drill } = snapshot;
    const root = nodes.root;
    const fail = (message: string) =>
      context.addIssue({ code: "custom", message });
    if (!root || root.ply !== 0 || root.strictFen !== snapshot.rootFen) {
      fail("Root missing or inconsistent");
      return;
    }
    const entries = Object.entries(nodes);
    if (
      entries.length > 4096 ||
      (mode === "STRICT_OTB" && drill === "ASSISTED_EVAL_BAR")
    ) {
      fail("Invalid snapshot bounds or assistance mode");
      return;
    }
    const byId = (id: string | null) =>
      id !== null && Object.hasOwn(nodes, id) ? nodes[id] : undefined;
    for (const [id, node] of entries) {
      if (
        node.nodeId !== id ||
        node.mode !== mode ||
        new Set(node.children).size !== node.children.length
      ) {
        fail("Invalid node identity, mode or duplicate child");
        return;
      }
      if (id !== "root") {
        const parent = byId(node.parentId);
        if (
          !parent ||
          parent.ply + 1 !== node.ply ||
          !parent.children.includes(id) ||
          (!parent.strictlyLegal &&
            (node.strictlyLegal ||
              node.firstCorruptionPly !== parent.firstCorruptionPly))
        ) {
          fail("Invalid parent, depth or corruption propagation");
          return;
        }
      }
      if (node.children.some((child) => byId(child)?.parentId !== id)) {
        fail("Dangling child or wrong parent");
        return;
      }
    }
    const candidates = new Set(snapshot.candidateIds);
    if (
      candidates.size !== snapshot.candidateIds.length ||
      candidates.size !== root.children.length ||
      root.children.some((id) => !candidates.has(id)) ||
      (snapshot.committedNodeId !== null &&
        !candidates.has(snapshot.committedNodeId))
    ) {
      fail("Invalid root candidates or commitment");
      return;
    }
    if (snapshot.lifecycle !== "SUBMITTED") return;
    if (!candidates.size || snapshot.committedNodeId === null) {
      fail("A submitted snapshot requires a commitment");
      return;
    }
    if (drill === "QUESTION") {
      let node = byId(snapshot.question?.justificationNodeId ?? null);
      while (node && node.ply > 1) node = byId(node.parentId);
      if (!node || node.ply !== 1 || node.nodeId !== snapshot.committedNodeId) {
        fail("Question justification must belong to the committed candidate");
      }
    }
  },
);

const snapshotAnswer = z.discriminatedUnion("type", [
  z
    .object({
      type: z.literal("BAND"),
      band: z.enum(["WHITE_BETTER", "EQUAL", "BLACK_BETTER"]),
    })
    .strict(),
  z
    .object({
      type: z.literal("SQUARE"),
      square: z.string().regex(/^[a-h][1-8]$/),
    })
    .strict(),
  z
    .object({
      type: z.literal("PIECE"),
      square: z.string().regex(/^[a-h][1-8]$/),
    })
    .strict(),
  z.object({ type: z.literal("PAWN_MOVE"), move: uci }).strict(),
  z.object({ type: z.literal("PLAN"), optionId: captureId }).strict(),
]);
const snapshotResponse = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("TREE") }).strict(),
  z
    .object({ kind: z.literal("CLOSED_ANSWER"), answer: snapshotAnswer })
    .strict(),
  z
    .object({
      kind: z.literal("MOVE_SEQUENCE"),
      marks: z
        .array(
          z
            .object({
              nodeId: captureId,
              by: z.enum(["PLAYER", "OPPONENT"]),
              mark: z.enum(["KEPT", "CHANGED"]).nullable(),
            })
            .strict(),
        )
        .max(256),
    })
    .strict(),
]);

const trainingSnapshotV21Schema = trainingSnapshotShape
  .extend({
    schemaVersion: z.literal("2.1.0"),
    drill: z.enum([...drill.options, "PLAY_OUT"]),
    response: snapshotResponse,
    reasonChoiceId: captureId.nullable().optional(),
    freeTextReason: z.string().max(500).nullable().optional(),
  })
  .superRefine((snapshot, context) => {
    const {
      response,
      reasonChoiceId,
      freeTextReason,
      schemaVersion,
      ...capture
    } = snapshot;
    const entries = Object.values(capture.nodes);
    const core = trainingSnapshotV20Schema.safeParse({
      ...capture,
      schemaVersion: "2.0.0",
      lifecycle:
        response.kind !== "TREE" && entries.length === 1
          ? "DRAFT"
          : capture.lifecycle,
      drill:
        capture.drill === "PLAY_OUT" || response.kind === "CLOSED_ANSWER"
          ? "MIXED"
          : capture.drill,
    });
    if (!core.success) {
      for (const issue of core.error.issues) context.addIssue(issue);
    }
    const fail = (message: string) =>
      context.addIssue({ code: "custom", path: ["response"], message });
    if (
      capture.mode === "STRICT_OTB" &&
      capture.drill === "ASSISTED_EVAL_BAR"
    ) {
      fail("Evaluation-bar practice requires an assisted run");
    }
    if (capture.drill === "PLAY_OUT" && response.kind !== "MOVE_SEQUENCE") {
      fail("Play Out stores a move sequence");
    }
    if (
      response.kind === "CLOSED_ANSWER" &&
      (entries.length !== 1 || capture.question !== null)
    ) {
      fail("A closed answer keeps only its root");
    }
    if (response.kind === "MOVE_SEQUENCE") {
      if (
        response.marks.length !== entries.length - 1 ||
        new Set(response.marks.map(({ nodeId }) => nodeId)).size !==
          response.marks.length ||
        entries.some(
          (node) => node.children.length > 1 || !node.strictlyLegal,
        ) ||
        capture.question !== null
      ) {
        fail("A move sequence is one legal line with one mark per move");
      }
      if (
        response.marks.some(({ nodeId, by, mark }) => {
          const node = Object.hasOwn(capture.nodes, nodeId)
            ? capture.nodes[nodeId]
            : undefined;
          return (
            !node ||
            node.ply === 0 ||
            (node.ply % 2 === 1) !== (by === "PLAYER") ||
            (by === "OPPONENT" && mark !== null)
          );
        })
      ) {
        fail("A sequence mark must name the recorded move and side");
      }
    }
  })
  .transform(({ reasonChoiceId, freeTextReason, ...snapshot }) => ({
    ...snapshot,
    ...(reasonChoiceId === undefined ? {} : { reasonChoiceId }),
    ...(freeTextReason === undefined ? {} : { freeTextReason }),
  }));

export const TrainingSnapshotSchema = z.union([
  trainingSnapshotV20Schema,
  trainingSnapshotV21Schema,
]) satisfies z.ZodType<TrainingSnapshot, z.ZodTypeDef, unknown>;

const maxSnapshotBytes = 2_097_152;
const encoder = new TextEncoder();
const snapshotPrefix = encoder.encode("chess2gm.snapshot.v2\n");
const reservedKeys = new Set(["__proto__", "prototype", "constructor"]);

function scanSnapshotJson(input: string) {
  const scalarToken =
    /(?:true|false|null|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?)/y;
  let offset = 0;
  function skipWhitespace() {
    while (/[ \t\r\n]/.test(input[offset] ?? "")) offset++;
  }
  function scanString() {
    const start = offset;
    if (input[offset++] !== '"') throw new Error("INVALID_SNAPSHOT_JSON");
    while (offset < input.length) {
      const character = input[offset++];
      if (character === '"') return input.slice(start, offset);
      if (character === "\\") offset++;
    }
    throw new Error("INVALID_SNAPSHOT_JSON");
  }
  function scanValue(depth: number) {
    skipWhitespace();
    const token = input[offset];
    if (token !== "{" && token !== "[") {
      if (token === '"') {
        scanString();
      } else {
        scalarToken.lastIndex = offset;
        if (!scalarToken.test(input)) throw new Error("INVALID_SNAPSHOT_JSON");
        offset = scalarToken.lastIndex;
      }
      return;
    }
    if (depth >= 127) throw new Error("INVALID_SNAPSHOT_JSON");
    offset++;
    const close = token === "{" ? "}" : "]";
    const keys = token === "{" ? new Set<string>() : null;
    skipWhitespace();
    if (input[offset] === close) {
      offset++;
      return;
    }
    while (true) {
      skipWhitespace();
      if (keys) {
        const key: unknown = JSON.parse(scanString());
        if (typeof key !== "string" || reservedKeys.has(key) || keys.has(key)) {
          throw new Error("INVALID_SNAPSHOT_JSON");
        }
        keys.add(key);
        skipWhitespace();
        if (input[offset++] !== ":") throw new Error("INVALID_SNAPSHOT_JSON");
      }
      scanValue(depth + 1);
      skipWhitespace();
      const delimiter = input[offset++];
      if (delimiter === close) return;
      if (delimiter !== ",") throw new Error("INVALID_SNAPSHOT_JSON");
    }
  }
  scanValue(0);
  skipWhitespace();
  if (offset !== input.length) throw new Error("INVALID_SNAPSHOT_JSON");
}

function quoteScalar(value: string): string {
  for (const character of value) {
    const code = character.charCodeAt(0);
    if (character.length === 1 && code >= 0xd800 && code <= 0xdfff) {
      throw new Error("INVALID_SNAPSHOT_JSON");
    }
  }
  return JSON.stringify(value);
}

function compareUtf8(a: Uint8Array, b: Uint8Array) {
  for (let index = 0; index < Math.min(a.length, b.length); index++) {
    const difference = (a[index] ?? 0) - (b[index] ?? 0);
    if (difference) return difference;
  }
  return a.length - b.length;
}

function canonicalJson(value: unknown): string {
  if (typeof value === "string") return quoteScalar(value);
  if (value === null || typeof value === "boolean")
    return JSON.stringify(value);
  if (typeof value === "number" && Number.isSafeInteger(value))
    return String(value);
  if (Array.isArray(value))
    return "[" + value.map(canonicalJson).join(",") + "]";
  if (typeof value === "object" && value !== null) {
    const entries = Object.entries(value as Record<string, unknown>)
      .map(([key, entry]) => ({
        key,
        bytes: encoder.encode(key),
        value: entry,
      }))
      .sort((a, b) => compareUtf8(a.bytes, b.bytes));
    return (
      "{" +
      entries
        .map(
          (entry) => quoteScalar(entry.key) + ":" + canonicalJson(entry.value),
        )
        .join(",") +
      "}"
    );
  }
  throw new Error("INVALID_SNAPSHOT_JSON");
}

function snapshotWire(input: string) {
  if (
    input.length > maxSnapshotBytes ||
    encoder.encode(input).length > maxSnapshotBytes
  ) {
    throw new Error("SNAPSHOT_INPUT_LIMIT");
  }
  scanSnapshotJson(input);
  const value: unknown = JSON.parse(input);
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new Error("INVALID_SNAPSHOT_JSON");
  }
  const bytes = encoder.encode(canonicalJson(value));
  if (bytes.length > maxSnapshotBytes) throw new Error("SNAPSHOT_INPUT_LIMIT");
  return { value, bytes };
}

export function parseSnapshotJson(input: string): unknown {
  return snapshotWire(input).value;
}

export async function canonicalSnapshot(input: string) {
  const { bytes } = snapshotWire(input);
  const prefixed = new Uint8Array(snapshotPrefix.length + bytes.length);
  prefixed.set(snapshotPrefix);
  prefixed.set(bytes, snapshotPrefix.length);
  const digest = new Uint8Array(
    await globalThis.crypto.subtle.digest("SHA-256", prefixed),
  );
  const sha256 = Array.from(digest, (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
  return { bytes, sha256 };
}

const evidenceId = z
  .string()
  .min(1)
  .max(128)
  .refine((value) => !value.includes("\0"));
const sha256Hex = z.string().regex(/^[0-9a-f]{64}$/);
const square = z.string().regex(/^[a-h][1-8]$/);
const moveLine = z.array(uci).min(1).max(256);
const schemaVersionV2 = z.literal("2.0.0");
const finiteNonNegative = z.number().finite().nonnegative();
const finitePositive = z.number().finite().positive();

function allUnique(values: readonly string[]): boolean {
  return new Set(values).size === values.length;
}

const faultCodeSchema = z.enum([
  "AUTHORED_DECISION_NOT_MET",
  "AUTHORED_REQUIRED_SLOT_UNMET",
  "RETAINED_IMAGE_FAULT",
  "GHOST_VACATED_SQUARE_CONFLICT",
  "GHOST_OCCUPIED_SQUARE_CONFLICT",
  "PHANTOM_PIN_FAULT",
  "UNPINNED_DEFENDER_ERROR",
  "VACATED_FLIGHT_SQUARE_ERROR",
  "ILLEGAL_IMAGINED_MOVE",
  "PREMATURE_QUIESCENCE_STOP",
  "ODD_PLY_OWN_MOVE_TERMINATION",
  "OPTIMISTIC_STOPPING_SHORT",
  "PESSIMISTIC_FEAR_PRUNING",
  "POST_PROMOTION_HORIZON_STOP",
  "CANDIDATE_OMISSION_BLUNDER",
  "IMPULSIVE_OBVIOUS_BLUNDER",
  "EINSTELLUNG_FIXATION_TRAP",
  "HOPE_CHESS_TRAP_ATTEMPT",
  "PASSIVE_RETREAT_BIAS",
  "CIRCULAR_BRANCH_THRASHING",
  "GHOST_CHASING_SELF_SABOTAGE",
  "MISSED_OPPONENT_INTERMEZZO",
  "MOVE_ORDER_INVERSION_FAULT",
  "MISSED_RETROACTIVE_ROOT_INVERSION",
  "MISSED_OPPONENT_DEFENSIVE_RESOURCE",
  "TABOO_SQUARE_FILTERING_ERROR",
  "IRREVERSIBLE_PAWN_IMPULSE_FAULT",
  "PREMATURE_TENSION_RELEASE",
  "WORST_PIECE_NEGLECT",
  "BAD_BISHOP_BAILOUT_OR_SELF_LOCK",
  "IMPATIENT_CASH_IN_COUNTERPLAY_FAULT",
  "CRITICAL_MOMENT_INITIATIVE_DECAY",
  "INVERTED_BLURRY_HORIZON_HIERARCHY",
  "CORRECT_CALCULATION_FAULTY_LEAF_EVAL",
  "ENDGAME_TEMPO_OR_BAHR_MISCOUNT",
  "ENDGAME_OPPOSITION_OR_TRIANGULATION_FAULT",
  "ENDGAME_PREMATURE_RESERVE_TEMPO_BURN",
  "ENDGAME_OCB_BLOCKADE_COLOR_BLUNDER",
  "ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP",
  "DECISION_NOT_FULL",
  "JUSTIFICATION_NOT_FULL",
]);

const auditV2Schema = z
  .object({
    schemaVersion: schemaVersionV2,
    auditId: evidenceId,
    submissionId: evidenceId,
    mode,
    inputSha256: sha256Hex,
    evaluatorManifestSha256: sha256Hex,
    auditPurpose: z.enum(["INITIAL", "RECOVERY", "REPROCESS"]),
    sequence: safeInteger.min(1),
    createdAtMs: safeInteger,
    supersedesAuditId: evidenceId.nullable(),
    status: z.enum(["COMPLETE", "PARTIAL", "FAILED"]),
    primaryFault: evidenceId.nullable(),
    faults: z
      .array(
        z
          .object({
            faultId: evidenceId,
            code: faultCodeSchema,
            nodeId: evidenceId,
          })
          .strict(),
      )
      .max(4096),
    coverage: z
      .object({
        required: z.array(evidenceId).max(4096).refine(allUnique),
        assessed: z.array(evidenceId).max(4096).refine(allUnique),
      })
      .strict(),
    grade: z
      .object({
        rubricId: evidenceId,
        rubricVersion: evidenceId,
        maxBasePoints: finitePositive,
        basePoints: z.number().finite().nonnegative(),
        bonusPoints: z.number().finite().nonnegative(),
        coveredBranches: safeInteger,
        totalBranches: safeInteger,
      })
      .strict()
      .refine(
        (g) =>
          g.basePoints <= g.maxBasePoints &&
          g.coveredBranches <= g.totalBranches,
      )
      .nullable(),
    objectiveScore: z
      .union([
        z
          .object({
            kind: z.literal("CP"),
            cp: z.number().int().min(-100000).max(100000),
            perspective: z.enum(["WHITE", "ROOT_SIDE"]),
            bound: z.enum(["EXACT", "LOWER", "UPPER"]),
          })
          .strict(),
        z
          .object({
            kind: z.literal("MATE"),
            distanceMoves: safeInteger.min(1),
            distancePlies: safeInteger.min(1).nullable(),
            winningColor: z.enum(["w", "b"]),
            bound: z.enum(["EXACT", "LOWER", "UPPER"]),
          })
          .strict(),
      ])
      .nullable(),
    humanPolicy: z
      .object({
        coverage: z.enum(["FULL", "TOP_K"]),
        moves: z
          .array(
            z
              .object({
                move: uci,
                probability: z.number().finite().min(0).max(1),
              })
              .strict(),
          )
          .max(218),
      })
      .strict()
      .superRefine((policy, context) => {
        if (!allUnique(policy.moves.map((entry) => entry.move))) {
          context.addIssue({
            code: "custom",
            message: "Duplicate policy move",
          });
        }
        const sum = policy.moves.reduce(
          (acc, entry) => acc + entry.probability,
          0,
        );
        if (
          sum > 1 + 1e-6 ||
          (policy.coverage === "FULL" && Math.abs(sum - 1) > 1e-6)
        ) {
          context.addIssue({
            code: "custom",
            message: "Invalid human policy probability sum",
          });
        }
      })
      .nullable(),
  })
  .strict();

const challengeV2Schema = z
  .object({
    challengeId: evidenceId,
    runId: evidenceId,
    sourceAuditId: evidenceId,
    faultIds: z.array(evidenceId).min(1).max(256).refine(allUnique),
    attempts: z
      .array(
        z
          .object({
            attemptId: evidenceId,
            moves: moveLine,
            enteredAtMs: safeInteger,
          })
          .strict(),
      )
      .max(256),
    verifications: z
      .array(
        z
          .object({
            verificationId: evidenceId,
            acceptedAttemptId: evidenceId,
            evaluatorManifestSha256: sha256Hex,
            completedAtMs: safeInteger,
            remainingFaultIds: z.array(evidenceId).max(256).refine(allUnique),
          })
          .strict(),
      )
      .max(256),
  })
  .strict();

const resolutionVerificationV2Schema = z.union([
  z
    .object({
      kind: z.literal("SUBMISSION"),
      submissionId: evidenceId,
      auditId: evidenceId,
    })
    .strict(),
  z
    .object({
      kind: z.literal("CHALLENGES"),
      challengeIds: z.array(evidenceId).min(1).max(1024).refine(allUnique),
    })
    .strict(),
  z.object({ kind: z.literal("GIVE_UP") }).strict(),
  z
    .object({
      kind: z.literal("REVIEW_POLICY"),
      auditId: evidenceId.nullable(),
    })
    .strict(),
  z.object({ kind: z.literal("EXPIRY") }).strict(),
]);

const resolutionV2Schema = z
  .object({
    runId: evidenceId,
    mode,
    initialSubmissionId: evidenceId.nullable(),
    initialAuditId: evidenceId.nullable(),
    finalSubmissionId: evidenceId.nullable(),
    outcome: z.enum([
      "INITIAL_SUCCESS",
      "INITIAL_ASSISTED_SUCCESS",
      "UNASSISTED_CORRECTION",
      "ASSISTED_CORRECTION",
      "GIVEN_UP",
      "CLOSED_WITHOUT_CORRECTION",
      "CLOSED_NOT_ASSESSED",
      "ABANDONED",
    ]),
    verification: resolutionVerificationV2Schema,
    resolvedAtMs: safeInteger,
    assistanceEventIds: z.array(evidenceId).max(4096).refine(allUnique),
  })
  .strict();

const operationalActionSchema = z.enum(["SUBMIT", "RETRY", "LEAVE", "GIVE_UP"]);
const operationalViewBase = z
  .object({
    schemaVersion: schemaVersionV2,
    runId: evidenceId,
    mode,
    latestSubmissionId: evidenceId.nullable(),
    attemptIndex: safeInteger.min(1).max(1024).nullable(),
    jobId: evidenceId.nullable(),
    retryAfterMs: safeInteger.nullable(),
    actions: z.array(operationalActionSchema).min(1).max(4),
  })
  .strict();

function validateOperationalView(
  view: z.infer<typeof operationalViewBase>,
  context: z.RefinementCtx,
) {
  if (
    !allUnique(view.actions) ||
    (view.latestSubmissionId === null && view.attemptIndex !== null)
  ) {
    context.addIssue({ code: "custom", message: "Invalid operational view" });
  }
}

export const OperationalViewSchema = operationalViewBase.superRefine(
  validateOperationalView,
);

function operationalStageSchema<
  const S extends "ANALYZING" | "AUDITING" | "RECOVERABLE_ERROR",
>(stage: S) {
  return operationalViewBase
    .extend({ stage: z.literal(stage) })
    .strict()
    .superRefine(validateOperationalView);
}

export const BlindCheckViewSchema = z
  .object({
    schemaVersion: schemaVersionV2,
    stage: z.literal("BLIND_CHECK"),
    runId: evidenceId,
    mode,
    submissionId: evidenceId,
    attemptIndex: z.literal(1),
    prompt: z.literal("REVIEW_YOUR_ANALYSIS"),
    actions: z
      .array(z.enum(["CONFIRM", "REVISE", "LEAVE", "GIVE_UP"]))
      .min(1)
      .max(4)
      .refine(allUnique),
  })
  .strict();

export const SelfCheckViewSchema = z
  .object({
    schemaVersion: schemaVersionV2,
    stage: z.literal("SELF_CHECK"),
    runId: evidenceId,
    mode,
    attemptIndex: safeInteger.min(1).max(1024),
    submissionId: evidenceId,
    auditId: evidenceId,
    prompt: z.enum(["RECHECK_YOUR_ANALYSIS", "TRY_AGAIN_OR_REQUEST_HELP"]),
    actions: z
      .array(z.enum(["EDIT", "RETRY", "REQUEST_HELP", "LEAVE", "GIVE_UP"]))
      .min(1)
      .max(5)
      .refine(allUnique),
  })
  .strict();

export const PinpointViewSchema = z
  .object({
    schemaVersion: schemaVersionV2,
    stage: z.literal("PINPOINT"),
    runId: evidenceId,
    mode,
    breakdownNodeId: evidenceId,
    breakdownFaultId: evidenceId.optional(),
    breakdownFaultIds: z.array(evidenceId).max(64).refine(allUnique).optional(),
    faultIds: z.array(evidenceId).max(64).refine(allUnique),
    currentFen: fen,
    question: z.string().min(1).max(280),
    highlightSquares: z.array(square).max(2).refine(allUnique),
    submissionId: evidenceId,
    auditId: evidenceId,
    assistanceEventId: evidenceId,
    assistanceTier: z.enum(["PINPOINT", "GEOMETRIC_HINT"]),
  })
  .strict()
  .superRefine((view, context) => {
    if (
      view.assistanceTier === "PINPOINT" &&
      view.highlightSquares.length > 0
    ) {
      context.addIssue({
        code: "custom",
        message: "Geometric highlights require GEOMETRIC_HINT tier",
      });
    }
  });

export const SparringViewSchema = z
  .object({
    schemaVersion: schemaVersionV2,
    stage: z.literal("SPARRING"),
    runId: evidenceId,
    mode,
    challengeId: evidenceId,
    submissionId: evidenceId,
    auditId: evidenceId,
    assistanceEventId: evidenceId,
    currentFen: fen,
    question: z.string().min(1).max(280),
    actions: z
      .array(z.enum(["MOVE", "REQUEST_HINT", "LEAVE", "GIVE_UP"]))
      .min(1)
      .max(4)
      .refine(allUnique),
  })
  .strict();

const recallSoundnessSchema = z
  .object({
    evaluatedMoveUci: uci,
    assessment: z.enum(["SOUND", "UNSOUND", "NOT_ASSESSED"]),
    cpLoss: z.number().int().nonnegative().nullable(),
    manifestSha256: z
      .string()
      .regex(/^[0-9a-f]{64}$/)
      .optional(),
  })
  .strict();

const receiptViewFields = {
  schemaVersion: schemaVersionV2,
  runId: evidenceId,
  mode,
  rootFen: fen,
  resolution: resolutionV2Schema,
  initialAudit: auditV2Schema.nullable(),
  finalAudit: auditV2Schema.nullable(),
  challenges: z.array(challengeV2Schema).max(1024),
  playerLines: z.array(moveLine).max(256),
  bestLine: moveLine.nullable(),
  alternatives: z
    .array(
      z
        .object({
          moves: moveLine,
          creditPoints: finiteNonNegative.nullable(),
          label: z.string().min(1).max(280).nullable(),
        })
        .strict(),
    )
    .max(256),
  gradeBreakdown: z
    .array(
      z
        .object({
          slotId: evidenceId,
          nodeId: evidenceId,
          required: z.boolean(),
          status: evidenceId,
          points: finiteNonNegative.nullable(),
          limitation: z.string().min(1).max(128).nullable(),
        })
        .strict(),
    )
    .max(1024)
    .nullable(),
  summary: z.string().max(4000),
  sourceGame: z
    .object({
      sourceGameId: evidenceId,
      ply: z.number().int().nonnegative(),
    })
    .strict()
    .optional(),
  recallSoundness: recallSoundnessSchema.optional(),
};

export const ReceiptPayloadSchema = z.object(receiptViewFields).strict();

export const ReceiptViewSchema = z
  .object({
    ...receiptViewFields,
    stage: z.literal("RECEIPT"),
  })
  .strict();

export const ReceiptEndpointResponseSchema = z.union([
  ReceiptViewSchema,
  ReceiptPayloadSchema.transform((view) => ({
    ...view,
    stage: "RECEIPT" as const,
  })),
]);

const outcomeLevelSchema = z.enum([
  "FULL",
  "PARTIAL",
  "NOT_YET",
  "NOT_ASSESSED",
]);

const lineMoveVerdictSchema = z.enum(["RIGHT", "TEMPTING", "WRONG"]);

export const LineReviewSchema = z
  .object({
    solution: z
      .array(
        z
          .object({
            accepted: z.array(uci).min(1).max(4).refine(allUnique),
            reply: uci.nullable(),
          })
          .strict(),
      )
      .max(8),
    played: z
      .array(
        z
          .object({
            sequence: z.number().int().min(1).max(9),
            step: z.number().int().min(1).max(8),
            uci,
            verdict: lineMoveVerdictSchema,
            reply: uci.nullable(),
          })
          .strict()
          .refine((mv) => mv.reply === null || mv.verdict === "RIGHT"),
      )
      .max(9),
  })
  .strict()
  .superRefine((line, ctx) => {
    for (let i = 0; i < line.solution.length; i += 1) {
      const step = line.solution[i];
      if (!step) continue;
      const isLast = i + 1 === line.solution.length;
      const valid = isLast
        ? step.reply === null
        : step.accepted.length === 1 && step.reply !== null;
      if (!valid) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "INVALID_LINE_REVIEW",
        });
      }
    }
  });

export const ImmediateReviewViewSchema = z
  .object({
    stage: z.literal("IMMEDIATE_REVIEW"),
    runId: evidenceId,
    mode,
    decision: outcomeLevelSchema,
    justification: outcomeLevelSchema.nullable(),
    acceptedMoves: z.array(uci).max(256).refine(allUnique),
    correctAnswer: snapshotAnswer.nullable(),
    keyReply: uci.nullable(),
    explanation: z.string().max(4000),
    resolutionOutcome: z.enum([
      "INITIAL_SUCCESS",
      "INITIAL_ASSISTED_SUCCESS",
      "UNASSISTED_CORRECTION",
      "ASSISTED_CORRECTION",
      "GIVEN_UP",
      "CLOSED_WITHOUT_CORRECTION",
      "CLOSED_NOT_ASSESSED",
      "ABANDONED",
    ]),
    recallSoundness: recallSoundnessSchema.optional(),
    line: LineReviewSchema.optional(),
  })
  .strict();

const runMoveEntrySchema = z
  .object({
    sequence: z.number().int().min(1).max(9),
    uci,
    verdict: lineMoveVerdictSchema,
    reply: uci.nullable(),
  })
  .strict();

const runMoveProgressFields = {
  runId: evidenceId,
  nextSequence: z.number().int().min(1).max(9),
  currentFen: fen,
  moves: z.array(runMoveEntrySchema).max(9),
};

const ImmediateReviewPayloadSchema = ImmediateReviewViewSchema.omit({
  stage: true,
});

export const RunMoveViewSchema = z.union([
  z.object({ stage: z.literal("CONTINUE"), ...runMoveProgressFields }).strict(),
  z
    .object({ stage: z.literal("TRY_AGAIN"), ...runMoveProgressFields })
    .strict(),
  z
    .object({
      stage: z.literal("DONE"),
      review: ImmediateReviewPayloadSchema,
    })
    .strict(),
]);

export const LearnerReviewViewSchema = z.union([
  operationalStageSchema("ANALYZING"),
  operationalStageSchema("AUDITING"),
  operationalStageSchema("RECOVERABLE_ERROR"),
  BlindCheckViewSchema,
  SelfCheckViewSchema,
  PinpointViewSchema,
  SparringViewSchema,
  ReceiptViewSchema,
  ImmediateReviewViewSchema,
]) satisfies z.ZodType<LearnerReviewView>;

const exerciseDrillSchema = z.enum([...drill.options, "PLAY_OUT"]);

const resolutionOutcomeSchema = z.enum([
  "INITIAL_SUCCESS",
  "INITIAL_ASSISTED_SUCCESS",
  "UNASSISTED_CORRECTION",
  "ASSISTED_CORRECTION",
  "GIVEN_UP",
  "CLOSED_WITHOUT_CORRECTION",
  "CLOSED_NOT_ASSESSED",
  "ABANDONED",
]);

export const ArchiveEntryViewSchema = z
  .object({
    runId: evidenceId,
    resolvedAt: z.string().min(1).max(64),
    mode,
    drill: exerciseDrillSchema,
    outcome: resolutionOutcomeSchema,
  })
  .strict() satisfies z.ZodType<ArchiveEntryView>;

export const ArchiveListViewSchema = z
  .object({
    items: z.array(ArchiveEntryViewSchema).max(50),
    nextCursor: z.string().min(1).max(512).nullable(),
  })
  .strict() satisfies z.ZodType<ArchiveListView>;

export const GuestCreatedViewSchema = z
  .object({
    principalId: captureId,
  })
  .strict();
export type GuestCreatedView = z.infer<typeof GuestCreatedViewSchema>;

export const SessionIdentityViewSchema = z.discriminatedUnion("kind", [
  z
    .object({
      kind: z.literal("GUEST"),
      principalId: captureId.optional(),
      guestHandoffPending: z.unknown().optional(),
    })
    .strict(),
  z
    .object({
      kind: z.literal("ACCOUNT"),
      accountId: captureId,
      principalId: captureId.nullable(),
      linkedPrincipalIds: z.array(captureId),
      expiresAt: z.string().min(1),
      guestDecisionPending: z.boolean(),
      guestSetAside: z.boolean(),
      tier: z.string().optional(),
      guestSetAsideExpired: z.boolean().optional(),
      guestPrincipalId: captureId.optional(),
      guestHandoffPending: z.unknown().optional(),
    })
    .strict(),
]);
export type SessionIdentityView = z.infer<typeof SessionIdentityViewSchema>;

const runPurposeSchema = z.enum([
  "PRACTICE",
  "LESSON_ATTEMPT",
  "REVIEW",
  "MASTERY_CHECK",
  "BENCHMARK",
  "CALIBRATION",
]);

export const StartRunRequestSchema = z
  .object({
    commandKey: captureId,
    positionId: captureId,
    exerciseVersionId: captureId.nullable(),
    mode,
    drill: exerciseDrillSchema,
    linkedRunId: captureId.nullable(),
    purpose: runPurposeSchema.optional(),
  })
  .strict();
export type StartRunRequest = z.infer<typeof StartRunRequestSchema>;

const promptOptionSchema = z
  .object({
    id: captureId,
    text: z.string().min(1),
  })
  .strict();

const closedAnswerPromptSchema = z
  .object({
    type: z.enum(["BAND", "SQUARE", "PIECE", "PAWN_MOVE", "PLAN"]),
    options: z.array(promptOptionSchema),
  })
  .strict();

const exercisePromptSchema = z
  .object({
    question: z.string().min(1).nullable(),
    closedAnswer: closedAnswerPromptSchema.nullable(),
    reasons: z.array(promptOptionSchema),
    freeTextReason: z.boolean(),
  })
  .strict();

export const RunStartViewSchema = z
  .object({
    runId: captureId,
    mode,
    drill: exerciseDrillSchema,
    position: z
      .object({
        positionId: captureId,
        rootFen: fen,
        history: z
          .object({
            startFen: fen,
            moves: z.array(uci).max(4096),
            completeness: z.enum(["COMPLETE", "PARTIAL"]),
          })
          .strict(),
      })
      .strict(),
    runContext: z
      .object({
        purpose: runPurposeSchema,
        effectiveReviewPolicy: z.enum(["STAGED", "DEFERRED", "IMMEDIATE"]),
        countsTowardMastery: z.boolean(),
      })
      .strict(),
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
        prompt: exercisePromptSchema.nullable(),
      })
      .strict()
      .nullable(),
  })
  .strict() satisfies z.ZodType<RunStartView>;

export const SaveDraftRequestSchema = z
  .object({
    commandKey: captureId,
    draftId: captureId.nullable(),
    expectedRevision: safeInteger,
    snapshot: z.string(),
  })
  .strict();
export type SaveDraftRequest = z.infer<typeof SaveDraftRequestSchema>;

export const SaveDraftResultSchema = z
  .object({
    draftId: captureId,
    revision: safeInteger.min(1),
    forked: z.boolean(),
  })
  .strict();
export type SaveDraftResult = z.infer<typeof SaveDraftResultSchema>;

export const LoadDraftResultSchema = z
  .object({
    draftId: captureId,
    revision: safeInteger.min(1),
    snapshot: z.string(),
    conflicts: z.array(
      z
        .object({
          draftId: captureId,
          revision: safeInteger.min(1),
        })
        .strict(),
    ),
  })
  .strict();
export type LoadDraftResult = z.infer<typeof LoadDraftResultSchema>;

export const CommitSubmissionRequestSchema = z
  .object({
    submissionId: captureId,
    idempotencyKey: captureId,
    expectedPreviousSubmissionId: captureId.nullable(),
    snapshot: z.string(),
    blindRevision: z.boolean().optional(),
  })
  .strict();
export type CommitSubmissionRequest = z.infer<
  typeof CommitSubmissionRequestSchema
>;

export const AsyncCommitSubmissionResultSchema = z
  .object({
    submissionId: captureId,
    jobId: captureId,
    attemptIndex: safeInteger.min(1),
    duplicate: z.boolean(),
  })
  .strict();
export type AsyncCommitSubmissionResult = z.infer<
  typeof AsyncCommitSubmissionResultSchema
>;

export const CommitSubmissionResultSchema = z.union([
  AsyncCommitSubmissionResultSchema,
  ImmediateReviewViewSchema,
]);
export type CommitSubmissionResult = z.infer<
  typeof CommitSubmissionResultSchema
>;

export const JobStateSchema = z.enum([
  "QUEUED",
  "WAITING_FOR_BUDGET",
  "RUNNING",
  "COMPLETE",
  "PARTIAL",
  "FAILED",
  "CANCELLED",
]);
export type JobState = z.infer<typeof JobStateSchema>;

export const JobProgressViewSchema = z
  .object({
    kind: z.enum(["AUDIT", "GAME_ANALYSIS"]).optional(),
    state: JobStateSchema,
    pliesDone: safeInteger.optional(),
    totalPlies: safeInteger.optional(),
    retryAfterMs: safeInteger.nullable().optional(),
  })
  .strict();
export type JobProgressView = z.infer<typeof JobProgressViewSchema>;

export const CancelJobResultSchema = z
  .object({
    state: JobStateSchema,
  })
  .strict();
export type CancelJobResult = z.infer<typeof CancelJobResultSchema>;

export const RecoverJobResultSchema = z
  .object({
    jobId: captureId,
    state: JobStateSchema,
  })
  .strict();
export type RecoverJobResult = z.infer<typeof RecoverJobResultSchema>;

export const ConfirmBlindCheckRequestSchema = z
  .object({
    commandKey: evidenceId,
    action: z.literal("CONFIRM"),
  })
  .strict();
export type ConfirmBlindCheckRequest = z.infer<
  typeof ConfirmBlindCheckRequestSchema
>;

export const ConfirmBlindCheckResultSchema = z
  .object({
    runId: evidenceId,
    confirmed: z.literal(true),
  })
  .strict();
export type ConfirmBlindCheckResult = z.infer<
  typeof ConfirmBlindCheckResultSchema
>;

export const GiveUpRequestSchema = z
  .object({
    commandKey: evidenceId,
  })
  .strict();
export type GiveUpRequest = z.infer<typeof GiveUpRequestSchema>;

export const GiveUpResultSchema = z
  .object({
    runId: evidenceId,
    outcome: z.literal("GIVEN_UP"),
    eventId: evidenceId,
  })
  .strict();
export type GiveUpResult = z.infer<typeof GiveUpResultSchema>;

export const RequestHelpRequestSchema = z
  .object({
    commandKey: evidenceId,
    expectedSubmissionId: evidenceId,
    tier: z.enum(["PINPOINT", "GEOMETRIC_HINT"]),
  })
  .strict();
export type RequestHelpRequest = z.infer<typeof RequestHelpRequestSchema>;

export const HelpAckResultSchema = z
  .object({
    eventId: evidenceId,
    acknowledgedAtMs: safeInteger,
  })
  .strict();
export type HelpAckResult = z.infer<typeof HelpAckResultSchema>;

export const CreateChallengeRequestSchema = z
  .object({
    commandKey: captureId,
    helpEventId: evidenceId,
    faultIds: z.array(evidenceId).min(1).max(64).refine(allUnique),
  })
  .strict();
export type CreateChallengeRequest = z.infer<
  typeof CreateChallengeRequestSchema
>;

export const SubmitChallengeAttemptRequestSchema = z
  .object({
    commandKey: captureId,
    moves: moveLine,
  })
  .strict();
export type SubmitChallengeAttemptRequest = z.infer<
  typeof SubmitChallengeAttemptRequestSchema
>;

export const ChallengeAttemptResultSchema = z.union([
  z
    .object({
      challengeId: evidenceId,
      attemptId: evidenceId,
      runId: evidenceId,
      legal: z.literal(true),
      resultingFen: fen,
      verified: z.literal(true),
      verificationStatus: z.literal("VERIFIED"),
      verificationId: evidenceId,
      remainingFaultIds: z.array(evidenceId).max(256),
      repaired: z.boolean(),
      resolved: z.boolean(),
      runState: z.string().min(1),
      soundAlternative: z.boolean().optional(),
    })
    .strict(),
  z
    .object({
      challengeId: evidenceId,
      attemptId: evidenceId,
      runId: evidenceId,
      legal: z.literal(true),
      resultingFen: fen,
      verified: z.literal(false),
      verificationStatus: z.literal("UNAVAILABLE"),
      retryable: z.literal(true),
      repaired: z.literal(false),
      message: z.string().min(1),
    })
    .strict(),
]);
export type ChallengeAttemptResult = z.infer<
  typeof ChallengeAttemptResultSchema
>;

export const KeepPositionRequestSchema = z
  .object({
    commandKey: evidenceId,
  })
  .strict();
export type KeepPositionRequest = z.infer<typeof KeepPositionRequestSchema>;

export const KeepPositionResponseSchema = z
  .object({
    kept: z.literal(true),
    itemId: evidenceId,
    runId: evidenceId,
  })
  .strict();
export type KeepPositionResponse = z.infer<typeof KeepPositionResponseSchema>;

export const RemoveKeptResponseSchema = z
  .object({
    removed: z.literal(true),
    itemId: evidenceId,
  })
  .strict();
export type RemoveKeptResponse = z.infer<typeof RemoveKeptResponseSchema>;

export const KeptPositionItemSchema = z
  .object({
    itemId: evidenceId,
    keptAt: z.string().min(1),
    available: z.boolean(),
    exerciseVersionId: evidenceId.nullable().optional(),
    positionId: evidenceId.nullable().optional(),
    drill: drill.nullable().optional(),
  })
  .strict();
export type KeptPositionItem = z.infer<typeof KeptPositionItemSchema>;

export const KeptPositionsResponseSchema = z
  .object({
    keptPositions: z.array(KeptPositionItemSchema),
  })
  .strict();
export type KeptPositionsResponse = z.infer<typeof KeptPositionsResponseSchema>;

export const TargetBandSchema = z.enum(["WIN", "EQUAL", "HOLD"]);
export type TargetBand = z.infer<typeof TargetBandSchema>;

export const StartPlayoutRequestSchema = z
  .object({
    commandKey: captureId,
    targetBand: TargetBandSchema.optional(),
  })
  .strict();
export type StartPlayoutRequest = z.infer<typeof StartPlayoutRequestSchema>;

export const PlayOutMoveViewSchema = z
  .object({
    ply: z.number().int().min(1),
    actor: z.enum(["PLAYER", "OPPONENT"]),
    uci,
    resultingFen: fen,
    band: z.string().min(1),
    mark: z.enum(["KEPT", "CHANGED"]).nullable(),
    engineBanded: z.boolean(),
    inTablebase: z.boolean(),
  })
  .strict();
export type PlayOutMoveView = z.infer<typeof PlayOutMoveViewSchema>;

export const PlayoutResponseSchema = z
  .object({
    attemptId: captureId,
    runId: captureId,
    attemptNumber: z.number().int().min(1),
    purpose: z.enum(["PRACTICE", "ASSESSMENT"]),
    state: z.string().min(1),
    stopReason: z.string().min(1).nullable(),
    currentFen: fen,
    targetBand: TargetBandSchema,
    currentPly: safeInteger,
    playerTurn: z.boolean(),
    finalBand: z.string().min(1).nullable(),
    engineBanded: z.boolean(),
    retriesRemaining: safeInteger,
    moves: z.array(PlayOutMoveViewSchema),
  })
  .strict();
export type PlayoutResponse = z.infer<typeof PlayoutResponseSchema>;

const fileLetter = z.string().regex(/^[a-h]$/);
export const DeclaredDeltaSchema = z
  .object({
    movedPieces: z
      .array(
        z
          .object({
            from: square,
            to: square,
          })
          .strict(),
      )
      .max(32),
    removedSquares: z.array(square).max(32),
    pawnFilesChanged: z.array(fileLetter).max(8),
  })
  .strict();
export type DeclaredDelta = z.infer<typeof DeclaredDeltaSchema>;

export const DeclareCheckpointRequestSchema = z
  .object({
    commandKey: captureId,
    nodeId: captureId,
    draftRevision: safeInteger,
    declaredDelta: DeclaredDeltaSchema,
  })
  .strict();
export type DeclareCheckpointRequest = z.infer<
  typeof DeclareCheckpointRequestSchema
>;

export const CheckpointResponseSchema = z.union([
  z.object({ checkpointId: captureId, passed: z.boolean() }).strict(),
  z.object({ checkpointId: captureId, recorded: z.literal(true) }).strict(),
]);
export type CheckpointResponse = z.infer<typeof CheckpointResponseSchema>;

export const GoalKindSchema = z.enum([
  "ONLINE_RATING",
  "FIDE_SELF_REPORTED",
  "TRAINING_DAYS",
]);
export type GoalKind = z.infer<typeof GoalKindSchema>;

export const OnlineRatingSnapshotSchema = z
  .object({
    platform: z.string().min(1),
    timeControl: z.string().min(1),
    rating: z.number().int(),
    playedAt: z.string().min(1),
  })
  .strict();
export type OnlineRatingSnapshot = z.infer<typeof OnlineRatingSnapshotSchema>;

export const GoalViewSchema = z
  .object({
    goalId: captureId,
    kind: GoalKindSchema,
    detail: z.record(z.string(), z.unknown()),
    weightingEnabled: z.boolean(),
    label: z.string().min(1).nullable(),
    latestOnlineRating: OnlineRatingSnapshotSchema.nullable(),
    createdAt: z.string().min(1),
    endedAt: z.string().min(1).nullable(),
  })
  .strict();
export type GoalView = z.infer<typeof GoalViewSchema>;

export const ConsistencyWeekViewSchema = z
  .object({
    weekStart: z.string().min(1),
    targetDays: z.number().int().min(1).max(7),
    activeDays: safeInteger,
    met: z.boolean(),
    inProgress: z.boolean(),
  })
  .strict();
export type ConsistencyWeekView = z.infer<typeof ConsistencyWeekViewSchema>;

export const ConsistencySummaryViewSchema = z
  .object({
    enabled: z.boolean(),
    timezone: z.string().min(1),
    currentStreakWeeks: safeInteger,
    currentWeekActiveDays: safeInteger,
    currentTargetDays: z.number().int().min(1).max(7).nullable(),
    recentWeeks: z.array(ConsistencyWeekViewSchema),
  })
  .strict();
export type ConsistencySummaryView = z.infer<
  typeof ConsistencySummaryViewSchema
>;

export const PracticeSessionKindSchema = z.enum([
  "DAILY",
  "CALIBRATION",
  "AD_HOC_GROUP",
]);
export type PracticeSessionKind = z.infer<typeof PracticeSessionKindSchema>;

export const ReviewScheduleKindSchema = z.enum([
  "RETENTION",
  "TRANSFER",
  "MAINTENANCE",
]);
export type ReviewScheduleKind = z.infer<typeof ReviewScheduleKindSchema>;

export const HomeResumableSessionSchema = z
  .object({
    sessionId: captureId,
    kind: PracticeSessionKindSchema,
    planId: captureId.nullable(),
    startedAt: z.string().min(1),
    completedSlots: safeInteger,
    totalSlots: safeInteger,
    nextSlotOrdinal: safeInteger.nullable(),
  })
  .strict();
export type HomeResumableSession = z.infer<typeof HomeResumableSessionSchema>;

export const HomeDueReviewItemSchema = z
  .object({
    itemId: captureId.nullable(),
    kind: ReviewScheduleKindSchema,
  })
  .strict();
export type HomeDueReviewItem = z.infer<typeof HomeDueReviewItemSchema>;

export const HomeDueReviewsSchema = z
  .object({
    total: safeInteger,
    retention: safeInteger,
    transfer: safeInteger,
    maintenance: safeInteger,
    items: z.array(HomeDueReviewItemSchema),
  })
  .strict();
export type HomeDueReviews = z.infer<typeof HomeDueReviewsSchema>;

export const HomeViewSchema = z
  .object({
    resumableSession: HomeResumableSessionSchema.nullable(),
    dueReviews: HomeDueReviewsSchema,
    consistency: ConsistencySummaryViewSchema,
    goals: z.array(GoalViewSchema),
    calibrationCompleted: z.boolean(),
    hasBenchmarkBaseline: z.boolean(),
    pendingRuns: safeInteger,
  })
  .strict();
export type HomeView = z.infer<typeof HomeViewSchema>;

export const PlanSlotViewSchema = z
  .object({ ordinal: safeInteger.min(1) })
  .strict();
export type PlanSlotView = z.infer<typeof PlanSlotViewSchema>;

export const DifficultySuggestionSchema = z
  .object({
    suggestedDifficultyDelta: z.number().int(),
    reason: z.string().min(1),
    sampleSize: safeInteger,
    accuracy: z.number().finite().min(0).max(1),
    requiresOverrideConfirmation: z.boolean(),
  })
  .strict();
export type DifficultySuggestion = z.infer<typeof DifficultySuggestionSchema>;

export const RecommendedLessonSchema = z
  .object({
    lessonId: captureId,
    lessonVersionId: captureId,
    theme: z.string().min(1),
    skill: z.string().min(1),
    title: z.string().min(1),
    reason: z.string().min(1),
    errorRate: z.number().finite().min(0).max(1),
    sampleSize: safeInteger,
  })
  .strict();
export type RecommendedLesson = z.infer<typeof RecommendedLessonSchema>;

export const PlanOverrideViewSchema = z
  .object({
    skills: z.array(z.string().min(1)).nullable(),
    depths: z.array(z.string().min(1)).nullable(),
    difficultyBand: z.number().int().min(1).max(5).nullable(),
  })
  .strict();
export type PlanOverrideView = z.infer<typeof PlanOverrideViewSchema>;

export const CreatePlanRequestSchema = z
  .object({
    commandKey: captureId,
    minutes: z.number().int().min(1).max(240),
  })
  .strict();
export type CreatePlanRequest = z.infer<typeof CreatePlanRequestSchema>;

export const OverridePlanRequestSchema = z
  .object({
    commandKey: captureId,
    skills: z.array(z.string().min(1)).max(16).nullable().optional(),
    depths: z.array(z.string().min(1)).max(16).nullable().optional(),
    difficultyBand: z.number().int().min(1).max(5).nullable().optional(),
  })
  .strict();
export type OverridePlanRequest = z.infer<typeof OverridePlanRequestSchema>;

export const PlanViewSchema = z
  .object({
    planId: captureId,
    parentPlanId: captureId.nullable(),
    settingsVersionId: captureId,
    minutes: z.number().int().min(1).max(240),
    override: PlanOverrideViewSchema.optional(),
    slots: z.array(PlanSlotViewSchema),
    difficultySuggestion: DifficultySuggestionSchema.nullable(),
    recommendedLessons: z.array(RecommendedLessonSchema),
  })
  .strict();
export type PlanView = z.infer<typeof PlanViewSchema>;

export const CreatePracticeSessionRequestSchema = z
  .object({
    commandKey: captureId,
    kind: PracticeSessionKindSchema,
    mode,
    planId: captureId.nullable().optional(),
  })
  .strict();
export type CreatePracticeSessionRequest = z.infer<
  typeof CreatePracticeSessionRequestSchema
>;

export const NextPracticeSessionRunRequestSchema = z
  .object({
    commandKey: captureId,
    positionId: captureId.nullable().optional(),
    exerciseVersionId: captureId.nullable().optional(),
    drill: exerciseDrillSchema.nullable().optional(),
    purpose: z
      .enum(["PRACTICE", "REVIEW", "CALIBRATION", "MASTERY_CHECK"])
      .nullable()
      .optional(),
  })
  .strict();
export type NextPracticeSessionRunRequest = z.infer<
  typeof NextPracticeSessionRunRequestSchema
>;

export const SessionSlotViewSchema = z
  .object({
    ordinal: safeInteger,
    itemId: captureId.nullable(),
    exerciseVersionId: captureId.nullable(),
    purpose: z.string().min(1).nullable(),
    runId: captureId.nullable(),
    runState: z.string().min(1).nullable(),
    resolved: z.boolean(),
    skipped: z.boolean(),
  })
  .strict();
export type SessionSlotView = z.infer<typeof SessionSlotViewSchema>;

export const PracticeSessionViewSchema = z
  .object({
    sessionId: captureId,
    kind: PracticeSessionKindSchema,
    mode,
    planId: captureId.nullable(),
    startedAt: z.string().min(1),
    endedAt: z.string().min(1).nullable(),
    slots: z.array(SessionSlotViewSchema),
    nextSlotOrdinal: safeInteger.nullable(),
  })
  .strict();
export type PracticeSessionView = z.infer<typeof PracticeSessionViewSchema>;

export const SessionSummaryRunViewSchema = z
  .object({
    ordinal: safeInteger,
    runId: captureId,
    state: z.enum(["RESOLVED", "UNFINISHED"]),
    resolutionOutcome: resolutionOutcomeSchema.nullable().optional(),
    decisionLevel: outcomeLevelSchema.nullable().optional(),
    justificationLevel: outcomeLevelSchema.nullable().optional(),
    receiptPath: z.string().min(1).nullable().optional(),
  })
  .strict();
export type SessionSummaryRunView = z.infer<typeof SessionSummaryRunViewSchema>;

export const PracticeSessionSummarySchema = z
  .object({
    sessionId: captureId,
    kind: PracticeSessionKindSchema,
    mode,
    startedAt: z.string().min(1),
    endedAt: z.string().min(1).nullable(),
    runs: z.array(SessionSummaryRunViewSchema),
  })
  .strict();
export type PracticeSessionSummary = z.infer<
  typeof PracticeSessionSummarySchema
>;

export const PracticeSessionNextResultSchema = RunStartViewSchema;
export type PracticeSessionNextResult = z.infer<
  typeof PracticeSessionNextResultSchema
>;

export const GamePlatformSchema = z.enum(["CHESS_COM", "LICHESS", "CURATED"]);
export type GamePlatform = z.infer<typeof GamePlatformSchema>;

export const TimeControlClassSchema = z.enum([
  "BULLET",
  "BLITZ",
  "RAPID",
  "CLASSICAL",
  "UNKNOWN",
]);
export type TimeControlClass = z.infer<typeof TimeControlClassSchema>;

export const PlayerColorSchema = z.enum(["w", "b"]);
export type PlayerColor = z.infer<typeof PlayerColorSchema>;

export const GameResultSchema = z.enum(["1-0", "0-1", "1/2-1/2", "*"]);
export type GameResult = z.infer<typeof GameResultSchema>;

export const GameListItemSchema = z
  .object({
    sourceGameId: captureId,
    platform: GamePlatformSchema,
    upstreamGameId: z.string().min(1),
    playerColor: PlayerColorSchema,
    playerRating: z.number().int().nullable(),
    opponentRating: z.number().int().nullable(),
    timeControl: z.string().nullable(),
    timeControlClass: TimeControlClassSchema,
    gameResult: GameResultSchema,
    playedAt: z.string().min(1).nullable(),
    analysisState: z.string().min(1),
    pliesDone: safeInteger,
    totalPlies: safeInteger.optional(),
    measuresReady: z.boolean(),
    configVersion: z.string(),
  })
  .strict();
export type GameListItem = z.infer<typeof GameListItemSchema>;

export const GamesListResponseSchema = z
  .object({
    games: z.array(GameListItemSchema),
    limit: safeInteger.min(1).max(50),
    offset: safeInteger,
    configVersion: z.string(),
  })
  .strict();
export type GamesListResponse = z.infer<typeof GamesListResponseSchema>;

export const AnalyzeGamesRequestSchema = z
  .object({
    sourceGameIds: z.array(captureId).min(1).max(50),
  })
  .strict();
export type AnalyzeGamesRequest = z.infer<typeof AnalyzeGamesRequestSchema>;

export const EnqueuedAnalysisJobSchema = z
  .object({
    jobId: captureId,
    sourceGameId: captureId,
    configVersion: z.string().min(1),
    state: z.string().min(1),
  })
  .strict();
export type EnqueuedAnalysisJob = z.infer<typeof EnqueuedAnalysisJobSchema>;

export const AnalyzeGamesResponseSchema = z
  .object({
    jobs: z.array(EnqueuedAnalysisJobSchema),
  })
  .strict();
export type AnalyzeGamesResponse = z.infer<typeof AnalyzeGamesResponseSchema>;

export const PhaseMoveQualitySchema = z
  .object({
    moves: safeInteger,
    exact: safeInteger,
    smallLoss: safeInteger,
    mistake: safeInteger,
    blunder: safeInteger,
    mateBandEvents: safeInteger,
  })
  .strict();
export type PhaseMoveQuality = z.infer<typeof PhaseMoveQualitySchema>;

export const MoveQualityByPhaseSchema = z
  .object({
    opening: PhaseMoveQualitySchema,
    middlegame: PhaseMoveQualitySchema,
    endgame: PhaseMoveQualitySchema,
  })
  .strict();
export type MoveQualityByPhase = z.infer<typeof MoveQualityByPhaseSchema>;

export const TimeUseMeasuresSchema = z
  .object({
    avgSpentOpeningSec: z.number().finite().nullable(),
    avgSpentMiddlegameSec: z.number().finite().nullable(),
    avgSpentEndgameSec: z.number().finite().nullable(),
    avgSpentOnLossSec: z.number().finite().nullable(),
    lossMovesTimed: safeInteger,
    lowClockErrors: safeInteger,
  })
  .strict();
export type TimeUseMeasures = z.infer<typeof TimeUseMeasuresSchema>;

export const ConversionMeasureSchema = z
  .object({
    winningThresholdCp: z.number().int(),
    heldWin: z.boolean(),
    firstWinningPly: safeInteger,
  })
  .strict();
export type ConversionMeasure = z.infer<typeof ConversionMeasureSchema>;

export const GameMeasuresSchema = z
  .object({
    schemaVersion: z.string().min(1),
    configVersion: z.string().min(1),
    phaseRuleVersion: z.string().min(1),
    totalPlayerMoves: safeInteger,
    moveQualityByPhase: MoveQualityByPhaseSchema,
    timeUse: TimeUseMeasuresSchema.nullable(),
    conversion: ConversionMeasureSchema.nullable(),
    depthBeforeDeparture: safeInteger.nullable().optional(),
    judgedSituations: z.unknown(),
  })
  .strict();
export type GameMeasures = z.infer<typeof GameMeasuresSchema>;

export const GameMeasuresResponseSchema = z
  .object({
    sourceGameId: captureId,
    platform: GamePlatformSchema,
    timeControl: z.string().nullable(),
    timeControlClass: TimeControlClassSchema,
    playedAt: z.string().min(1).nullable(),
    analysisState: z.string().min(1),
    configVersion: z.string(),
    sample: z.object({ games: z.literal(1) }).strict(),
    withheldDueToUnresolvedExercise: z.boolean(),
    measures: GameMeasuresSchema.nullable(),
  })
  .strict();
export type GameMeasuresResponse = z.infer<typeof GameMeasuresResponseSchema>;

export const BaselineStatusSchema = z.enum([
  "READY",
  "NOT_ENOUGH_DATA",
  "PERIOD_INCOMPLETE",
  "ANALYSIS_PENDING",
]);
export type BaselineStatus = z.infer<typeof BaselineStatusSchema>;

export const BaselineFiguresSchema = z
  .object({
    totalPlayerMoves: safeInteger,
    openingExactRate: z.number().finite().nullable(),
    openingMoves: safeInteger,
    middlegameExactRate: z.number().finite().nullable(),
    middlegameMoves: safeInteger,
    endgameExactRate: z.number().finite().nullable(),
    endgameMoves: safeInteger,
    conversionOpportunities: safeInteger,
    conversionsHeld: safeInteger,
    latestRating: z.number().int().nullable(),
    earliestRatingInPeriod: z.number().int().nullable(),
  })
  .strict();
export type BaselineFigures = z.infer<typeof BaselineFiguresSchema>;

export const GameBaselineViewSchema = z
  .object({
    baselineId: captureId.nullable(),
    platform: GamePlatformSchema,
    handle: z.string().min(1),
    timeControlClass: TimeControlClassSchema,
    ruleVersion: z.string().min(1),
    periodStart: z.string().min(1).nullable(),
    periodEnd: z.string().min(1).nullable(),
    gameCount: safeInteger,
    configVersion: z.string(),
    status: BaselineStatusSchema,
    figures: BaselineFiguresSchema.nullable(),
    recomputingConfigVersion: z.boolean(),
  })
  .strict();
export type GameBaselineView = z.infer<typeof GameBaselineViewSchema>;

export const GameBaselinesResponseSchema = z
  .object({
    configVersion: z.string(),
    baselines: z.array(GameBaselineViewSchema),
  })
  .strict();
export type GameBaselinesResponse = z.infer<typeof GameBaselinesResponseSchema>;

export const ImportPlatformSchema = z.enum(["CHESS_COM", "LICHESS"]);
export type ImportPlatform = z.infer<typeof ImportPlatformSchema>;

export const ImportStateSchema = z.enum([
  "QUEUED",
  "RUNNING",
  "COMPLETE",
  "FAILED",
  "CANCELLED",
]);
export type ImportState = z.infer<typeof ImportStateSchema>;

export const ImportCountsSchema = z
  .object({
    fetched: safeInteger,
    stored: safeInteger,
    duplicates: safeInteger,
    unsupported: safeInteger,
    refused: safeInteger,
  })
  .strict();
export type ImportCounts = z.infer<typeof ImportCountsSchema>;

export const StartImportRequestSchema = z
  .object({
    commandKey: captureId,
    platform: ImportPlatformSchema,
    username: z.string().min(2).max(30),
    maxGames: z.number().int().min(1).optional(),
  })
  .strict();
export type StartImportRequest = z.infer<typeof StartImportRequestSchema>;

export const StartImportResponseSchema = z
  .object({
    importId: captureId,
    state: z.literal("QUEUED"),
  })
  .strict();
export type StartImportResponse = z.infer<typeof StartImportResponseSchema>;

export const ImportProgressViewSchema = z
  .object({
    state: ImportStateSchema,
    counts: ImportCountsSchema,
    errorCode: z.string().min(1).nullable(),
  })
  .strict();
export type ImportProgressView = z.infer<typeof ImportProgressViewSchema>;

export const ActiveImportJobSchema = z
  .object({
    importId: captureId,
    platform: ImportPlatformSchema,
    username: z.string().min(1),
    state: ImportStateSchema,
    counts: ImportCountsSchema,
    errorCode: z.string().min(1).nullable(),
  })
  .strict();
export type ActiveImportJob = z.infer<typeof ActiveImportJobSchema>;

export const ActiveImportResponseSchema = z
  .object({
    activeImport: ActiveImportJobSchema.nullable(),
  })
  .strict();
export type ActiveImportResponse = z.infer<typeof ActiveImportResponseSchema>;

export const CancelImportResponseSchema = z
  .object({
    state: ImportStateSchema,
  })
  .strict();
export type CancelImportResponse = z.infer<typeof CancelImportResponseSchema>;

export const PersonalListItemSchema = z
  .object({
    exerciseVersionId: captureId,
    positionId: captureId,
    createdAt: z.string().min(1),
    attempted: z.boolean(),
  })
  .strict();
export type PersonalListItem = z.infer<typeof PersonalListItemSchema>;

export const PersonalListResponseSchema = z
  .object({
    items: z.array(PersonalListItemSchema),
  })
  .strict();
export type PersonalListResponse = z.infer<typeof PersonalListResponseSchema>;

export const GoalsListResponseSchema = z
  .object({
    goals: z.array(GoalViewSchema),
    consistency: ConsistencySummaryViewSchema,
  })
  .strict();
export type GoalsListResponse = z.infer<typeof GoalsListResponseSchema>;

export const CreateGoalRequestSchema = z
  .object({
    kind: GoalKindSchema,
    detail: z.record(z.string(), z.unknown()),
    weightingEnabled: z.boolean().optional(),
  })
  .strict();
export type CreateGoalRequest = z.infer<typeof CreateGoalRequestSchema>;

export const CreateGoalResponseSchema = z
  .object({
    goalId: captureId,
  })
  .strict();
export type CreateGoalResponse = z.infer<typeof CreateGoalResponseSchema>;

export const DeleteGoalResponseSchema = z
  .object({
    ended: z.literal(true),
  })
  .strict();
export type DeleteGoalResponse = z.infer<typeof DeleteGoalResponseSchema>;

export const WeeklyTargetRequestSchema = z
  .object({
    targetDays: z.number().int().min(1).max(7),
    timezone: z.string().min(1).max(64).optional(),
    enabled: z.boolean().optional(),
  })
  .strict();
export type WeeklyTargetRequest = z.infer<typeof WeeklyTargetRequestSchema>;

export const WeeklyTargetResponseSchema = z
  .object({
    consistency: ConsistencySummaryViewSchema,
  })
  .strict();
export type WeeklyTargetResponse = z.infer<typeof WeeklyTargetResponseSchema>;

export const ReliableChangeVerdictSchema = z.enum([
  "IMPROVED",
  "DECLINED",
  "NO_RELIABLE_CHANGE",
  "NOT_ENOUGH_DATA",
]);
export type ReliableChangeVerdict = z.infer<typeof ReliableChangeVerdictSchema>;

export const ProgressResultKindSchema = z.enum([
  "REAL_GAMES",
  "BENCHMARK_TESTS",
  "TRAINING_PRACTICE",
]);
export type ProgressResultKind = z.infer<typeof ProgressResultKindSchema>;

export const ProgressValueKindSchema = z.enum(["RATE", "RATING"]);
export type ProgressValueKind = z.infer<typeof ProgressValueKindSchema>;

export const ProgressMeasureValueSchema = z
  .object({
    value: z.number().finite().nullable(),
    intervalLow: z.number().finite().nullable(),
    intervalHigh: z.number().finite().nullable(),
    sampleSize: safeInteger,
    periodStart: z.string().min(1).nullable(),
    periodEnd: z.string().min(1).nullable(),
  })
  .strict();
export type ProgressMeasureValue = z.infer<typeof ProgressMeasureValueSchema>;

export const ProgressAreaDeltaSchema = z
  .object({
    percentagePoints: z.number().finite().nullable(),
    ratingPoints: z.number().finite().nullable(),
    relativePercent: z.number().finite().nullable(),
  })
  .strict();
export type ProgressAreaDelta = z.infer<typeof ProgressAreaDeltaSchema>;

export const RealGameProgressAreaSchema = z
  .object({
    platform: z.string().min(1),
    timeControlClass: z.string().min(1),
    area: z.string().min(1),
    valueKind: ProgressValueKindSchema,
    kindOfResult: ProgressResultKindSchema,
    configVersion: z.string(),
    recomputingConfigVersion: z.boolean(),
    verdict: ReliableChangeVerdictSchema,
    reason: z.string().min(1).nullable(),
    criteriaName: z.string().min(1),
    baselinePeriodStart: z.string().min(1).nullable(),
    baselinePeriodEnd: z.string().min(1).nullable(),
    before: ProgressMeasureValueSchema.nullable(),
    after: ProgressMeasureValueSchema.nullable(),
    change: ProgressAreaDeltaSchema.nullable(),
  })
  .strict();
export type RealGameProgressArea = z.infer<typeof RealGameProgressAreaSchema>;

export const BenchmarkProgressAreaSchema = z
  .object({
    conditions: z.record(z.string(), z.unknown()).nullable(),
    area: z.string().min(1),
    kindOfResult: ProgressResultKindSchema,
    verdict: ReliableChangeVerdictSchema,
    reason: z.string().min(1).nullable(),
    criteriaName: z.string().min(1),
    labels: z.array(z.string().min(1)),
    before: ProgressMeasureValueSchema.nullable(),
    after: ProgressMeasureValueSchema.nullable(),
    change: ProgressAreaDeltaSchema.nullable(),
  })
  .strict();
export type BenchmarkProgressArea = z.infer<typeof BenchmarkProgressAreaSchema>;

export const TrainingPracticeAreaSchema = z
  .object({
    skill: z.string().min(1),
    purpose: z.string().min(1),
    verdict: ReliableChangeVerdictSchema,
    reason: z.string().min(1),
    kindOfResult: ProgressResultKindSchema,
    practiceLabel: z.string().min(1),
    sampleSize: safeInteger,
    firstExposureSample: safeInteger,
    fullRate: z.number().finite().nullable(),
    periodStart: z.string().min(1).nullable(),
    periodEnd: z.string().min(1).nullable(),
  })
  .strict();
export type TrainingPracticeArea = z.infer<typeof TrainingPracticeAreaSchema>;

export const TrainingModeSummarySchema = z
  .object({
    mode,
    kindOfResult: ProgressResultKindSchema,
    practiceLabel: z.string().min(1),
    pendingRuns: safeInteger,
    abandonedRuns: safeInteger,
    areas: z.array(TrainingPracticeAreaSchema),
  })
  .strict();
export type TrainingModeSummary = z.infer<typeof TrainingModeSummarySchema>;

export const TimeSpentEntrySchema = z
  .object({
    skill: z.string().min(1),
    depth: z.string().min(1),
    totalMs: safeInteger,
    eventCount: safeInteger,
  })
  .strict();
export type TimeSpentEntry = z.infer<typeof TimeSpentEntrySchema>;

export const ProgressSummaryResponseSchema = z
  .object({
    projectionVersion: z.string().min(1),
    reliableChangeVersion: z.string().min(1),
    realGames: z.array(RealGameProgressAreaSchema),
    benchmarks: z.array(BenchmarkProgressAreaSchema),
    training: z.array(TrainingModeSummarySchema),
    timeSpent: z.array(TimeSpentEntrySchema),
  })
  .strict();
export type ProgressSummaryResponse = z.infer<
  typeof ProgressSummaryResponseSchema
>;

export const SkillBandRelativeSchema = z.enum([
  "STRONGER",
  "SIMILAR",
  "WEAKER",
  "NOT_ENOUGH_EVIDENCE",
]);
export type SkillBandRelative = z.infer<typeof SkillBandRelativeSchema>;

export const BoundedRateSchema = z
  .object({
    numerator: safeInteger,
    denominator: safeInteger,
    rate: z.number().finite().nullable(),
    projectionVersion: z.string().min(1),
    belowMinSample: z.boolean(),
  })
  .strict();
export type BoundedRate = z.infer<typeof BoundedRateSchema>;

export const OutcomeCountsSchema = z
  .object({
    FULL: safeInteger,
    PARTIAL: safeInteger,
    NOT_YET: safeInteger,
  })
  .strict();
export type OutcomeCounts = z.infer<typeof OutcomeCountsSchema>;

export const EvidenceRowViewSchema = z
  .object({
    skill: z.string().min(1),
    theme: z.string().min(1),
    depth: z.string().min(1),
    purpose: z.string().min(1),
    truthSourceType: z.string().min(1),
    exposure: z.string().min(1),
    difficultyBand: z.number().int(),
    projectionVersion: z.string().min(1),
    n: safeInteger,
    notAssessedN: safeInteger,
    decisionCounts: OutcomeCountsSchema,
    justificationCounts: OutcomeCountsSchema,
    lastOutcomeAt: z.string().min(1).nullable(),
  })
  .strict();
export type EvidenceRowView = z.infer<typeof EvidenceRowViewSchema>;

export const ResolutionMetricsViewSchema = z
  .object({
    drill: z.string().min(1),
    projectionVersion: z.string().min(1),
    assessedFirstAttempts: safeInteger,
    initiallyFlawed: safeInteger,
    initialSoundRate: BoundedRateSchema.nullable(),
    unassistedCorrections: safeInteger,
    correctedAtBlindCheck: safeInteger,
    assistedCorrections: safeInteger,
    closedWithoutCorrection: safeInteger,
    givenUp: safeInteger,
    abandoned: safeInteger,
    unresolved: safeInteger,
    assessmentPending: safeInteger,
    skipped: safeInteger,
  })
  .strict();
export type ResolutionMetricsView = z.infer<typeof ResolutionMetricsViewSchema>;

export const FaultFamilyMetricViewSchema = z
  .object({
    drill: z.string().min(1),
    family: z.string().min(1),
    exposure: z.string().min(1),
    difficultyBand: z.number().int(),
    projectionVersion: z.string().min(1),
    assessedN: safeInteger,
    presentN: safeInteger,
    faultRate: BoundedRateSchema.nullable(),
  })
  .strict();
export type FaultFamilyMetricView = z.infer<typeof FaultFamilyMetricViewSchema>;

export const EstimateSeriesSchema = z
  .object({
    status: z.enum(["PROVISIONAL", "READY", "NOT_ENOUGH_DATA"]),
    algorithmVersion: z.string().min(1),
    estimate: z.number().finite().nullable(),
    intervalLow: z.number().finite().nullable(),
    intervalHigh: z.number().finite().nullable(),
    assessedSample: safeInteger,
    minSample: safeInteger,
  })
  .strict();
export type EstimateSeries = z.infer<typeof EstimateSeriesSchema>;

export const SkillEvidenceBandSchema = z
  .object({
    skill: z.string().min(1),
    assessedSample: safeInteger,
    fullCount: safeInteger,
    band: SkillBandRelativeSchema,
  })
  .strict();
export type SkillEvidenceBand = z.infer<typeof SkillEvidenceBandSchema>;

export const ModeEstimateViewSchema = z
  .object({
    pendingRuns: safeInteger,
    abandonedRuns: safeInteger,
    decision: EstimateSeriesSchema,
    justification: EstimateSeriesSchema,
    perSkill: z.array(SkillEvidenceBandSchema),
  })
  .strict();
export type ModeEstimateView = z.infer<typeof ModeEstimateViewSchema>;

export const ModeProgressionViewSchema = z
  .object({
    mode,
    projectionVersion: z.string().min(1),
    pendingRuns: safeInteger,
    abandonedRuns: safeInteger,
    evidence: z.array(EvidenceRowViewSchema),
    resolutions: z.array(ResolutionMetricsViewSchema),
    faultFamilies: z.array(FaultFamilyMetricViewSchema),
    estimate: ModeEstimateViewSchema,
  })
  .strict();
export type ModeProgressionView = z.infer<typeof ModeProgressionViewSchema>;

export const DueReviewViewSchema = z
  .object({
    itemId: captureId.nullable(),
    kind: ReviewScheduleKindSchema,
    dueAt: z.string().min(1),
    intervalIndex: safeInteger,
    available: z.boolean(),
    unavailableReason: z.string().min(1).nullable(),
    settingsVersionId: captureId,
  })
  .strict();
export type DueReviewView = z.infer<typeof DueReviewViewSchema>;

export const DueReviewsGroupedSchema = z
  .object({
    retention: z.array(DueReviewViewSchema),
    transfer: z.array(DueReviewViewSchema),
    maintenance: z.array(DueReviewViewSchema),
  })
  .strict();
export type DueReviewsGrouped = z.infer<typeof DueReviewsGroupedSchema>;

export const ProgressionResponseSchema = z
  .object({
    projectionVersion: z.string().min(1),
    modes: z.array(ModeProgressionViewSchema),
    dueReviews: DueReviewsGroupedSchema,
    goals: z.array(GoalViewSchema),
    consistency: ConsistencySummaryViewSchema,
  })
  .strict();
export type ProgressionResponse = z.infer<typeof ProgressionResponseSchema>;

export const PlanTierSchema = z.enum(["FREE", "PRO"]);
export type PlanTier = z.infer<typeof PlanTierSchema>;

export const BillingPlanItemSchema = z
  .object({
    planKey: z.string().min(1),
    tier: PlanTierSchema,
    cadence: z.string().min(1),
    amountCents: safeInteger,
    currency: z.string().min(1),
  })
  .strict();
export type BillingPlanItem = z.infer<typeof BillingPlanItemSchema>;

export const BillingPlansResponseSchema = z
  .object({
    plans: z.array(BillingPlanItemSchema),
  })
  .strict();
export type BillingPlansResponse = z.infer<typeof BillingPlansResponseSchema>;

export const BillingEntitlementFeaturesSchema = z
  .object({
    dailyAuditLimit: safeInteger,
    dailyAuditsUsed: safeInteger,
    dailyImmediateLimit: safeInteger,
    dailyImportsLimit: safeInteger,
    dailyImportsUsed: safeInteger,
    maxImportGames: safeInteger,
    gameAnalysisMonthlyLimit: safeInteger,
    benchmarks: z.boolean(),
    adaptiveQueues: z.boolean(),
    playOut: z.boolean(),
    recall: z.boolean(),
  })
  .strict();
export type BillingEntitlementFeatures = z.infer<
  typeof BillingEntitlementFeaturesSchema
>;

export const BillingEntitlementSchema = z
  .object({
    tier: PlanTierSchema,
    source: z.string().min(1),
    validUntil: z.string().min(1).nullable(),
    subscriptionStatus: z.string().min(1).nullable(),
    cancelAtPeriodEnd: z.boolean(),
    currentPeriodEnd: z.string().min(1).nullable(),
    graceUntil: z.string().min(1).nullable(),
    features: BillingEntitlementFeaturesSchema,
  })
  .strict();
export type BillingEntitlement = z.infer<typeof BillingEntitlementSchema>;

export const CreateCheckoutRequestSchema = z
  .object({
    planKey: z.enum(["pro_monthly", "pro_annual"]),
    idempotencyKey: captureId,
    successUrl: z.string().min(1).max(2048).optional(),
  })
  .strict();
export type CreateCheckoutRequest = z.infer<typeof CreateCheckoutRequestSchema>;

export const CreateCheckoutResponseSchema = z
  .object({
    checkoutId: captureId,
    polarCheckoutId: z.string().min(1).nullable(),
    checkoutUrl: z.string().min(1).nullable(),
    state: z.string().min(1),
    expiresAt: z.string().min(1),
    replayed: z.boolean(),
  })
  .strict();
export type CreateCheckoutResponse = z.infer<
  typeof CreateCheckoutResponseSchema
>;

export const BillingPortalResponseSchema = z
  .object({
    portalUrl: z.string().min(1),
  })
  .strict();
export type BillingPortalResponse = z.infer<typeof BillingPortalResponseSchema>;

export const AccountExportStartResponseSchema = z
  .object({
    exportId: captureId,
    state: z.enum(["READY", "DOWNLOADED", "EXPIRED"]),
    expiresAt: z.string().min(1),
    manifest: z.record(z.string(), z.unknown()).optional(),
  })
  .strict();
export type AccountExportStartResponse = z.infer<
  typeof AccountExportStartResponseSchema
>;

export const AccountExportStatusSchema = z
  .object({
    exportId: captureId,
    state: z.enum(["READY", "DOWNLOADED", "EXPIRED"]),
    expiresAt: z.string().min(1),
    downloadedAt: z.string().min(1).optional(),
    manifest: z.record(z.string(), z.unknown()).optional(),
    archive: z.record(z.string(), z.unknown()).optional(),
  })
  .strict();
export type AccountExportStatus = z.infer<typeof AccountExportStatusSchema>;

export const EraseGuestRequestSchema = z
  .object({
    confirmation: z.string().min(1),
    guestSecret: z.string().min(1).optional(),
    parkedSecret: z.string().min(1).optional(),
  })
  .strict();
export type EraseGuestRequest = z.infer<typeof EraseGuestRequestSchema>;

export const ErasureStartResponseSchema = z
  .object({
    erasureId: captureId,
    state: z.string().min(1),
    targetPrincipals: z.array(captureId),
  })
  .strict();
export type ErasureStartResponse = z.infer<typeof ErasureStartResponseSchema>;
