import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import test from "node:test";

import {
  DEFAULT_DAILY_REVIEW_CAP,
  applyDailyReviewCap,
  buildPlanReasonEntries,
  computeRollingConsistencyRatio,
  resolveDailyReviewCap,
  shouldShowBenchmarkOffer,
} from "../apps/web/src/features/home/home.state.ts";
import { PRIMARY_NAV_ITEMS, matchRoute } from "../apps/web/src/app/router.ts";
import { FixtureApiAdapter } from "../apps/web/src/platform/api.fixture.ts";

function walkFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory()
      ? walkFiles(`${dir}/${entry.name}`)
      : [`${dir}/${entry.name}`],
  );
}

test("applyDailyReviewCap bounds due items at default 12 and computes non-punitive overflow reserve", () => {
  const fifteen = Array.from({ length: 15 }, (_, idx) => ({
    itemId: `item-${idx + 1}`,
  }));
  const capped = applyDailyReviewCap(fifteen, DEFAULT_DAILY_REVIEW_CAP);
  assert.equal(capped.activeDue.length, 12);
  assert.equal(capped.overflowCount, 3);

  const custom = applyDailyReviewCap(fifteen, 6);
  assert.equal(custom.activeDue.length, 6);
  assert.equal(custom.overflowCount, 9);

  const underCap = applyDailyReviewCap(fifteen.slice(0, 5), 12);
  assert.equal(underCap.activeDue.length, 5);
  assert.equal(underCap.overflowCount, 0);

  assert.equal(resolveDailyReviewCap(undefined), 12);
  assert.equal(resolveDailyReviewCap(0), 12);
  assert.equal(resolveDailyReviewCap(20), 20);
});

test("computeRollingConsistencyRatio computes 14-day rolling label independent of week ordering", () => {
  const empty = computeRollingConsistencyRatio([]);
  assert.deepEqual(empty, { activeDays: 0, windowDays: 14, label: "0/14d" });

  const twoWeeks = computeRollingConsistencyRatio([
    {
      weekStart: "2026-11-30",
      targetDays: 6,
      activeDays: 6,
      met: true,
      inProgress: false,
    },
    {
      weekStart: "2026-12-07",
      targetDays: 6,
      activeDays: 6,
      met: true,
      inProgress: true,
    },
    {
      weekStart: "2026-11-23",
      targetDays: 4,
      activeDays: 4,
      met: true,
      inProgress: false,
    },
  ]);
  assert.deepEqual(twoWeeks, {
    activeDays: 12,
    windowDays: 14,
    label: "12/14d",
  });
});

test("shouldShowBenchmarkOffer requires calibrationCompleted, no baseline, and not declined", () => {
  assert.equal(
    shouldShowBenchmarkOffer(
      { calibrationCompleted: false, hasBenchmarkBaseline: false },
      false,
    ),
    false,
  );
  assert.equal(
    shouldShowBenchmarkOffer(
      { calibrationCompleted: true, hasBenchmarkBaseline: true },
      false,
    ),
    false,
  );
  assert.equal(
    shouldShowBenchmarkOffer(
      { calibrationCompleted: true, hasBenchmarkBaseline: false },
      true,
    ),
    false,
  );
  assert.equal(
    shouldShowBenchmarkOffer(
      { calibrationCompleted: true, hasBenchmarkBaseline: false },
      false,
    ),
    true,
  );
  assert.equal(shouldShowBenchmarkOffer(null, false), false);
});

test("buildPlanReasonEntries converts server reason codes without disclosing upcoming themes", async () => {
  const api = new FixtureApiAdapter();
  await api.ensureSession();
  const planRes = await api.createPlan({
    commandKey: "cmd-test-plan",
    minutes: 25,
  });
  assert.equal(planRes.ok, true);
  const summary = buildPlanReasonEntries(planRes.data);
  assert.ok(summary.skillEntries.length > 0);
  assert.ok(summary.depthEntries.length > 0);
  assert.equal(summary.overrideSummary, null);

  const combinedText = [
    ...summary.skillEntries.map((e) => `${e.label} ${e.prose}`),
    ...summary.depthEntries.map((e) => `${e.label} ${e.prose}`),
  ].join(" ");
  assert.doesNotMatch(combinedText, /rook_endgame_activity|fork|intermezzo/i);

  const overridden = await api.overridePlan(planRes.data.planId, {
    commandKey: "cmd-test-override",
    skills: ["ENDGAME"],
    depths: ["DEEP_ANALYSIS"],
  });
  assert.equal(overridden.ok, true);
  const overrideSummary = buildPlanReasonEntries(overridden.data);
  assert.match(overrideSummary.overrideSummary ?? "", /Endgame/);
  assert.match(overrideSummary.overrideSummary ?? "", /Deep Analysis/);
});

test("router matches /archive and /sessions/:sessionId/summary and exposes 5 primary nav items", () => {
  assert.deepEqual(matchRoute("/archive"), { kind: "archive" });
  assert.deepEqual(matchRoute("/sessions/sess-fixture-daily-1/summary"), {
    kind: "sessionSummary",
    sessionId: "sess-fixture-daily-1",
  });
  assert.deepEqual(
    PRIMARY_NAV_ITEMS.map((item) => item.label),
    ["Today", "Progress", "Games", "Archive", "Settings"],
  );
});

test("FixtureApiAdapter archive runs resolve receipts and removeKeptItem clears due review items", async () => {
  const api = new FixtureApiAdapter();
  await api.ensureSession();

  const archiveRes = await api.listArchive({ limit: 20 });
  assert.equal(archiveRes.ok, true);
  assert.ok(archiveRes.data.items.length > 0);

  const firstRunId = archiveRes.data.items[0].runId;
  const receiptRes = await api.getReceipt(firstRunId);
  assert.equal(receiptRes.ok, true);
  assert.equal(receiptRes.data.stage, "RECEIPT");

  const homeBefore = await api.getHome();
  assert.equal(homeBefore.ok, true);
  const firstDueId = homeBefore.data.dueReviews.items[0].itemId;
  assert.ok(firstDueId);

  const rmRes = await api.removeKeptItem(firstDueId);
  assert.equal(rmRes.ok, true);
  const homeAfter = await api.getHome();
  assert.equal(homeAfter.ok, true);
  assert.equal(
    homeAfter.data.dueReviews.total,
    homeBefore.data.dueReviews.total - 1,
  );
});

test("features/ contains zero direct mode string comparisons and zero forbidden analyst copy", () => {
  const modeComparison =
    /(?:===|!==|==|!=)\s*["'](?:GUIDED|STANDARD|STRICT_OTB)["']|["'](?:GUIDED|STANDARD|STRICT_OTB)["']\s*(?:===|!==|==|!=)|case\s+["'](?:GUIDED|STANDARD|STRICT_OTB)["']\s*:/;
  const forbiddenCopy = /AI Coach|Brilliant!/i;

  for (const file of walkFiles("apps/web/src/features")) {
    const source = readFileSync(file, "utf8");
    assert.equal(
      modeComparison.test(source),
      false,
      `Direct mode comparison in ${file}`,
    );
    assert.equal(
      forbiddenCopy.test(source),
      false,
      `Forbidden copy in ${file}`,
    );
  }
});
