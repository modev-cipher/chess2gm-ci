import { test, expect } from "@playwright/test";

test("goals, weekly target, vacation freeze, hide streaks/ratings, polar portal, and 1-click export", async ({
  page,
}) => {
  await page.goto("/settings?fixture=1");

  // Change weekly target from 4 to 5 days/week
  await page.getByTestId("setting-weekly-target-5").click();
  await expect(page.getByTestId("setting-weekly-target-5")).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  await page.getByRole("link", { name: "Today" }).click();
  await expect(page.getByTestId("home-consistency")).toContainText(
    "2 / 5 days",
  );

  // Toggle Vacation Freeze -> pauses weekly streak without breaking
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByTestId("setting-vacation-freeze").click();
  await expect(page.getByTestId("setting-vacation-freeze")).toHaveAttribute(
    "aria-checked",
    "true",
  );

  await page.getByRole("link", { name: "Today" }).click();
  await expect(page.getByTestId("home-consistency-paused")).toBeVisible();

  await page.getByRole("link", { name: "Progress" }).click();
  await expect(page.getByTestId("progress-consistency-paused")).toBeVisible();

  // Resume weekly target, then enable Hide Streaks & Hide Ratings
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByTestId("setting-vacation-freeze").click();
  await page.getByTestId("setting-hide-streaks").click();
  await page.getByTestId("setting-hide-ratings").click();

  await expect(page.getByTestId("settings-goals")).toContainText(
    "Target hidden",
  );

  await page.getByRole("link", { name: "Today" }).click();
  await expect(page.getByTestId("home-consistency")).toHaveCount(0);

  await page.getByRole("link", { name: "Progress" }).click();
  await expect(page.getByTestId("progress-consistency")).toHaveCount(0);
  await expect(
    page.getByTestId("progress-estimates-hidden-STANDARD"),
  ).toBeVisible();
  await expect(
    page.getByTestId("progress-real-CHESS_COM-RAPID-RATING"),
  ).toContainText("Rating hidden");

  // 1-click export & Polar portal behavior for guest
  await page.getByRole("link", { name: "Settings" }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByTestId("setting-export-data").click(),
  ]);
  expect(download.suggestedFilename()).toMatch(/chess2gm-export-.*\.json$/);

  await page.getByTestId("setting-billing-portal").click();
  await expect(page.getByTestId("settings-billing")).toContainText(
    "email magic-link account",
  );
});

test("polar billing portal opens link for signed-in account", async ({
  page,
}) => {
  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        kind: "ACCOUNT",
        accountId: "acc-test-1",
        principalId: "prin-test-1",
        email: "player@example.com",
        linkedPrincipalIds: ["prin-test-1"],
        expiresAt: "2027-01-11T00:00:00Z",
        guestDecisionPending: false,
        guestSetAside: false,
        tier: "PRO",
      }),
    }),
  );
  await page.route("**/api/goals", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        goals: [],
        consistency: {
          enabled: true,
          timezone: "UTC",
          currentStreakWeeks: 1,
          currentWeekActiveDays: 2,
          currentTargetDays: 4,
          recentWeeks: [],
        },
      }),
    }),
  );
  await page.route("**/api/billing/plans", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ plans: [] }),
    }),
  );
  await page.route("**/api/billing/entitlement", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        tier: "PRO",
        source: "SUBSCRIPTION",
        validUntil: "2027-01-11T00:00:00Z",
        subscriptionStatus: "ACTIVE",
        cancelAtPeriodEnd: false,
        currentPeriodEnd: "2027-01-11T00:00:00Z",
        graceUntil: null,
        features: {
          dailyAuditLimit: 50,
          dailyAuditsUsed: 0,
          dailyImmediateLimit: 200,
          dailyImportsLimit: 10,
          dailyImportsUsed: 0,
          maxImportGames: 2000,
          gameAnalysisMonthlyLimit: 1000,
          benchmarks: true,
          adaptiveQueues: true,
          playOut: true,
          recall: true,
        },
      }),
    }),
  );
  await page.route("**/api/billing/portal", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        portalUrl: "https://sandbox.polar.sh/portal/acc-test-1",
      }),
    }),
  );

  await page.goto("/settings?tab=account");
  await page.getByTestId("setting-billing-portal").click();
  const portalLink = page.getByRole("link", {
    name: /Open Polar customer portal/i,
  });
  await expect(portalLink).toBeVisible();
  await expect(portalLink).toHaveAttribute(
    "href",
    "https://sandbox.polar.sh/portal/acc-test-1",
  );
});

test("benchmark offer stays hidden before calibration, appears after calibration, and persists decline", async ({
  page,
}) => {
  let calibrated = false;

  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "GUEST", principalId: "guest-bench-1" }),
    }),
  );
  await page.route("**/api/plans", (route) =>
    route.fulfill({
      status: 402,
      contentType: "application/json",
      body: JSON.stringify({
        error: { code: "PAYMENT_REQUIRED", retryable: false },
      }),
    }),
  );
  await page.route("**/api/home", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        resumableSession: null,
        dueReviews: {
          total: 0,
          retention: 0,
          transfer: 0,
          maintenance: 0,
          items: [],
        },
        consistency: {
          enabled: true,
          timezone: "UTC",
          currentStreakWeeks: 0,
          currentWeekActiveDays: 0,
          currentTargetDays: 4,
          recentWeeks: [],
        },
        goals: [],
        calibrationCompleted: calibrated,
        hasBenchmarkBaseline: false,
        pendingRuns: 0,
      }),
    }),
  );

  // Before calibration: hidden
  await page.goto("/?shell=legacy");
  await expect(page.getByTestId("home-screen")).toBeVisible();
  await expect(page.getByTestId("home-benchmark-offer")).toHaveCount(0);

  // After calibration: visible, and declining hides it across reload
  calibrated = true;
  await page.reload();
  await expect(page.getByTestId("home-benchmark-offer")).toBeVisible();

  await page.getByTestId("home-benchmark-decline").click();
  await expect(page.getByTestId("home-benchmark-offer")).toHaveCount(0);

  await page.reload();
  await expect(page.getByTestId("home-benchmark-offer")).toHaveCount(0);
});
