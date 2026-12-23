import { test, expect, type Page } from "@playwright/test";

async function readLiveRegions(page: Page) {
  return page.evaluate(() =>
    Array.from(
      document.querySelectorAll('[aria-live], [role="status"], [role="alert"]'),
    ).map((el) => ({
      role: el.getAttribute("role"),
      live: el.getAttribute("aria-live"),
      text: (el.textContent ?? "").trim(),
    })),
  );
}

test("T-018-02 ShortcutSheet dialog opens with ?, traps focus, and returns focus on Esc", async ({
  page,
}) => {
  await page.goto("/session/new?fixtures=workbench-standard");
  const shortcutsBtn = page.getByTestId("shortcuts-btn");
  await expect(shortcutsBtn).toBeVisible();

  await shortcutsBtn.focus();
  await expect(shortcutsBtn).toBeFocused();

  await page.keyboard.press("?");
  const sheet = page.getByTestId("shortcut-sheet");
  await expect(sheet).toBeVisible();
  const closeBtn = sheet.getByRole("button", { name: "Close shortcuts" });
  await expect(closeBtn).toBeFocused();

  await page.keyboard.press("Tab");
  await expect(closeBtn).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(closeBtn).toBeFocused();

  const focusInside = await sheet.evaluate((el) =>
    el.contains(document.activeElement),
  );
  expect(focusInside).toBe(true);

  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await expect(shortcutsBtn).toBeFocused();
});

test("T-018-02 ShortcutSheet keeps Tab trapped after clicking non-focusable text and restores focus on Esc", async ({
  page,
}) => {
  await page.goto("/session/new?fixtures=workbench-standard");
  const shortcutsBtn = page.getByTestId("shortcuts-btn");
  await expect(shortcutsBtn).toBeVisible();

  await shortcutsBtn.focus();
  await expect(shortcutsBtn).toBeFocused();

  await page.keyboard.press("?");
  const sheet = page.getByTestId("shortcut-sheet");
  await expect(sheet).toBeVisible();
  const closeBtn = sheet.getByRole("button", { name: "Close shortcuts" });
  const heading = sheet.getByRole("heading", { name: "Keyboard shortcuts" });

  await heading.click();
  expect(
    await sheet.evaluate((el) => el.contains(document.activeElement)),
  ).toBe(true);
  await page.keyboard.press("Tab");
  expect(
    await sheet.evaluate((el) => el.contains(document.activeElement)),
  ).toBe(true);
  await expect(closeBtn).toBeFocused();

  await heading.click();
  await page.keyboard.press("Shift+Tab");
  expect(
    await sheet.evaluate((el) => el.contains(document.activeElement)),
  ).toBe(true);
  await expect(closeBtn).toBeFocused();

  await page.evaluate(() => {
    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
  });
  await page.keyboard.press("Tab");
  expect(
    await sheet.evaluate((el) => el.contains(document.activeElement)),
  ).toBe(true);
  await expect(closeBtn).toBeFocused();

  await page.evaluate(() => {
    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
  });
  await page.keyboard.press("Shift+Tab");
  expect(
    await sheet.evaluate((el) => el.contains(document.activeElement)),
  ).toBe(true);
  await expect(closeBtn).toBeFocused();

  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await expect(shortcutsBtn).toBeFocused();
  const restoredIsBody = await page.evaluate(
    () => document.activeElement === document.body,
  );
  expect(restoredIsBody).toBe(false);
});

test("T-018-02 prefers-reduced-motion renders cleanly without errors", async ({
  page,
}) => {
  const consoleErrors: string[] = [];
  const pageErrors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") consoleErrors.push(msg.text());
  });
  page.on("pageerror", (err) => {
    pageErrors.push(err.message);
  });

  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/session/new?fixtures=self-check");
  await expect(page.getByTestId("self-check-request-help")).toBeVisible();

  // Triggering hold-to-reveal under reduced motion starts cleanly without animations failing
  const holdBtn = page.getByTestId("self-check-request-help");
  const box = await holdBtn.boundingBox();
  expect(box).not.toBeNull();
  await page.mouse.move(box!.x + box!.width / 2, box!.y + box!.height / 2);
  await page.mouse.down();
  await expect(holdBtn).toHaveAttribute("data-holding", "true");
  await page.mouse.up();

  await page.goto("/?fixtures=signed");
  await expect(page.locator("main")).toBeVisible();

  expect(consoleErrors).toEqual([]);
  expect(pageErrors).toEqual([]);
});

test("T-018-02 Strict OTB entry live-region text stays neutral and identical for legal vs illegal moves", async ({
  page,
}) => {
  // 1. Legal move: e2 -> e4
  await page.goto("/session/new?fixtures=workbench-strict");
  await expect(
    page.locator('.sb-boardhost .bd-in [data-sq="e2"]'),
  ).toBeVisible();
  await page.locator('.sb-boardhost .bd-in [data-sq="e2"]').click();
  await page.locator('.sb-boardhost .bd-in [data-sq="e4"]').click();

  await expect(page.getByTestId("cand-tab-A")).toBeVisible();
  const legalLive = await readLiveRegions(page);
  const legalText = legalLive.map((r) => r.text).join(" ");
  expect(legalText).not.toMatch(/legal|illegal|invalid|cannot|blocked|error/i);

  // 2. Illegal empty-origin move: e3 -> e4
  await page.goto("/session/new?fixtures=workbench-strict");
  await expect(
    page.locator('.sb-boardhost .bd-in [data-sq="e3"]'),
  ).toBeVisible();
  await page.locator('.sb-boardhost .bd-in [data-sq="e3"]').click();
  await page.locator('.sb-boardhost .bd-in [data-sq="e4"]').click();

  await expect(page.getByTestId("cand-tab-A")).toBeVisible();
  const illegalLive = await readLiveRegions(page);
  const illegalText = illegalLive.map((r) => r.text).join(" ");
  expect(illegalText).not.toMatch(
    /legal|illegal|invalid|cannot|blocked|error/i,
  );

  // Live-region structures and texts must not diverge between legal and illegal entry
  expect(illegalLive).toEqual(legalLive);
});
