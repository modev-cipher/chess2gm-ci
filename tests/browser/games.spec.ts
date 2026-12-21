import { test, expect } from "@playwright/test";

test("games supports simultaneous platform linking, sync health states, cancel, and force resync", async ({
  page,
}) => {
  await page.goto("/games?fixture=1");
  await expect(page.getByTestId("games-screen")).toBeVisible();

  // Simultaneous side-by-side linking inputs + ownership notice
  await expect(page.getByTestId("games-link-chesscom")).toBeVisible();
  await expect(page.getByTestId("games-link-lichess")).toBeVisible();
  await expect(page.getByTestId("games-ownership-notice")).toContainText(
    "Public username lookup is not proof of account ownership.",
  );

  // Sync Health panel visible right below linking
  const syncPanel = page.getByTestId("sync-health-panel");
  await expect(syncPanel).toBeVisible();
  await expect(page.getByTestId("sync-last-synced")).not.toHaveText(
    "Not synced yet",
  );

  // 1. Chess.com complete sync + Force Resync
  await page.getByTestId("games-chesscom-username").fill("club_improver");
  await page.getByTestId("games-chesscom-sync-btn").click();
  await expect(page.getByTestId("sync-health-status")).toHaveAttribute(
    "data-sync-state",
    "COMPLETE",
    { timeout: 5000 },
  );
  await expect(page.getByTestId("sync-imported-count")).toHaveText("28");
  await expect(page.getByTestId("sync-skipped-count")).toHaveText("1");

  await page.getByTestId("sync-force-resync-btn").click();
  await expect(page.getByTestId("sync-health-status")).toHaveAttribute(
    "data-sync-state",
    "COMPLETE",
    { timeout: 5000 },
  );

  // 2. Lichess rate-limited wait (not failure) -> completes
  await page.getByTestId("games-lichess-username").fill("rate_limited");
  await page.getByTestId("games-lichess-sync-btn").click();
  await expect(page.getByTestId("sync-health-status")).toHaveAttribute(
    "data-sync-state",
    "RATE_LIMITED",
    { timeout: 5000 },
  );
  await expect(page.getByTestId("sync-health-status")).toContainText(
    "Waiting on provider rate limit",
  );
  await expect(page.getByTestId("sync-health-error")).toHaveCount(0);
  await expect(page.getByTestId("sync-health-status")).toHaveAttribute(
    "data-sync-state",
    "COMPLETE",
    { timeout: 5000 },
  );

  // 3. Unknown handle shows explicit failure notice
  await page.getByTestId("games-chesscom-username").fill("unknown_handle");
  await page.getByTestId("games-chesscom-sync-btn").click();
  await expect(page.getByTestId("sync-health-status")).toHaveAttribute(
    "data-sync-state",
    "FAILED",
    { timeout: 5000 },
  );
  await expect(page.getByTestId("sync-health-error")).toContainText(
    "UNKNOWN_HANDLE",
  );

  // 4. Cancel an active queued import
  await page.getByTestId("games-lichess-username").fill("cancel_target");
  await page.getByTestId("games-lichess-sync-btn").click();
  await page.getByTestId("sync-cancel-btn").click();
  await expect(page.getByTestId("sync-health-status")).toHaveAttribute(
    "data-sync-state",
    "CANCELLED",
  );
  await expect(page.getByTestId("sync-health-notice")).toContainText(
    "Import canceled",
  );
});

test("games filter toggles bullet/short aborts, neutral personal queue opens Stage 1 with HistoryScrubber, and archive opens receipt", async ({
  page,
}) => {
  await page.goto("/games?fixture=1");

  // Default filter excludes Bullet & <20-ply aborts
  const filterCheckbox = page.getByTestId("games-filter-bullet-aborts");
  await expect(filterCheckbox).toBeChecked();
  await expect(page.getByTestId("game-row-game-fixture-rapid-1")).toBeVisible();
  await expect(page.getByTestId("game-row-game-fixture-bullet-1")).toHaveCount(
    0,
  );
  await expect(page.getByTestId("game-row-game-fixture-abort-1")).toHaveCount(
    0,
  );

  // Uncheck filter -> reveals Bullet and short abort games
  await filterCheckbox.uncheck();
  await expect(
    page.getByTestId("game-row-game-fixture-bullet-1"),
  ).toBeVisible();
  await expect(page.getByTestId("game-row-game-fixture-abort-1")).toBeVisible();

  // Analyze unanalyzed game
  await page.getByTestId("game-analyze-game-fixture-rapid-2").click();
  await expect(
    page.getByTestId("game-analysis-state-game-fixture-rapid-2"),
  ).toHaveText("Analyzed");

  // Neutral personal queue: zero game result, opponent, theme, or ply spoilers
  const personalQueue = page.getByTestId("personal-queue");
  await expect(personalQueue).toBeVisible();
  const queueText = await personalQueue.innerText();
  expect(queueText).toContain("Position #1");
  expect(queueText).toContain("Unattempted");
  expect(queueText).toContain("Attempted");
  expect(queueText).not.toMatch(
    /1-0|0-1|1\/2-1\/2|intermezzo|rook_endgame|opponent/i,
  );

  // Train position (pos-fixture-2 has 4-ply history) -> Stage 1 with HistoryScrubber
  await page.getByTestId("personal-train-ev-personal-3").click();
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);
  await expect(page.getByTestId("history-scrubber")).toBeVisible();
  await expect(page.getByTestId("history-replay-btn")).toContainText(
    "Replay last 4 plies",
  );

  // Archive opens resolved Receipt
  await page.getByRole("link", { name: "Archive" }).click();
  await expect(page.getByTestId("archive-screen")).toBeVisible();
  await page
    .getByTestId("archive-entry-run-fixture-arch-1")
    .locator("a")
    .click();
  await expect(page.getByTestId("analysis-receipt")).toBeVisible();
});
