import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
  ASSISTANCE_POLICY,
  ArchiveListViewSchema,
  AssistancePolicySchema,
  CheckpointResponseSchema,
  JobProgressViewSchema,
  KeptPositionItemSchema,
  LearnerReviewViewSchema,
  PinpointViewSchema,
  TrainingSnapshotSchema,
  canonicalSnapshot,
  getAssistancePolicy,
  parseSnapshotJson,
} from "../packages/contracts/src/index.ts";

const viewCorpus = JSON.parse(
  readFileSync(
    new URL(
      "../packages/contracts/fixtures/learner-views-v2.json",
      import.meta.url,
    ),
    "utf8",
  ),
);

const corpus = JSON.parse(
  readFileSync(
    new URL(
      "../packages/contracts/fixtures/snapshots-v2.json",
      import.meta.url,
    ),
    "utf8",
  ),
);

test("TypeScript capture matches the shared native and WASM corpus", async () => {
  for (const { id, input, valid, snapshotSha256 } of corpus) {
    if (!valid) {
      assert.throws(
        () => TrainingSnapshotSchema.parse(parseSnapshotJson(input)),
        id,
      );
      continue;
    }
    const snapshot = TrainingSnapshotSchema.parse(parseSnapshotJson(input));
    const { bytes, sha256 } = await canonicalSnapshot(input);
    assert.equal(sha256, snapshotSha256, id);
    assert.deepEqual(JSON.parse(new TextDecoder().decode(bytes)), snapshot, id);
  }
});

test("TypeScript enforces raw and canonical snapshot limits", async () => {
  const submitted = corpus.find(({ id }) => id === "submitted");
  const atLimit = submitted.input.padEnd(2_097_152);
  assert.equal(
    (await canonicalSnapshot(atLimit)).sha256,
    submitted.snapshotSha256,
  );
  await assert.rejects(
    canonicalSnapshot(atLimit + " "),
    /SNAPSHOT_INPUT_LIMIT/,
  );
  const expanding = '{"numbers":[' + "1e15,".repeat(139_999) + "1e15]}";
  assert.ok(expanding.length < 2_097_152);
  await assert.rejects(canonicalSnapshot(expanding), /SNAPSHOT_INPUT_LIMIT/);
});

test("TypeScript learner review views match the shared parity corpus", () => {
  for (const { id, valid, payload } of viewCorpus) {
    if (valid) {
      const parsed = LearnerReviewViewSchema.parse(payload);
      assert.deepEqual(parsed, payload, id);
    } else {
      assert.throws(() => LearnerReviewViewSchema.parse(payload), id);
    }
  }
});

test("TypeScript evidence schema bounds match Rust validators", () => {
  const receipt = structuredClone(
    viewCorpus.find(({ id }) => id === "receipt-initial-success").payload,
  );

  // Empty TOP_K humanPolicy passes; non-unit FULL policy and >218 moves fail.
  receipt.initialAudit.humanPolicy = { coverage: "TOP_K", moves: [] };
  assert.doesNotThrow(() => LearnerReviewViewSchema.parse(receipt));

  receipt.initialAudit.humanPolicy = {
    coverage: "FULL",
    moves: [{ move: "e2e4", probability: 0.4 }],
  };
  assert.throws(() => LearnerReviewViewSchema.parse(receipt));
  receipt.initialAudit.humanPolicy = null;

  // sequence === 0 and maxBasePoints === 0 fail just like Rust.
  const badSeq = structuredClone(receipt);
  badSeq.initialAudit.sequence = 0;
  assert.throws(() => LearnerReviewViewSchema.parse(badSeq));

  const badGrade = structuredClone(receipt);
  badGrade.initialAudit.grade.maxBasePoints = 0;
  badGrade.initialAudit.grade.basePoints = 0;
  assert.throws(() => LearnerReviewViewSchema.parse(badGrade));
});

test("TypeScript archive schemas are closed and reject extra fields", () => {
  const valid = {
    items: [
      {
        runId: "run-1",
        resolvedAt: "2026-12-11T09:15:10.000000Z",
        mode: "STANDARD",
        drill: "PLAY_OUT",
        outcome: "INITIAL_SUCCESS",
      },
    ],
    nextCursor: null,
  };
  assert.deepEqual(ArchiveListViewSchema.parse(valid), valid);
  for (const forbidden of [
    "fault",
    "grade",
    "theme",
    "position",
    "sourceGame",
  ]) {
    const bad = structuredClone(valid);
    bad.items[0][forbidden] = "leaked";
    assert.throws(() => ArchiveListViewSchema.parse(bad));
  }
});

test("TypeScript assistance policy matrix matches shared fixture and rejects unknown modes", () => {
  const fixture = JSON.parse(
    readFileSync(
      new URL(
        "../packages/contracts/fixtures/assistance-policy.json",
        import.meta.url,
      ),
      "utf8",
    ),
  );
  assert.deepEqual(AssistancePolicySchema.parse(ASSISTANCE_POLICY), fixture);
  for (const mode of ["GUIDED", "STANDARD", "STRICT_OTB"]) {
    assert.deepEqual(getAssistancePolicy(mode), fixture[mode], mode);
  }
  for (const unknown of ["", "guided", "UNKNOWN", "toString", "__proto__"]) {
    assert.throws(() => getAssistancePolicy(unknown), /Unsupported/, unknown);
  }
});

test("CheckpointResponseSchema enforces disclosure boundary", () => {
  assert.deepEqual(
    CheckpointResponseSchema.parse({ checkpointId: "cp-1", passed: true }),
    { checkpointId: "cp-1", passed: true },
  );
  assert.deepEqual(
    CheckpointResponseSchema.parse({ checkpointId: "cp-2", recorded: true }),
    { checkpointId: "cp-2", recorded: true },
  );
  assert.throws(() =>
    CheckpointResponseSchema.parse({
      checkpointId: "cp-3",
      recorded: true,
      passed: false,
    }),
  );
  assert.throws(() =>
    CheckpointResponseSchema.parse({
      checkpointId: "cp-4",
      recorded: false,
    }),
  );
});

test("PinpointViewSchema, JobProgressViewSchema, and KeptPositionItemSchema enforce F-07 and F-09 contracts", () => {
  const pinpoint = {
    schemaVersion: "2.0.0",
    stage: "PINPOINT",
    runId: "run-1",
    mode: "STANDARD",
    breakdownNodeId: "n1",
    breakdownFaultId: "f1",
    breakdownFaultIds: ["f1", "f2"],
    faultIds: ["f1"],
    currentFen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
    question: "Check this branch.",
    highlightSquares: [],
    submissionId: "s1",
    auditId: "a1",
    assistanceEventId: "h1",
    assistanceTier: "PINPOINT",
  };
  assert.deepEqual(PinpointViewSchema.parse(pinpoint), pinpoint);
  assert.throws(() =>
    PinpointViewSchema.parse({ ...pinpoint, faultIds: ["f1", "f1"] }),
  );
  assert.throws(() => {
    const missingFaultIds = { ...pinpoint };
    delete missingFaultIds.faultIds;
    PinpointViewSchema.parse(missingFaultIds);
  });

  const auditQueued = { kind: "AUDIT", state: "QUEUED", retryAfterMs: 1000 };
  const auditComplete = { kind: "AUDIT", state: "COMPLETE" };
  const gameRunning = {
    kind: "GAME_ANALYSIS",
    state: "RUNNING",
    pliesDone: 3,
    totalPlies: 15,
    retryAfterMs: 2000,
  };
  const gameDone = {
    kind: "GAME_ANALYSIS",
    state: "COMPLETE",
    pliesDone: 15,
    totalPlies: 15,
  };
  for (const valid of [auditQueued, auditComplete, gameRunning, gameDone]) {
    assert.deepEqual(JobProgressViewSchema.parse(valid), valid);
  }
  assert.throws(() =>
    JobProgressViewSchema.parse({ ...auditComplete, extra: 1 }),
  );

  const keptFull = {
    itemId: "item-1",
    keptAt: "2026-12-18T00:00:00Z",
    available: true,
    exerciseVersionId: "item-1-v2",
    positionId: "pos-1",
    drill: "NEXT_MOVE",
  };
  const keptUnavailable = {
    itemId: "item-2",
    keptAt: "2026-12-18T00:00:00Z",
    available: false,
    exerciseVersionId: null,
    positionId: null,
    drill: null,
  };
  assert.deepEqual(KeptPositionItemSchema.parse(keptFull), keptFull);
  assert.deepEqual(
    KeptPositionItemSchema.parse(keptUnavailable),
    keptUnavailable,
  );
  assert.throws(() =>
    KeptPositionItemSchema.parse({ ...keptFull, extraField: true }),
  );
});
