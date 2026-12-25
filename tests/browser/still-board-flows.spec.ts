import { test, expect } from "@playwright/test";

test("Drills 5-tab hub syncs ?tab= param, honors deep link, and supports arrow keys", async ({
  page,
}) => {
  await page.goto("/drills?fixtures=signed");

  const tabs = [
    { id: "drills", label: "Focus Drills" },
    { id: "lessons", label: "Lessons" },
    { id: "openings", label: "Openings" },
    { id: "benchmarks", label: "Benchmarks" },
    { id: "kept", label: "Kept" },
  ] as const;

  for (const tab of tabs) {
    await expect(page.getByTestId(`drills-tab-${tab.id}`)).toContainText(
      tab.label,
    );
  }

  await expect(page.getByTestId("drills-tab-drills")).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByTestId("drills-panel-drills")).toBeVisible();

  await page.getByTestId("drills-tab-lessons").click();
  await expect(page).toHaveURL(/tab=lessons/);
  await expect(page.getByTestId("drills-panel-lessons")).toBeVisible();

  await page.getByTestId("drills-tab-kept").click();
  await expect(page).toHaveURL(/tab=kept/);
  await expect(page.getByTestId("drills-panel-kept")).toBeVisible();

  // Direct load selects Openings tab
  await page.goto("/drills?tab=openings&fixtures=signed");
  const openingsTab = page.getByTestId("drills-tab-openings");
  await expect(openingsTab).toHaveAttribute("aria-selected", "true");
  await expect(page.getByTestId("drills-panel-openings")).toBeVisible();

  // ArrowRight -> Benchmarks, ArrowLeft -> Openings
  await openingsTab.focus();
  await page.keyboard.press("ArrowRight");
  await expect(page).toHaveURL(/tab=benchmarks/);
  await expect(page.getByTestId("drills-tab-benchmarks")).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByTestId("drills-tab-benchmarks")).toBeFocused();

  await page.keyboard.press("ArrowLeft");
  await expect(page).toHaveURL(/tab=openings/);
  await expect(page.getByTestId("drills-tab-openings")).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByTestId("drills-tab-openings")).toBeFocused();
});

test("Native Archive renders without legacy style.css markers", async ({
  page,
}) => {
  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "GUEST", principalId: "guest-archive-1" }),
    }),
  );
  await page.route("**/api/archive*", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        items: [
          {
            runId: "run-arch-1",
            drill: "MIXED",
            mode: "STANDARD",
            outcome: "INITIAL_SUCCESS",
            resolvedAt: "2026-11-24T12:00:00Z",
          },
        ],
        nextCursor: null,
      }),
    }),
  );

  await page.goto("/archive");
  await expect(page.getByTestId("archive-screen")).toBeVisible();
  await expect(
    page.getByRole("heading", { level: 1, name: "Archive" }),
  ).toBeVisible();
  await expect(page.getByTestId("archive-entry-run-arch-1")).toBeVisible();

  const legacyMarkers = await page.evaluate(() => {
    const legacyStyles = Array.from(
      document.querySelectorAll(
        "style[data-vite-dev-id], link[rel='stylesheet']",
      ),
    ).filter((el) => {
      const id = el.getAttribute("data-vite-dev-id") ?? "";
      const href = el.getAttribute("href") ?? "";
      return (
        /\/style\.css(?:\?|$)/.test(id) || /\/style\.css(?:\?|$)/.test(href)
      );
    });
    const deskToken = getComputedStyle(document.documentElement)
      .getPropertyValue("--desk")
      .trim();
    return {
      legacyStyleCount: legacyStyles.length,
      deskToken,
      hasLegacyBoardClass: document.querySelectorAll(".c2gm-board").length,
    };
  });

  expect(legacyMarkers.legacyStyleCount).toBe(0);
  expect(legacyMarkers.deskToken).toBe("");
  expect(legacyMarkers.hasLegacyBoardClass).toBe(0);
});

test("Settings adult-serious controls persist and propagate to AppBar, Today, Games, and Progress", async ({
  page,
}) => {
  await page.goto("/settings?fixtures=signed&tab=train");

  const hideStreaks = page.getByTestId("setting-hide-streaks");
  const hideRatings = page.getByTestId("setting-hide-ratings");
  const vacationPause = page.getByTestId("setting-vacation-pause");
  const cap8 = page.getByTestId("setting-daily-cap-8");

  await expect(hideStreaks).toHaveAttribute("aria-checked", "false");
  await expect(hideRatings).toHaveAttribute("aria-checked", "false");
  await expect(vacationPause).toHaveAttribute("aria-checked", "false");
  await expect(page.locator(".abar .week")).toBeVisible();

  // Baseline checks before hiding
  await page.goto("/games?fixtures=signed");
  await expect(page.locator("section[aria-labelledby='src-h']")).toContainText(
    "1620",
  );
  await page.goto("/progress?fixtures=signed");
  await expect(page.locator(".pf-rating")).toContainText("1576");
  await expect(page.locator(".pf-cons")).toBeVisible();

  // Toggle controls in Settings
  await page.goto("/settings?fixtures=signed&tab=train");
  await hideStreaks.click();
  await hideRatings.click();
  await cap8.click();
  await vacationPause.click();

  await expect(hideStreaks).toHaveAttribute("aria-checked", "true");
  await expect(hideRatings).toHaveAttribute("aria-checked", "true");
  await expect(cap8).toHaveAttribute("aria-pressed", "true");
  await expect(vacationPause).toHaveAttribute("aria-checked", "true");
  await expect(page.locator(".abar .week")).toHaveCount(0);
  await expect(page.getByText("Paused while you’re away.")).toBeVisible();

  // Reload preserves persisted localStorage settings
  await page.reload();
  await expect(page.getByTestId("setting-hide-streaks")).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await expect(page.getByTestId("setting-hide-ratings")).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await expect(page.getByTestId("setting-daily-cap-8")).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  // Today: streak card & AppBar tracker hidden; daily cap reflected in Quick Review
  await page.goto("/?fixtures=signed");
  await expect(page.locator(".abar .week")).toHaveCount(0);
  await expect(page.locator("[aria-labelledby='wk-h']")).toHaveCount(0);
  await page.getByTestId("today-mode-quick").click();
  await expect(page.locator(".co-cap-link")).toContainText("Up to 8 a day");

  // Games: rating masked as Hidden
  await page.goto("/games?fixtures=signed");
  await expect(page.locator("section[aria-labelledby='src-h']")).toContainText(
    "Hidden",
  );
  await expect(
    page.locator("section[aria-labelledby='src-h']"),
  ).not.toContainText("1620");

  // Progress: ratings hidden card shown, consistency section hidden
  await page.goto("/progress?fixtures=signed");
  await expect(page.getByTestId("ratings-hidden-card")).toBeVisible();
  await expect(page.locator(".pf-cons")).toHaveCount(0);
});

test("Workbench ergonomics: ShortcutSheet, Flip (F), Zen Mode (Z), HoldToRevealButton, and ReceiptPanel scrub", async ({
  page,
}) => {
  // 1. Standard workbench shortcuts
  await page.goto("/session/new?fixtures=workbench-standard");
  await expect(page.locator(".sb-desk")).toBeVisible();

  // ShortcutSheet via ? and close via Escape
  await page.keyboard.press("?");
  await expect(page.getByTestId("shortcut-sheet")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("shortcut-sheet")).toHaveCount(0);

  // Flip board via F
  const flipBtn = page.getByTestId("flip-board-btn");
  await expect(flipBtn).toHaveAttribute("aria-pressed", "false");
  await page.keyboard.press("f");
  await expect(flipBtn).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("f");
  await expect(flipBtn).toHaveAttribute("aria-pressed", "false");

  // Calm Zen mode via Z and exit via Escape
  const desk = page.locator(".sb-desk");
  await expect(desk).toHaveAttribute("data-zen", "false");
  await page.keyboard.press("z");
  await expect(desk).toHaveAttribute("data-zen", "true");
  await expect(page.getByTestId("zen-exit-pill")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(desk).toHaveAttribute("data-zen", "false");
  await expect(page.getByTestId("zen-exit-pill")).toHaveCount(0);

  // 2. HoldToRevealButton in self-check fixture
  await page.goto("/session/new?fixtures=self-check");
  const holdBtn = page.getByTestId("self-check-request-help");
  await expect(holdBtn).toBeVisible();
  await expect(holdBtn).toHaveAttribute("data-holding", "false");
  await expect(page.locator("html[data-nav]")).toHaveCount(0);
  const holdBox = await holdBtn.boundingBox();
  expect(holdBox).not.toBeNull();
  await page.mouse.move(
    holdBox!.x + holdBox!.width / 2,
    holdBox!.y + holdBox!.height / 2,
  );
  await page.mouse.down();
  await expect(holdBtn).toHaveAttribute("data-holding", "true");
  await page.mouse.up();
  await expect(holdBtn).toHaveAttribute("data-holding", "false");

  // 3. ReceiptPanel live scrub + Return to root via Escape
  await page.goto("/session/new?fixtures=receipt");
  await expect(page.getByTestId("analysis-receipt")).toBeVisible();
  const critPly2 = page.getByTestId("receipt-critical-ply-2");
  await expect(critPly2).toBeVisible();
  await critPly2.click();
  await expect(critPly2).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByTestId("receipt-return-root")).toBeVisible();
  await expect(page.getByTestId("board-return-root")).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(critPly2).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByTestId("receipt-return-root")).toHaveCount(0);
});
