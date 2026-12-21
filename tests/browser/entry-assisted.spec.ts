import { test, expect, type Page } from "@playwright/test";

async function squareCenter(page: Page, square: string) {
  const locator = page.locator(`.c2gm-board-square[data-square="${square}"]`);
  await locator.scrollIntoViewIfNeeded();
  const box = await locator.boundingBox();
  expect(box).not.toBeNull();
  return {
    x: box!.x + box!.width / 2,
    y: box!.y + box!.height / 2,
  };
}

async function dragSquare(page: Page, from: string, to: string) {
  const start = await squareCenter(page, from);
  const end = await squareCenter(page, to);
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(end.x, end.y, { steps: 5 });
  await page.mouse.up();
}

test("Guided and Standard reject the same illegal tap and drag with one neutral message", async ({
  page,
}) => {
  const expectedMessage = "That move is not legal from this position.";

  for (const mode of ["GUIDED", "STANDARD"] as const) {
    await page.goto(`/dev/capture?mode=${mode}&preset=start`);

    // Illegal tap: g1 -> e2
    await page.locator('.c2gm-board-square[data-square="g1"]').click();
    await page.locator('.c2gm-board-square[data-square="e2"]').click();
    await expect(page.getByTestId("capture-rejection")).toHaveText(
      expectedMessage,
    );
    await expect(page.locator(".capture-line-item")).toHaveCount(0);

    // Illegal drag: g1 -> e2
    await dragSquare(page, "g1", "e2");
    await expect(page.getByTestId("capture-rejection")).toHaveText(
      expectedMessage,
    );
    await expect(page.locator(".capture-line-item")).toHaveCount(0);

    // Illegal blocked-ray drag: f1 -> c4
    await dragSquare(page, "f1", "c4");
    await expect(page.getByTestId("capture-rejection")).toHaveText(
      expectedMessage,
    );
    await expect(page.locator(".capture-line-item")).toHaveCount(0);
  }
});

test("Guided castling, en passant, disambiguation, and persistent ghost pieces", async ({
  page,
}) => {
  // Castling by king drag
  await page.goto("/dev/capture?mode=GUIDED&preset=castling");
  await dragSquare(page, "e1", "g1");
  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator(".capture-line-item").nth(0)).toContainText("e1g1");
  await expect(
    page.locator('[data-overlay="ghost"][data-square="g1"][data-piece="wK"]'),
  ).toHaveCount(1);
  await expect(
    page.locator('[data-overlay="ghost"][data-square="f1"][data-piece="wR"]'),
  ).toHaveCount(1);
  await expect(page.locator('[data-overlay="arrow"]')).toHaveCount(1);

  // En passant by destination tap
  await page.goto("/dev/capture?mode=GUIDED&preset=en-passant");
  await page.locator('.c2gm-board-square[data-square="d6"]').click();
  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator(".capture-line-item").nth(0)).toContainText("e5d6");

  // Disambiguation chooser
  await page.goto("/dev/capture?mode=GUIDED&preset=disambiguation");
  await page.locator('.c2gm-board-square[data-square="d3"]').click();
  const disambig = page.getByTestId("disambiguation-chooser");
  await expect(disambig).toBeVisible();
  await disambig.locator('[data-origin-square="f2"]').click();
  await expect(disambig).toHaveCount(0);
  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator(".capture-line-item").nth(0)).toContainText("f2d3");
});

test("Standard promotion chooser with Escape cancel and fading trace without ghost pieces", async ({
  page,
}) => {
  await page.goto("/dev/capture?mode=STANDARD&preset=promotion");

  await dragSquare(page, "a7", "a8");
  const promo = page.getByTestId("promotion-chooser");
  await expect(promo).toBeVisible();
  const choiceOrder = await promo
    .locator("[data-promotion-piece]")
    .evaluateAll((els) =>
      els.map((e) => e.getAttribute("data-promotion-piece")),
    );
  expect(choiceOrder).toEqual(["q", "r", "b", "n"]);

  // Escape closes chooser with no node added
  await page.keyboard.press("Escape");
  await expect(promo).toHaveCount(0);
  await expect(page.locator(".capture-line-item")).toHaveCount(0);

  // Drag again and choose knight underpromotion
  await dragSquare(page, "a7", "a8");
  await expect(promo).toBeVisible();
  await promo.locator('[data-promotion-piece="n"]').click();
  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator(".capture-line-item").nth(0)).toContainText(
    "a7a8n",
  );

  // Standard renders a single transient neutral confirmation arrow, zero ghost pieces or persistent highlights, and fades after TRACE_FADE_MS (600ms)
  await expect(page.locator('[data-overlay="ghost"]')).toHaveCount(0);
  await expect(
    page.locator('[data-overlay="arrow"][data-tone="neutral"]'),
  ).toHaveCount(1);
  await expect(page.locator('[data-overlay="highlight"]')).toHaveCount(0);

  await page.waitForTimeout(750);
  await expect(page.locator("[data-overlay]")).toHaveCount(0);
});
