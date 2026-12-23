import { test, expect } from "@playwright/test";

test("progress renders Real Games -> Benchmarks -> Training -> Consistency in strict order with dual-encoded verdicts, Practice separation, provisional badges, and small-sample count honesty", async ({
  page,
}) => {
  await page.goto("/progress?fixture=1");
  await expect(page.getByTestId("progress-screen")).toBeVisible();

  const realGames = page.getByTestId("progress-real-games");
  const benchmarks = page.getByTestId("progress-benchmarks");
  const training = page.getByTestId("progress-training");
  const consistency = page.getByTestId("progress-consistency");

  await expect(realGames).toBeVisible();
  await expect(benchmarks).toBeVisible();
  await expect(training).toBeVisible();
  await expect(consistency).toBeVisible();

  // Strict T-034-03 ordering: Real Games -> Benchmarks -> Training -> Consistency
  const realBox = await realGames.boundingBox();
  const benchBox = await benchmarks.boundingBox();
  const trainBox = await training.boundingBox();
  const consBox = await consistency.boundingBox();
  expect(realBox).not.toBeNull();
  expect(benchBox).not.toBeNull();
  expect(trainBox).not.toBeNull();
  expect(consBox).not.toBeNull();
  expect(realBox!.y).toBeLessThan(benchBox!.y);
  expect(benchBox!.y).toBeLessThan(trainBox!.y);
  expect(trainBox!.y).toBeLessThan(consBox!.y);

  // Dual-encoded verdicts (icon + text) and numeric delta only when IMPROVED/DECLINED
  await expect(
    page.getByTestId("progress-verdict-CHESS_COM-RAPID-RATING"),
  ).toHaveText("↑ Improved");
  await expect(
    page.getByTestId("progress-delta-CHESS_COM-RAPID-RATING"),
  ).toContainText("+82 rating points");

  await expect(
    page.getByTestId("progress-verdict-CHESS_COM-RAPID-OPENING_EXACT"),
  ).toHaveText("— No reliable change yet");
  await expect(
    page.getByTestId("progress-delta-CHESS_COM-RAPID-OPENING_EXACT"),
  ).toHaveCount(0);

  await expect(
    page.getByTestId("progress-verdict-LICHESS-CLASSICAL-CONVERSION"),
  ).toHaveText("○ Not enough data");
  await expect(
    page.getByTestId("progress-delta-LICHESS-CLASSICAL-CONVERSION"),
  ).toHaveCount(0);

  // Training section carries Practice label and no word implying real-game improvement
  const trainingText = await training.innerText();
  expect(trainingText).toContain("Practice");
  expect(trainingText).not.toMatch(/\b(?:improved|improvement|merged)\b/i);

  // Provisional RD / interval badge & small-sample count honesty
  await expect(
    page.getByTestId("progress-provisional-STANDARD-decision"),
  ).toHaveText("Provisional");
  await expect(
    page.getByTestId("progress-rate-STRICT_OTB-NEXT_MOVE"),
  ).toContainText("3 / 4");
  await expect(
    page.getByTestId("progress-rate-STRICT_OTB-NEXT_MOVE"),
  ).not.toContainText("75%");

  // Plain-word pending & abandoned runs line
  await expect(
    page.getByTestId("progress-pending-abandoned-STANDARD"),
  ).toContainText(
    "unfinished, not counted yet; 1 left unfinished, counted as first attempt",
  );

  // Concise Analyst voice check across entire dashboard
  const fullText = await page.getByTestId("progress-screen").innerText();
  expect(fullText).not.toMatch(/AI Coach|Brilliant!/i);
});

test("mobile 390x844 session keeps 1:1 board square and sticky at top without horizontal overflow", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/session/new?fixture=1&mode=STANDARD&preset=start");
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  const boardSurface = page.locator(".c2gm-board-surface");
  await expect(boardSurface).toBeVisible();
  const initialBox = await boardSurface.boundingBox();
  expect(initialBox).not.toBeNull();
  expect(Math.abs(initialBox!.width - initialBox!.height)).toBeLessThanOrEqual(
    1,
  );

  const headerBox = await page.locator(".session-page-header").boundingBox();
  const initialStageBox = await page
    .locator(".capture-board-stage")
    .boundingBox();
  expect(headerBox).not.toBeNull();
  expect(initialStageBox).not.toBeNull();
  // ME-03: Mobile header must not overlap the top of the sticky board stage.
  expect(headerBox!.y + headerBox!.height).toBeLessThanOrEqual(
    initialStageBox!.y + 1,
  );

  const stagePosition = await page
    .locator(".capture-board-stage")
    .evaluate((el) => getComputedStyle(el).position);
  expect(stagePosition).toBe("sticky");

  await page.evaluate(() => window.scrollBy(0, 260));
  const stickyBox = await page.locator(".capture-board-stage").boundingBox();
  const scrolledHeaderBox = await page
    .locator(".session-page-header")
    .boundingBox();
  expect(stickyBox).not.toBeNull();
  expect(stickyBox!.y).toBeGreaterThanOrEqual(0);
  expect(stickyBox!.y).toBeLessThanOrEqual(8);
  if (scrolledHeaderBox) {
    expect(scrolledHeaderBox.y + scrolledHeaderBox.height).toBeLessThanOrEqual(
      stickyBox!.y + 1,
    );
  }

  const noOverflow = await page.evaluate(
    () => document.documentElement.scrollWidth <= window.innerWidth,
  );
  expect(noOverflow).toBe(true);
});
