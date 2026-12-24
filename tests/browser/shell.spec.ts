import { test, expect } from "@playwright/test";

test("shell navigates by click across primary routes and updates aria-current", async ({
  page,
}) => {
  await page.goto("/today");
  const nav = page.getByRole("navigation", { name: "Primary" });

  await expect(
    page.getByRole("heading", { level: 1, name: "Today" }),
  ).toBeVisible();
  await expect(nav.getByRole("link", { name: "Today" })).toHaveAttribute(
    "aria-current",
    "page",
  );

  await nav.getByRole("link", { name: "Progress" }).click();
  await expect(page).toHaveURL(/\/progress$/);
  await expect(
    page.getByRole("heading", { level: 1, name: "Progress" }),
  ).toBeVisible();
  await expect(nav.getByRole("link", { name: "Progress" })).toHaveAttribute(
    "aria-current",
    "page",
  );

  await nav.getByRole("link", { name: "Games" }).click();
  await expect(page).toHaveURL(/\/games$/);
  await expect(
    page.getByRole("heading", { level: 1, name: "Games" }),
  ).toBeVisible();

  await nav.getByRole("link", { name: "Archive" }).click();
  await expect(page).toHaveURL(/\/archive$/);
  await expect(
    page.getByRole("heading", { level: 1, name: "Archive" }),
  ).toBeVisible();

  await page.goto("/settings");
  await expect(
    page.getByRole("heading", { level: 1, name: "Settings" }),
  ).toBeVisible();
});

test("shell supports keyboard navigation and browser back/forward", async ({
  page,
}) => {
  await page.goto("/today");
  const nav = page.getByRole("navigation", { name: "Primary" });

  const progressLink = nav.getByRole("link", { name: "Progress" });
  await progressLink.focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/progress$/);
  await expect(
    page.getByRole("heading", { level: 1, name: "Progress" }),
  ).toBeVisible();

  const gamesLink = nav.getByRole("link", { name: "Games" });
  await gamesLink.focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/games$/);
  await expect(
    page.getByRole("heading", { level: 1, name: "Games" }),
  ).toBeVisible();

  await page.goBack();
  await expect(page).toHaveURL(/\/progress$/);
  await expect(
    page.getByRole("heading", { level: 1, name: "Progress" }),
  ).toBeVisible();

  await page.goForward();
  await expect(page).toHaveURL(/\/games$/);
  await expect(
    page.getByRole("heading", { level: 1, name: "Games" }),
  ).toBeVisible();
});

test("shell renders session route, not-found route, and tolerates unreachable API", async ({
  page,
}) => {
  await page.route("**/api/health/live", (route) =>
    route.fulfill({
      status: 503,
      contentType: "application/json",
      body: JSON.stringify({
        status: "unavailable",
        service: "chess2gm-api",
        apiVersion: "1",
      }),
    }),
  );

  await page.goto("/session/run-42");
  await expect(page.locator("main")).toBeVisible();

  await page.goto("/no-such-route");
  await expect(
    page.getByRole("heading", { name: "Page not found" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Go to Today" }).click();
  await expect(page).toHaveURL(/\/today$/);
  await expect(
    page.getByRole("heading", { level: 1, name: "Today" }),
  ).toBeVisible();

  await page.setViewportSize({ width: 390, height: 844 });
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
});
