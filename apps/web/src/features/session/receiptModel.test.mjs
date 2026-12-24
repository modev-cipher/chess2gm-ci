import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { registerHooks } from "node:module";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

registerHooks({
  resolve(specifier, context, nextResolve) {
    try {
      return nextResolve(specifier, context);
    } catch (err) {
      if (
        (specifier.startsWith("./") || specifier.startsWith("../")) &&
        context.parentURL &&
        !specifier.endsWith(".ts") &&
        !specifier.endsWith(".js")
      ) {
        const candidateUrl = new URL(`${specifier}.ts`, context.parentURL);
        if (existsSync(fileURLToPath(candidateUrl))) {
          return nextResolve(candidateUrl.href, context);
        }
      }
      throw err;
    }
  },
});

const {
  buildDivergenceDiffModel,
  computeReceiptImpact,
  deriveReceiptErrorClass,
  deriveReceiptSkills,
  formatCandidateTabContent,
  formatSourceGameProvenance,
} = await import("./receiptModel.ts");

function makeReceipt(overrides = {}) {
  return {
    schemaVersion: "2.0.0",
    runId: "run-1",
    mode: "STANDARD",
    rootFen: "5r1k/6pp/7N/3Q4/8/8/6PP/6K1 w - - 0 18",
    resolution: {
      runId: "run-1",
      mode: "STANDARD",
      initialSubmissionId: "sub-1",
      initialAuditId: "aud-1",
      finalSubmissionId: "sub-1",
      outcome: "INITIAL_SUCCESS",
      verification: {
        kind: "SUBMISSION",
        submissionId: "sub-1",
        auditId: "aud-1",
      },
      resolvedAtMs: 3000,
      assistanceEventIds: [],
    },
    initialAudit: {
      schemaVersion: "2.0.0",
      auditId: "aud-1",
      submissionId: "sub-1",
      mode: "STANDARD",
      inputSha256: "a".repeat(64),
      evaluatorManifestSha256: "b".repeat(64),
      auditPurpose: "INITIAL",
      sequence: 1,
      createdAtMs: 1000,
      supersedesAuditId: null,
      status: "COMPLETE",
      primaryFault: null,
      faults: [],
      coverage: { required: ["n1"], assessed: ["n1"] },
      grade: null,
      objectiveScore: {
        kind: "CP",
        cp: 120,
        perspective: "ROOT_SIDE",
        bound: "EXACT",
      },
      humanPolicy: null,
    },
    finalAudit: null,
    challenges: [],
    playerLines: [["d5g8", "f8g8", "h6f7"]],
    bestLine: ["d5g8", "f8g8", "h6f7"],
    alternatives: [],
    gradeBreakdown: null,
    summary: "Clean forced mate calculated to the end.",
    ...overrides,
  };
}

describe("Wave 2b receiptModel", () => {
  it("detects exact divergence ply and aligns move prefixes from rootFen", () => {
    const model = buildDivergenceDiffModel({
      rootFen: "5r1k/6pp/7N/3Q4/8/8/6PP/6K1 w - - 0 18",
      attemptLine: ["d5g8", "f8g8", "h6g4"],
      criticalLine: ["d5g8", "f8g8", "h6f7"],
      hasInitialFault: true,
    });
    assert.equal(model.divergencePly, 3);
    assert.equal(model.divergenceCallout, "The lines part on White’s move 19");
    assert.equal(model.cells[0]?.movePrefix, "18.");
    assert.equal(model.cells[1]?.movePrefix, "18…");
    assert.equal(model.cells[2]?.movePrefix, "19.");
    assert.equal(model.cells[0]?.isMatched, true);
    assert.equal(model.cells[2]?.isDivergence, true);
  });

  it("flags horizon cut when Attempt 1 stops short of Verified Critical with an initial fault", () => {
    const model = buildDivergenceDiffModel({
      rootFen: "5r1k/6pp/7N/3Q4/8/8/6PP/6K1 b - - 0 22",
      attemptLine: ["f8f1"],
      criticalLine: ["f8f1", "g1f1"],
      hasInitialFault: true,
    });
    assert.equal(model.divergencePly, 2);
    assert.equal(model.divergenceCallout, "You stopped before White’s move 23");
    assert.equal(model.cells[0]?.movePrefix, "22…");
    assert.equal(model.cells[1]?.movePrefix, "23.");
  });

  it("computes logistic win% and win-probability delta across initial and final audits", () => {
    const rcpt = makeReceipt({
      resolution: {
        ...makeReceipt().resolution,
        outcome: "UNASSISTED_CORRECTION",
      },
      initialAudit: {
        ...makeReceipt().initialAudit,
        objectiveScore: {
          kind: "CP",
          cp: 0,
          perspective: "ROOT_SIDE",
          bound: "EXACT",
        },
      },
      finalAudit: {
        ...makeReceipt().initialAudit,
        auditId: "aud-2",
        objectiveScore: {
          kind: "CP",
          cp: 250,
          perspective: "ROOT_SIDE",
          bound: "EXACT",
        },
      },
    });
    const impact = computeReceiptImpact(rcpt);
    assert.ok(impact.winPct !== null && impact.winPct > 70);
    assert.ok(impact.winDeltaPp !== null && impact.winDeltaPp > 20);
    assert.equal(impact.outcomeTone, "good");
  });

  it("formats post-resolution personal-game provenance and hides when absent", () => {
    assert.equal(formatSourceGameProvenance(undefined), null);
    assert.equal(
      formatSourceGameProvenance(
        { sourceGameId: "sg-1", ply: 35 },
        { platform: "LICHESS", timeControlClass: "RAPID" },
      ),
      "From your Lichess Rapid game, move 18",
    );
    assert.equal(
      formatSourceGameProvenance({ sourceGameId: "sg-2", ply: 24 }),
      "From your imported game, move 12",
    );
  });

  it("derives error class and skills cleanly from fault codes or sound resolution", () => {
    const sound = makeReceipt();
    assert.equal(deriveReceiptErrorClass(sound), "Sound Calculation");
    assert.ok(
      deriveReceiptSkills(sound, "FIND_THE_WIN").tags.includes("Tactics"),
    );

    const faulted = makeReceipt({
      initialAudit: {
        ...makeReceipt().initialAudit,
        primaryFault: "f1",
        faults: [
          {
            faultId: "f1",
            code: "MISSED_OPPONENT_INTERMEZZO",
            nodeId: "n2",
          },
        ],
      },
    });
    assert.equal(deriveReceiptErrorClass(faulted), "Allowed Tactic");
    const skillData = deriveReceiptSkills(faulted, "MIXED");
    assert.ok(skillData.tags.includes("Intermezzo"));
  });

  it("masks Strict OTB candidate tabs so zero coordinate echo appears before commit", () => {
    const masked = formatCandidateTabContent({
      tag: "A",
      moveLabel: "e2-e4",
      evalGlyph: "±",
      plyCount: 2,
      maskNotation: true,
    });
    assert.equal(masked.isMasked, true);
    assert.equal(masked.tag, "A");
    assert.equal(masked.text, "2 moves");
    assert.equal(masked.evalGlyph, "");
    assert.equal(masked.text.includes("e2"), false);
    assert.equal(masked.ariaLabel, "Candidate A, 2 moves");

    const unmasked = formatCandidateTabContent({
      tag: "A",
      moveLabel: "Nf3",
      evalGlyph: "±",
      plyCount: 2,
      maskNotation: false,
    });
    assert.equal(unmasked.isMasked, false);
    assert.equal(unmasked.text, "Nf3");
    assert.equal(unmasked.evalGlyph, "±");
  });
});
