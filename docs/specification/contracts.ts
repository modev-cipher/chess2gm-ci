/** Executable boundary specification, not an application implementation. */
import { z } from 'zod';

export const Id = z.string().min(1).max(128);
export const ModeSchema = z.enum(['GUIDED', 'STANDARD', 'STRICT_OTB']);
export type Mode = z.infer<typeof ModeSchema>;
export const SquareSchema = z.string().regex(/^[a-h][1-8]$/);
export const UciSchema = z.string().regex(/^[a-h][1-8][a-h][1-8][qrbn]?$/);
// Syntactic transport validation only. A chess adapter must replay/validate semantics.
export const FenSchema = z.string().regex(/^(?:[prnbqkPRNBQK1-8]+\/){7}[prnbqkPRNBQK1-8]+ [wb] (?:-|[KQkq]+) (?:-|[a-h][36]) \d+ [1-9]\d*$/);
export const FaultSchema = z.enum([
  'NONE_SOUND', 'AUTHORED_DECISION_NOT_MET', 'AUTHORED_REQUIRED_SLOT_UNMET',
  'RETAINED_IMAGE_FAULT', 'GHOST_VACATED_SQUARE_CONFLICT',
  'GHOST_OCCUPIED_SQUARE_CONFLICT', 'PHANTOM_PIN_FAULT', 'UNPINNED_DEFENDER_ERROR',
  'VACATED_FLIGHT_SQUARE_ERROR', 'ILLEGAL_IMAGINED_MOVE', 'PREMATURE_QUIESCENCE_STOP',
  'ODD_PLY_OWN_MOVE_TERMINATION', 'OPTIMISTIC_STOPPING_SHORT', 'PESSIMISTIC_FEAR_PRUNING',
  'POST_PROMOTION_HORIZON_STOP', 'CANDIDATE_OMISSION_BLUNDER', 'IMPULSIVE_OBVIOUS_BLUNDER',
  'EINSTELLUNG_FIXATION_TRAP', 'HOPE_CHESS_TRAP_ATTEMPT', 'PASSIVE_RETREAT_BIAS',
  'CIRCULAR_BRANCH_THRASHING', 'GHOST_CHASING_SELF_SABOTAGE', 'MISSED_OPPONENT_INTERMEZZO',
  'MOVE_ORDER_INVERSION_FAULT', 'MISSED_RETROACTIVE_ROOT_INVERSION',
  'MISSED_OPPONENT_DEFENSIVE_RESOURCE', 'TABOO_SQUARE_FILTERING_ERROR',
  'IRREVERSIBLE_PAWN_IMPULSE_FAULT', 'PREMATURE_TENSION_RELEASE', 'WORST_PIECE_NEGLECT',
  'BAD_BISHOP_BAILOUT_OR_SELF_LOCK', 'IMPATIENT_CASH_IN_COUNTERPLAY_FAULT',
  'CRITICAL_MOMENT_INITIATIVE_DECAY', 'INVERTED_BLURRY_HORIZON_HIERARCHY',
  'CORRECT_CALCULATION_FAULTY_LEAF_EVAL', 'ENDGAME_TEMPO_OR_BAHR_MISCOUNT',
  'ENDGAME_OPPOSITION_OR_TRIANGULATION_FAULT', 'ENDGAME_PREMATURE_RESERVE_TEMPO_BURN',
  'ENDGAME_OCB_BLOCKADE_COLOR_BLUNDER', 'ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP',
]);
export const DrillSchema = z.enum([
  'MIXED', 'NEXT_MOVE', 'FIND_THE_WIN', 'QUESTION', 'RESOURCE_HUNT', 'CLEAN_CONVERSION',
  'CHECKPOINT_369', 'TIMED_MIXED_BLOCK', 'ASSISTED_EVAL_BAR',
]);
export const AssistancePolicy = {
  GUIDED: { validateLegality: true, destinationAuto: true, legalMenu: true, verifyCheckpoint: true, preCommitReminder: true, visualAssistance: "LEARNING_AIDS" },
  STANDARD: { validateLegality: true, destinationAuto: true, legalMenu: true, verifyCheckpoint: false, preCommitReminder: true, visualAssistance: "TRANSIENT_TRACE" },
  STRICT_OTB: { validateLegality: false, destinationAuto: false, legalMenu: false, verifyCheckpoint: false, preCommitReminder: false, visualAssistance: "REGISTRATION_ONLY" },
} as const;

export const CheckpointSchema = z.object({
  checkpointId: Id, runId: Id, nodeId: Id, mode: ModeSchema,
  declaredAtMs: z.number().int().nonnegative(),
  movedPieces: z.array(z.object({from:SquareSchema,to:SquareSchema}).strict()),
  removedSquares: z.array(SquareSchema), pawnFilesChanged: z.array(z.string().regex(/^[a-h]$/)),
  phase: z.enum(['ANALYSIS','REVIEW']), assessed: z.boolean(),
  passed: z.boolean().nullable(), verificationVisibleToLearner: z.boolean(),
}).strict().superRefine((v,c)=>{
  if ((!v.assessed && v.passed!==null) ||
      (v.verificationVisibleToLearner && !v.assessed) ||
      (v.phase==='ANALYSIS' && v.mode!=='GUIDED' && v.verificationVisibleToLearner))
    c.addIssue({code:'custom',message:'Checkpoint verification violates mode/disclosure policy'});
});

export const MoveIntentSchema = z.object({
  mode: ModeSchema,
  style: z.enum(['ORIGIN_DESTINATION', 'DESTINATION_ONLY']),
  origin: SquareSchema.nullable(), destination: SquareSchema,
  promotion: z.enum(['q', 'r', 'b', 'n']).nullable(),
}).strict().superRefine((v, c) => {
  if ((v.style === 'ORIGIN_DESTINATION' && v.origin === null) ||
      (v.mode === 'STRICT_OTB' && (v.style !== 'ORIGIN_DESTINATION' || v.origin === null))) {
    c.addIssue({ code: 'custom', message: 'Explicit origin/destination required for this input policy' });
  }
});

export const NodeSchema = z.object({
  nodeId: Id, parentId: Id.nullable(), ply: z.number().int().min(0).max(256), mode: ModeSchema,
  move: UciSchema.nullable(), declaredEval: z.enum(['+-', '+/-', '=', '-/+', '-+', 'UNCLEAR']).nullable(),
  strictlyLegal: z.boolean(), strictFen: FenSchema.nullable(), firstCorruptionPly: z.number().int().min(1).nullable(),
  corruption: z.enum(['GHOST_ORIGIN', 'PIN_BREACH', 'BLOCKED_RAY', 'UNRESOLVED_CHECK', 'ILLEGAL_GEOMETRY', 'INHERITED']).nullable(),
  children: z.array(Id), enteredAtMs: z.number().int().nonnegative(),
  input: z.enum(['ROOT', 'DRAG', 'ORIGIN_TARGET_TAP', 'DESTINATION_TAP', 'VOICE']),
}).strict().superRefine((v, c) => {
  if (v.ply === 0 && (v.parentId !== null || v.move !== null || !v.strictlyLegal || v.strictFen === null || v.firstCorruptionPly !== null || v.corruption !== null || v.input !== 'ROOT'))
    c.addIssue({ code: 'custom', message: 'Invalid root invariants' });
  if (v.ply > 0 && (v.parentId === null || v.move === null || v.input === 'ROOT'))
    c.addIssue({ code: 'custom', message: 'Non-root requires parent and raw move' });
  if (v.strictlyLegal && (v.strictFen === null || v.firstCorruptionPly !== null || v.corruption !== null))
    c.addIssue({ code: 'custom', message: 'Legal node requires FEN and no corruption' });
  if (!v.strictlyLegal && (v.mode !== 'STRICT_OTB' || v.strictFen !== null || v.firstCorruptionPly === null || v.corruption === null || v.firstCorruptionPly > v.ply))
    c.addIssue({ code: 'custom', message: 'Invalid relaxed-state evidence' });
  if (v.mode === 'STRICT_OTB' && v.input === 'DESTINATION_TAP')
    c.addIssue({ code: 'custom', message: 'Strict forbids destination-only input' });
});

const TreeBase = z.object({
  schemaVersion: z.literal('1.0.0'), treeId: Id, runId: Id, positionId: Id, mode: ModeSchema,
  lifecycle: z.enum(['DRAFT', 'SUBMITTED']), rootFen: FenSchema, drill: DrillSchema,
  priorFens: z.array(FenSchema).max(8), nodes: z.record(Id, NodeSchema),
  candidateIds: z.array(Id), committedNodeId: Id.nullable(),
  question: z.object({ option: z.enum(['YES', 'NO', 'A', 'B']), justificationNodeId: Id }).strict().nullable(),
  elapsedMs: z.number().int().nonnegative(),
}).strict();
function validateTree(v: z.infer<typeof TreeBase>, c: z.RefinementCtx) {
  const issue = (message: string) => c.addIssue({ code: 'custom', message });
  const root = v.nodes.root;
  if (!root || root.ply !== 0 || root.strictFen !== v.rootFen) issue('Root missing or inconsistent');
  for (const [id, n] of Object.entries(v.nodes)) {
    if (n.nodeId !== id || n.mode !== v.mode) issue('Node identity/mode mismatch');
    if (new Set(n.children).size !== n.children.length) issue('Duplicate child');
    if (id !== 'root') {
      const p = n.parentId === null ? undefined : v.nodes[n.parentId];
      if (!p || p.ply + 1 !== n.ply || !p.children.includes(id)) issue('Invalid parent/depth/backlink');
      if (p && !p.strictlyLegal && (n.strictlyLegal || n.firstCorruptionPly !== p.firstCorruptionPly)) issue('Corruption must propagate');
    } else if (n.parentId !== null) issue('Root cannot have a parent');
    for (const childId of n.children) {
      if (!v.nodes[childId] || v.nodes[childId]?.parentId !== id) issue('Dangling child or wrong parent');
    }
  }
  if (new Set(v.candidateIds).size !== v.candidateIds.length) issue('Duplicate candidates');
  if (root && (root.children.length !== v.candidateIds.length || root.children.some(x => !v.candidateIds.includes(x)))) issue('Root children and candidates differ');
  for (const id of v.candidateIds) if (v.nodes[id]?.parentId !== 'root' || v.nodes[id]?.ply !== 1) issue('Invalid root candidate');
  if (v.committedNodeId !== null && !v.candidateIds.includes(v.committedNodeId)) issue('Committed move is not a root candidate');
  if (v.lifecycle === 'SUBMITTED' && (!v.candidateIds.length || v.committedNodeId === null)) issue('Submission requires candidate and commitment');
  if (v.lifecycle === 'SUBMITTED' && v.drill === 'QUESTION' && (!v.question || !v.nodes[v.question.justificationNodeId])) issue('Question requires existing justification node');
  // Depth increases along every edge; together with parent validation this excludes cycles/disconnected roots.
}
export const VariationTreeSchema = TreeBase.superRefine(validateTree);
export const SubmittedVariationTreeDAGSchema = TreeBase.extend({ lifecycle: z.literal('SUBMITTED') }).superRefine(validateTree);
export type VariationTree = z.infer<typeof VariationTreeSchema>;

export const SubmissionSchema = z.object({
  schemaVersion: z.literal('1.0.0'), submissionId: Id, runId: Id, mode: ModeSchema,
  attemptIndex: z.number().int().min(1), initialSubmissionId: Id, previousSubmissionId: Id.nullable(),
  idempotencyKey: Id, snapshotSha256: z.string().regex(/^[a-f0-9]{64}$/),
  submittedAtMs: z.number().int().nonnegative(), tree: SubmittedVariationTreeDAGSchema,
}).strict().superRefine((v, c) => {
  if (v.tree.runId !== v.runId || v.tree.mode !== v.mode ||
      (v.attemptIndex === 1 && (v.initialSubmissionId !== v.submissionId || v.previousSubmissionId !== null)) ||
      (v.attemptIndex > 1 && (v.previousSubmissionId === null || v.initialSubmissionId === v.submissionId)))
    c.addIssue({ code: 'custom', message: 'Invalid submission identity/attempt chain' });
});

export const GradeSchema = z.object({
  rubricId: Id, rubricVersion: Id, maxBasePoints: z.number().positive(), basePoints: z.number().nonnegative(),
  bonusPoints: z.number().nonnegative(), coveredBranches: z.number().int().nonnegative(), totalBranches: z.number().int().nonnegative(),
}).strict().superRefine((v, c) => {
  if (v.basePoints > v.maxBasePoints || v.coveredBranches > v.totalBranches)
    c.addIssue({ code: 'custom', message: 'Rubric bounds exceeded' });
});
export const ScoreSchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('CP'), cp: z.number().int(), perspective: z.enum(['WHITE', 'ROOT_SIDE']) }).strict(),
  z.object({ kind: z.literal('MATE'), distancePlies: z.number().int().nonnegative(), winningColor: z.enum(['w', 'b']) }).strict(),
]);
export const RuleEvidenceSchema = z.object({
  ruleId: Id, ruleVersion: Id, status: z.enum(['OBSERVED', 'NOT_OBSERVED', 'NOT_ASSESSED']),
  evidenceNodeIds: z.array(Id), limitation: z.string().nullable(),
}).strict();
export const AuditSchema = z.object({
  auditId: Id, submissionId: Id, inputSha256: z.string().regex(/^[a-f0-9]{64}$/), mode: ModeSchema,
  evaluatorVersion: Id, status: z.enum(['COMPLETE', 'PARTIAL', 'FAILED']),
  primaryFault: FaultSchema.nullable(), breakdownNodeId: Id.nullable(),
  rules: z.array(RuleEvidenceSchema), grade: GradeSchema.nullable(),
  objectiveScore: ScoreSchema.nullable(), humanPolicy: z.array(z.object({ move: UciSchema, probability: z.number().min(0).max(1) }).strict()).nullable(),
}).strict().superRefine((v, c) => {
  if ((v.status !== 'COMPLETE' && (v.grade !== null || v.primaryFault !== null)) || (v.status === 'COMPLETE' && v.primaryFault === null))
    c.addIssue({ code: 'custom', message: 'Incomplete analysis cannot claim a final grade/fault assessment' });
});

export const AssistanceEventSchema = z.object({
  eventId: Id, runId: Id, submissionId: Id, mode: ModeSchema,
  tier: z.enum(['PINPOINT', 'GEOMETRIC_HINT', 'EVAL_BAR', 'SOLUTION']), deliveredAtMs: z.number().int().nonnegative(),
}).strict();
export const ResolutionSchema = z.object({
  runId: Id, mode: ModeSchema, initialSubmissionId: Id, finalSubmissionId: Id,
  initialAuditId: Id, finalAuditId: Id,
  outcome: z.enum(['INITIAL_SUCCESS', 'UNASSISTED_CORRECTION', 'ASSISTED_CORRECTION', 'GIVEN_UP']),
  resolvedAtMs: z.number().int().nonnegative(), assistanceEventIds: z.array(Id),
}).strict().superRefine((v, c) => {
  if ((v.outcome === 'INITIAL_SUCCESS' && (v.initialSubmissionId !== v.finalSubmissionId || v.assistanceEventIds.length)) ||
      (v.outcome === 'UNASSISTED_CORRECTION' && (v.initialSubmissionId === v.finalSubmissionId || v.assistanceEventIds.length)) ||
      (v.outcome === 'ASSISTED_CORRECTION' && v.assistanceEventIds.length === 0))
    c.addIssue({ code: 'custom', message: 'Resolution outcome conflicts with assistance/attempt evidence' });
});
export const RunEvidenceSchema = z.object({
  runId: Id, mode: ModeSchema, submissions: z.array(SubmissionSchema).min(1), audits: z.array(AuditSchema).min(1),
  assistance: z.array(AssistanceEventSchema), resolution: ResolutionSchema.nullable(),
}).strict().superRefine((v, c) => {
  const fail = (message: string) => c.addIssue({ code: 'custom', message });
  const first = v.submissions[0];
  const ids = new Set(v.submissions.map(s => s.submissionId));
  if (ids.size !== v.submissions.length) fail('Duplicate submissions');
  v.submissions.forEach((s, i) => {
    if (s.runId !== v.runId || s.mode !== v.mode || s.attemptIndex !== i+1 || s.initialSubmissionId !== first?.submissionId || s.previousSubmissionId !== (i ? v.submissions[i-1]?.submissionId : null)) fail('Broken submission chain');
  });
  for (const a of v.audits) {
    const s = v.submissions.find(s => s.submissionId === a.submissionId);
    if (!s || s.mode !== a.mode || s.snapshotSha256 !== a.inputSha256) fail('Audit does not match submission');
  }
  for (const h of v.assistance) if (h.runId !== v.runId || h.mode !== v.mode || !ids.has(h.submissionId)) fail('Assistance belongs to another run');
  if (v.resolution) {
    const r=v.resolution;
    if (r.runId !== v.runId || r.mode !== v.mode || r.initialSubmissionId !== first?.submissionId || !ids.has(r.finalSubmissionId)) fail('Resolution identity mismatch');
    const delivered = v.assistance.filter(h => h.deliveredAtMs <= r.resolvedAtMs);
    if (delivered.length !== r.assistanceEventIds.length || delivered.some(h => !r.assistanceEventIds.includes(h.eventId))) fail('Resolution must retain all delivered assistance');
    if (v.assistance.some(h => h.deliveredAtMs > r.resolvedAtMs)) fail('Help delivered after final resolution');
    const firstAudit=v.audits.find(a => a.auditId===r.initialAuditId && a.submissionId===r.initialSubmissionId);
    const finalAudit=v.audits.find(a => a.auditId===r.finalAuditId && a.submissionId===r.finalSubmissionId);
    if (!firstAudit || !finalAudit) fail('Resolution must reference exact retained audit versions');
    if (r.outcome !== 'GIVEN_UP' && (!finalAudit || finalAudit.status!=='COMPLETE' || finalAudit.primaryFault !== 'NONE_SOUND')) fail('Success requires a completed sound final audit');
    if (r.outcome==='INITIAL_SUCCESS' && firstAudit?.primaryFault!=='NONE_SOUND') fail('Initial success requires a sound first audit');
    if ((r.outcome==='UNASSISTED_CORRECTION' || r.outcome==='ASSISTED_CORRECTION') &&
        (!firstAudit || firstAudit.status!=='COMPLETE' || firstAudit.primaryFault===null || firstAudit.primaryFault==='NONE_SOUND')) fail('Correction requires an initially flawed audit');
  }
});

export const SelfCheckViewSchema = z.object({
  stage: z.literal('SELF_CHECK'), runId: Id, mode: ModeSchema, attemptIndex: z.number().int().positive(),
  prompt: z.enum(['RECHECK_YOUR_ANALYSIS', 'TRY_AGAIN_OR_REQUEST_HELP']),
  actions: z.array(z.enum(['EDIT', 'RETRY', 'REQUEST_HELP', 'LEAVE', 'GIVE_UP'])),
}).strict();
export const PinpointViewSchema = z.object({
  stage: z.literal('PINPOINT'), runId: Id, mode: ModeSchema, breakdownNodeId: Id,
  currentFen: FenSchema, question: z.string().min(1).max(280), highlightSquares: z.array(SquareSchema).max(2),
}).strict();
export const ReceiptViewSchema = z.object({
  stage: z.literal('RECEIPT'), runId: Id, mode: ModeSchema, resolution: ResolutionSchema,
  initialAudit: AuditSchema, finalAudit: AuditSchema, summary: z.string(),
}).strict().superRefine((v,c)=>{
  if (v.runId!==v.resolution.runId || v.mode!==v.resolution.mode || v.initialAudit.submissionId!==v.resolution.initialSubmissionId || v.finalAudit.submissionId!==v.resolution.finalSubmissionId || v.initialAudit.auditId!==v.resolution.initialAuditId || v.finalAudit.auditId!==v.resolution.finalAuditId)
    c.addIssue({code:'custom',message:'Receipt evidence mismatch'});
});
// The controller must authorize the transition from durable resolution/help records.
export const LearnerReviewViewSchema = z.union([SelfCheckViewSchema, PinpointViewSchema, ReceiptViewSchema]);
export const SocraticFormatRequestSchema = z.object({
  persona: z.enum(['SURGICAL', 'DIRECT', 'STRUCTURAL', 'DEFENSIVE']),
  fault: FaultSchema, verifiedFacts: z.array(z.object({ factId: Id, text: z.string().max(500) }).strict()).max(20),
  forbiddenMoveTokens: z.array(z.string().min(1)).max(100),
}).strict();
export const SocraticFormatResponseSchema = z.object({ text: z.string().min(1).max(280), source: z.enum(['MODEL', 'LOCAL_TEMPLATE']) }).strict();

export const WorkerRequestSchema = z.object({
  jobId: Id, submissionId: Id, inputSha256: z.string().regex(/^[a-f0-9]{64}$/),
  evaluatorVersion: Id, fen: FenSchema, priorFens: z.array(FenSchema).max(256),
  budgetMs: z.number().int().min(1).max(30000),
}).strict();
export const WorkerResultSchema = WorkerRequestSchema.pick({jobId:true,submissionId:true,inputSha256:true,evaluatorVersion:true}).extend({
  status: z.enum(['COMPLETE','PARTIAL','TERMINAL','FAILED','CANCELLED']),
  terminal: z.enum(['CHECKMATE','STALEMATE','DRAW']).nullable(), score: ScoreSchema.nullable(), error: z.string().nullable(),
}).strict();

export const GameImportRequestSchema = z.object({
  importId: Id, platform: z.enum(['CHESS_COM','LICHESS']), username: z.string().regex(/^[a-zA-Z0-9_-]{2,30}$/),
  maxGames: z.number().int().min(1).max(50),
}).strict();
export const NormalizedGameSchema = z.object({
  gameId: Id, platform: z.enum(['CHESS_COM','LICHESS','CURATED']), rootFen: FenSchema,
  moves: z.array(UciSchema).max(2000), playerColor: z.enum(['w','b']),
  playerRating: z.number().int().nonnegative().nullable(), opponentRating: z.number().int().nonnegative().nullable(),
  clocksSeconds: z.array(z.number().nonnegative().nullable()).nullable(), sourceUrl: z.string().url().nullable(),
}).strict();
export const GameImportStreamChunkSchema = z.discriminatedUnion('type',[
  z.object({type:z.literal('PROGRESS'),importId:Id,gamesRead:z.number().int().nonnegative()}).strict(),
  z.object({type:z.literal('GAME'),importId:Id,game:NormalizedGameSchema}).strict(),
  z.object({type:z.literal('COMPLETE'),importId:Id,gameCount:z.number().int().nonnegative()}).strict(),
  z.object({type:z.literal('ERROR'),importId:Id,code:z.enum(['RATE_LIMIT','UNSUPPORTED','UNAVAILABLE','INVALID_INPUT']),retryAfterSeconds:z.number().int().nonnegative().nullable()}).strict(),
]);
export const CriticalPositionSchema = z.object({
  positionId:Id, rootFen:FenSchema, priorFens:z.array(FenSchema).max(8), sourceGameId:Id.nullable(),
  ply:z.number().int().nonnegative(), sourceUrl:z.string().url().nullable(),
  miningRuleId:Id, miningVersion:Id, provenanceStatus:z.enum(['SYNTHETIC','RIGHTS_PENDING','USABLE']),
}).strict();
export const ClaimAnonymousSyncRequestSchema = z.object({
  batchId:Id, deviceId:Id, submissions:z.array(SubmissionSchema).max(100), audits:z.array(AuditSchema).max(100),
  assistance:z.array(AssistanceEventSchema).max(100), resolutions:z.array(ResolutionSchema).max(100),
}).strict();
export const ClaimAnonymousSyncResponseSchema = z.object({
  batchId:Id, records:z.array(z.object({recordId:Id,status:z.enum(['ACCEPTED','DUPLICATE','REJECTED']),reason:z.string().nullable()}).strict()).max(400),
}).strict();
export const CognitiveTelemetrySnapshotSchema = z.object({
  profileId:Id, mode:ModeSchema, ruleVersion:Id, assessedFirstAttempts:z.number().int().nonnegative(),
  initiallyFlawed:z.number().int().nonnegative(), unassistedCorrections:z.number().int().nonnegative(),
  assistedCorrections:z.number().int().nonnegative(), unresolved:z.number().int().nonnegative(),
}).strict().superRefine((v,c)=>{
  if (v.initiallyFlawed>v.assessedFirstAttempts || v.unassistedCorrections+v.assistedCorrections+v.unresolved>v.initiallyFlawed)
    c.addIssue({code:'custom',message:'Aggregate counts exceed assessed baseline'});
});
