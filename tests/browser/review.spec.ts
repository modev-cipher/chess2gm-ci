import { test, expect } from "@playwright/test";

test("sound first try: blind check stays neutral -> 5-band 20-second receipt", async ({
  page,
}) => {
  await page.goto(
    "/session/new?fixture=1&mode=STANDARD&preset=start&scenario=sound",
  );
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();

  await page.getByTestId("commit-submit").click();
  await page.getByTestId("reminder-confirm").click();

  const blindCheck = page.getByTestId("review-blind-check");
  await expect(blindCheck).toBeVisible();
  const blindText = await blindCheck.innerText();
  expect(blindText).not.toMatch(/correct|blunder|fault|win probability|cp/i);

  await page.getByTestId("blind-check-confirm").click();

  const receipt = page.getByTestId("analysis-receipt");
  await expect(receipt).toBeVisible();
  await expect(page.getByTestId("receipt-outcome-chip")).toContainText(
    "Initial success",
  );
  await expect(page.getByTestId("receipt-band-impact")).toBeVisible();
  await expect(page.getByTestId("receipt-band-diff")).toBeVisible();
  await expect(page.getByTestId("receipt-band-takeaway")).toBeVisible();
  await expect(page.getByTestId("receipt-band-skills")).toBeVisible();
  await expect(page.getByTestId("receipt-band-actions")).toBeVisible();
});

test("flawed -> blind check -> self-check (zero spoiler) -> reload -> unassisted repair -> receipt", async ({
  page,
}) => {
  await page.goto(
    "/session/new?fixture=1&mode=STRICT_OTB&preset=start&scenario=flawed",
  );
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();
  await page.getByTestId("draft-save-now").click();
  await expect(page.getByTestId("draft-sync-status")).toContainText(
    "Draft saved",
  );

  await page.getByTestId("commit-submit").click();

  const blindCheck = page.getByTestId("review-blind-check");
  await expect(blindCheck).toBeVisible();
  await page.getByTestId("blind-check-confirm").click();

  const selfCheck = page.getByTestId("review-self-check");
  await expect(selfCheck).toBeVisible();
  const selfText = await selfCheck.innerText();
  expect(selfText).not.toMatch(/e2e4|ply 1|MISSED_|breakdownNodeId/i);

  // Reload preserves durable SELF_CHECK stage
  await page.reload();
  await expect(page.getByTestId("review-self-check")).toBeVisible();

  // Edit & retry unassisted with a new candidate move
  await page.getByTestId("self-check-edit").click();
  await expect(page.getByTestId("tree-navigator")).toBeVisible();
  await page.getByTestId("tree-fork-root").click();
  await page.locator('.c2gm-board-square[data-square="d2"]').click();
  await page.locator('.c2gm-board-square[data-square="d4"]').click();
  await page.getByTestId("tree-commit-candidate-n2").click();
  await page.getByTestId("commit-submit").click();

  const receipt = page.getByTestId("analysis-receipt");
  await expect(receipt).toBeVisible();
  await expect(page.getByTestId("receipt-outcome-chip")).toContainText(
    "Unassisted correction",
  );
  await expect(page.getByTestId("receipt-error-class")).toContainText(
    "Allowed Tactic",
  );
});

test("history scrubber replays last 4 plies with dimmed board and Escape returns to root", async ({
  page,
}) => {
  const startFen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
  const rootAfter4Fen =
    "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3";

  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "GUEST", principalId: "guest-hist-1" }),
    }),
  );
  await page.route("**/api/runs", (route) =>
    route.fulfill({
      status: 201,
      contentType: "application/json",
      body: JSON.stringify({
        runId: "run-http-hist-1",
        mode: "STANDARD",
        drill: "MIXED",
        position: {
          positionId: "pos-hist-1",
          rootFen: rootAfter4Fen,
          history: {
            startFen,
            moves: ["e2e4", "e7e5", "g1f3", "b8c6"],
            completeness: "COMPLETE",
          },
        },
        runContext: {
          purpose: "PRACTICE",
          effectiveReviewPolicy: "STAGED",
          countsTowardMastery: false,
        },
        exercise: null,
      }),
    }),
  );
  await page.route("**/api/runs/run-http-hist-1/draft", (route) =>
    route.fulfill({
      status: 404,
      contentType: "application/json",
      body: JSON.stringify({ error: { code: "NOT_FOUND", retryable: false } }),
    }),
  );
  await page.route("**/api/runs/run-http-hist-1/review", (route) =>
    route.fulfill({
      status: 404,
      contentType: "application/json",
      body: JSON.stringify({ error: { code: "NOT_FOUND", retryable: false } }),
    }),
  );

  await page.goto("/session/new?mode=STANDARD&shell=legacy");
  await expect(page).toHaveURL(/\/session\/run-http-hist-1/);

  const scrubber = page.getByTestId("history-scrubber");
  await expect(scrubber).toBeVisible();
  await expect(page.getByTestId("history-replay-btn")).toContainText(
    "Replay last 4 plies",
  );

  await page.getByTestId("history-replay-btn").click();
  await expect(page.locator('.c2gm-board[data-dimmed="true"]')).toHaveCount(1);
  await expect(page.getByTestId("return-to-root-btn")).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(page.locator('.c2gm-board[data-dimmed="true"]')).toHaveCount(0);
  await expect(page.getByTestId("return-to-root-btn")).toHaveCount(0);
});

test("immediate review renders decision/justification chips concisely", async ({
  page,
}) => {
  await page.goto(
    "/session/new?fixture=1&mode=STRICT_OTB&preset=start&scenario=immediate",
  );
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();
  await page.getByTestId("commit-submit").click();

  const imm = page.getByTestId("immediate-review");
  await expect(imm).toBeVisible();
  await expect(page.getByTestId("immediate-decision")).toContainText("FULL");
  await expect(page.getByTestId("immediate-justification")).toContainText(
    "FULL",
  );
});

test("CR-01 & HI-04: Strict OTB masks CommitBar pre-commit, reveals Pinpoint post-commit, and ignores capture hotkeys in review stages", async ({
  page,
}) => {
  await page.goto(
    "/session/new?fixture=1&scenario=flawed&mode=STRICT_OTB&preset=start",
  );
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();

  // HI-04 pre-commit: CommitBar must mask raw UCI notation in STRICT_OTB.
  await expect(page.getByTestId("commit-candidate-summary")).toContainText(
    "•••",
  );
  await expect(page.getByTestId("commit-candidate-summary")).not.toContainText(
    "e2e4",
  );

  await page.getByTestId("commit-submit").click();
  await expect(page.getByTestId("review-blind-check")).toBeVisible();

  // CR-01: Reloading into BLIND_CHECK resets commitState to IDLE; Backspace & Cmd/Ctrl+Enter
  // must NOT mutate hidden tree or trigger unintended submissions.
  await page.reload();
  await expect(page.getByTestId("review-blind-check")).toBeVisible();
  await page.keyboard.press("Backspace");
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(page.getByTestId("review-blind-check")).toBeVisible();

  await page.getByTestId("blind-check-confirm").click();
  await expect(page.getByTestId("review-self-check")).toBeVisible();

  // Reveal Pinpoint via 450ms press-and-hold.
  const pinpointBtn = page.getByTestId("hint-pinpoint-btn");
  await pinpointBtn.scrollIntoViewIfNeeded();
  const box = await pinpointBtn.boundingBox();
  expect(box).not.toBeNull();
  await page.mouse.move(box!.x + box!.width / 2, box!.y + box!.height / 2);
  await page.mouse.down();
  await page.waitForTimeout(520);
  await page.mouse.up();

  await expect(page.getByTestId("review-pinpoint")).toBeVisible();
  // HI-04 post-commit: PinpointPanel must reveal committed move notation instead of "•••".
  await expect(page.getByTestId("review-pinpoint")).not.toContainText("•••");
});
