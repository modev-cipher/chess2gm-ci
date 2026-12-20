const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const S = require("../.verification-build/backend-core.js");
const Six = require("../.verification-build/six-skill.js");
const W = require("../.verification-build/snapshot-wire.js");
const V1 = require("../.verification-build/contracts.js");
const sample = JSON.parse(
  fs.readFileSync(
    require("node:path").join(__dirname, "../specification/examples.json"),
    "utf8",
  ),
).find((x) => x.id === "EX-02").payload;
const hash = "a".repeat(64);
test("the mode line visibility fixture matches the assistance policy", () => {
  const fixture = require("../../packages/contracts/fixtures/mode-line-visibility.json");
  assert.deepEqual(fixture, Object.fromEntries(Object.entries(V1.AssistancePolicy).map(
    ([mode, policy]) => [mode, policy.visualAssistance === "LEARNING_AIDS"],
  )));
});
test("the shared worker corpus verifies packet shape, correlation and canonical digest", () => {
  const fixtures = JSON.parse(fs.readFileSync(require("node:path").join(__dirname, "../../packages/contracts/fixtures/worker-v2.json"), "utf8"));
  const { createHash } = require("node:crypto");
  for (const { kind, id, payload, valid, sha256 } of fixtures) {
    if (kind === "acceptWorkerResult") {
      assert.equal(S.acceptWorkerResult(payload.request, payload.result).success, valid, id);
    } else if (kind === "workInputSha256") {
      const canonicalize = () => W.canonicalSnapshot(W.parseSnapshotJson(payload));
      if (!valid) {
        assert.throws(canonicalize, undefined, id);
        continue;
      }
      const digest = createHash("sha256").update("chess2gm.work.v2\n").update(canonicalize()).digest("hex");
      assert.equal(digest, sha256, id);
    } else {
      assert.equal(S[kind + "Schema"].safeParse(payload).success, valid, id);
    }
  }
});
test("the shared evidence corpus matches the Rust validator's expected verdicts", () => {
  const fixtures = JSON.parse(fs.readFileSync(require("node:path").join(__dirname, "../../packages/contracts/fixtures/evidence-v2.json"), "utf8"));
  for (const { schema, id, payload, valid } of fixtures) {
    const parsed = S[schema + "Schema"].safeParse(payload);
    assert.equal(parsed.success, valid, schema + " " + id);
  }
});
function episode() {
  const tree = structuredClone(sample);
  delete tree.priorFens;
  Object.assign(tree, {
    schemaVersion: "2.0.0",
    history: { startFen: tree.rootFen, moves: [], completeness: "PARTIAL" },
  });
  const submission = {
    schemaVersion: "2.0.0",
    submissionId: "s1",
    runId: tree.runId,
    mode: tree.mode,
    attemptIndex: 1,
    initialSubmissionId: "s1",
    previousSubmissionId: null,
    idempotencyKey: "k1",
    snapshotSha256: hash,
    evaluatorManifestSha256: hash,
    submittedAtMs: 1000,
    tree,
  };
  const audit = {
    schemaVersion: "2.0.0",
    auditId: "a1",
    submissionId: "s1",
    mode: tree.mode,
    inputSha256: hash,
    evaluatorManifestSha256: hash,
    auditPurpose: "INITIAL",
    sequence: 1,
    createdAtMs: 2000,
    supersedesAuditId: null,
    status: "COMPLETE",
    primaryFault: null,
    faults: [],
    coverage: { required: ["move-quality"], assessed: ["move-quality"] },
    grade: null,
    objectiveScore: null,
    humanPolicy: null,
  };
  return {
    schemaVersion: "2.0.0",
    runId: tree.runId,
    mode: tree.mode,
    drill: tree.drill,
    positionId: tree.positionId,
    submissions: [submission],
    audits: [audit],
    assistance: [],
    challenges: [],
    resolution: {
      runId: tree.runId,
      mode: tree.mode,
      initialSubmissionId: "s1",
      initialAuditId: "a1",
      finalSubmissionId: "s1",
      outcome: "INITIAL_SUCCESS",
      verification: { kind: "SUBMISSION", submissionId: "s1", auditId: "a1" },
      resolvedAtMs: 3000,
      assistanceEventIds: [],
    },
  };
}
test("v2 preserves the valid capture baseline and closes question/numeric/width gaps", () => {
  const e = episode();
  assert(S.RunEvidenceV2Schema.safeParse(e).success);
  const t = structuredClone(e.submissions[0].tree);
  t.drill = "QUESTION";
  t.question = { option: "YES", justificationNodeId: "root" };
  assert(!S.VariationTreeV2Schema.safeParse(t).success);
  t.question.justificationNodeId = "n1";
  assert(S.VariationTreeV2Schema.safeParse(t).success);
  t.elapsedMs = Number.MAX_SAFE_INTEGER + 1;
  assert(!S.VariationTreeV2Schema.safeParse(t).success);
});
test("sound first attempts with evaluation-bar assistance have an explicit assisted outcome", () => {
  const e = episode();
  e.drill = "ASSISTED_EVAL_BAR";
  e.submissions[0].tree.drill = "ASSISTED_EVAL_BAR";
  e.assistance = [
    {
      eventId: "h1",
      runId: e.runId,
      submissionId: null,
      mode: e.mode,
      tier: "EVAL_BAR",
      authorizedAtMs: 500,
      acknowledgedAtMs: null,
    },
  ];
  e.resolution.outcome = "INITIAL_ASSISTED_SUCCESS";
  e.resolution.assistanceEventIds = ["h1"];
  assert(S.RunEvidenceV2Schema.safeParse(e).success);
  e.resolution.outcome = "INITIAL_SUCCESS";
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
});
test("later re-audits cannot replace the original audit or duplicate identities", () => {
  const e = episode();
  e.audits[0].primaryFault = "f1";
  e.audits[0].faults = [
    { faultId: "f1", code: "MISSED_OPPONENT_DEFENSIVE_RESOURCE", nodeId: "n1" },
  ];
  const revised = {
    ...structuredClone(e.audits[0]),
    auditPurpose: "REPROCESS",
    auditId: "a2",
    sequence: 2,
    createdAtMs: 2500,
    supersedesAuditId: "a1",
    primaryFault: null,
    faults: [],
  };
  e.audits.push(revised);
  e.resolution.initialAuditId = "a2";
  e.resolution.verification.auditId = "a2";
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
  e.resolution = null;
  e.audits[1].auditId = "a1";
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
});
test("verified sparring resolves faults without rewriting the submitted tree", () => {
  const e = episode();
  e.audits[0].primaryFault = "f1";
  e.audits[0].faults = [
    { faultId: "f1", code: "MISSED_OPPONENT_DEFENSIVE_RESOURCE", nodeId: "n1" },
  ];
  e.assistance = [
    {
      eventId: "h1",
      runId: e.runId,
      submissionId: "s1",
      mode: e.mode,
      tier: "PINPOINT",
      authorizedAtMs: 2100,
      acknowledgedAtMs: null,
    },
  ];
  e.challenges = [
    {
      challengeId: "c1",
      runId: e.runId,
      sourceAuditId: "a1",
      faultIds: ["f1"],
      attempts: [{ attemptId: "ca1", moves: ["e2e4"], enteredAtMs: 2200 }],
      verifications: [{
        verificationId: "cv1",
        acceptedAttemptId: "ca1",
        evaluatorManifestSha256: hash,
        completedAtMs: 2500,
        remainingFaultIds: [],
      }],
    },
  ];
  Object.assign(e.resolution, {
    outcome: "ASSISTED_CORRECTION",
    assistanceEventIds: ["h1"],
    verification: { kind: "CHALLENGES", challengeIds: ["c1"] },
  });
  assert(S.RunEvidenceV2Schema.safeParse(e).success);
  e.challenges[0].verifications[0].remainingFaultIds = ["f1"];
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
});
test("give-up does not require inventing a completed audit", () => {
  const e = episode();
  e.audits = [];
  e.resolution.initialAuditId = null;
  e.resolution.outcome = "GIVEN_UP";
  e.resolution.verification = { kind: "GIVE_UP" };
  assert(S.RunEvidenceV2Schema.safeParse(e).success);
});
test("assistance provenance cannot be added after resolution or to an incompatible drill", () => {
  const e = episode();
  e.assistance = [
    {
      eventId: "h1",
      runId: e.runId,
      submissionId: null,
      mode: e.mode,
      tier: "EVAL_BAR",
      authorizedAtMs: 4000,
      acknowledgedAtMs: null,
    },
  ];
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
  e.assistance[0].authorizedAtMs = 500;
  e.resolution.outcome = "INITIAL_ASSISTED_SUCCESS";
  e.resolution.assistanceEventIds = ["h1"];
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
});
test("wire parsing rejects invalid Unicode and prototype-sensitive keys", () => {
  assert.throws(() => W.parseSnapshotJson('{"treeId":"\\ud800"}'));
  assert.throws(() => W.parseSnapshotJson('{"__proto__":{}}'));
});
test("a run cannot change its frozen position, drill, history or evaluator between attempts", () => {
  for (const field of ["positionId", "drill", "history", "manifest"]) {
    const e = episode();
    e.resolution = null;
    const next = structuredClone(e.submissions[0]);
    Object.assign(next, {
      submissionId: "s2",
      attemptIndex: 2,
      previousSubmissionId: "s1",
      idempotencyKey: "k2",
      submittedAtMs: 2200,
    });
    if (field === "manifest") next.evaluatorManifestSha256 = "b".repeat(64);
    else if (field === "positionId") next.tree.positionId = "another-position";
    else if (field === "drill") next.tree.drill = "NEXT_MOVE";
    else next.tree.history.completeness = "COMPLETE";
    e.submissions.push(next);
    assert(!S.RunEvidenceV2Schema.safeParse(e).success, field);
  }
});
test("grade and import numeric boundaries reject non-finite or unsafe values", () => {
  const a = episode().audits[0];
  a.grade = {
    rubricId: "r",
    rubricVersion: "1",
    maxBasePoints: Infinity,
    basePoints: Infinity,
    bonusPoints: 0,
    coveredBranches: 0,
    totalBranches: 0,
  };
  assert(!S.AuditV2Schema.safeParse(a).success);
});
test("challenge evidence requires a complete source audit and cannot resolve an older snapshot", () => {
  const e = episode();
  e.resolution = null;
  e.audits[0].status = "PARTIAL";
  e.audits[0].faults = [
    { faultId: "f1", code: "MISSED_OPPONENT_DEFENSIVE_RESOURCE", nodeId: "n1" },
  ];
  e.challenges = [
    {
      challengeId: "c1",
      runId: e.runId,
      sourceAuditId: "a1",
      faultIds: ["f1"],
      attempts: [],
      verifications: [],
    },
  ];
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
});
test("give-up before committing records no invented cognitive attempt", () => {
  const e = episode();
  e.submissions = [];
  e.audits = [];
  Object.assign(e.resolution, {
    initialSubmissionId: null,
    initialAuditId: null,
    finalSubmissionId: null,
    outcome: "GIVEN_UP",
    verification: { kind: "GIVE_UP" },
  });
  assert(S.RunEvidenceV2Schema.safeParse(e).success);
});
test("worker completion is fenced, correlated and semantically closed", () => {
  const request = {
    schemaVersion: "2.0.0",
    jobId: "j",
    workUnitId: "u",
    submissionId: "s1",
    inputSha256: hash,
    workInputSha256: hash,
    evaluatorManifestSha256: hash,
    leaseToken: 2,
    coverageKey: "root:n1",
    history: { startFen: sample.rootFen, moves: [], completeness: "PARTIAL" },
    rootFen: sample.rootFen,
    movesFromRoot: [],
    fen: sample.rootFen,
    budget: { timeMs: 1000, nodes: 10000, threads: 1, hashMiB: 16, multiPv: 2 },
  };
  const result = {
    schemaVersion: "2.0.0",
    jobId: "j",
    workUnitId: "u",
    submissionId: "s1",
    inputSha256: hash,
    workInputSha256: hash,
    evaluatorManifestSha256: hash,
    leaseToken: 2,
    coverageKey: "root:n1",
    status: "TERMINAL",
    terminal: null,
    score: null,
    error: null,
    achieved: { nodes: 0, depth: 0, elapsedMs: 0 },
  };
  assert(!S.WorkerResultV2Schema.safeParse(result).success);
  result.terminal = "STALEMATE";
  assert(S.acceptWorkerResult(request, result).success);
  result.leaseToken = 1;
  assert(!S.acceptWorkerResult(request, result).success);
});
test("assessment work can complete without fabricating an objective score", () => {
  const packet = {
    schemaVersion: "2.0.0",
    jobId: "j",
    workUnitId: "u",
    submissionId: "s1",
    inputSha256: hash,
    workInputSha256: hash,
    evaluatorManifestSha256: hash,
    leaseToken: 1,
    coverageKey: "rubric",
    workKind: "RUBRIC",
    status: "COMPLETE",
    assessment: {
      coverage: { required: ["idea"], assessed: ["idea"] },
      rules: [],
      grade: null,
      humanPolicy: null,
      limitations: [],
    },
    error: null,
  };
  assert(S.AssessmentWorkResultV2Schema.safeParse(packet).success);
  packet.assessment.coverage.assessed = [];
  assert(!S.AssessmentWorkResultV2Schema.safeParse(packet).success);
});
test("V2 receipt projections support precommit give-up and keep self-check non-spoiling", () => {
  const e = episode();
  Object.assign(e.resolution, {
    initialSubmissionId: null,
    initialAuditId: null,
    finalSubmissionId: null,
    outcome: "GIVEN_UP",
    verification: { kind: "GIVE_UP" },
  });
  const view = {
    schemaVersion: "2.0.0",
    stage: "RECEIPT",
    runId: e.runId,
    mode: e.mode,
    resolution: e.resolution,
    initialAudit: null,
    finalAudit: null,
    challenges: [],
    summary: "No submitted analysis was assessed.",
  };
  assert(S.ReceiptViewV2Schema.safeParse(view).success);
  assert(
    !S.ReceiptViewV2Schema.safeParse({ ...view, resolution: null }).success,
  );
  const self = {
    schemaVersion: "2.0.0",
    stage: "SELF_CHECK",
    runId: e.runId,
    mode: e.mode,
    attemptIndex: 1,
    submissionId: "s1",
    auditId: "a1",
    prompt: "RECHECK_YOUR_ANALYSIS",
    actions: ["EDIT"],
  };
  assert(S.SelfCheckViewV2Schema.safeParse(self).success);
  assert(
    !S.SelfCheckViewV2Schema.safeParse({ ...self, grade: { basePoints: 0 } })
      .success,
  );
});
test("policy distributions and normalized import metadata preserve real semantics", () => {
  assert(
    !S.HumanPolicyV2Schema.safeParse({
      coverage: "TOP_K",
      moves: [
        { move: "e2e4", probability: 0.8 },
        { move: "e2e4", probability: 0.8 },
      ],
    }).success,
  );
  assert(
    S.HumanPolicyV2Schema.safeParse({
      coverage: "TOP_K",
      moves: [{ move: "e2e4", probability: 0.8 }],
    }).success,
  );
  const g = {
    gameId: "g",
    platform: "LICHESS",
    rootFen: sample.rootFen,
    moves: ["e2e4"],
    playerColor: "w",
    playerRating: null,
    opponentRating: null,
    clocksSeconds: [null],
    sourceUrl: null,
    timeControl: "600+5",
    variant: "STANDARD",
    result: "1-0",
    playedAt: null,
  };
  assert(S.NormalizedGameV2Schema.safeParse(g).success);
  assert(S.NormalizedGameV2Schema.safeParse({ ...g, contentSha256: hash }).success);
  assert(!S.NormalizedGameV2Schema.safeParse({ ...g, contentSha256: "invalid" }).success);
  g.clocksSeconds = [];
  assert(!S.NormalizedGameV2Schema.safeParse(g).success);
});
test("the same snapshot corpus is accepted/rejected and hashed across runtimes", () => {
  const corpus = JSON.parse(
    fs.readFileSync(
      require("node:path").join(
        __dirname,
        "../../packages/contracts/fixtures/snapshots-v2.json",
      ),
      "utf8",
    ),
  );
  const crypto = require("node:crypto");
  for (const f of corpus) {
    let accepted = false;
    try {
      const value = W.parseSnapshotJson(f.input);
      accepted = Six.SnapshotSchema.safeParse(value).success;
      if (accepted)
        assert.equal(
          crypto
            .createHash("sha256")
            .update(W.SNAPSHOT_PREFIX + W.canonicalSnapshot(value))
            .digest("hex"),
          f.snapshotSha256,
          f.id,
        );
    } catch (error) {
      if (f.valid) throw error;
    }
    assert.equal(accepted, f.valid, f.id);
  }
});
test("authored rubric slots bound defense, alternative and bonus credit independently", () => {
  const alt = { moves: ["e2e4"], verificationDigest: hash };
  const rubric = {
    rubricId: "r",
    version: "1",
    positionId: "p",
    trainingSide: "w",
    goal: "MIXED",
    drawClaimPolicy: "OPTIMAL_CLAIM",
    maxBasePoints: 3,
    items: [
      {
        itemId: "idea",
        points: 3,
        required: true,
        alternatives: [{ ...alt, creditPoints: 1 }],
        requiredDefenses: [
          { defenseId: "reply", points: 2, alternatives: [alt] },
        ],
        transpositionPolicy: "EXACT_HISTORY",
        applicability: "ASSESSED",
      },
    ],
    source: { sourceId: "synthetic", rights: "SYNTHETIC", locator: "fixture" },
    bonusItems: [{ itemId: "bonus", points: 1, alternatives: [alt] }],
  };
  // Use the actual declared drill from the retained capture fixture.
  rubric.goal = sample.drill;
  const grade = {
    rubricId: "r",
    rubricVersion: "1",
    maxBasePoints: 3,
    basePoints: 3,
    bonusPoints: 1,
    coveredBranches: 2,
    totalBranches: 2,
  };
  assert(S.RubricV2Schema.safeParse(rubric).success);
  assert(S.validateGradeAgainstRubric(rubric, grade).success);
  for (const changed of [
    { ...grade, bonusPoints: 2 },
    { ...grade, totalBranches: 1 },
    { ...grade, rubricVersion: "2" },
  ])
    assert(!S.validateGradeAgainstRubric(rubric, changed).success);
  rubric.items[0].alternatives[0].creditPoints = 2;
  assert(!S.RubricV2Schema.safeParse(rubric).success);
  rubric.items[0].alternatives[0].creditPoints = 1;
  rubric.items[0].applicability = "NOT_ASSESSED";
  assert(!S.validateGradeAgainstRubric(rubric, grade).success);
});
test("newer cognitive work and analytic reprocessing cannot be bypassed at resolution", () => {
  const e = episode();
  const second = structuredClone(e.submissions[0]);
  Object.assign(second, {
    submissionId: "s2",
    attemptIndex: 2,
    previousSubmissionId: "s1",
    idempotencyKey: "k2",
    submittedAtMs: 2100,
  });
  e.submissions.push(second);
  e.resolution.finalSubmissionId = "s2";
  // The original is sound, but current work still needs verified evidence.
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
  const current = {
    ...structuredClone(e.audits[0]),
    auditId: "a2",
    submissionId: "s2",
    auditPurpose: "RECOVERY",
    sequence: 2,
    createdAtMs: 2500,
  };
  e.audits.push(current);
  e.resolution.verification = {
    kind: "SUBMISSION",
    submissionId: "s2",
    auditId: "a2",
  };
  assert(S.RunEvidenceV2Schema.safeParse(e).success);
  const revised = {
    ...structuredClone(current),
    auditId: "a3",
    auditPurpose: "REPROCESS",
    supersedesAuditId: "a2",
    sequence: 3,
    createdAtMs: 2600,
  };
  e.audits.push(revised);
  e.resolution.verification.auditId = "a3";
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
});
test("standalone resolution rejects invented no-attempt success and mismatched verification", () => {
  const r = episode().resolution;
  assert(
    !S.ResolutionV2Schema.safeParse({
      ...r,
      initialSubmissionId: null,
      initialAuditId: null,
      finalSubmissionId: null,
    }).success,
  );
  assert(
    !S.ResolutionV2Schema.safeParse({ ...r, verification: { kind: "GIVE_UP" } })
      .success,
  );
  assert(
    !S.ResolutionV2Schema.safeParse({
      ...r,
      verification: { kind: "SUBMISSION", submissionId: "s2", auditId: "a1" },
    }).success,
  );
});
test("clues and challenges require a completed canonical source at authorization time", () => {
  const e = episode();
  e.resolution = null;
  e.assistance = [
    {
      eventId: "h1",
      runId: e.runId,
      submissionId: "s1",
      mode: e.mode,
      tier: "PINPOINT",
      authorizedAtMs: 1500,
      acknowledgedAtMs: null,
    },
  ];
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
  e.assistance = [];
  e.audits[0].primaryFault = "f1";
  e.audits[0].faults = [
    { faultId: "f1", code: "MISSED_OPPONENT_DEFENSIVE_RESOURCE", nodeId: "n1" },
  ];
  e.audits.push({
    ...structuredClone(e.audits[0]),
    auditId: "a2",
    auditPurpose: "RECOVERY",
    sequence: 2,
    createdAtMs: 2200,
  });
  e.challenges = [
    {
      challengeId: "c1",
      runId: e.runId,
      sourceAuditId: "a2",
      faultIds: ["f1"],
      attempts: [],
      verifications: [],
    },
  ];
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
});
test("sparring receipt includes the current canonical assessment being repaired", () => {
  const e = episode();
  e.audits[0].primaryFault = "f1";
  e.audits[0].faults = [
    { faultId: "f1", code: "MISSED_OPPONENT_DEFENSIVE_RESOURCE", nodeId: "n1" },
  ];
  const challenge = {
    challengeId: "c1",
    runId: e.runId,
    sourceAuditId: "a1",
    faultIds: ["f1"],
    attempts: [{ attemptId: "ca1", moves: ["e2e4"], enteredAtMs: 2200 }],
    verifications: [{
      verificationId: "cv1",
      acceptedAttemptId: "ca1",
      evaluatorManifestSha256: hash,
      completedAtMs: 2500,
      remainingFaultIds: [],
    }],
  };
  Object.assign(e.resolution, {
    outcome: "ASSISTED_CORRECTION",
    assistanceEventIds: ["h1"],
    verification: { kind: "CHALLENGES", challengeIds: ["c1"] },
  });
  const receipt = {
    schemaVersion: "2.0.0",
    stage: "RECEIPT",
    runId: e.runId,
    mode: e.mode,
    resolution: e.resolution,
    initialAudit: e.audits[0],
    finalAudit: e.audits[0],
    challenges: [challenge],
    summary: "Assisted repair; original faults retained.",
  };
  assert(S.ReceiptViewV2Schema.safeParse(receipt).success);
  receipt.finalAudit = null;
  assert(!S.ReceiptViewV2Schema.safeParse(receipt).success);
});

function assistedEpisode() {
  const e = episode();
  e.audits[0].primaryFault = "f1";
  e.audits[0].faults = [
    { faultId: "f1", code: "MISSED_OPPONENT_DEFENSIVE_RESOURCE", nodeId: "n1" },
  ];
  e.assistance = [
    {
      eventId: "h1",
      runId: e.runId,
      submissionId: "s1",
      mode: e.mode,
      tier: "PINPOINT",
      authorizedAtMs: 2100,
      acknowledgedAtMs: null,
    },
  ];
  e.challenges = [
    {
      challengeId: "c1",
      runId: e.runId,
      sourceAuditId: "a1",
      faultIds: ["f1"],
      attempts: [{ attemptId: "ca1", moves: ["e2e4"], enteredAtMs: 2200 }],
      verifications: [{
        verificationId: "cv1",
        acceptedAttemptId: "ca1",
        evaluatorManifestSha256: hash,
        completedAtMs: 2500,
        remainingFaultIds: [],
      }],
    },
  ];
  Object.assign(e.resolution, {
    outcome: "ASSISTED_CORRECTION",
    assistanceEventIds: ["h1"],
    verification: { kind: "CHALLENGES", challengeIds: ["c1"] },
  });
  return e;
}
test("a wrong verified reply can be followed by a retained verified repair", () => {
  const e = assistedEpisode();
  const challenge = e.challenges[0];
  const [verification] = challenge.verifications;
  const wrong = { ...verification, remainingFaultIds: ["f1"] };
  const repair = {
    ...verification,
    verificationId: "cv2",
    acceptedAttemptId: "ca2",
    completedAtMs: 2800,
  };
  challenge.attempts.push({ attemptId: "ca2", moves: ["e2e4"], enteredAtMs: 2600 });
  e.challenges[0] = { ...challenge, verifications: [wrong, repair] };
  assert(S.RunEvidenceV2Schema.safeParse(e).success);
  const receipt = {
    schemaVersion: "2.0.0", stage: "RECEIPT", runId: e.runId, mode: e.mode,
    resolution: e.resolution, initialAudit: e.audits[0], finalAudit: e.audits[0],
    challenges: e.challenges, summary: "Synthetic failed reply followed by a repair.",
  };
  assert(S.ReceiptViewV2Schema.safeParse(receipt).success);
  repair.acceptedAttemptId = "ca1";
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
  repair.acceptedAttemptId = "ca2";
  repair.completedAtMs = 3100;
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
  assert(!S.ReceiptViewV2Schema.safeParse(receipt).success);
});
test("geometric assistance cannot bypass its pinpoint stage", () => {
  const e = assistedEpisode();
  e.resolution = null;
  e.challenges = [];
  e.assistance[0].tier = "GEOMETRIC_HINT";
  assert(!S.RunEvidenceV2Schema.safeParse(e).success);
  e.assistance.unshift({
    ...e.assistance[0],
    eventId: "pin",
    tier: "PINPOINT",
    authorizedAtMs: 2050,
  });
  assert(S.RunEvidenceV2Schema.safeParse(e).success);
});
test("challenge input requires current-snapshot pinpoint authorization before entry", () => {
  for (const timing of ["missing", "late", "stale", "resolved"]) {
    const e = assistedEpisode();
    if (timing === "missing") {
      e.assistance = [];
      e.resolution = null;
    }
    if (timing === "late") {
      e.assistance[0].authorizedAtMs = 2300;
      e.resolution = null;
    }
    if (timing === "stale") {
      e.resolution = null;
      e.submissions.push({
        ...structuredClone(e.submissions[0]),
        submissionId: "s2",
        attemptIndex: 2,
        previousSubmissionId: "s1",
        idempotencyKey: "k2",
        submittedAtMs: 2150,
      });
    }
    if (timing === "resolved")
      e.challenges[0].attempts.push({
        attemptId: "late",
        moves: ["e2e4"],
        enteredAtMs: 3100,
      });
    assert(!S.RunEvidenceV2Schema.safeParse(e).success, timing);
  }
  const retained = assistedEpisode();
  retained.resolution = null;
  retained.submissions.push({
    ...structuredClone(retained.submissions[0]),
    submissionId: "s2",
    attemptIndex: 2,
    previousSubmissionId: "s1",
    idempotencyKey: "k2",
    submittedAtMs: 2600,
  });
  assert(S.RunEvidenceV2Schema.safeParse(retained).success);
});
test("standalone resolution preserves assistance classification and repair kind", () => {
  const r = episode().resolution;
  for (const changed of [
    { ...r, assistanceEventIds: ["h1"] },
    { ...r, outcome: "INITIAL_ASSISTED_SUCCESS" },
    {
      ...r,
      outcome: "UNASSISTED_CORRECTION",
      verification: { kind: "CHALLENGES", challengeIds: ["c1"] },
    },
    { ...r, outcome: "UNASSISTED_CORRECTION" },
  ])
    assert(!S.ResolutionV2Schema.safeParse(changed).success);
  assert(
    S.ResolutionV2Schema.safeParse({
      ...r,
      outcome: "INITIAL_ASSISTED_SUCCESS",
      assistanceEventIds: ["h1"],
    }).success,
  );
});
test("receipt outcomes and challenge evidence cannot contradict their embedded baseline", () => {
  const e = assistedEpisode();
  const receipt = {
    schemaVersion: "2.0.0",
    stage: "RECEIPT",
    runId: e.runId,
    mode: e.mode,
    resolution: e.resolution,
    initialAudit: e.audits[0],
    finalAudit: e.audits[0],
    challenges: e.challenges,
    summary: "Synthetic protocol fixture.",
  };
  assert(S.ReceiptViewV2Schema.safeParse(receipt).success);
  const wrongOutcome = structuredClone(receipt);
  wrongOutcome.resolution.outcome = "INITIAL_ASSISTED_SUCCESS";
  assert(!S.ReceiptViewV2Schema.safeParse(wrongOutcome).success);
  const wrongManifest = structuredClone(receipt);
  wrongManifest.challenges[0].verifications[0].evaluatorManifestSha256 = "b".repeat(
    64,
  );
  assert(!S.ReceiptViewV2Schema.safeParse(wrongManifest).success);
  const changedEvaluator = structuredClone(receipt);
  changedEvaluator.finalAudit = {
    ...changedEvaluator.finalAudit,
    evaluatorManifestSha256: "b".repeat(64),
  };
  changedEvaluator.challenges[0].verifications[0].evaluatorManifestSha256 =
    "b".repeat(64);
  assert(!S.ReceiptViewV2Schema.safeParse(changedEvaluator).success);
  const foreignFault = structuredClone(receipt);
  foreignFault.challenges[0].faultIds.push("invented");
  assert(!S.ReceiptViewV2Schema.safeParse(foreignFault).success);
});
test("self-check projections identify their immutable source and bound attempt numbers", () => {
  const e = episode();
  const view = {
    schemaVersion: "2.0.0",
    stage: "SELF_CHECK",
    runId: e.runId,
    mode: e.mode,
    attemptIndex: 1,
    prompt: "RECHECK_YOUR_ANALYSIS",
    actions: ["EDIT"],
  };
  assert(!S.SelfCheckViewV2Schema.safeParse(view).success);
  const bound = { ...view, submissionId: "s1", auditId: "a1" };
  assert(S.SelfCheckViewV2Schema.safeParse(bound).success);
  assert(
    !S.SelfCheckViewV2Schema.safeParse({ ...bound, attemptIndex: 1025 })
      .success,
  );
});
test("worker requests retain root-to-target history and a distinct unit digest", () => {
  const correlation = {
    schemaVersion: "2.0.0",
    jobId: "j",
    workUnitId: "u",
    submissionId: "s1",
    inputSha256: hash,
    evaluatorManifestSha256: hash,
    leaseToken: 1,
    coverageKey: "node",
  };
  const request = {
    ...correlation,
    history: { startFen: sample.rootFen, moves: [], completeness: "PARTIAL" },
    fen: sample.rootFen,
    budget: { timeMs: 1000, nodes: 10000, threads: 1, hashMiB: 16, multiPv: 2 },
  };
  assert(!S.WorkerRequestV2Schema.safeParse(request).success);
  const bound = {
    ...request,
    rootFen: sample.rootFen,
    movesFromRoot: [],
    workInputSha256: "b".repeat(64),
  };
  const result = {
    ...correlation,
    workInputSha256: "b".repeat(64),
    status: "COMPLETE",
    terminal: null,
    score: { kind: "CP", cp: 0, perspective: "WHITE", bound: "EXACT" },
    error: null,
    achieved: { nodes: 1000, depth: 8, elapsedMs: 500 },
  };
  assert(S.acceptWorkerResult(bound, result).success);
  assert(
    !S.acceptWorkerResult(bound, { ...result, workInputSha256: "c".repeat(64) })
      .success,
  );
  assert(
    S.WorkerRequestV2Schema.safeParse({
      ...bound,
      history: { ...bound.history, moves: Array(4096).fill("e2e4") },
      movesFromRoot: Array(256).fill("e7e5"),
    }).success,
  );
  assert(
    !S.WorkerRequestV2Schema.safeParse({
      ...bound,
      movesFromRoot: Array(257).fill("e2e4"),
    }).success,
  );
});

test("assisted projections bind source evidence without accepting unearned geometric clues", () => {
  const source = {
    schemaVersion: "2.0.0",
    runId: "run",
    mode: "STANDARD",
    submissionId: "s1",
    auditId: "a1",
    assistanceEventId: "h1",
    currentFen: sample.rootFen,
  };
  const pinpoint = {
    ...source,
    stage: "PINPOINT",
    breakdownNodeId: "n1",
    faultIds: ["f1"],
    question: "Check this continuation.",
    highlightSquares: [],
    assistanceTier: "PINPOINT",
  };
  const sparring = {
    ...source,
    stage: "SPARRING",
    challengeId: "c1",
    question: "What would you play?",
    actions: ["MOVE"],
  };
  assert(S.PinpointViewV2Schema.safeParse(pinpoint).success);
  assert(S.SparringViewV2Schema.safeParse(sparring).success);
  for (const field of ["submissionId", "auditId", "assistanceEventId"]) {
    for (const [schema, value] of [
      [S.PinpointViewV2Schema, pinpoint],
      [S.SparringViewV2Schema, sparring],
    ]) {
      const missing = { ...value };
      delete missing[field];
      assert(!schema.safeParse(missing).success, field);
    }
  }
  assert(
    !S.PinpointViewV2Schema.safeParse({ ...pinpoint, highlightSquares: ["e4"] })
      .success,
  );
  assert(
    !S.PinpointViewV2Schema.safeParse({ ...pinpoint, faultIds: ["f1", "f1"] })
      .success,
  );
  assert(
    S.PinpointViewV2Schema.safeParse({
      ...pinpoint,
      assistanceTier: "GEOMETRIC_HINT",
      highlightSquares: ["e4"],
    }).success,
  );
});
test("human requests keep rules paths separate from bounded model context", () => {
  const request = {
    schemaVersion: "2.0.0",
    jobId: "j",
    workUnitId: "u",
    submissionId: "s1",
    inputSha256: hash,
    workInputSha256: "b".repeat(64),
    evaluatorManifestSha256: hash,
    leaseToken: 1,
    coverageKey: "human",
    fen: sample.rootFen,
    rootFen: sample.rootFen,
    movesFromRoot: [],
    rulesHistory: {
      startFen: sample.rootFen,
      moves: [],
      completeness: "PARTIAL",
    },
    orderedModelFens: [],
    availablePriorPlies: 0,
    ratings: {
      sourceScale: "UNKNOWN",
      timeControl: null,
      selfRating: null,
      opponentRating: null,
    },
    modelSha256: "c".repeat(64),
    preprocessingVersion: "fixture-only",
    outputKind: "RAW_POLICY",
  };
  assert(S.HumanPolicyRequestV2Schema.safeParse(request).success);
  for (const field of ["workInputSha256", "rootFen", "movesFromRoot"]) {
    const missing = { ...request };
    delete missing[field];
    assert(!S.HumanPolicyRequestV2Schema.safeParse(missing).success, field);
  }
  assert(
    !S.HumanPolicyRequestV2Schema.safeParse({
      ...request,
      orderedModelFens: Array(257).fill(sample.rootFen),
    }).success,
  );
});

test("NEXT_MOVE capture permits a one-ply decision in each assistance mode", () => {
  for (const mode of ["GUIDED", "STANDARD", "STRICT_OTB"]) {
    const tree = structuredClone(episode().submissions[0].tree);
    tree.drill = "NEXT_MOVE";
    tree.mode = mode;
    for (const node of Object.values(tree.nodes)) node.mode = mode;
    assert.equal(Object.keys(tree.nodes).length, 2);
    assert(S.VariationTreeV2Schema.safeParse(tree).success, mode);
  }
});
test("QUESTION capture records a NO line without certifying the answer or requiring a replacement", () => {
  const { Chess } = require("chess.js");
  for (const mode of ["GUIDED", "STANDARD", "STRICT_OTB"]) {
    const tree = structuredClone(episode().submissions[0].tree);
    tree.drill = "QUESTION";
    tree.mode = mode;
    for (const node of Object.values(tree.nodes)) node.mode = mode;
    const board = new Chess(tree.nodes.n1.strictFen);
    board.move("e5");
    tree.nodes.n1.children = ["reply"];
    tree.nodes.reply = {
      ...structuredClone(tree.nodes.n1),
      nodeId: "reply",
      parentId: "n1",
      ply: 2,
      move: "e7e5",
      strictFen: board.fen(),
      children: [],
      enteredAtMs: 2000,
    };
    tree.question = { option: "NO", justificationNodeId: "reply" };
    assert.equal(tree.candidateIds.length, 1);
    assert(S.VariationTreeV2Schema.safeParse(tree).success, mode);
    tree.question.justificationNodeId = "root";
    assert(!S.VariationTreeV2Schema.safeParse(tree).success, mode);
  }
});

test("authored rubric corpus matches the native parser and chess boundary", () => {
  const { Chess } = require("chess.js");
  const file = require("node:path").join(__dirname, "../../apps/api/tests/fixtures/rubrics/cases.json");
  const corpus = JSON.parse(fs.readFileSync(file, "utf8"));
  const legal = (fen, moves) => {
    try {
      const board = new Chess(fen);
      for (const move of moves) {
        board.move({ from: move.slice(0, 2), to: move.slice(2, 4),
          ...(move.length === 5 ? { promotion: move[4] } : {}) });
      }
      return true;
    } catch {
      return false;
    }
  };
  for (const { id, valid, rootFen, rubric } of corpus) {
    const parsed = S.RubricV2Schema.safeParse(rubric);
    if (!parsed.success) {
      assert.equal(valid, false, id);
      continue;
    }
    const { items, bonusItems, question } = parsed.data;
    const alternatives = [
      ...items.flatMap((item) => [
        ...item.alternatives,
        ...item.requiredDefenses.flatMap((slot) => slot.alternatives),
      ]),
      ...bonusItems.flatMap((item) => item.alternatives),
    ];
    const candidates = question?.kind === "YES_NO" ? [question.candidate]
      : question?.kind === "A_B" ? [question.aMove, question.bMove] : [];
    const accepted = legal(rootFen, [])
      && candidates.every((candidate) => legal(rootFen, [candidate]))
      && alternatives.every((alternative) => legal(rootFen, alternative.moves));
    assert.equal(accepted, valid, id);
  }
});

test("the rubric checker accepts every grade matched by the native scoring corpus", () => {
  const { Chess } = require("chess.js");
  const file = require("node:path").join(__dirname, "../../apps/api/tests/fixtures/rubrics/scoring.json");
  const { rubrics, cases } = JSON.parse(fs.readFileSync(file, "utf8"));
  assert(cases.length >= 20);
  for (const fixture of cases) {
    const rubric = rubrics[fixture.rubric];
    assert(S.RubricV2Schema.safeParse(rubric).success, fixture.id);
    for (const path of fixture.paths) {
      const board = new Chess();
      for (const move of path) {
        const play = () => board.move({
          from: move.slice(0, 2), to: move.slice(2, 4), promotion: move[4],
        });
        if (fixture.mode === "STRICT_OTB" && move === "a3a4") {
          assert.throws(play, fixture.id);
        } else {
          assert.doesNotThrow(play, fixture.id);
        }
      }
    }
    if (fixture.grade) {
      const grade = {
        ...fixture.grade,
        rubricId: rubric.rubricId,
        rubricVersion: rubric.version,
        maxBasePoints: rubric.maxBasePoints,
      };
      assert(S.validateGradeAgainstRubric(rubric, grade).success, fixture.id);
    }
  }
});

test("the specification assistance policy matches the shared runtime fixture", () => {
  const fixture = JSON.parse(
    fs.readFileSync(
      require("node:path").join(
        __dirname,
        "../../packages/contracts/fixtures/assistance-policy.json",
      ),
      "utf8",
    ),
  );
  assert.deepEqual(V1.AssistancePolicy, fixture);
});
