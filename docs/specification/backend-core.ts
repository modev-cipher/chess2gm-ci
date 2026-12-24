/** Version 2 DRAFT server boundary, revision 2026-10-25. Not a released API contract.
 * V1 capture/history remains readable via contracts.ts.
 * Schema validity is not authorization or proof of engine-produced facts.
 */
import { z } from "zod";
import * as V1 from "./contracts";
export const SafeInt = z.number().int().min(0).max(Number.MAX_SAFE_INTEGER);
const PositiveInt = SafeInt.refine((n) => n > 0);
const Sha = z.string().regex(/^[a-f0-9]{64}$/);
const ids = z
  .array(V1.Id)
  .max(4096)
  .superRefine((v, c) => {
    if (new Set(v).size !== v.length)
      c.addIssue({ code: "custom", message: "Duplicate identities" });
  });
export const BACKEND_LIMITS = {
  bodyBytes: 2_097_152,
  treeNodes: 4096,
  treeDepth: 256,
  historyPlies: 4096,
} as const;
const BoundedFen = V1.FenSchema.max(160);
export const HistoryV2Schema = z
  .object({
    startFen: BoundedFen,
    moves: z.array(V1.UciSchema).max(4096),
    completeness: z.enum(["COMPLETE", "PARTIAL"]),
  })
  .strict();
const NodeV2 = V1.NodeSchema.innerType()
  .extend({ strictFen: BoundedFen.nullable(), enteredAtMs: SafeInt })
  .superRefine((v, c) => {
    const result = V1.NodeSchema.safeParse(v);
    if (!result.success)
      for (const issue of result.error.issues) c.addIssue(issue);
  });
const Tree = V1.VariationTreeSchema.innerType()
  .omit({ priorFens: true })
  .extend({
    schemaVersion: z.literal("2.0.0"),
    rootFen: BoundedFen,
    nodes: z.record(V1.Id, NodeV2),
    history: HistoryV2Schema,
    elapsedMs: SafeInt,
  })
  .strict();
function safeNumbers(value: unknown): boolean {
  if (typeof value === "number") return Number.isSafeInteger(value);
  if (Array.isArray(value)) return value.every(safeNumbers);
  if (value !== null && typeof value === "object")
    return Object.values(value).every(safeNumbers);
  return true;
}
export const VariationTreeV2Schema = Tree.superRefine((v, c) => {
  const { history, ...legacy } = v;
  const result = V1.VariationTreeSchema.safeParse({
    ...legacy,
    schemaVersion: "1.0.0",
    priorFens: [],
  });
  if (!result.success)
    for (const issue of result.error.issues) c.addIssue(issue);
  if (!safeNumbers(v))
    c.addIssue({
      code: "custom",
      message: "Snapshot numbers must be exact safe integers",
    });
  if (v.mode === "STRICT_OTB" && v.drill === "ASSISTED_EVAL_BAR")
    c.addIssue({
      code: "custom",
      message: "Evaluation-bar practice requires an explicitly assisted run",
    });
  if (Object.keys(v.nodes).length > BACKEND_LIMITS.treeNodes)
    c.addIssue({
      code: "custom",
      message:
        "Tree node limit exceeded; preserve draft and reject without truncation",
    });
  if (v.lifecycle === "SUBMITTED" && v.drill === "QUESTION") {
    let id = v.question?.justificationNodeId;
    if (!id || id === "root")
      c.addIssue({
        code: "custom",
        message: "A question needs a continuation, not the root",
      });
    else {
      let remaining = 257;
      while (id && v.nodes[id]?.parentId !== "root" && remaining-- > 0)
        id = v.nodes[id]?.parentId ?? undefined;
      if (id !== v.committedNodeId)
        c.addIssue({
          code: "custom",
          message: "Justification must belong to the committed candidate",
        });
    }
  }
});
export const SubmissionV2Schema = z
  .object({
    schemaVersion: z.literal("2.0.0"),
    submissionId: V1.Id,
    runId: V1.Id,
    mode: V1.ModeSchema,
    attemptIndex: PositiveInt.refine((n) => n <= 1024),
    initialSubmissionId: V1.Id,
    previousSubmissionId: V1.Id.nullable(),
    idempotencyKey: V1.Id,
    snapshotSha256: Sha,
    evaluatorManifestSha256: Sha,
    submittedAtMs: SafeInt,
    tree: VariationTreeV2Schema,
  })
  .strict()
  .superRefine((v, c) => {
    if (
      v.tree.lifecycle !== "SUBMITTED" ||
      v.tree.mode !== v.mode ||
      v.tree.runId !== v.runId ||
      (v.attemptIndex === 1 &&
        (v.initialSubmissionId !== v.submissionId ||
          v.previousSubmissionId !== null)) ||
      (v.attemptIndex > 1 &&
        (v.previousSubmissionId === null ||
          v.initialSubmissionId === v.submissionId))
    )
      c.addIssue({
        code: "custom",
        message: "Invalid immutable submission chain",
      });
  });
export const HumanPolicyV2Schema = z
  .object({
    coverage: z.enum(["FULL", "TOP_K"]),
    moves: z
      .array(
        z
          .object({
            move: V1.UciSchema,
            probability: z.number().finite().min(0).max(1),
          })
          .strict(),
      )
      .max(218),
  })
  .strict()
  .superRefine((v, c) => {
    const sum = v.moves.reduce((n, m) => n + m.probability, 0);
    if (
      new Set(v.moves.map((m) => m.move)).size !== v.moves.length ||
      sum > 1 + 1e-6 ||
      (v.coverage === "FULL" && Math.abs(sum - 1) > 1e-6)
    )
      c.addIssue({
        code: "custom",
        message: "Invalid unique full/top-k distribution",
      });
  });
export const GradeV2Schema = z
  .object({
    rubricId: V1.Id,
    rubricVersion: V1.Id,
    maxBasePoints: z.number().finite().positive(),
    basePoints: z.number().finite().nonnegative(),
    bonusPoints: z.number().finite().nonnegative(),
    coveredBranches: SafeInt,
    totalBranches: SafeInt,
  })
  .strict()
  .superRefine((v, c) => {
    if (v.basePoints > v.maxBasePoints || v.coveredBranches > v.totalBranches)
      c.addIssue({ code: "custom", message: "Rubric bounds exceeded" });
  });
export const ObjectiveScoreV2Schema = z.discriminatedUnion("kind", [
  z
    .object({
      kind: z.literal("CP"),
      cp: z.number().int().safe(),
      perspective: z.enum(["WHITE", "ROOT_SIDE"]),
      bound: z.enum(["EXACT", "LOWER", "UPPER"]),
    })
    .strict(),
  z
    .object({
      kind: z.literal("MATE"),
      distanceMoves: SafeInt,
      distancePlies: SafeInt.nullable(),
      winningColor: z.enum(["w", "b"]),
      bound: z.enum(["EXACT", "LOWER", "UPPER"]),
    })
    .strict(),
]);
const Fault = z
  .object({
    faultId: V1.Id,
    code: V1.FaultSchema.refine((v) => v !== "NONE_SOUND"),
    nodeId: V1.Id,
  })
  .strict();
export const AuditV2Schema = z
  .object({
    schemaVersion: z.literal("2.0.0"),
    auditId: V1.Id,
    submissionId: V1.Id,
    mode: V1.ModeSchema,
    inputSha256: Sha,
    evaluatorManifestSha256: Sha,
    auditPurpose: z.enum(["INITIAL", "RECOVERY", "REPROCESS"]),
    sequence: PositiveInt,
    createdAtMs: SafeInt,
    supersedesAuditId: V1.Id.nullable(),
    status: z.enum(["COMPLETE", "PARTIAL", "FAILED"]),
    primaryFault: V1.Id.nullable(),
    faults: z.array(Fault).max(4096),
    coverage: z.object({ required: ids, assessed: ids }).strict(),
    grade: GradeV2Schema.nullable(),
    objectiveScore: ObjectiveScoreV2Schema.nullable(),
    humanPolicy: HumanPolicyV2Schema.nullable(),
  })
  .strict()
  .superRefine((v, c) => {
    if (
      new Set(v.faults.map((f) => f.faultId)).size !== v.faults.length ||
      (v.primaryFault !== null &&
        !v.faults.some((f) => f.faultId === v.primaryFault))
    )
      c.addIssue({ code: "custom", message: "Ambiguous fault evidence" });
    if (
      v.status === "COMPLETE" &&
      (v.coverage.required.length === 0 ||
        v.coverage.required.some((id) => !v.coverage.assessed.includes(id)) ||
        (v.faults.length > 0 && v.primaryFault === null))
    )
      c.addIssue({
        code: "custom",
        message:
          "Complete audit requires all required coverage and a primary observed fault when flawed",
      });
    if (
      v.status !== "COMPLETE" &&
      (v.grade !== null || v.primaryFault !== null)
    )
      c.addIssue({
        code: "custom",
        message:
          "Partial/failed work cannot produce a final grade or assessment",
      });
  });
export const AssistanceV2Schema = z
  .object({
    eventId: V1.Id,
    runId: V1.Id,
    submissionId: V1.Id.nullable(),
    mode: V1.ModeSchema,
    tier: z.enum(["PINPOINT", "GEOMETRIC_HINT", "EVAL_BAR", "SOLUTION"]),
    authorizedAtMs: SafeInt,
    acknowledgedAtMs: SafeInt.nullable(),
  })
  .strict()
  .superRefine((v, c) => {
    if (v.acknowledgedAtMs !== null && v.acknowledgedAtMs < v.authorizedAtMs)
      c.addIssue({
        code: "custom",
        message: "Acknowledgement precedes authorization",
      });
  });
export const ChallengeV2Schema = z
  .object({
    challengeId: V1.Id,
    runId: V1.Id,
    sourceAuditId: V1.Id,
    faultIds: ids,
    attempts: z
      .array(
        z
          .object({
            attemptId: V1.Id,
            moves: z.array(V1.UciSchema).min(1).max(256),
            enteredAtMs: SafeInt,
          })
          .strict(),
      )
      .max(256),
    verifications: z
      .array(
        z
          .object({
            verificationId: V1.Id,
            acceptedAttemptId: V1.Id,
            evaluatorManifestSha256: Sha,
            completedAtMs: SafeInt,
            remainingFaultIds: ids,
          })
          .strict(),
      )
      .max(256),
  })
  .strict()
  .superRefine((v, c) => {
    if (
      new Set(v.attempts.map((a) => a.attemptId)).size !== v.attempts.length ||
      v.faultIds.length === 0 ||
      new Set(v.verifications.map((verify) => verify.verificationId)).size !==
        v.verifications.length ||
      new Set(v.verifications.map((verify) => verify.acceptedAttemptId)).size !==
        v.verifications.length ||
      v.verifications.some(
        (verify) =>
          !v.attempts.some(
            (a) => a.attemptId === verify.acceptedAttemptId &&
              a.enteredAtMs <= verify.completedAtMs,
          ),
      )
    )
      c.addIssue({
        code: "custom",
        message:
          "Challenge verification must reference an actual retained attempt",
      });
  });
export const ResolutionV2Schema = z
  .object({
    runId: V1.Id,
    mode: V1.ModeSchema,
    initialSubmissionId: V1.Id.nullable(),
    initialAuditId: V1.Id.nullable(),
    finalSubmissionId: V1.Id.nullable(),
    outcome: z.enum([
      "INITIAL_SUCCESS",
      "INITIAL_ASSISTED_SUCCESS",
      "UNASSISTED_CORRECTION",
      "ASSISTED_CORRECTION",
      "GIVEN_UP",
    ]),
    verification: z.discriminatedUnion("kind", [
      z
        .object({
          kind: z.literal("SUBMISSION"),
          submissionId: V1.Id,
          auditId: V1.Id,
        })
        .strict(),
      z.object({ kind: z.literal("CHALLENGES"), challengeIds: ids }).strict(),
      z.object({ kind: z.literal("GIVE_UP") }).strict(),
    ]),
    resolvedAtMs: SafeInt,
    assistanceEventIds: ids,
  })
  .strict()
  .superRefine((v, c) => {
    if (
      (v.outcome === "GIVEN_UP") !== (v.verification.kind === "GIVE_UP") ||
      (v.initialSubmissionId === null &&
        (v.finalSubmissionId !== null ||
          v.initialAuditId !== null ||
          v.outcome !== "GIVEN_UP")) ||
      (v.initialSubmissionId !== null && v.finalSubmissionId === null) ||
      (v.outcome !== "GIVEN_UP" && v.initialAuditId === null) ||
      (v.verification.kind === "SUBMISSION" &&
        v.verification.submissionId !== v.finalSubmissionId) ||
      (v.verification.kind === "CHALLENGES" &&
        (v.verification.challengeIds.length === 0 ||
          !["INITIAL_ASSISTED_SUCCESS", "ASSISTED_CORRECTION"].includes(
            v.outcome,
          ))) ||
      (["INITIAL_SUCCESS", "UNASSISTED_CORRECTION"].includes(v.outcome) &&
        v.assistanceEventIds.length !== 0) ||
      (["INITIAL_ASSISTED_SUCCESS", "ASSISTED_CORRECTION"].includes(
        v.outcome,
      ) &&
        v.assistanceEventIds.length === 0) ||
      (v.outcome === "UNASSISTED_CORRECTION" &&
        v.finalSubmissionId === v.initialSubmissionId)
    )
      c.addIssue({
        code: "custom",
        message:
          "Resolution identities and verification must describe the same actual outcome",
      });
  });
export const RunEvidenceV2Schema = z
  .object({
    schemaVersion: z.literal("2.0.0"),
    runId: V1.Id,
    mode: V1.ModeSchema,
    drill: V1.DrillSchema,
    positionId: V1.Id,
    submissions: z.array(SubmissionV2Schema).max(1024),
    audits: z.array(AuditV2Schema).max(4096),
    assistance: z.array(AssistanceV2Schema).max(4096),
    challenges: z.array(ChallengeV2Schema).max(1024),
    resolution: ResolutionV2Schema.nullable(),
  })
  .strict()
  .superRefine((v, c) => {
    const fail = (message: string) => c.addIssue({ code: "custom", message });
    const first = v.submissions[0],
      latest = v.submissions[v.submissions.length - 1];
    const canonicalFor = (
      submission: z.infer<typeof SubmissionV2Schema> | undefined,
      atMs = Infinity,
    ) =>
      v.audits
        .filter(
          (a) =>
            submission &&
            a.submissionId === submission.submissionId &&
            a.status === "COMPLETE" &&
            a.auditPurpose !== "REPROCESS" &&
            a.evaluatorManifestSha256 === submission.evaluatorManifestSha256 &&
            a.createdAtMs <= atMs,
        )
        .sort((a, b) => a.sequence - b.sequence)[0];
    const sameHistory = (s: z.infer<typeof SubmissionV2Schema>) =>
      first &&
      JSON.stringify(s.tree.history) === JSON.stringify(first.tree.history);
    if (v.mode === "STRICT_OTB" && v.drill === "ASSISTED_EVAL_BAR")
      fail("Evaluation-bar practice cannot be a Strict OTB run");
    for (const values of [
      v.submissions.map((s) => s.submissionId),
      v.submissions.map((s) => s.idempotencyKey),
      v.audits.map((a) => a.auditId),
      v.audits.map((a) => String(a.sequence)),
      v.assistance.map((a) => a.eventId),
      v.challenges.map((a) => a.challengeId),
      v.challenges.flatMap((ch) => ch.attempts.map((a) => a.attemptId)),
      v.challenges.flatMap((ch) => ch.verifications.map((verify) => verify.verificationId)),
    ])
      if (new Set(values).size !== values.length)
        fail("Duplicate evidence identity");
    v.submissions.forEach((s, i) => {
      if (
        s.runId !== v.runId ||
        s.mode !== v.mode ||
        s.tree.positionId !== v.positionId ||
        s.tree.drill !== v.drill ||
        s.attemptIndex !== i + 1 ||
        s.initialSubmissionId !== first?.submissionId ||
        s.previousSubmissionId !==
          (i ? v.submissions[i - 1]!.submissionId : null) ||
        (i > 0 && s.submittedAtMs < v.submissions[i - 1]!.submittedAtMs) ||
        s.evaluatorManifestSha256 !== first?.evaluatorManifestSha256 ||
        s.tree.rootFen !== first?.tree.rootFen ||
        !sameHistory(s)
      )
        fail("Broken or changed run context/submission chain");
    });
    for (const a of v.audits) {
      const s = v.submissions.find((s) => s.submissionId === a.submissionId);
      if (
        !s ||
        s.mode !== a.mode ||
        s.snapshotSha256 !== a.inputSha256 ||
        (a.auditPurpose !== "REPROCESS" &&
          s.evaluatorManifestSha256 !== a.evaluatorManifestSha256) ||
        a.createdAtMs < s.submittedAtMs
      )
        fail("Audit identity/configuration mismatch");
      if (a.auditPurpose === "REPROCESS" && a.supersedesAuditId === null)
        fail("Reprocessing must retain explicit lineage");
      if (s && a.faults.some((f) => !Object.hasOwn(s.tree.nodes, f.nodeId)))
        fail("Fault refers to a node outside its immutable snapshot");
      if (a.supersedesAuditId) {
        const old = v.audits.find((x) => x.auditId === a.supersedesAuditId);
        if (
          !old ||
          old.submissionId !== a.submissionId ||
          old.sequence >= a.sequence ||
          old.createdAtMs > a.createdAtMs
        )
          fail("Invalid re-audit lineage");
      }
    }
    for (const h of v.assistance) {
      if (
        h.runId !== v.runId ||
        h.mode !== v.mode ||
        (h.submissionId !== null &&
          !v.submissions.some((s) => s.submissionId === h.submissionId)) ||
        (h.tier === "EVAL_BAR" && v.drill !== "ASSISTED_EVAL_BAR") ||
        (!["EVAL_BAR", "SOLUTION"].includes(h.tier) && h.submissionId === null)
      )
        fail("Foreign or incompatible assistance");
      if (h.tier === "PINPOINT" || h.tier === "GEOMETRIC_HINT") {
        const atSubmission = v.submissions
          .filter((s) => s.submittedAtMs <= h.authorizedAtMs)
          .at(-1);
        const source = canonicalFor(atSubmission, h.authorizedAtMs);
        if (
          !source ||
          source.faults.length === 0 ||
          h.submissionId !== atSubmission?.submissionId
        )
          fail(
            "A clue requires the current completed flawed assessment at authorization",
          );
      }
      if (
        h.tier === "GEOMETRIC_HINT" &&
        !v.assistance.some(
          (prior) =>
            prior.tier === "PINPOINT" &&
            prior.submissionId === h.submissionId &&
            prior.authorizedAtMs <= h.authorizedAtMs,
        )
      )
        fail(
          "Geometric assistance requires prior pinpoint authorization for this snapshot",
        );
    }
    for (const challenge of v.challenges) {
      const a = v.audits.find((a) => a.auditId === challenge.sourceAuditId);
      if (
        challenge.runId !== v.runId ||
        !a ||
        a.status !== "COMPLETE" ||
        a.auditPurpose === "REPROCESS" ||
        canonicalFor(
          v.submissions.find((s) => s.submissionId === a.submissionId),
        )?.auditId !== a.auditId ||
        challenge.faultIds.some(
          (id) => !a.faults.some((f) => f.faultId === id),
        ) ||
        challenge.attempts.some(
          (at) => at.enteredAtMs < (a?.createdAtMs ?? 0),
        ) ||
        challenge.verifications.some((verify) =>
          verify.evaluatorManifestSha256 !== a.evaluatorManifestSha256 ||
          verify.remainingFaultIds.some((id) => !challenge.faultIds.includes(id)),
        )
      )
        fail("Foreign/unverified challenge");
      for (const attempt of challenge.attempts) {
        const currentAtEntry = v.submissions
          .filter((s) => s.submittedAtMs <= attempt.enteredAtMs)
          .at(-1);
        if (
          currentAtEntry?.submissionId !== a?.submissionId ||
          !v.assistance.some(
            (h) =>
              h.tier === "PINPOINT" &&
              h.submissionId === a?.submissionId &&
              h.authorizedAtMs <= attempt.enteredAtMs,
          ) ||
          (v.resolution && attempt.enteredAtMs > v.resolution.resolvedAtMs)
        )
          fail(
            "Challenge input requires current-snapshot pinpoint authorization before resolution",
          );
      }
    }
    const r = v.resolution;
    if (
      v.assistance.some((h) => h.tier === "SOLUTION") &&
      r?.outcome !== "GIVEN_UP"
    )
      fail(
        "A solution authorization requires the terminal give-up transaction",
      );
    if (!r) return;
    const baseline = canonicalFor(first, r.resolvedAtMs),
      current = canonicalFor(latest, r.resolvedAtMs);
    if (
      r.runId !== v.runId ||
      r.mode !== v.mode ||
      r.initialSubmissionId !== (first?.submissionId ?? null) ||
      r.finalSubmissionId !== (latest?.submissionId ?? null) ||
      r.initialAuditId !== (baseline?.auditId ?? null) ||
      v.submissions.some((s) => s.submittedAtMs > r.resolvedAtMs)
    )
      fail(
        "Resolution must retain the original baseline and latest committed snapshot",
      );
    const authorized = v.assistance.filter(
      (h) => h.authorizedAtMs <= r.resolvedAtMs,
    );
    if (authorized.length !== v.assistance.length)
      fail("Run assistance cannot be authorized after final resolution");
    if (
      authorized.length !== r.assistanceEventIds.length ||
      authorized.some((h) => !r.assistanceEventIds.includes(h.eventId))
    )
      fail("Retain every possibly exposed pre-resolution hint");
    if (r.outcome === "GIVEN_UP") {
      if (r.verification.kind !== "GIVE_UP") fail("Give-up is not success");
      return;
    }
    if (!baseline || !latest || r.verification.kind === "GIVE_UP") {
      fail(
        "Success requires a completed original assessment and committed snapshot",
      );
      return;
    }
    const assisted = authorized.length > 0;
    if (
      (r.outcome === "INITIAL_SUCCESS" ||
        r.outcome === "UNASSISTED_CORRECTION") &&
      assisted
    )
      fail("Assisted work cannot be unassisted");
    if (
      (r.outcome === "INITIAL_ASSISTED_SUCCESS" ||
        r.outcome === "ASSISTED_CORRECTION") &&
      !assisted
    )
      fail("Assisted outcome needs retained assistance");
    const initiallySound = baseline.faults.length === 0;
    if (r.outcome.startsWith("INITIAL_") && !initiallySound)
      fail("Initial success must retain a sound first attempt");
    if (r.outcome.endsWith("CORRECTION") && initiallySound)
      fail("Correction requires a flawed original audit");
    if (r.verification.kind === "SUBMISSION") {
      const verification = r.verification;
      const a = v.audits.find(
        (a) =>
          a.auditId === verification.auditId &&
          a.submissionId === verification.submissionId,
      );
      if (
        !a ||
        a.auditId !== current?.auditId ||
        a.submissionId !== r.finalSubmissionId ||
        a.status !== "COMPLETE" ||
        a.faults.length ||
        a.createdAtMs > r.resolvedAtMs
      )
        fail(
          "Success needs the sound original-config baseline of the current snapshot",
        );
      if (
        r.outcome === "UNASSISTED_CORRECTION" &&
        r.finalSubmissionId === first?.submissionId
      )
        fail("Independent repair needs a new cognitive snapshot");
    } else if (r.verification.kind === "CHALLENGES") {
      if (
        !["ASSISTED_CORRECTION", "INITIAL_ASSISTED_SUCCESS"].includes(
          r.outcome,
        ) ||
        !current ||
        current.faults.length === 0 ||
        r.verification.challengeIds.length === 0
      )
        fail(
          "Challenge repair needs the current flawed original-config assessment and assistance",
        );
      const resolved = new Set<string>();
      for (const id of r.verification.challengeIds) {
        const challenge = v.challenges.find((ch) => ch.challengeId === id);
        if (
          !challenge ||
          challenge.sourceAuditId !== current?.auditId ||
          !challenge.verifications.some((verify) =>
            verify.remainingFaultIds.length === 0 && verify.completedAtMs <= r.resolvedAtMs,
          )
        )
          fail("Incomplete current-snapshot challenge verification");
        else challenge.faultIds.forEach((f) => resolved.add(f));
      }
      if (current?.faults.some((f) => !resolved.has(f.faultId)))
        fail("Resolving one challenge cannot certify remaining faults");
    }
  });
const Correlation = z
  .object({
    schemaVersion: z.literal("2.0.0"),
    jobId: V1.Id,
    workUnitId: V1.Id,
    submissionId: V1.Id,
    inputSha256: Sha,
    workInputSha256: Sha,
    evaluatorManifestSha256: Sha,
    leaseToken: PositiveInt,
    coverageKey: V1.Id,
  })
  .strict();
export const WorkerRequestV2Schema = Correlation.extend({
  history: HistoryV2Schema,
  rootFen: BoundedFen,
  movesFromRoot: z.array(V1.UciSchema).max(BACKEND_LIMITS.treeDepth),
  fen: BoundedFen,
  budget: z
    .object({
      timeMs: PositiveInt.refine((n) => n <= 30000),
      nodes: PositiveInt,
      threads: PositiveInt.refine((n) => n <= 64),
      hashMiB: PositiveInt.refine((n) => n <= 4096),
      multiPv: PositiveInt.refine((n) => n <= 218),
    })
    .strict(),
}).strict();
export const HumanPolicyRequestV2Schema = Correlation.extend({
  fen: BoundedFen,
  rootFen: BoundedFen,
  movesFromRoot: z.array(V1.UciSchema).max(BACKEND_LIMITS.treeDepth),
  rulesHistory: HistoryV2Schema,
  orderedModelFens: z.array(BoundedFen).max(256),
  availablePriorPlies: SafeInt,
  ratings: z
    .object({
      sourceScale: z.string().min(1).max(128),
      timeControl: z.string().max(128).nullable(),
      selfRating: SafeInt.max(2147483647).nullable(),
      opponentRating: SafeInt.max(2147483647).nullable(),
    })
    .strict(),
  modelSha256: Sha,
  preprocessingVersion: V1.Id,
  outputKind: z.literal("RAW_POLICY"),
}).strict();
export const WorkerResultV2Schema = Correlation.extend({
  status: z.enum(["COMPLETE", "PARTIAL", "TERMINAL", "FAILED", "CANCELLED"]),
  terminal: z.enum(["CHECKMATE", "STALEMATE", "DRAW"]).nullable(),
  score: ObjectiveScoreV2Schema.nullable(),
  error: V1.Id.nullable(),
  achieved: z
    .object({ nodes: SafeInt, depth: SafeInt, elapsedMs: SafeInt })
    .strict(),
})
  .strict()
  .superRefine((v, c) => {
    if (
      (v.status === "TERMINAL") !== (v.terminal !== null) ||
      (v.status === "FAILED") !== (v.error !== null) ||
      ((v.status === "FAILED" || v.status === "CANCELLED") &&
        v.score !== null) ||
      (v.status === "COMPLETE" && v.score === null)
    )
      c.addIssue({ code: "custom", message: "Inconsistent worker completion" });
  });
export function acceptWorkerResult(
  request: unknown,
  result: unknown,
): { success: boolean } {
  const a = WorkerRequestV2Schema.safeParse(request),
    b = WorkerResultV2Schema.safeParse(result);
  if (!a.success || !b.success) return { success: false };
  return {
    success: (
      [
        "jobId",
        "workUnitId",
        "submissionId",
        "inputSha256",
        "workInputSha256",
        "evaluatorManifestSha256",
        "leaseToken",
        "coverageKey",
      ] as const
    ).every((key) => a.data[key] === b.data[key]),
  };
}
/** The position-engine lane above requires a score; assessment work does not. */
export const AssessmentWorkResultV2Schema = Correlation.extend({
  workKind: z.enum(["RUBRIC", "COVERAGE_PLAN", "HUMAN_POLICY"]),
  status: z.enum(["COMPLETE", "PARTIAL", "FAILED"]),
  assessment: z
    .object({
      coverage: z.object({ required: ids, assessed: ids }).strict(),
      rules: z.array(V1.RuleEvidenceSchema).max(4096),
      grade: GradeV2Schema.nullable(),
      humanPolicy: HumanPolicyV2Schema.nullable(),
      limitations: z.array(z.string().max(500)).max(100),
    })
    .strict()
    .nullable(),
  error: V1.Id.nullable(),
})
  .strict()
  .superRefine((v, c) => {
    if (
      (v.status === "FAILED") !== (v.error !== null) ||
      (v.status !== "FAILED" && v.assessment === null) ||
      (v.status === "COMPLETE" &&
        v.assessment &&
        (v.assessment.coverage.required.length === 0 ||
          v.assessment.coverage.required.some(
            (id) => !v.assessment?.coverage.assessed.includes(id),
          ))) ||
      (v.status !== "COMPLETE" &&
        v.assessment?.grade !== null &&
        v.assessment?.grade !== undefined) ||
      (v.workKind === "HUMAN_POLICY" &&
        v.status === "COMPLETE" &&
        v.assessment?.humanPolicy == null)
    )
      c.addIssue({
        code: "custom",
        message: "Incomplete or inconsistent assessment work",
      });
  });

export const SelfCheckViewV2Schema = V1.SelfCheckViewSchema.extend({
  schemaVersion: z.literal("2.0.0"),
  submissionId: V1.Id,
  auditId: V1.Id,
  attemptIndex: PositiveInt.refine((n) => n <= 1024),
}).strict();
export const PinpointViewV2Schema = V1.PinpointViewSchema.extend({
  schemaVersion: z.literal("2.0.0"),
  submissionId: V1.Id,
  auditId: V1.Id,
  assistanceEventId: V1.Id,
  faultIds: z.array(V1.Id).max(64),
  currentFen: BoundedFen,
  assistanceTier: z.enum(["PINPOINT", "GEOMETRIC_HINT"]),
})
  .strict()
  .superRefine((v, c) => {
    if (new Set(v.faultIds).size !== v.faultIds.length)
      c.addIssue({ code: "custom", message: "Fault ids must be unique" });
    if (v.assistanceTier === "PINPOINT" && v.highlightSquares.length)
      c.addIssue({
        code: "custom",
        message: "Geometric highlighting requires its recorded assistance tier",
      });
  });
export const SparringViewV2Schema = z
  .object({
    schemaVersion: z.literal("2.0.0"),
    stage: z.literal("SPARRING"),
    runId: V1.Id,
    mode: V1.ModeSchema,
    challengeId: V1.Id,
    submissionId: V1.Id,
    auditId: V1.Id,
    assistanceEventId: V1.Id,
    currentFen: BoundedFen,
    question: z.string().min(1).max(280),
    actions: z
      .array(z.enum(["MOVE", "REQUEST_HINT", "LEAVE", "GIVE_UP"]))
      .max(4),
  })
  .strict();
export const ReceiptViewV2Schema = z
  .object({
    schemaVersion: z.literal("2.0.0"),
    stage: z.literal("RECEIPT"),
    runId: V1.Id,
    mode: V1.ModeSchema,
    resolution: ResolutionV2Schema,
    initialAudit: AuditV2Schema.nullable(),
    finalAudit: AuditV2Schema.nullable(),
    challenges: z.array(ChallengeV2Schema).max(1024),
    summary: z.string().max(4000),
  })
  .strict()
  .superRefine((v, c) => {
    const r = v.resolution;
    const fail = () =>
      c.addIssue({
        code: "custom",
        message: "Receipt evidence does not match its retained resolution",
      });
    if (
      v.runId !== r.runId ||
      v.mode !== r.mode ||
      v.initialAudit?.auditId !== (r.initialAuditId ?? undefined) ||
      (v.initialAudit &&
        (v.initialAudit.submissionId !== r.initialSubmissionId ||
          v.initialAudit.mode !== v.mode))
    )
      fail();
    for (const audit of [v.initialAudit, v.finalAudit]) {
      if (
        audit &&
        (audit.status !== "COMPLETE" ||
          audit.auditPurpose === "REPROCESS" ||
          audit.createdAtMs > r.resolvedAtMs)
      )
        fail();
    }
    if (
      (r.outcome.startsWith("INITIAL_") &&
        v.initialAudit?.faults.length !== 0) ||
      (r.outcome.endsWith("CORRECTION") && !v.initialAudit?.faults.length)
    )
      fail();
    if (
      v.finalAudit &&
      (v.finalAudit.submissionId !== r.finalSubmissionId ||
        v.finalAudit.mode !== v.mode ||
        (v.initialAudit &&
          v.finalAudit.evaluatorManifestSha256 !==
            v.initialAudit.evaluatorManifestSha256))
    )
      fail();
    if (r.verification.kind === "SUBMISSION") {
      if (
        v.finalAudit?.auditId !== r.verification.auditId ||
        v.finalAudit.faults.length
      )
        fail();
    }
    if (r.verification.kind === "CHALLENGES") {
      const chosen = r.verification.challengeIds;
      if (
        !v.finalAudit ||
        v.finalAudit.faults.length === 0 ||
        new Set(v.challenges.map((ch) => ch.challengeId)).size !==
          chosen.length ||
        v.challenges.length !== chosen.length ||
        v.challenges.some(
          (ch) =>
            ch.runId !== v.runId ||
            !chosen.includes(ch.challengeId) ||
            ch.sourceAuditId !== v.finalAudit?.auditId ||
            ch.verifications.some((verify) =>
              verify.evaluatorManifestSha256 !== v.finalAudit?.evaluatorManifestSha256 ||
              verify.completedAtMs > r.resolvedAtMs ||
              verify.remainingFaultIds.some((id) => !ch.faultIds.includes(id)),
            ) ||
            !ch.verifications.some((verify) => verify.remainingFaultIds.length === 0),
        ) ||
        v.challenges.some(
          (ch) =>
            ch.faultIds.some(
              (id) => !v.finalAudit?.faults.some((f) => f.faultId === id),
            ) || ch.attempts.some((a) => a.enteredAtMs > r.resolvedAtMs),
        ) ||
        v.finalAudit.faults.some(
          (f) => !v.challenges.some((ch) => ch.faultIds.includes(f.faultId)),
        )
      )
        fail();
    } else if (v.challenges.length) fail();
  });
// Structural projections do not authorize a stage. The controller must load the
// active owner, immutable run evidence and block barrier from durable storage.
export const LearnerReviewViewV2Schema = z.union([
  SelfCheckViewV2Schema,
  PinpointViewV2Schema,
  SparringViewV2Schema,
  ReceiptViewV2Schema,
]);
export const NormalizedGameV2Schema = V1.NormalizedGameSchema.extend({
  clocksSeconds: z
    .array(z.number().finite().nonnegative().nullable())
    .max(2000)
    .nullable(),
  playerRating: SafeInt.max(2147483647).nullable(),
  opponentRating: SafeInt.max(2147483647).nullable(),
  timeControl: z.string().max(128).nullable(),
  variant: z.literal("STANDARD"),
  result: z.enum(["1-0", "0-1", "1/2-1/2", "*"]),
  playedAt: z.string().datetime().nullable(),
  contentSha256: Sha.optional(),
})
  .strict()
  .superRefine((v, c) => {
    if (v.clocksSeconds !== null && v.clocksSeconds.length !== v.moves.length)
      c.addIssue({
        code: "custom",
        message: "One nullable clock per ply is required",
      });
  });
const RubricAlternative = z
  .object({
    moves: z.array(V1.UciSchema).min(1).max(256),
    verificationDigest: Sha,
    creditPoints: z.number().finite().nonnegative().optional(),
  })
  .strict();
const RubricAssessmentScope = z
  .object({
    requiredCapabilities: z.array(z.enum(["OBJECTIVE", "HUMAN_POLICY", "TABLEBASE"])).max(3),
    requiredRuleIds: ids,
  })
  .strict()
  .refine((scope) => new Set(scope.requiredCapabilities).size === scope.requiredCapabilities.length);
const RubricQuestionFields = {
  proposition: z.string().min(1).max(300),
  proofSlotIds: ids.refine((slots) => slots.length > 0),
  replacementRequired: z.boolean(),
};
const RubricQuestionBinding = z.discriminatedUnion("kind", [
  z.object({
    ...RubricQuestionFields,
    kind: z.literal("YES_NO"),
    candidate: V1.UciSchema,
    expected: z.enum(["YES", "NO"]),
  }).strict(),
  z.object({
    ...RubricQuestionFields,
    kind: z.literal("A_B"),
    aMove: V1.UciSchema,
    bMove: V1.UciSchema,
    expected: z.enum(["A", "B"]),
  }).strict(),
]);
export const RubricV2Schema = z
  .object({
    rubricId: V1.Id,
    version: V1.Id,
    positionId: V1.Id,
    trainingSide: z.enum(["w", "b"]),
    goal: V1.DrillSchema,
    drawClaimPolicy: z.literal("OPTIMAL_CLAIM"),
    maxBasePoints: z.number().finite().positive(),
    items: z
      .array(
        z
          .object({
            itemId: V1.Id,
            points: z.number().finite().nonnegative(),
            required: z.boolean(),
            alternatives: z.array(RubricAlternative).min(1).max(218),
            requiredDefenses: z
              .array(
                z
                  .object({
                    defenseId: V1.Id,
                    points: z.number().finite().nonnegative(),
                    alternatives: z.array(RubricAlternative).min(1).max(218),
                  })
                  .strict(),
              )
              .max(218)
              .default([]),
            transpositionPolicy: z.enum(["EXACT_HISTORY", "RULES_EQUIVALENT"]),
            applicability: z.enum(["ASSESSED", "NOT_ASSESSED"]),
          })
          .strict(),
      )
      .min(1)
      .max(4096),
    source: z
      .object({
        sourceId: V1.Id,
        rights: z.enum(["SYNTHETIC", "USABLE", "PENDING"]),
        locator: z.string().max(512),
      })
      .strict(),
    partialDecisionMoves: z.array(V1.UciSchema).max(218).default([]),
    bonusItems: z
      .array(
        z
          .object({
            itemId: V1.Id,
            points: z.number().finite().nonnegative(),
            alternatives: z.array(RubricAlternative).min(1).max(218),
          })
          .strict(),
      )
      .max(4096)
      .default([]),
    assessmentScope: RubricAssessmentScope.optional(),
    question: RubricQuestionBinding.optional(),
  })
  .strict()
  .superRefine((v, c) => {
    const allIds = [
      ...v.items.map((i) => i.itemId),
      ...v.items.flatMap((i) => i.requiredDefenses.map((d) => d.defenseId)),
      ...v.bonusItems.map((i) => i.itemId),
    ];
    if (
      new Set(allIds).size !== allIds.length ||
      !v.items.some((item) => item.required) ||
      !Number.isFinite(v.bonusItems.reduce((n, i) => n + i.points, 0)) ||
      v.items.reduce((n, i) => n + i.points, 0) > v.maxBasePoints
    )
      c.addIssue({
        code: "custom",
        message: "Rubric identity or score bounds violated",
      });
    const required = new Map(v.items.filter((item) => item.required).flatMap((item) => [
      [item.itemId, item.alternatives] as const,
      ...item.requiredDefenses.map((slot) => [slot.defenseId, slot.alternatives] as const),
    ]));
    const question = v.question;
    const rootMoves = new Set(v.items.flatMap((item) => item.alternatives.map((path) => path.moves[0])));
    if (new Set(v.partialDecisionMoves).size !== v.partialDecisionMoves.length
        || v.partialDecisionMoves.some((move) => !rootMoves.has(move))
        || (v.goal === "QUESTION" && v.partialDecisionMoves.length > 0))
      c.addIssue({ code: "custom", message: "Partial decision moves must be distinct authored root moves" });
    const anchor = question?.kind === "YES_NO"
      ? question.candidate
      : question?.expected === "A" ? question.aMove : question?.bMove;
    if ((v.goal === "QUESTION") !== (v.question !== undefined)
      || v.question?.proofSlotIds.some((id) =>
        !required.get(id)?.some((alternative) => alternative.moves[0] === anchor))
      || (v.question?.kind === "A_B" && v.question.aMove === v.question.bMove))
      c.addIssue({
        code: "custom",
        message: "Question must bind distinct candidates and required proof",
      });
    for (const item of v.items) {
      const defenseTotal = item.requiredDefenses.reduce(
          (n, d) => n + d.points,
          0,
        ),
        recognition = item.points - defenseTotal;
      if (
        recognition < 0 ||
        item.alternatives.some(
          (a) => a.creditPoints !== undefined && a.creditPoints > recognition,
        ) ||
        item.requiredDefenses.some((d) =>
          d.alternatives.some(
            (a) => a.creditPoints !== undefined && a.creditPoints > d.points,
          ),
        )
      )
        c.addIssue({
          code: "custom",
          message:
            "Authored alternative/defense credit exceeds its item allocation",
        });
    }
    if (
      v.bonusItems.some((i) =>
        i.alternatives.some(
          (a) => a.creditPoints !== undefined && a.creditPoints > i.points,
        ),
      )
    )
      c.addIssue({
        code: "custom",
        message: "Bonus alternative exceeds its authored allocation",
      });
  });
export function validateGradeAgainstRubric(
  rubric: unknown,
  grade: unknown,
): { success: boolean } {
  const r = RubricV2Schema.safeParse(rubric),
    g = GradeV2Schema.safeParse(grade);
  if (!r.success || !g.success) return { success: false };
  const required = r.data.items
    .filter((i) => i.required)
    .reduce((n, i) => n + 1 + i.requiredDefenses.length, 0);
  return {
    success:
      r.data.items.every((i) => i.applicability === "ASSESSED") &&
      g.data.rubricId === r.data.rubricId &&
      g.data.rubricVersion === r.data.version &&
      g.data.maxBasePoints === r.data.maxBasePoints &&
      g.data.totalBranches === required &&
      g.data.basePoints <= r.data.items.reduce((n, i) => n + i.points, 0) &&
      g.data.bonusPoints <= r.data.bonusItems.reduce((n, i) => n + i.points, 0),
  };
}
