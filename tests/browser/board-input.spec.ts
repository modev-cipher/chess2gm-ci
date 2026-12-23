import { test, expect, type Page } from "@playwright/test";

async function squareCenter(page: Page, square: string) {
  const box = await page
    .locator(`.c2gm-board-square[data-square="${square}"]`)
    .boundingBox();
  expect(box).not.toBeNull();
  return {
    x: box!.x + box!.width / 2,
    y: box!.y + box!.height / 2,
  };
}

test("board supports mouse tap, drag, outside-board cancel, and pointercancel", async ({
  page,
}) => {
  await page.goto("/dev/capture?mode=GUIDED&preset=start");

  // Mouse tap e2 -> e4
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator(".capture-line-item").nth(0)).toContainText("e2e4");

  // Mouse drag e7 -> e5
  const e7 = await squareCenter(page, "e7");
  const e5 = await squareCenter(page, "e5");
  await page.mouse.move(e7.x, e7.y);
  await page.mouse.down();
  await page.mouse.move(e5.x, e5.y, { steps: 5 });
  await page.mouse.up();
  await expect(page.locator(".capture-line-item")).toHaveCount(2);
  await expect(page.locator(".capture-line-item").nth(1)).toContainText("e7e5");

  // Drag released outside board emits CANCEL and adds no move
  const g1 = await squareCenter(page, "g1");
  await page.mouse.move(g1.x, g1.y);
  await page.mouse.down();
  await page.mouse.move(5, 5, { steps: 5 });
  await page.mouse.up();
  await expect(page.locator(".capture-line-item")).toHaveCount(2);

  // pointercancel emits CANCEL and adds no move
  await page.evaluate(({ x, y }) => {
    const surface = document.querySelector(".c2gm-board-surface");
    if (!surface) throw new Error("Missing board surface");
    surface.dispatchEvent(
      new PointerEvent("pointerdown", {
        bubbles: true,
        pointerId: 77,
        clientX: x,
        clientY: y,
      }),
    );
    window.dispatchEvent(
      new PointerEvent("pointercancel", {
        bubbles: true,
        pointerId: 77,
      }),
    );
  }, g1);
  await expect(page.locator(".capture-line-item")).toHaveCount(2);
});

test("board supports touch tap and drag", async ({ browser }) => {
  const context = await browser.newContext({ hasTouch: true });
  const page = await context.newPage();
  try {
    await page.goto("/dev/capture?mode=GUIDED&preset=start");
    await page
      .locator('.c2gm-board-square[data-square="e2"]')
      .scrollIntoViewIfNeeded();
    const e2 = await squareCenter(page, "e2");
    const e4 = await squareCenter(page, "e4");
    await page.touchscreen.tap(e2.x, e2.y);
    await page.touchscreen.tap(e4.x, e4.y);
    await expect(page.locator(".capture-line-item")).toHaveCount(1);
    await expect(page.locator(".capture-line-item").nth(0)).toContainText(
      "e2e4",
    );
  } finally {
    await context.close();
  }
});

test("keyboard navigation moves focus, Enter taps, Escape cancels, and focus survives overlay updates", async ({
  page,
}) => {
  await page.goto("/dev/capture?mode=GUIDED&preset=start");
  await expect(page.locator("[data-root-piece]")).toHaveCount(32);

  const rootHandles = await page.evaluateHandle(() =>
    Array.from(document.querySelectorAll("[data-root-piece]")),
  );

  const e2Btn = page.locator('.c2gm-board-square[data-square="e2"]');
  await expect(e2Btn).toHaveAttribute("aria-label", "e2, white pawn");
  await e2Btn.focus();
  await expect(e2Btn).toBeFocused();

  await page.keyboard.press("ArrowUp");
  await expect(
    page.locator('.c2gm-board-square[data-square="e3"]'),
  ).toBeFocused();
  await page.keyboard.press("ArrowUp");
  const e4Btn = page.locator('.c2gm-board-square[data-square="e4"]');
  await expect(e4Btn).toBeFocused();

  // Destination-first keyboard tap adds e2e4 and introduces ghost/arrow overlays without losing focus on e4
  await page.keyboard.press("Enter");
  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator('[data-overlay="ghost"]')).toHaveCount(1);
  await expect(page.locator('[data-overlay="arrow"]')).toHaveCount(1);
  await expect(e4Btn).toBeFocused();

  // Select e7 via keyboard and cancel with Escape
  const e7Btn = page.locator('.c2gm-board-square[data-square="e7"]');
  await e7Btn.focus();
  await page.keyboard.press(" ");
  await expect(
    page.locator('[data-overlay="highlight"][data-square="e7"]'),
  ).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(
    page.locator('[data-overlay="highlight"][data-square="e7"]'),
  ).toHaveCount(0);
  await expect(page.locator(".capture-line-item")).toHaveCount(1);

  const rootIdentityPreserved = await page.evaluate((before) => {
    const after = Array.from(document.querySelectorAll("[data-root-piece]"));
    return (
      before.length === 32 &&
      after.length === 32 &&
      before.every((el, idx) => el === after[idx])
    );
  }, rootHandles);
  expect(rootIdentityPreserved).toBe(true);
});
