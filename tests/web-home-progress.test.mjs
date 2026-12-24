import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import test from "node:test";

import {
  DEFAULT_DAILY_REVIEW_CAP,
  applyDailyReviewCap,
  computeRollingConsistencyRatio,
  shouldShowBenchmarkOffer,
} from "../apps/web/src/features/home/home.state.ts";
import {
  filterGamesList,
  formatAnalysisStateLabel,
  formatSyncHealthStatus,
  summarizeImportCounts,
} from "../apps/web/src/features/games/games.state.ts";
import {
  formatBoundedRate,
  formatPendingAbandonedLine,
  formatVerdictLabel,
  isProvisionalEstimate,
} from "../apps/web/src/features/progress/progress.state.ts";
import { FixtureApiAdapter } from "../apps/web/src/platform/api.fixture.ts";

function walkFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory()
      ? walkFiles(`${dir}/${entry.name}`)
      : [`${dir}/${entry.name}`],
  );
}

test("applyDailyReviewCap enforces default cap of 12 and computes overflow reserve", () => {
  const eighteen = Array.from({ length: 18 }, (_, i) => ({
    itemId: `rev-${i + 1}`,
  }));
  const defaultCapped = applyDailyReviewCap(eighteen);
  assert.equal(DEFAULT_DAILY_REVIEW_CAP, 12);
  assert.equal(defaultCapped.activeDue.length, 12);
  assert.equal(defaultCapped.overflowCount, 6);

  const customCapped = applyDailyReviewCap(eighteen, 8);
  assert.equal(customCapped.activeDue.length, 8);
  assert.equal(customCapped.overflowCount, 10);

  const exactCapped = applyDailyReviewCap(eighteen.slice(0, 12), 12);
  assert.equal(exactCapped.activeDue.length, 12);
  assert.equal(exactCapped.overflowCount, 0);
});

test("computeRollingConsistencyRatio computes 14-day rolling active ratio", () => {
  assert.deepEqual(computeRollingConsistencyRatio([]), {
    activeDays: 0,
    windowDays: 14,
    label: "0/14d",
  });

  const ratio = computeRollingConsistencyRatio([
    {
      weekStart: "2026-11-30",
      targetDays: 4,
      activeDays: 4,
      met: true,
      inProgress: false,
    },
    {
      weekStart: "2026-12-07",
      targetDays: 4,
      activeDays: 3,
      met: false,
      inProgress: true,
    },
    {
      weekStart: "2026-11-23",
      targetDays: 4,
      activeDays: 5,
      met: true,
      inProgress: false,
    },
  ]);
  assert.deepEqual(ratio, {
    activeDays: 7,
    windowDays: 14,
    label: "7/14d",
  });
});

test("shouldShowBenchmarkOffer gates strictly on calibration, no baseline, and not declined", () => {
  assert.equal(
    shouldShowBenchmarkOffer(
      { calibrationCompleted: false, hasBenchmarkBaseline: false },
      false,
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
  assert.equal(
    shouldShowBenchmarkOffer(
      { calibrationCompleted: true, hasBenchmarkBaseline: false },
      true,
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
});

test("filterGamesList excludes Bullet and <20-ply aborts using totalPlies without hiding mid-analysis long games", () => {
  const sampleGames = [
    {
      sourceGameId: "g-rapid",
      timeControlClass: "RAPID",
      pliesDone: 74,
      totalPlies: 74,
      analysisState: "COMPLETE",
    },
    {
      sourceGameId: "g-classical-mid",
      timeControlClass: "CLASSICAL",
      pliesDone: 12,
      totalPlies: 88,
      analysisState: "RUNNING",
    },
    {
      sourceGameId: "g-waiting-budget",
      timeControlClass: "RAPID",
      pliesDone: 8,
      totalPlies: 64,
      analysisState: "WAITING_FOR_BUDGET",
    },
    {
      sourceGameId: "g-bullet",
      timeControlClass: "BULLET",
      pliesDone: 62,
      totalPlies: 62,
      analysisState: "COMPLETE",
    },
    {
      sourceGameId: "g-abort-unanalyzed",
      timeControlClass: "BLITZ",
      pliesDone: 0,
      totalPlies: 6,
      analysisState: "NOT_QUEUED",
    },
    {
      sourceGameId: "g-legacy-complete-abort",
      timeControlClass: "BLITZ",
      pliesDone: 19,
      analysisState: "COMPLETE",
    },
    {
      sourceGameId: "g-boundary-20",
      timeControlClass: "BLITZ",
      pliesDone: 20,
      totalPlies: 20,
      analysisState: "COMPLETE",
    },
    {
      sourceGameId: "g-unparsed",
      timeControlClass: "RAPID",
      pliesDone: 0,
      analysisState: "NOT_QUEUED",
    },
  ];

  const defaultFiltered = filterGamesList(sampleGames, {
    excludeBulletAndAborts: true,
  });
  assert.deepEqual(
    defaultFiltered.map((g) => g.sourceGameId),
    [
      "g-rapid",
      "g-classical-mid",
      "g-waiting-budget",
      "g-boundary-20",
      "g-unparsed",
    ],
  );

  const allShown = filterGamesList(sampleGames, {
    excludeBulletAndAborts: false,
  });
  assert.equal(allShown.length, sampleGames.length);

  assert.equal(
    formatAnalysisStateLabel("WAITING_FOR_BUDGET"),
    "Waiting for daily budget",
  );
  assert.equal(formatAnalysisStateLabel("PARTIAL"), "Partially analyzed");
  assert.equal(formatAnalysisStateLabel("CANCELLED"), "Cancelled");
});

test("formatSyncHealthStatus maps all import states and keeps RATE_LIMITED waiting, not failure", () => {
  const rateLimited = formatSyncHealthStatus({
    state: "QUEUED",
    errorCode: "RATE_LIMITED",
  });
  assert.equal(rateLimited.statusKey, "RATE_LIMITED");
  assert.equal(rateLimited.label, "Waiting on provider rate limit");
  assert.equal(rateLimited.isFailure, false);
  assert.equal(rateLimited.isWaiting, true);

  const directRateLimit = formatSyncHealthStatus({ state: "RATE_LIMITED" });
  assert.equal(directRateLimit.label, "Waiting on provider rate limit");
  assert.equal(directRateLimit.isFailure, false);

  assert.equal(formatSyncHealthStatus({ state: "QUEUED" }).isWaiting, true);
  assert.equal(formatSyncHealthStatus({ state: "RUNNING" }).isFailure, false);
  assert.equal(formatSyncHealthStatus({ state: "COMPLETE" }).isFailure, false);
  assert.equal(formatSyncHealthStatus({ state: "CANCELLED" }).isFailure, false);
  assert.equal(formatSyncHealthStatus({ state: "CANCELED" }).isFailure, false);

  const failed = formatSyncHealthStatus({
    state: "FAILED",
    errorCode: "UNKNOWN_HANDLE",
  });
  assert.equal(failed.isFailure, true);
  assert.match(failed.label, /failed/i);

  assert.deepEqual(
    summarizeImportCounts({
      fetched: 32,
      stored: 28,
      duplicates: 2,
      unsupported: 1,
      refused: 1,
    }),
    {
      importedCount: 28,
      skippedUnsupportedCount: 1,
      fetchedCount: 32,
      duplicateCount: 2,
      refusedCount: 1,
    },
  );
});

test("progress.state helpers enforce dual-encoded verdicts, small-sample suppression, provisional checks, and plain pending/abandoned copy", () => {
  assert.deepEqual(formatVerdictLabel("IMPROVED"), {
    verdict: "IMPROVED",
    icon: "↑",
    label: "Improved",
    text: "↑ Improved",
  });
  assert.deepEqual(formatVerdictLabel("DECLINED"), {
    verdict: "DECLINED",
    icon: "↓",
    label: "Declined",
    text: "↓ Declined",
  });
  assert.deepEqual(formatVerdictLabel("NO_RELIABLE_CHANGE"), {
    verdict: "NO_RELIABLE_CHANGE",
    icon: "—",
    label: "No reliable change yet",
    text: "— No reliable change yet",
  });
  assert.deepEqual(formatVerdictLabel("NOT_ENOUGH_DATA"), {
    verdict: "NOT_ENOUGH_DATA",
    icon: "○",
    label: "Not enough data",
    text: "○ Not enough data",
  });

  assert.equal(
    formatBoundedRate({
      numerator: 3,
      denominator: 4,
      rate: null,
      belowMinSample: true,
    }),
    "3 / 4",
  );
  assert.equal(
    formatBoundedRate({
      numerator: 3,
      denominator: 4,
      rate: 0.75,
      belowMinSample: true,
    }),
    "3 / 4",
  );
  assert.equal(
    formatBoundedRate({
      numerator: 9,
      denominator: 12,
      rate: 0.75,
      belowMinSample: false,
    }),
    "75% (n=12)",
  );

  assert.equal(
    isProvisionalEstimate({
      status: "PROVISIONAL",
      assessedSample: 30,
      minSample: 8,
      intervalLow: 0.65,
      intervalHigh: 0.83,
    }),
    true,
  );
  assert.equal(
    isProvisionalEstimate({
      status: "READY",
      assessedSample: 5,
      minSample: 8,
      intervalLow: 0.5,
      intervalHigh: 0.9,
    }),
    true,
  );
  assert.equal(
    isProvisionalEstimate({
      status: "NOT_ENOUGH_DATA",
      assessedSample: 0,
      minSample: 8,
      intervalLow: null,
      intervalHigh: null,
    }),
    true,
  );
  assert.equal(
    isProvisionalEstimate({
      status: "READY",
      assessedSample: 20,
      minSample: 8,
      intervalLow: 0.4,
      intervalHigh: 0.72,
    }),
    true,
  );
  assert.equal(
    isProvisionalEstimate({
      status: "READY",
      assessedSample: 20,
      minSample: 8,
      intervalLow: 0.65,
      intervalHigh: 0.83,
    }),
    false,
  );

  assert.equal(
    formatPendingAbandonedLine(3, 2),
    "3 unfinished, not counted yet; 2 left unfinished, counted as first attempts",
  );
  assert.equal(
    formatPendingAbandonedLine(0, 1),
    "0 unfinished, not counted yet; 1 left unfinished, counted as first attempt",
  );
});

test("FixtureApiAdapter covers getHome, listArchive, listGames, neutral listPersonal, and separated getProgressSummary", async () => {
  const api = new FixtureApiAdapter();
  await api.ensureSession();

  const homeRes = await api.getHome();
  assert.equal(homeRes.ok, true);
  assert.equal(homeRes.data.dueReviews.total, 15);
  assert.ok(homeRes.data.resumableSession);

  const archiveRes = await api.listArchive({ limit: 20 });
  assert.equal(archiveRes.ok, true);
  assert.ok(archiveRes.data.items.length > 0);

  const gamesRes = await api.listGames({ limit: 50 });
  assert.equal(gamesRes.ok, true);
  assert.ok(gamesRes.data.games.some((g) => g.timeControlClass === "BULLET"));
  assert.ok(
    gamesRes.data.games.some((g) => g.pliesDone > 0 && g.pliesDone < 20),
  );

  const personalRes = await api.listPersonal();
  assert.equal(personalRes.ok, true);
  assert.ok(personalRes.data.items.length > 0);
  for (const item of personalRes.data.items) {
    assert.deepEqual(
      Object.keys(item).sort(),
      ["attempted", "createdAt", "exerciseVersionId", "positionId"],
      "Personal queue items must not expose game result, opponent, theme, or ply spoilers",
    );
    assert.equal("gameResult" in item, false);
    assert.equal("opponent" in item, false);
    assert.equal("opponentRating" in item, false);
    assert.equal("theme" in item, false);
    assert.equal("ply" in item, false);
  }

  const progressRes = await api.getProgressSummary();
  assert.equal(progressRes.ok, true);
  assert.ok(progressRes.data.realGames.length > 0);
  assert.ok(progressRes.data.benchmarks.length > 0);
  assert.ok(progressRes.data.training.length > 0);
  assert.equal("mergedScore" in progressRes.data, false);
  assert.equal("overallScore" in progressRes.data, false);
  for (const modeEntry of progressRes.data.training) {
    assert.equal(modeEntry.kindOfResult, "TRAINING_PRACTICE");
    assert.match(modeEntry.practiceLabel, /Practice/i);
  }
});

test("games and progress feature modules contain zero direct mode string comparisons and zero forbidden copy", () => {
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
