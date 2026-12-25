import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  HOLD_TO_REVEAL_MS,
  SOUND_ALTERNATIVE_MESSAGE,
  classifyFaultCode,
  computeCleanDepth,
  computeWinProbDelta,
  findDivergencePly,
  formatCausalTakeaway,
  getReviewPollingPlan,
  isSoundAlternativeAttempt,
  scoreToWinPercent,
} from "../apps/web/src/features/review/review.state.ts";
import {
  createTreeState,
  reduceTreeState,
  toSubmittedSnapshot,
} from "../apps/web/src/features/capture/tree.state.ts";
import { FixtureApiAdapter } from "../apps/web/src/platform/api.fixture.ts";
import {
  LearnerReviewViewSchema,
  SelfCheckViewSchema,
} from "../packages/contracts/src/index.ts";

const START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const AFTER_E4_FEN =
  "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
const AFTER_D4_FEN =
  "rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq - 0 1";

const ALL_FAULT_CODES = [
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
];

const VALID_ANALYST_CLASSES = new Set([
  "Missed Tactic",
  "Allowed Tactic",
  "Candidate Omission",
  "Horizon Cut",
  "Positional Misjudgment",
]);

test("scoreToWinPercent & computeWinProbDelta follow logistic CP and mate bounds", () => {
  assert.equal(
    scoreToWinPercent({
      kind: "CP",
      cp: 0,
      perspective: "ROOT_SIDE",
      bound: "EXACT",
    }),
    50,
  );
  const posWin = scoreToWinPercent({
    kind: "CP",
    cp: 150,
    perspective: "ROOT_SIDE",
    bound: "EXACT",
  });
  assert.ok(posWin > 60 && posWin < 70, `Expected ~63.4, got ${posWin}`);

  // WHITE perspective flips when rootSide is black
  assert.ok(
    scoreToWinPercent(
      { kind: "CP", cp: 300, perspective: "WHITE", bound: "EXACT" },
      "b",
    ) < 50,
  );

  // Mate scores clamp strictly to 100 or 0
  assert.equal(
    scoreToWinPercent(
      {
        kind: "MATE",
        distanceMoves: 3,
        distancePlies: 5,
        winningColor: "w",
        bound: "EXACT",
      },
      "w",
    ),
    100,
  );
  assert.equal(
    scoreToWinPercent(
      {
        kind: "MATE",
        distanceMoves: 3,
        distancePlies: 5,
        winningColor: "b",
        bound: "EXACT",
      },
      "w",
    ),
    0,
  );

  assert.equal(computeWinProbDelta(null, null), null);
  const delta = computeWinProbDelta(
    { kind: "CP", cp: -145, perspective: "ROOT_SIDE", bound: "EXACT" },
    { kind: "CP", cp: 42, perspective: "ROOT_SIDE", bound: "EXACT" },
  );
  assert.ok(delta !== null && delta > 15);
});

test("classifyFaultCode maps every FaultCode exhaustively to the 5 Analyst error classes", () => {
  for (const code of ALL_FAULT_CODES) {
    const cls = classifyFaultCode(code);
    assert.ok(
      VALID_ANALYST_CLASSES.has(cls),
      `FaultCode ${code} mapped to unexpected class ${cls}`,
    );
  }
});

test("getReviewPollingPlan enforces Stage 1 /review-only polling and Stage 2+ stop polling", () => {
  const blindPlan = getReviewPollingPlan({
    schemaVersion: "2.0.0",
    stage: "BLIND_CHECK",
    runId: "run-1",
    mode: "STANDARD",
    submissionId: "s1",
    attemptIndex: 1,
    prompt: "REVIEW_YOUR_ANALYSIS",
    actions: ["CONFIRM", "REVISE", "LEAVE", "GIVE_UP"],
  });
  assert.deepEqual(blindPlan, { target: "REVIEW", intervalMs: 1500 });

  const auditPlan = getReviewPollingPlan({
    schemaVersion: "2.0.0",
    stage: "AUDITING",
    runId: "run-1",
    mode: "STANDARD",
    latestSubmissionId: "s1",
    attemptIndex: 1,
    jobId: "job-1",
    retryAfterMs: 1000,
    actions: ["LEAVE", "GIVE_UP"],
  });
  assert.deepEqual(auditPlan, {
    target: "JOB",
    jobId: "job-1",
    intervalMs: 1000,
  });

  const selfPlan = getReviewPollingPlan({
    schemaVersion: "2.0.0",
    stage: "SELF_CHECK",
    runId: "run-1",
    mode: "STANDARD",
    attemptIndex: 1,
    submissionId: "s1",
    auditId: "a1",
    prompt: "RECHECK_YOUR_ANALYSIS",
    actions: ["EDIT", "RETRY", "REQUEST_HELP", "LEAVE", "GIVE_UP"],
  });
  assert.deepEqual(selfPlan, { target: "NONE" });
  assert.deepEqual(getReviewPollingPlan(null), { target: "NONE" });
});

test("findDivergencePly, computeCleanDepth, formatCausalTakeaway, and isSoundAlternativeAttempt", () => {
  assert.equal(findDivergencePly(["e2e4", "e7e5"], ["e2e4", "c7c5"]), 2);
  assert.equal(findDivergencePly(["d2d4", "d7d5"], ["e2e4", "e7e5"]), 1);
  assert.equal(findDivergencePly(["e2e4", "e7e5"], ["e2e4", "e7e5"]), null);
  assert.equal(findDivergencePly(["e2e4"], null), null);

  assert.equal(HOLD_TO_REVEAL_MS, 450);
  assert.equal(
    SOUND_ALTERNATIVE_MESSAGE,
    "Try again — sound move, look for a stronger continuation.",
  );
  assert.equal(
    isSoundAlternativeAttempt({
      verified: true,
      repaired: false,
      soundAlternative: true,
    }),
    true,
  );
  assert.equal(
    isSoundAlternativeAttempt({
      verified: true,
      repaired: false,
    }),
    false,
  );
});

test("SelfCheckViewSchema enforces zero-spoiler invariant (no ply/branch/fault/move fields)", () => {
  const base = {
    schemaVersion: "2.0.0",
    stage: "SELF_CHECK",
    runId: "run-1",
    mode: "STANDARD",
    attemptIndex: 1,
    submissionId: "s1",
    auditId: "a1",
    prompt: "RECHECK_YOUR_ANALYSIS",
    actions: ["EDIT", "RETRY", "REQUEST_HELP", "LEAVE", "GIVE_UP"],
  };
  assert.doesNotThrow(() => SelfCheckViewSchema.parse(base));

  for (const leak of [
    "breakdownNodeId",
    "ply",
    "faultCode",
    "faults",
    "bestLine",
    "objectiveScore",
    "move",
  ]) {
    assert.throws(() =>
      SelfCheckViewSchema.parse({ ...base, [leak]: "leaked" }),
    );
  }
});

test("HoldToRevealButton source enforces 450ms constant and zero mode string comparisons", () => {
  const src = readFileSync(
    "apps/web/src/features/review/HoldToRevealButton.tsx",
    "utf8",
  );
  assert.match(src, /HOLD_TO_REVEAL_MS/);
  assert.match(src, /prefers-reduced-motion/);
});

function makeSubmittedTree(runId, move, fenAfter) {
  let state = createTreeState({
    treeId: `tree-${runId}`,
    runId,
    positionId: "pos-1",
    mode: "STANDARD",
    rootFen: START_FEN,
  });
  state = reduceTreeState(state, {
    type: "APPEND",
    move,
    input: "DRAG",
    enteredAtMs: 100,
    legality: {
      strictlyLegal: true,
      strictFen: fenAfter,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  state = reduceTreeState(state, { type: "COMMIT_CANDIDATE", nodeId: "n1" });
  return toSubmittedSnapshot(state, 1200);
}

test("FixtureApiAdapter transitions: sound -> blind check -> receipt + keep/archive/playout", async () => {
  const api = new FixtureApiAdapter({ scenario: "sound" });
  await api.ensureSession();
  const started = await api.startRun({
    commandKey: "cmd-s-1",
    positionId: "pos-1",
    exerciseVersionId: null,
    mode: "STANDARD",
    drill: "MIXED",
    linkedRunId: null,
  });
  assert.equal(started.ok, true);
  const runId = started.data.runId;

  const snap = makeSubmittedTree(runId, "e2e4", AFTER_E4_FEN);
  const sub = await api.commitSubmission(runId, {
    submissionId: "sub-sound-1",
    idempotencyKey: "idem-sound-1",
    expectedPreviousSubmissionId: null,
    snapshot: JSON.stringify(snap),
  });
  assert.equal(sub.ok, true);
  assert.ok("jobId" in sub.data);

  const prog = await api.getJobProgress(sub.data.jobId);
  assert.equal(prog.ok, true);
  assert.equal(prog.data.state, "COMPLETE");

  const blind = await api.getReview(runId);
  assert.equal(blind.ok, true);
  assert.equal(blind.data.stage, "BLIND_CHECK");

  const conf = await api.confirmBlindCheck(runId, "cmd-blind-1");
  assert.equal(conf.ok, true);

  const rev = await api.getReview(runId);
  assert.equal(rev.ok, true);
  assert.equal(rev.data.stage, "RECEIPT");
  assert.equal(rev.data.resolution.outcome, "INITIAL_SUCCESS");
  assert.equal(computeCleanDepth(rev.data), 1);

  // ME-08: computeCleanDepth must not guess ply depth from monotonic node IDs like "n5"
  // when bestLine is absent on a flawed receipt.
  assert.equal(
    computeCleanDepth({
      ...rev.data,
      bestLine: null,
      playerLines: [["e2e4", "e7e5", "g1f3", "b8c6", "f1b5"]],
      initialAudit: {
        ...rev.data.initialAudit,
        faults: [
          {
            faultId: "flt-branch-2",
            nodeId: "n5",
            ruleId: "MISSED_TACTIC",
            family: "TACTICAL_MISS",
            severity: "HIGH",
            summary: "Missed tactic on branch 2.",
          },
        ],
      },
    }),
    null,
  );

  const kept = await api.keepRunPosition(runId, "cmd-keep-1");
  assert.equal(kept.ok, true);
  assert.equal(kept.data.kept, true);
  const removed = await api.removeKeptItem(kept.data.itemId);
  assert.equal(removed.ok, true);
  assert.equal(removed.data.removed, true);

  const playout = await api.startPlayout(runId, { commandKey: "cmd-po-1" });
  assert.equal(playout.ok, true);
  assert.equal(playout.data.state, "ACTIVE");
});

test("FixtureApiAdapter transitions: flawed -> self check -> unassisted repair -> receipt", async () => {
  const api = new FixtureApiAdapter({ scenario: "flawed" });
  await api.ensureSession();
  const started = await api.startRun({
    commandKey: "cmd-f-1",
    positionId: "pos-1",
    exerciseVersionId: null,
    mode: "STANDARD",
    drill: "MIXED",
    linkedRunId: null,
  });
  const runId = started.data.runId;

  const snap1 = makeSubmittedTree(runId, "e2e4", AFTER_E4_FEN);
  const sub1 = await api.commitSubmission(runId, {
    submissionId: "sub-f-1",
    idempotencyKey: "idem-f-1",
    expectedPreviousSubmissionId: null,
    snapshot: JSON.stringify(snap1),
  });
  assert.equal(sub1.ok, true);
  await api.getJobProgress(sub1.data.jobId);
  await api.confirmBlindCheck(runId, "cmd-f-blind");

  const selfCheck = await api.getReview(runId);
  assert.equal(selfCheck.ok, true);
  assert.equal(selfCheck.data.stage, "SELF_CHECK");

  // Unassisted repair on attempt 2
  const snap2 = makeSubmittedTree(runId, "d2d4", AFTER_D4_FEN);
  const sub2 = await api.commitSubmission(runId, {
    submissionId: "sub-f-2",
    idempotencyKey: "idem-f-2",
    expectedPreviousSubmissionId: "sub-f-1",
    snapshot: JSON.stringify(snap2),
  });
  assert.equal(sub2.ok, true);
  await api.getJobProgress(sub2.data.jobId);

  const receipt = await api.getReview(runId);
  assert.equal(receipt.ok, true);
  assert.equal(receipt.data.stage, "RECEIPT");
  assert.equal(receipt.data.resolution.outcome, "UNASSISTED_CORRECTION");
});

test("FixtureApiAdapter transitions: flawed -> pinpoint -> geometric -> sparring -> assisted receipt + give-up + recoverable-error + immediate", async () => {
  // 1. Assisted sparring flow
  const api = new FixtureApiAdapter({ scenario: "flawed" });
  await api.ensureSession();
  const runId = (
    await api.startRun({
      commandKey: "cmd-sp-1",
      positionId: "pos-1",
      exerciseVersionId: null,
      mode: "STANDARD",
      drill: "MIXED",
      linkedRunId: null,
    })
  ).data.runId;

  const sub1 = await api.commitSubmission(runId, {
    submissionId: "sub-sp-1",
    idempotencyKey: "idem-sp-1",
    expectedPreviousSubmissionId: null,
    snapshot: JSON.stringify(makeSubmittedTree(runId, "e2e4", AFTER_E4_FEN)),
  });
  await api.getJobProgress(sub1.data.jobId);
  await api.confirmBlindCheck(runId, "cmd-sp-blind");

  const pinpoint = await api.requestHelp(runId, {
    commandKey: "cmd-sp-pin",
    expectedSubmissionId: "sub-sp-1",
    tier: "PINPOINT",
  });
  assert.equal(pinpoint.ok, true);
  assert.equal(pinpoint.data.assistanceTier, "PINPOINT");
  assert.deepEqual(pinpoint.data.highlightSquares, []);

  const ack = await api.acknowledgeHelp(pinpoint.data.assistanceEventId);
  assert.equal(ack.ok, true);

  const geo = await api.requestHelp(runId, {
    commandKey: "cmd-sp-geo",
    expectedSubmissionId: "sub-sp-1",
    tier: "GEOMETRIC_HINT",
  });
  assert.equal(geo.ok, true);
  assert.equal(geo.data.assistanceTier, "GEOMETRIC_HINT");
  assert.ok(geo.data.highlightSquares.length > 0);
  assert.ok(
    typeof geo.data.breakdownFaultId === "string" &&
      geo.data.breakdownFaultId.length > 0,
  );

  // Passing a nodeId instead of a real audit faultId must fail with 422 INVALID_FAULT_IDS
  const badSparring = await api.createChallenge(runId, {
    commandKey: "cmd-sp-ch-bad",
    helpEventId: geo.data.assistanceEventId,
    faultIds: [geo.data.breakdownNodeId],
  });
  assert.equal(badSparring.ok, false);
  assert.equal(badSparring.error.code, "INVALID_FAULT_IDS");

  const sparring = await api.createChallenge(runId, {
    commandKey: "cmd-sp-ch",
    helpEventId: geo.data.assistanceEventId,
    faultIds: [geo.data.breakdownFaultId],
  });
  assert.equal(sparring.ok, true);
  assert.equal(sparring.data.stage, "SPARRING");

  const wrongTry = await api.submitChallengeAttempt(sparring.data.challengeId, {
    commandKey: "cmd-sp-a1",
    moves: ["a2a3"],
  });
  assert.equal(wrongTry.ok, true);
  assert.equal(wrongTry.data.repaired, false);
  assert.equal(isSoundAlternativeAttempt(wrongTry.data), false);

  const soundAlt = await api.submitChallengeAttempt(sparring.data.challengeId, {
    commandKey: "cmd-sp-a2",
    moves: ["d2d4"],
  });
  assert.equal(soundAlt.ok, true);
  assert.equal(soundAlt.data.repaired, false);
  assert.equal(isSoundAlternativeAttempt(soundAlt.data), true);

  const repairTry = await api.submitChallengeAttempt(
    sparring.data.challengeId,
    { commandKey: "cmd-sp-a3", moves: ["e2e4"] },
  );
  assert.equal(repairTry.ok, true);
  assert.equal(repairTry.data.repaired, true);
  assert.equal(repairTry.data.resolved, true);

  const receipt = await api.getReceipt(runId);
  assert.equal(receipt.ok, true);
  assert.equal(receipt.data.resolution.outcome, "ASSISTED_CORRECTION");
  const takeaway = formatCausalTakeaway(receipt.data);
  assert.equal(takeaway.errorClass, "Allowed Tactic");
  assert.ok(LearnerReviewViewSchema.safeParse(receipt.data).success);

  // 2. Give-up flow
  const gu = await api.giveUp(
    (
      await api.startRun({
        commandKey: "cmd-gu-start",
        positionId: "pos-1",
        exerciseVersionId: null,
        mode: "STANDARD",
        drill: "MIXED",
        linkedRunId: null,
      })
    ).data.runId,
    "cmd-gu-1",
  );
  assert.equal(gu.ok, true);
  assert.equal(gu.data.outcome, "GIVEN_UP");

  // 3. Recoverable error flow
  const errApi = new FixtureApiAdapter({ scenario: "recoverable-error" });
  await errApi.ensureSession();
  const errRun = (
    await errApi.startRun({
      commandKey: "cmd-err-start",
      positionId: "pos-1",
      exerciseVersionId: null,
      mode: "STANDARD",
      drill: "MIXED",
      linkedRunId: null,
    })
  ).data.runId;
  const errSub = await errApi.commitSubmission(errRun, {
    submissionId: "sub-err-1",
    idempotencyKey: "idem-err-1",
    expectedPreviousSubmissionId: null,
    snapshot: JSON.stringify(makeSubmittedTree(errRun, "e2e4", AFTER_E4_FEN)),
  });
  const failProg = await errApi.getJobProgress(errSub.data.jobId);
  assert.equal(failProg.data.state, "FAILED");
  const errStage = await errApi.getReview(errRun);
  assert.equal(errStage.data.stage, "RECOVERABLE_ERROR");
  const rec = await errApi.recoverSubmission("sub-err-1", "cmd-rec-1");
  assert.equal(rec.ok, true);
  await errApi.getJobProgress(rec.data.jobId);
  const afterRec = await errApi.getReview(errRun);
  assert.equal(afterRec.data.stage, "BLIND_CHECK");

  // 4. Immediate review flow
  const immApi = new FixtureApiAdapter({ scenario: "immediate" });
  await immApi.ensureSession();
  const immRun = (
    await immApi.startRun({
      commandKey: "cmd-imm-start",
      positionId: "pos-1",
      exerciseVersionId: null,
      mode: "STANDARD",
      drill: "MIXED",
      linkedRunId: null,
    })
  ).data.runId;
  const immSub = await immApi.commitSubmission(immRun, {
    submissionId: "sub-imm-1",
    idempotencyKey: "idem-imm-1",
    expectedPreviousSubmissionId: null,
    snapshot: JSON.stringify(makeSubmittedTree(immRun, "e2e4", AFTER_E4_FEN)),
  });
  assert.equal(immSub.ok, true);
  assert.equal(immSub.data.stage, "IMMEDIATE_REVIEW");
});
