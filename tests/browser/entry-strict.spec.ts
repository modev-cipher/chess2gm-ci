import { test, expect, type Page } from "@playwright/test";

async function captureOverlaySignature(page: Page) {
  return page.evaluate(() => {
    const overlays = Array.from(document.querySelectorAll("[data-overlay]"));
    const ghosts = document.querySelectorAll('[data-overlay="ghost"]').length;
    const arrows = document.querySelectorAll('[data-overlay="arrow"]').length;
    const rejections = document.querySelectorAll(
      '[data-testid="capture-rejection"]',
    ).length;
    const overlayClasses = overlays.map((el) => ({
      className: el.className,
      kind: el.getAttribute("data-overlay"),
      tone: el.getAttribute("data-tone"),
    }));
    const lineItems = Array.from(
      document.querySelectorAll(".capture-line-item"),
    ).map((el) => ({
      className: el.className,
      ply: el.getAttribute("data-ply"),
    }));
    return { ghosts, arrows, rejections, overlayClasses, lineItems };
  });
}

test("Strict OTB records legal and illegal entries with identical DOM structure and no piece images", async ({
  page,
}) => {
  // 1. Legal entry: e2 -> e4
  await page.goto("/dev/capture?mode=STRICT_OTB&preset=start");
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();

  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator(".capture-line-item").nth(0)).toContainText("e2e4");
  await expect(page.locator('[data-overlay="highlight"]')).toHaveCount(2);
  const legalSig = await captureOverlaySignature(page);

  expect(legalSig.ghosts).toBe(0);
  expect(legalSig.arrows).toBe(0);
  expect(legalSig.rejections).toBe(0);
  expect(legalSig.overlayClasses).toEqual([
    { className: "c2gm-overlay-highlight", kind: "highlight", tone: "neutral" },
    { className: "c2gm-overlay-highlight", kind: "highlight", tone: "neutral" },
  ]);

  // Wait past TRACE_FADE_MS (1150ms) -> no overlay remains
  await page.waitForTimeout(1300);
  await expect(page.locator("[data-overlay]")).toHaveCount(0);

  // 2. Illegal empty-origin entry: e3 -> e4
  await page.goto("/dev/capture?mode=STRICT_OTB&preset=start");
  await page.locator('.c2gm-board-square[data-square="e3"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();

  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator(".capture-line-item").nth(0)).toContainText("e3e4");
  await expect(page.locator('[data-overlay="highlight"]')).toHaveCount(2);
  const illegalSig = await captureOverlaySignature(page);

  // DOM class lists, overlay structure, and line item structure are identical to legal entry
  expect(illegalSig).toEqual(legalSig);

  // Wait past TRACE_FADE_MS -> no overlay remains
  await page.waitForTimeout(1300);
  await expect(page.locator("[data-overlay]")).toHaveCount(0);

  // 3. Subsequent entry after corruption is also recorded silently without leaks
  await page.locator('.c2gm-board-square[data-square="f1"]').click();
  await page.locator('.c2gm-board-square[data-square="c4"]').click();
  await expect(page.locator(".capture-line-item")).toHaveCount(2);
  await expect(page.locator(".capture-line-item").nth(1)).toContainText("f1c4");
  await expect(page.locator('[data-overlay="ghost"]')).toHaveCount(0);
  await expect(page.locator('[data-overlay="arrow"]')).toHaveCount(0);
  await expect(page.getByTestId("capture-rejection")).toHaveCount(0);
});

test("Strict OTB prompts for promotion piece when pawn moves to last rank", async ({
  page,
}) => {
  await page.goto("/dev/capture?mode=STRICT_OTB&preset=promotion");
  await page.locator('.c2gm-board-square[data-square="a7"]').click();
  await page.locator('.c2gm-board-square[data-square="a8"]').click();

  const promo = page.getByTestId("promotion-chooser");
  await expect(promo).toBeVisible();
  await promo.locator('[data-promotion-piece="q"]').click();

  await expect(page.locator(".capture-line-item")).toHaveCount(1);
  await expect(page.locator(".capture-line-item").nth(0)).toContainText(
    "a7a8q",
  );
  await expect(page.locator('[data-overlay="ghost"]')).toHaveCount(0);
});
