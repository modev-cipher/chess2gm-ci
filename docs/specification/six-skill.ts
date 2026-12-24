import { z } from "zod";
import * as Capture from "./backend-core";
import * as Base from "./contracts";

const positiveInt = Capture.SafeInt.refine((value) => value > 0);
const digest = z.string().regex(/^[a-f0-9]{64}$/);
const fen = Base.FenSchema.max(160);
const positionKey = z.string().max(156)
  .refine((key) => fen.safeParse(`${key} 0 1`).success, "Invalid position key");
const unique = (values: readonly string[]) => new Set(values).size === values.length;
const ids = z.array(Base.Id).refine(unique, "Duplicate identifiers");
const moveLine = z.array(Base.UciSchema).min(1).max(Capture.BACKEND_LIMITS.treeDepth);

export const DrillV21Schema = z.enum([...Base.DrillSchema.options, "PLAY_OUT"]);
export const SkillSchema = z.enum(["TACTICS", "CALCULATION", "POSITIONAL", "STRATEGY", "ENDGAME", "OPENING"]);
export const ReviewPolicySchema = z.enum(["STAGED", "DEFERRED", "IMMEDIATE"]);
export const AnswerKindSchema = z.enum(["TREE", "ONE_PLY", "MOVE_AND_REPLY", "CLOSED_ANSWER", "MOVE_SEQUENCE"]);
export const TruthSourceTypeSchema = z.enum(["RUBRIC", "PREPARED_SOLUTION", "ACCEPT_SET", "KEYED_ANSWER", "TABLEBASE", "REPERTOIRE", "SOUND_MOVES", "PREPARED_LINE"]);
export const OutcomeLevelSchema = z.enum(["FULL", "PARTIAL", "NOT_YET", "NOT_ASSESSED"]);

const interaction = z.enum(["SINGLE", "PLAY_OUT"]);
const pool = z.enum(["TRAINING", "BENCHMARK"]);
const difficultyBand = z.number().int().min(1).max(5);
const option = z.object({ id: Base.Id, text: z.string().min(1) }).strict();
const options = z.array(option)
  .refine((entries) => unique(entries.map((entry) => entry.id)), "Duplicate prompt identifiers");
const closedAnswerType = z.enum(["BAND", "SQUARE", "PIECE", "PAWN_MOVE", "PLAN"]);

export const PromptSchema = z.object({
  question: z.string().min(1).max(300).nullable(),
  closedAnswer: z.object({ type: closedAnswerType, options }).strict().nullable(),
  reasons: options,
  freeTextReason: z.boolean(),
}).strict().refine(({ closedAnswer }) =>
  closedAnswer === null || (closedAnswer.type === "PLAN" ? closedAnswer.options.length > 0 : closedAnswer.options.length === 0),
  "Options belong to a plan prompt");

export const ExerciseDefinitionSchema = z.object({
  itemId: Base.Id,
  exerciseVersionId: Base.Id,
  positionId: Base.Id,
  positionKey,
  skill: SkillSchema,
  theme: Base.Id,
  depth: z.enum(["FLUENCY", "DECISION", "DEEP_ANALYSIS"]),
  truthSourceType: TruthSourceTypeSchema,
  defaultReviewPolicy: ReviewPolicySchema,
  interaction,
  answerKind: AnswerKindSchema,
  pool,
  difficultyBand,
  reviewForm: z.enum(["EXACT_POSITION", "SAME_THEME"]),
  mustKnow: z.boolean(),
  source: z.object({
    sourceId: Base.Id,
    rightsTag: z.enum(["SYNTHETIC", "USABLE", "PENDING"]),
    locator: z.string().max(512),
  }).strict(),
  drill: DrillV21Schema,
  prompt: PromptSchema,
}).strict().superRefine((exercise, context) => {
  if ((exercise.answerKind === "CLOSED_ANSWER") !== (exercise.prompt.closedAnswer !== null)) {
    context.addIssue({ code: "custom", path: ["prompt", "closedAnswer"], message: "Prompt and answer kind disagree" });
  }
  if ((exercise.interaction === "PLAY_OUT" && exercise.answerKind !== "MOVE_SEQUENCE") ||
      (exercise.drill === "PLAY_OUT" &&
        (exercise.interaction !== "PLAY_OUT" || !exercise.prompt.question?.trim()))) {
    context.addIssue({ code: "custom", path: ["drill"], message: "Play Out requires a sequence and an exercise goal" });
  }
});

export const RunContextSchema = z.object({
  purpose: z.enum(["PRACTICE", "LESSON_ATTEMPT", "REVIEW", "MASTERY_CHECK", "BENCHMARK", "CALIBRATION"]),
  effectiveReviewPolicy: ReviewPolicySchema,
  countsTowardMastery: z.boolean(),
}).strict().refine(
  (value) => !((value.purpose === "LESSON_ATTEMPT" || value.purpose === "CALIBRATION") && value.countsTowardMastery)
    && (value.purpose !== "BENCHMARK" || value.effectiveReviewPolicy === "DEFERRED"),
  "Purpose conflicts with review policy or mastery",
);

export const ClosedAnswerSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("BAND"), band: z.enum(["WHITE_BETTER", "EQUAL", "BLACK_BETTER"]) }).strict(),
  z.object({ type: z.literal("SQUARE"), square: Base.SquareSchema }).strict(),
  z.object({ type: z.literal("PIECE"), square: Base.SquareSchema }).strict(),
  z.object({ type: z.literal("PAWN_MOVE"), move: Base.UciSchema }).strict(),
  z.object({ type: z.literal("PLAN"), optionId: Base.Id }).strict(),
]);

const moveMark = z.enum(["KEPT", "CHANGED"]);
const marks = z.array(z.object({
  nodeId: Base.Id,
  by: z.enum(["PLAYER", "OPPONENT"]),
  mark: moveMark.nullable(),
}).strict()).max(Capture.BACKEND_LIMITS.treeDepth);

export const SnapshotResponseSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("TREE") }).strict(),
  z.object({ kind: z.literal("CLOSED_ANSWER"), answer: ClosedAnswerSchema }).strict(),
  z.object({ kind: z.literal("MOVE_SEQUENCE"), marks }).strict(),
]);

export const SnapshotV21Schema = Capture.VariationTreeV2Schema.innerType().extend({
  schemaVersion: z.literal("2.1.0"),
  drill: DrillV21Schema,
  response: SnapshotResponseSchema,
  reasonChoiceId: Base.Id.nullable().optional(),
  freeTextReason: z.string().max(500).nullable().optional(),
}).strict().superRefine((snapshot, context) => {
  const { response, reasonChoiceId, freeTextReason, schemaVersion, ...capture } = snapshot;
  const moves = Object.values(capture.nodes).filter((node) => node.ply > 0);
  const stored = Capture.VariationTreeV2Schema.safeParse({
    ...capture,
    schemaVersion: "2.0.0",
    lifecycle: response.kind !== "TREE" && moves.length === 0 ? "DRAFT" : capture.lifecycle,
    drill: snapshot.drill === "PLAY_OUT" || response.kind === "CLOSED_ANSWER" ? "MIXED" : snapshot.drill,
  });
  if (!stored.success) {
    for (const issue of stored.error.issues) context.addIssue(issue);
  }
  const issue = (message: string) => context.addIssue({ code: "custom", path: ["response"], message });
  if (snapshot.mode === "STRICT_OTB" && snapshot.drill === "ASSISTED_EVAL_BAR") {
    issue("Evaluation-bar practice requires an explicitly assisted run");
  }
  if (snapshot.drill === "PLAY_OUT" && response.kind !== "MOVE_SEQUENCE") {
    issue("Play Out stores a move sequence");
  }
  if (response.kind === "CLOSED_ANSWER" &&
      (Object.keys(snapshot.nodes).length !== 1 || snapshot.candidateIds.length !== 0 ||
       snapshot.committedNodeId !== null || snapshot.question !== null)) {
    issue("A closed answer keeps only its root");
  }
  if (response.kind === "MOVE_SEQUENCE") {
    if (Object.values(snapshot.nodes).some((node) => node.children.length > 1 || !node.strictlyLegal) ||
        snapshot.question !== null || response.marks.length !== moves.length ||
        !unique(response.marks.map((entry) => entry.nodeId))) {
      issue("A move sequence is one legal line with one mark per move");
    }
    for (const entry of response.marks) {
      const node = snapshot.nodes[entry.nodeId];
      if (!node || node.ply === 0 || (node.ply % 2 === 1) !== (entry.by === "PLAYER") ||
          (entry.by === "OPPONENT" && entry.mark !== null)) {
        issue("A sequence mark must name the recorded move and side");
      }
    }
  }
});

export const SnapshotSchema = z.union([Capture.VariationTreeV2Schema, SnapshotV21Schema]);

const faultFamilies = z.array(z.object({
  family: Base.Id,
  status: z.enum(["PRESENT", "ABSENT", "NOT_ASSESSED"]),
}).strict()).refine((values) => unique(values.map((value) => value.family)), "Duplicate fault families");

export const OutcomeRecordSchema = z.object({
  submissionId: Base.Id,
  decision: OutcomeLevelSchema,
  justification: OutcomeLevelSchema.nullable(),
  truthSourceType: TruthSourceTypeSchema,
  runContext: RunContextSchema,
  exerciseVersionId: Base.Id.nullable(),
  settingsVersionId: Base.Id,
  evaluatorManifestSha256: digest,
  faultFamilies,
}).strict().refine(
  ({ decision, faultFamilies }) => decision !== "NOT_ASSESSED" ||
    faultFamilies.every(({ status }) => status === "NOT_ASSESSED"),
  "Unassessed decisions cannot certify fault-family results",
);

const resolutionV2 = Capture.ResolutionV2Schema.innerType();
const resolutionOutcome = z.enum([
  ...resolutionV2.shape.outcome.options,
  "CLOSED_WITHOUT_CORRECTION", "CLOSED_NOT_ASSESSED", "ABANDONED",
]);

export const ResolutionV21Schema = resolutionV2.extend({
  outcome: resolutionOutcome,
  verification: z.discriminatedUnion("kind", [
    ...resolutionV2.shape.verification.options,
    z.object({ kind: z.literal("REVIEW_POLICY"), auditId: Base.Id.nullable() }).strict(),
    z.object({ kind: z.literal("EXPIRY") }).strict(),
  ]),
}).strict().superRefine((record, context) => {
  let valid: boolean;
  switch (record.outcome) {
    case "CLOSED_WITHOUT_CORRECTION":
      valid = record.verification.kind === "REVIEW_POLICY" && record.verification.auditId !== null &&
        record.initialSubmissionId !== null && record.finalSubmissionId !== null &&
        record.initialAuditId !== null && record.assistanceEventIds.length === 0;
      break;
    case "CLOSED_NOT_ASSESSED":
      valid = record.verification.kind === "REVIEW_POLICY" &&
        record.initialSubmissionId !== null && record.finalSubmissionId !== null &&
        record.assistanceEventIds.length === 0;
      break;
    case "ABANDONED":
      valid = record.verification.kind === "EXPIRY" &&
        record.initialSubmissionId !== null && record.finalSubmissionId !== null;
      break;
    default:
      valid = Capture.ResolutionV2Schema.safeParse(record).success;
  }
  if (!valid) context.addIssue({ code: "custom", message: "Resolution lacks the evidence for its outcome" });
});

const verification = z.object({
  verificationId: Base.Id,
  manifestSha256: digest,
  depth: positiveInt.nullable(),
  marginCp: Capture.SafeInt.nullable(),
  readings: z.array(z.object({
    sourceId: Base.Id,
    result: z.enum(["AGREED", "DISAGREED", "UNAVAILABLE"]),
  }).strict()),
}).strict();
const acceptedMoves = z.array(z.object({
  move: Base.UciSchema,
  level: z.enum(["FULL", "PARTIAL"]),
  reasonId: Base.Id.nullable(),
}).strict()).min(1).refine((entries) => unique(entries.map((entry) => entry.move)), "Duplicate accepted moves");
const soundMoves = z.array(z.object({
  move: Base.UciSchema,
  level: z.enum(["FULL", "PARTIAL"]),
}).strict()).min(3).max(64)
  .refine((entries) => unique(entries.map((entry) => entry.move)), "Duplicate sound moves")
  .refine((entries) => entries.filter((entry) => entry.level === "FULL").length >= 3, "Need at least three full moves");
const preparedLineSteps = z.array(z.object({
  accepted: z.array(Base.UciSchema).min(1).max(4).refine(unique, "Duplicate accepted moves"),
  tempting: z.array(Base.UciSchema).max(3).refine(unique, "Duplicate tempting moves"),
  reply: Base.UciSchema.nullable(),
}).strict()).min(1).max(8).superRefine((steps, context) => {
  steps.forEach((step, index) => {
    const isLast = index === steps.length - 1;
    if (step.tempting.some((move) => step.accepted.includes(move))) {
      context.addIssue({ code: "custom", path: [index, "tempting"], message: "Tempting moves must be disjoint from accepted" });
    }
    if (isLast ? step.reply !== null : (step.accepted.length !== 1 || step.reply === null)) {
      context.addIssue({ code: "custom", path: [index], message: "Invalid prepared line step" });
    }
  });
});
const keyedMoves = z.array(Base.UciSchema).min(1).refine(unique, "Duplicate accepted moves");
const keyFields = { verification, explanation: z.string() };

export const TruthSourceDocumentSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("RUBRIC"), rubric: Capture.RubricV2Schema, ...keyFields }).strict(),
  z.object({ kind: z.literal("PREPARED_SOLUTION"), move: Base.UciSchema, keyReply: Base.UciSchema.nullable(), ...keyFields }).strict(),
  z.object({ kind: z.literal("ACCEPT_SET"), members: acceptedMoves, ...keyFields }).strict(),
  z.object({ kind: z.literal("SOUND_MOVES"), members: soundMoves, ...keyFields }).strict(),
  z.object({ kind: z.literal("PREPARED_LINE"), steps: preparedLineSteps, ...keyFields }).strict(),
  z.object({ kind: z.literal("KEYED_ANSWER"), answer: ClosedAnswerSchema, ...keyFields }).strict(),
  z.object({ kind: z.literal("TABLEBASE"), moves: keyedMoves, tableManifestSha256: digest, ...keyFields }).strict(),
  z.object({ kind: z.literal("REPERTOIRE"), move: Base.UciSchema, repertoireVersionId: Base.Id, ...keyFields }).strict(),
]);

export const RunStartViewSchema = z.object({
  runId: Base.Id,
  mode: Base.ModeSchema,
  drill: DrillV21Schema,
  position: z.object({ positionId: Base.Id, rootFen: fen, history: Capture.HistoryV2Schema }).strict(),
  runContext: RunContextSchema,
  exercise: z.object({ interaction, answerKind: AnswerKindSchema, prompt: PromptSchema.nullable() }).strict().nullable(),
}).strict();

export const ImmediateReviewViewSchema = z.object({
  stage: z.literal("IMMEDIATE_REVIEW"),
  runId: Base.Id,
  mode: Base.ModeSchema,
  decision: OutcomeLevelSchema,
  justification: OutcomeLevelSchema.nullable(),
  acceptedMoves: z.array(Base.UciSchema).refine(unique),
  correctAnswer: ClosedAnswerSchema.nullable(),
  keyReply: Base.UciSchema.nullable(),
  explanation: z.string(),
  resolutionOutcome,
}).strict();

export const PlayOutMoveRequestSchema = z.object({ ply: positiveInt, uci: Base.UciSchema }).strict();
export const PlayOutAssessmentReplySchema = z.object({
  ply: positiveInt,
  fen,
  reply: Base.UciSchema.nullable(),
  ended: z.boolean(),
}).strict();
export const PlayOutPracticeReplySchema = PlayOutAssessmentReplySchema.extend({
  mark: moveMark.nullable(),
});

const illustratedLine = z.object({ rootFen: fen, moves: moveLine }).strict();
export const LessonSchema = z.object({
  lessonId: Base.Id,
  theme: Base.Id,
  text: z.string().min(1),
  worked: illustratedLine,
  contrasting: illustratedLine,
  itemIds: ids.refine((entries) => entries.length > 0),
}).strict();

export const BenchmarkFormSchema = z.object({
  formId: Base.Id,
  exerciseVersionIds: ids.refine((entries) => entries.length > 0),
  conditions: z.object({ mode: Base.ModeSchema, durationMs: positiveInt.nullable() }).strict(),
}).strict();
export const DeferredSessionSchema = z.object({
  sessionId: Base.Id,
  kind: z.enum(["TIMED_BLOCK", "BENCHMARK"]),
  startedAtMs: Capture.SafeInt,
  closedAtMs: Capture.SafeInt.nullable(),
  abandoned: z.boolean(),
}).strict().refine((session) => session.closedAtMs === null ?
  !session.abandoned : session.closedAtMs >= session.startedAtMs,
  "Invalid deferred session closure");

export const ExerciseAttemptSchema = z.object({
  id: Base.Id,
  exercise: ExerciseDefinitionSchema,
  runContext: RunContextSchema,
  snapshot: SnapshotV21Schema,
  outcome: OutcomeRecordSchema,
  truth: TruthSourceDocumentSchema,
}).strict().superRefine(({ exercise, runContext, snapshot, outcome, truth }, context) => {
  const issue = (path: string[], message: string) => context.addIssue({ code: "custom", path, message });
  if (exercise.positionId !== snapshot.positionId || exercise.drill !== snapshot.drill ||
      exercise.positionKey.split(" ").slice(0, 2).join(" ") !==
        snapshot.rootFen.split(" ").slice(0, 2).join(" ") ||
      snapshot.lifecycle !== "SUBMITTED" || exercise.exerciseVersionId !== outcome.exerciseVersionId ||
      exercise.truthSourceType !== outcome.truthSourceType || exercise.truthSourceType !== truth.kind ||
      (exercise.pool === "BENCHMARK") !== (runContext.purpose === "BENCHMARK") ||
      runContext.purpose !== outcome.runContext.purpose ||
      runContext.effectiveReviewPolicy !== outcome.runContext.effectiveReviewPolicy ||
      runContext.countsTowardMastery !== outcome.runContext.countsTowardMastery) {
    issue(["outcome"], "Exercise, snapshot and outcome bindings disagree");
  }
  const moves = Object.values(snapshot.nodes).filter((node) => node.ply > 0);
  if (exercise.answerKind === "CLOSED_ANSWER") {
    const prompt = exercise.prompt.closedAnswer;
    if (snapshot.response.kind !== "CLOSED_ANSWER" || prompt?.type !== snapshot.response.answer.type) {
      issue(["snapshot", "response"], "Closed answer does not match the prompt control");
    } else if (snapshot.response.answer.type === "PLAN") {
      const optionId = snapshot.response.answer.optionId;
      if (!prompt.options.some((entry) => entry.id === optionId)) {
        issue(["snapshot", "response"], "Plan option is absent from the prompt");
      }
    }
    if (truth.kind === "KEYED_ANSWER" && truth.answer.type !== prompt?.type) {
      issue(["truth"], "Keyed answer does not match the prompt control");
    } else if (truth.kind === "KEYED_ANSWER" && truth.answer.type === "PLAN") {
      const optionId = truth.answer.optionId;
      if (!prompt?.options.some((entry) => entry.id === optionId)) {
        issue(["truth"], "Keyed option is absent from the prompt");
      }
    }
  } else if (exercise.answerKind === "MOVE_SEQUENCE") {
    if (snapshot.response.kind !== "MOVE_SEQUENCE") issue(["snapshot", "response"], "A sequence is required");
  } else if (snapshot.response.kind !== "TREE" ||
      (exercise.answerKind === "ONE_PLY" && moves.length !== 1) ||
      (exercise.answerKind === "MOVE_AND_REPLY" &&
        (moves.length < 1 || moves.length > 2 || snapshot.candidateIds.length !== 1))) {
    issue(["snapshot", "response"], "Tree does not fit the answer kind");
  }
  if (truth.kind === "PREPARED_SOLUTION" && truth.keyReply !== null && exercise.answerKind !== "MOVE_AND_REPLY") {
    issue(["truth"], "A keyed reply requires the move-and-reply answer kind");
  }
  if (exercise.answerKind === "MOVE_AND_REPLY" && truth.kind === "PREPARED_SOLUTION" &&
      truth.keyReply !== null && moves.length === 1 &&
      outcome.justification !== "NOT_YET" && outcome.justification !== "NOT_ASSESSED") {
    issue(["outcome", "justification"], "A key reply is needed to assess justification");
  }
  if (snapshot.reasonChoiceId != null && !exercise.prompt.reasons.some(({ id }) => id === snapshot.reasonChoiceId)) {
    issue(["snapshot", "reasonChoiceId"], "Reason is absent from the prompt");
  }
  if (truth.kind === "ACCEPT_SET" && truth.members.some(({ reasonId }) =>
    reasonId !== null && !exercise.prompt.reasons.some(({ id }) => id === reasonId))) {
    issue(["truth"], "Keyed reason is absent from the prompt");
  }
  if (snapshot.freeTextReason != null && !exercise.prompt.freeTextReason) {
    issue(["snapshot", "freeTextReason"], "The exercise did not offer free text");
  }
});
