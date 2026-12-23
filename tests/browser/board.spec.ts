import { test, expect } from "@playwright/test";

test("root piece elements keep exact DOM identity across overlay changes", async ({
  page,
}) => {
  await page.goto("/dev/board");
  await expect(page.locator("[data-root-piece]")).toHaveCount(32);
  const rootHandles = await page.evaluateHandle(() =>
    Array.from(document.querySelectorAll("[data-root-piece]")),
  );

  await page.getByRole("button", { name: "Sample overlays" }).click();
  await expect(page.locator('[data-overlay="highlight"]')).toHaveCount(2);
  await expect(page.locator('[data-overlay="ghost"]')).toHaveCount(1);
  await expect(page.locator('[data-overlay="arrow"]')).toHaveCount(2);

  const preservedSample = await page.evaluate((before) => {
    const after = Array.from(document.querySelectorAll("[data-root-piece]"));
    return (
      before.length === 32 &&
      after.length === 32 &&
      before.every((node, index) => node === after[index])
    );
  }, rootHandles);
  expect(preservedSample).toBe(true);

  await page.getByRole("button", { name: "Alternate overlays" }).click();
  await expect(page.locator('[data-overlay="arrow"]')).toHaveCount(1);

  const preservedAlternate = await page.evaluate((before) => {
    const after = Array.from(document.querySelectorAll("[data-root-piece]"));
    return (
      before.length === 32 &&
      after.length === 32 &&
      before.every((node, index) => node === after[index])
    );
  }, rootHandles);
  expect(preservedAlternate).toBe(true);

  await page.getByRole("button", { name: "No overlays" }).click();
  await expect(page.locator("[data-overlay]")).toHaveCount(0);

  const preservedCleared = await page.evaluate((before) => {
    const after = Array.from(document.querySelectorAll("[data-root-piece]"));
    return (
      before.length === 32 &&
      after.length === 32 &&
      before.every((node, index) => node === after[index])
    );
  }, rootHandles);
  expect(preservedCleared).toBe(true);
});

test("board mirrors files and ranks in black orientation and stays square from 280px up", async ({
  page,
}) => {
  await page.goto("/dev/board");
  const board = page.locator(".c2gm-board");

  await expect(board).toHaveAttribute("data-orientation", "white");
  await expect(page.locator(".c2gm-board-square").first()).toHaveAttribute(
    "data-square",
    "a8",
  );
  await expect(page.locator(".c2gm-board-square").last()).toHaveAttribute(
    "data-square",
    "h1",
  );
  await expect(page.getByTestId("board-ranks")).toHaveText("87654321");
  await expect(page.getByTestId("board-files")).toHaveText("abcdefgh");

  await page.getByRole("button", { name: "Black" }).click();
  await expect(board).toHaveAttribute("data-orientation", "black");
  await expect(page.locator(".c2gm-board-square").first()).toHaveAttribute(
    "data-square",
    "h1",
  );
  await expect(page.locator(".c2gm-board-square").last()).toHaveAttribute(
    "data-square",
    "a8",
  );
  await expect(page.getByTestId("board-ranks")).toHaveText("12345678");
  await expect(page.getByTestId("board-files")).toHaveText("hgfedcba");

  for (const width of [280, 390, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    const box = await page.locator(".c2gm-board-surface").boundingBox();
    expect(box).not.toBeNull();
    expect(Math.abs(box!.width - box!.height)).toBeLessThanOrEqual(1);
    expect(box!.width).toBeGreaterThan(0);
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
  }
});

test("board renders and loads all three original piece sets", async ({
  page,
}) => {
  await page.goto("/dev/board");
  const sets = [
    { id: "hall", label: "Hall" },
    { id: "club", label: "Club" },
    { id: "book", label: "Book" },
  ] as const;

  for (const pieceSet of sets) {
    await page.getByRole("button", { name: pieceSet.label }).click();
    await expect(page.locator(".c2gm-board")).toHaveAttribute(
      "data-piece-set",
      pieceSet.id,
    );
    await expect
      .poll(async () =>
        page.evaluate((expectedSet) => {
          const imgs = Array.from(
            document.querySelectorAll<HTMLImageElement>("[data-root-piece]"),
          );
          return (
            imgs.length === 32 &&
            imgs.every(
              (img) =>
                img.src.includes(`/pieces/${expectedSet}/`) &&
                img.complete &&
                img.naturalWidth > 0,
            )
          );
        }, pieceSet.id),
      )
      .toBe(true);
    await page.screenshot({
      path: `test-results/board-${pieceSet.id}.png`,
      fullPage: true,
    });
  }
});

test("invalid piece code renders nothing and logs once across re-renders", async ({
  page,
}) => {
  const warnings: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "warning") warnings.push(msg.text());
  });
  await page.goto("/dev/board");
  await page
    .getByRole("button", { name: "Include invalid piece code" })
    .click();
  await expect(page.locator("[data-root-piece]")).toHaveCount(32);
  await expect(page.locator('[data-root-piece][data-square="e4"]')).toHaveCount(
    0,
  );
  await page.getByRole("button", { name: "Sample overlays" }).click();
  await page.getByRole("button", { name: "Club" }).click();
  expect(warnings.filter((w) => w.includes("xZ"))).toHaveLength(1);
});
