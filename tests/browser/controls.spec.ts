import { expect, test, type Page } from "@playwright/test";

async function mockNewAccount(
  page: Page,
  imports: unknown[],
  tier: "FREE" | "PRO" = "FREE",
) {
  const json = (body: unknown) => ({
    status: 200,
    contentType: "application/json",
    body: JSON.stringify(body),
  });
  await page.route(
    (url) => url.pathname.startsWith("/api/"),
    (route) => {
      const path = new URL(route.request().url()).pathname;
      if (path === "/api/session") {
        return route.fulfill(
          json({
            kind: "ACCOUNT",
            accountId: "new-account",
            principalId: "new-account",
            linkedPrincipalIds: [],
            expiresAt: "2099-01-01T00:00:00Z",
            guestDecisionPending: false,
            guestSetAside: false,
            tier,
          }),
        );
      }
      if (path === "/api/progression") {
        return route.fulfill(
          json({
            projectionVersion: "1",
            modes: [],
            dueReviews: { retention: [], transfer: [], maintenance: [] },
            goals: [],
            consistency: {
              enabled: true,
              timezone: "UTC",
              currentStreakWeeks: 0,
              currentWeekActiveDays: 0,
              currentTargetDays: 3,
              recentWeeks: [],
            },
          }),
        );
      }
      if (path === "/api/billing/entitlement") {
        return route.fulfill(
          json({
            tier,
            source: "TEST",
            validUntil: null,
            subscriptionStatus: null,
            cancelAtPeriodEnd: false,
            currentPeriodEnd: null,
            graceUntil: null,
            features: {
              dailyAuditLimit: 100,
              dailyAuditsUsed: 0,
              dailyImmediateLimit: 100,
              dailyImportsLimit: 20,
              dailyImportsUsed: 0,
              maxImportGames: 1000,
              gameAnalysisMonthlyLimit: 100,
              benchmarks: tier === "PRO",
              adaptiveQueues: tier === "PRO",
              playOut: tier === "PRO",
              recall: tier === "PRO",
            },
          }),
        );
      }
      if (path === "/api/personal") return route.fulfill(json({ items: [] }));
      if (path === "/api/games")
        return route.fulfill(
          json({ games: [], limit: 50, offset: 0, configVersion: "1" }),
        );
      if (path === "/api/practice/queue") {
        return route.fulfill(json({ available: 0, reportedLimit: 20 }));
      }
      if (path === "/api/imports" && route.request().method() === "POST") {
        imports.push(route.request().postDataJSON());
      }
      return route.fulfill({
        status: 404,
        contentType: "application/json",
        body: JSON.stringify({ code: "NOT_FOUND", message: "Not found" }),
      });
    },
  );
}

test("a new account gets one way to start, and a pasted profile link picks the site", async ({
  page,
}) => {
  const imports: unknown[] = [];
  await mockNewAccount(page, imports);
  await page.goto("/today");

  await expect(
    page.getByRole("heading", { name: "Train on your own games" }),
  ).toHaveCount(1);
  await expect(page.getByTestId("today-session-mode")).toHaveCount(0);
  await expect(page.getByLabel("Username")).toHaveCount(1);

  const submit = page.getByRole("button", { name: "Import games" });
  const field = page.getByLabel("Username");
  await submit.click();
  await expect(field).toBeFocused();
  expect(imports).toHaveLength(0);

  await field.fill("@club-player");
  await expect(field).toHaveValue("club-player");

  await field.fill("https://www.chess.com/member/club-player");
  await expect(field).toHaveValue("club-player");
  await expect(page.getByRole("button", { name: "Chess.com" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  await submit.click();
  await expect.poll(() => imports.length).toBe(1);
  expect(imports[0]).toMatchObject({
    platform: "CHESS_COM",
    username: "club-player",
  });
});

test("Pro picks a session length and the plan asks for it", async ({
  page,
}) => {
  await mockNewAccount(page, [], "PRO");
  await page.goto("/today");
  const long = page.getByRole("button", { name: "45 min" });
  await long.click();
  await expect(long).toHaveAttribute("aria-pressed", "true");

  const planned = page.waitForRequest(
    (request) =>
      new URL(request.url()).pathname === "/api/plans" &&
      request.method() === "POST",
  );
  await page.getByRole("button", { name: "Start session" }).click();
  expect((await planned).postDataJSON()).toMatchObject({ minutes: 45 });
});

test("the mode is chosen in the open and carries into the session", async ({
  page,
}) => {
  await page.goto("/today?fixtures=signed");
  const modes = page.getByRole("group", { name: "Mode for this session" });
  const strict = modes.getByRole("button", { name: "Strict OTB" });
  await expect(modes.getByRole("button")).toHaveCount(3);
  await strict.focus();
  await page.keyboard.press("Enter");
  await expect(strict).toHaveAttribute("aria-pressed", "true");
  await expect(
    page.getByText("Nothing checked until you submit."),
  ).toBeVisible();

  await page.getByRole("button", { name: "Continue", exact: true }).click();
  await expect(page).toHaveURL(/mode=STRICT_OTB/);
});

test("the session's mode menu works from the keyboard and stays inside a short window", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1000, height: 420 });
  await page.goto("/session/new?fixtures=workbench-standard");
  const trigger = page.getByRole("button", { name: /^Assistance mode/ });
  await trigger.focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("menuitemradio", { name: /^Standard/ }),
  ).toBeFocused();

  const menu = page.getByRole("menu");
  await menu.evaluate((el) =>
    Promise.all(el.getAnimations().map((animation) => animation.finished)),
  );
  const box = await menu.boundingBox();
  expect(box!.y + box!.height).toBeLessThanOrEqual(420);

  await page.keyboard.press("ArrowDown");
  await expect(
    page.getByRole("menuitemradio", { name: /^Strict OTB/ }),
  ).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await expect(trigger).toBeFocused();
});

async function openDemo(page: Page, path: string): Promise<void> {
  await page.addInitScript(() =>
    window.localStorage.setItem("chess2gm.demo", "on"),
  );
  await page.goto(path);
  await expect(page.locator("h1").first()).toBeVisible();
}

test("a tip leaves from where it stands", async ({ page }) => {
  await openDemo(page, "/progress");
  await page.getByRole("button", { name: "More information" }).first().hover();
  const tip = page.getByRole("tooltip");
  await expect(tip).toHaveAttribute("data-shown", "true");
  const place = () =>
    page.locator(".tip").evaluate((el: HTMLElement) => el.style.cssText);
  const open = await place();
  await page.addStyleTag({
    content: ".tip { transition-duration: 5s !important; }",
  });
  await page.mouse.move(0, 0);
  await expect(page.locator(".tip")).toHaveAttribute("data-shown", "false");
  expect(await place()).toBe(open);
});

test("the last word before a commit closes on a press elsewhere, and hands focus back", async ({
  page,
}) => {
  await openDemo(page, "/today");
  await page.getByRole("button", { name: "Continue", exact: true }).click();
  await page.locator('[data-sq="d3"]').click();
  await page.locator('[data-sq="d8"]').click();
  const commit = page.getByRole("button", { name: "Commit", exact: true });
  const confirm = page.getByRole("dialog", { name: "Confirm submission" });

  await commit.click();
  await expect(page.getByRole("button", { name: "Commit now" })).toBeFocused();
  await page.locator('[data-sq="a5"]').click();
  await expect(confirm).toHaveCount(0);

  await commit.click();
  await expect(page.getByRole("button", { name: "Commit now" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(confirm).toHaveCount(0);
  await expect(commit).toBeFocused();
});

test("a dragged piece snaps, and the next press forgets it", async ({
  page,
}) => {
  await openDemo(page, "/today");
  await page.getByRole("button", { name: "Continue", exact: true }).click();
  const board = page.locator(".bd-wb");
  await expect(board).toBeVisible();
  await page
    .locator('[data-sq="d3"]')
    .dragTo(page.locator('[data-sq="d8"]'), { steps: 6 });
  await expect(page.getByText("After Qd8+")).toBeVisible();
  await page.locator('[data-sq="e8"]').click();
  await expect(board).not.toHaveAttribute("data-snap", "true");
});

test("a theme chosen by hand also colours the browser's own bar", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await page.addInitScript(() =>
    window.localStorage.setItem("chess2gm.pref.theme", JSON.stringify("light")),
  );
  await openDemo(page, "/today");
  const bars = await page
    .locator('meta[name="theme-color"]')
    .evaluateAll((all) => all.map((m) => (m as HTMLMetaElement).content));
  expect(new Set(bars)).toEqual(new Set(["#eceef3"]));
});

test("the phone menu lists each page once", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await openDemo(page, "/today");
  await page.getByRole("button", { name: /menu/i }).first().click();
  const names = await page.locator(".menu-pop a").allTextContents();
  expect(names).toContain("Settings");
  expect(new Set(names).size).toBe(names.length);
});

test("signing out on a shared computer forgets the last result seen", async ({
  page,
}) => {
  await mockNewAccount(page, []);
  await page.route("**/api/session/sign-out", (route) =>
    route.fulfill({ status: 200, json: { signedOut: true } }),
  );
  await page.goto("/today");
  await page.evaluate(() =>
    localStorage.setItem("c2gm:progress-seen", "Your rating|1576"),
  );
  await page
    .getByRole("button", { name: /account/i })
    .first()
    .click();
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect
    .poll(() => page.evaluate(() => localStorage.getItem("c2gm:progress-seen")))
    .toBeNull();
});

test("the puzzle level is saved, and a failed save keeps the old level", async ({
  page,
}) => {
  await mockNewAccount(page, []);
  let level = "MEDIUM";
  let fail = false;
  await page.route("**/api/practice/level", async (route) => {
    if (route.request().method() === "PUT") {
      if (fail) return route.fulfill({ status: 503, body: "" });
      level = route.request().postDataJSON().level;
    }
    return route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ level, source: "PLAYER" }),
    });
  });
  await page.goto("/settings?tab=train");

  const choice = page.getByRole("group", { name: "Puzzle level" });
  const pressed = (name: string) =>
    expect(choice.getByRole("button", { name })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  await pressed("Medium");
  await choice.getByRole("button", { name: "Hard" }).click();
  await pressed("Hard");
  await page.reload();
  await pressed("Hard");

  fail = true;
  await choice.getByRole("button", { name: "Easy" }).click();
  await expect(page.locator(".notice-bar")).toContainText("server");
  await pressed("Hard");
});

test("plan positions that are gone are skipped, and the session ends after the last", async ({
  page,
}) => {
  let lastWithdrawn = false;
  await mockNewAccount(page, [], "PRO");
  await page.route("**/api/plans", (route) =>
    route.fulfill({
      status: 201,
      contentType: "application/json",
      body: JSON.stringify({
        planId: "plan-skip",
        parentPlanId: null,
        settingsVersionId: "sv-1",
        minutes: 9,
        slots: [{ ordinal: 1 }, { ordinal: 2 }, { ordinal: 3 }],
        difficultySuggestion: null,
        recommendedLessons: [],
      }),
    }),
  );
  await page.route("**/api/plans/plan-skip/slots/*/runs", (route) => {
    const ordinal = new URL(route.request().url()).pathname.split("/")[5];
    if (ordinal === "2") {
      return route.fulfill({
        status: 422,
        contentType: "application/json",
        body: JSON.stringify({
          error: { code: "NO_CURATED_CONTENT", retryable: false },
        }),
      });
    }
    if (ordinal === "3" && lastWithdrawn) {
      return route.fulfill({
        status: 409,
        contentType: "application/json",
        body: JSON.stringify({
          error: { code: "ITEM_VERSION_NOT_CURRENT", retryable: false },
        }),
      });
    }
    return route.fulfill({
      status: 201,
      contentType: "application/json",
      body: JSON.stringify({
        runId: `run-slot-${ordinal}`,
        mode: "STANDARD",
        drill: "NEXT_MOVE",
        position: {
          positionId: `pos-slot-${ordinal}`,
          rootFen: "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
          history: {
            startFen: "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
            moves: [],
            completeness: "PARTIAL",
          },
        },
        runContext: {
          purpose: "PRACTICE",
          effectiveReviewPolicy: "IMMEDIATE",
          countsTowardMastery: true,
        },
        exercise: null,
      }),
    });
  });

  await page.goto("/today");
  await page.getByRole("button", { name: "Start session" }).click();
  await expect(page).toHaveURL(/\/session\/run-slot-1/);

  const entriesLeft = (finishFirst: boolean) =>
    page.evaluate((finish) => {
      const key = Object.keys(localStorage).find((k) =>
        k.includes("session-queue"),
      )!;
      const envelope = JSON.parse(localStorage.getItem(key)!);
      const queue = [envelope, ...Object.values(envelope)].find(
        (value) => value && Array.isArray((value as any).entries),
      ) as { currentIndex: number; entries: { outcome?: string }[] };
      if (finish) {
        queue.entries[0]!.outcome = "INITIAL_SUCCESS";
        queue.currentIndex = 1;
        localStorage.setItem(key, JSON.stringify(envelope));
      }
      return queue.entries.length;
    }, finishFirst);
  expect(await entriesLeft(true)).toBe(3);
  const saved = await page.evaluate(() => JSON.stringify(localStorage));

  await page.goto("/session?mode=STANDARD");
  await expect(page).toHaveURL(/\/session\/run-slot-3/);
  expect(await entriesLeft(false)).toBe(2);

  lastWithdrawn = true;
  await page.evaluate((copy) => {
    localStorage.clear();
    for (const [key, value] of Object.entries(JSON.parse(copy)))
      localStorage.setItem(key, value as string);
  }, saved);
  await page.goto("/session?mode=STANDARD");
  await expect(page).toHaveURL(/\/session\/summary/);
});
