import { test, expect, type Page } from "@playwright/test";

const VIEWPORTS = [
  { width: 1440, height: 900, label: "1440x900" },
  { width: 1024, height: 768, label: "1024x768" },
  { width: 768, height: 1024, label: "768x1024" },
  { width: 390, height: 844, label: "390x844" },
  { width: 320, height: 568, label: "320x568" },
] as const;

const THEMES = ["dark", "light"] as const;

const ROUTES = [
  { name: "today", path: "/?fixtures=signed", ready: "main" },
  {
    name: "drills",
    path: "/drills?fixtures=signed",
    ready: '[data-testid="drills-tabs"]',
  },
  { name: "games", path: "/games?fixtures=signed", ready: "main" },
  { name: "progress", path: "/progress?fixtures=signed", ready: "main" },
  {
    name: "settings",
    path: "/settings?fixtures=signed",
    ready: '[role="tablist"]',
  },
  {
    name: "archive",
    path: "/archive?fixtures=signed",
    ready: '[data-testid="archive-screen"]',
  },
] as const;

async function prepareTheme(page: Page, theme: (typeof THEMES)[number]) {
  await page.addInitScript((nextTheme) => {
    try {
      window.localStorage.setItem(
        "chess2gm.pref.theme",
        JSON.stringify(nextTheme),
      );
    } catch {
      // Ignore storage errors in restricted contexts.
    }
  }, theme);
}

function trackErrors(page: Page) {
  const consoleErrors: string[] = [];
  const pageErrors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") {
      consoleErrors.push(msg.text());
    }
  });
  page.on("pageerror", (err) => {
    pageErrors.push(err.message);
  });
  return { consoleErrors, pageErrors };
}

async function assertNoHorizontalOverflow(page: Page, context: string) {
  const metrics = await page.evaluate(() => {
    const innerWidth = window.innerWidth;
    const scrollWidth = document.documentElement.scrollWidth;
    const offenders =
      scrollWidth > innerWidth + 1
        ? Array.from(document.querySelectorAll("*"))
            .map((el) => {
              const r = el.getBoundingClientRect();
              return {
                tag: el.tagName.toLowerCase(),
                cls:
                  typeof el.className === "string"
                    ? el.className.slice(0, 60)
                    : "",
                text: (el.textContent ?? "").trim().slice(0, 30),
                right: Math.round(r.right),
                width: Math.round(r.width),
              };
            })
            .filter((item) => item.right > innerWidth + 1 && item.width > 0)
            .sort((a, b) => b.right - a.right)
            .slice(0, 6)
        : [];
    return { scrollWidth, innerWidth, offenders };
  });
  expect
    .soft(
      metrics.scrollWidth,
      `${context}: scrollWidth=${metrics.scrollWidth} exceeded innerWidth=${metrics.innerWidth}; offenders=${JSON.stringify(metrics.offenders)}`,
    )
    .toBeLessThanOrEqual(metrics.innerWidth + 1);
}

for (const theme of THEMES) {
  test(`T-018-01 responsive layout matrix (${theme} theme)`, async ({
    page,
  }) => {
    test.setTimeout(120_000);
    await prepareTheme(page, theme);
    await page.route("**/api/session", (route) =>
      route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({ kind: "GUEST", principalId: "guest-layout-1" }),
      }),
    );
    await page.route("**/api/archive*", (route) =>
      route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({ items: [], nextCursor: null }),
      }),
    );
    const { consoleErrors, pageErrors } = trackErrors(page);

    for (const vp of VIEWPORTS) {
      await page.setViewportSize({ width: vp.width, height: vp.height });

      for (const route of ROUTES) {
        await page.goto(route.path);
        await expect(page.locator(route.ready).first()).toBeVisible();
        const appliedTheme = await page.evaluate(
          () => document.documentElement.dataset.theme ?? "dark",
        );
        expect(appliedTheme).toBe(theme);
        await assertNoHorizontalOverflow(
          page,
          `${theme} ${vp.label} ${route.name}`,
        );
      }

      // Active Still-Board session workbench check
      await page.goto("/session/new?fixtures=workbench-standard");
      const board = page.locator(".sb-boardhost .bd").first();
      await expect(board).toBeVisible();
      await assertNoHorizontalOverflow(page, `${theme} ${vp.label} session`);

      const boardBox = await board.boundingBox();
      expect(boardBox, `${theme} ${vp.label} board boundingBox`).not.toBeNull();
      expect(
        boardBox!.x,
        `${theme} ${vp.label} board left edge clipped`,
      ).toBeGreaterThanOrEqual(-1);
      expect(
        boardBox!.x + boardBox!.width,
        `${theme} ${vp.label} board right edge clipped (${boardBox!.x} + ${boardBox!.width} > ${vp.width})`,
      ).toBeLessThanOrEqual(vp.width + 1);

      const flipBtn = page.getByTestId("flip-board-btn");
      await expect(flipBtn).toBeVisible();
      const flipBox = await flipBtn.boundingBox();
      expect(flipBox, `${theme} ${vp.label} flip button box`).not.toBeNull();
      expect(
        flipBox!.x + flipBox!.width,
        `${theme} ${vp.label} flip button clipped`,
      ).toBeLessThanOrEqual(vp.width + 1);

      const commitBtn = page.getByRole("button", { name: /^Commit$/ });
      await expect(commitBtn).toBeVisible();
      const commitBox = await commitBtn.boundingBox();
      expect(
        commitBox,
        `${theme} ${vp.label} commit button box`,
      ).not.toBeNull();
      expect(
        commitBox!.x,
        `${theme} ${vp.label} commit button left clipped`,
      ).toBeGreaterThanOrEqual(-1);
      expect(
        commitBox!.x + commitBox!.width,
        `${theme} ${vp.label} commit button right clipped (${commitBox!.x} + ${commitBox!.width} > ${vp.width})`,
      ).toBeLessThanOrEqual(vp.width + 1);

      const shortcutsBtn = page.getByTestId("shortcuts-btn");
      await expect(shortcutsBtn).toBeVisible();
      const shortcutsBox = await shortcutsBtn.boundingBox();
      expect(
        shortcutsBox,
        `${theme} ${vp.label} shortcuts button box`,
      ).not.toBeNull();
      expect(
        shortcutsBox!.x + shortcutsBox!.width,
        `${theme} ${vp.label} shortcuts button clipped`,
      ).toBeLessThanOrEqual(vp.width + 1);
    }

    expect(consoleErrors, `${theme} console errors`).toEqual([]);
    expect(pageErrors, `${theme} page errors`).toEqual([]);
  });
}

test("the sign-in sheet uses the shared buttons and fits a 320px phone", async ({
  page,
}) => {
  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "SIGNED_OUT" }),
    }),
  );
  await page.setViewportSize({ width: 320, height: 568 });
  await page.goto("/");
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page
    .getByRole("dialog", { name: "Menu" })
    .getByRole("button", { name: "Sign in" })
    .click();

  const sheet = page.getByRole("dialog", { name: "Sign in to chess2gm" });
  await expect(sheet).toBeVisible();
  await sheet.evaluate((el) =>
    Promise.all(el.getAnimations().map((animation) => animation.finished)),
  );
  const buttons = await sheet.getByRole("button").evaluateAll((els) =>
    els.map((el) => ({
      text: el.textContent,
      radius: getComputedStyle(el).borderTopLeftRadius,
      height: el.getBoundingClientRect().height,
    })),
  );
  expect(buttons.length).toBeGreaterThanOrEqual(3);
  for (const button of buttons) {
    expect(button.radius, `${button.text} is unstyled`).toBe("13px");
    expect(button.height, `${button.text} height`).toBeGreaterThanOrEqual(44);
  }
  await assertNoHorizontalOverflow(page, "320px sign-in sheet");
});

test("the name is read as chess2gm although its 2 is a drawing", async ({
  page,
}) => {
  await page.goto("/drills?fixtures=signed");
  const name = page.getByRole("link", { name: "chess2gm", exact: true });
  await expect(name).toBeVisible();
  await name.click();
  await expect(page.locator('a[aria-current="page"]').first()).toHaveText(
    "Today",
  );
});

const TABLES = [
  { name: "Today", path: "/today", action: "Continue" },
  { name: "Drills", path: "/drills", action: "From your own games" },
  { name: "Archive", path: "/archive", action: "Corrected with help" },
] as const;

for (const size of [
  { width: 1000, height: 568 },
  { width: 1440, height: 900 },
]) {
  test(`board and next action are seen together without scrolling at ${size.width}x${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await page.addInitScript(() =>
      window.localStorage.setItem("chess2gm.demo", "on"),
    );
    const boards: { x: number; y: number; width: number }[] = [];
    for (const table of TABLES) {
      await page.goto(table.path);
      const board = page.locator(".tb-board");
      await expect(board).toBeInViewport({ ratio: 1 });
      await expect(
        page
          .getByRole(table.name === "Archive" ? "link" : "button", {
            name: new RegExp(table.action),
          })
          .first(),
      ).toBeInViewport({ ratio: 1 });
      const { x, y, width } = (await board.boundingBox())!;
      boards.push({ x, y, width });
    }
    await page.goto("/drills");
    await expect(
      page.getByRole("group", { name: "Mode for drills" }),
    ).toBeInViewport({ ratio: 1 });
    expect(boards[1], "the board moved between pages").toEqual(boards[0]);
    expect(boards[2], "the board moved between pages").toEqual(boards[0]);

    await page.goto("/session/demo-1");
    await expect(page.locator(".sb-boardhost .bd")).toBeInViewport({
      ratio: 1,
    });
    await expect(
      page.getByRole("button", { name: "Back to Today" }),
    ).toBeInViewport({ ratio: 1 });
  });
}
