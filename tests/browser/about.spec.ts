import { test, expect } from "@playwright/test";

for (const theme of ["dark", "light"] as const) {
  test(`/about renders engine, assets, and software notices cleanly (${theme} mode)`, async ({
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

    await page.addInitScript((nextTheme) => {
      window.localStorage.setItem(
        "chess2gm.pref.theme",
        JSON.stringify(nextTheme),
      );
    }, theme);

    await page.route("**/api/session", (route) =>
      route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({ kind: "SIGNED_OUT" }),
      }),
    );

    await page.goto("/about");
    await expect(page.getByTestId("about-screen")).toBeVisible();
    await expect(
      page.getByRole("heading", { level: 1, name: "About & notices" }),
    ).toBeVisible();
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme);

    // Engine notice (server-only Stockfish 19 + corresponding-source offer)
    const engine = page.getByTestId("about-engine-section");
    await expect(engine).toContainText("Stockfish 19");
    await expect(engine).toContainText("Server-only");
    await expect(engine).toContainText("GPL-3.0-or-later");
    await expect(engine).toContainText("Corresponding-source offer");

    // Optional lock files reported as Absent
    const optional = page.getByTestId("about-optional-section");
    await expect(optional).toContainText("Tablebase artifact");
    await expect(optional).toContainText("Human-policy model artifact");
    await expect(optional.getByText("Absent")).toHaveCount(2);

    // Original artwork & self-hosted font inventory
    const assets = page.getByTestId("about-assets-section");
    for (const [family, holder] of [
      ["Geist Sans", "(C) 2023 Vercel"],
      ["Literata", "The Literata Project Authors"],
    ] as const) {
      const row = assets.locator("tr", { hasText: family }).first();
      await expect(row).toContainText(holder);
      const terms = await row
        .getByRole("link", { name: "OFL-1.1" })
        .getAttribute("href");
      const text = await (await page.request.get(terms!)).text();
      expect(text).toContain("SIL OPEN FONT LICENSE");
    }
    await expect(assets).toContainText("38 original SVG");
    await assets.locator("summary").click();
    await expect(assets).toContainText("/boards/wood.svg");
    await expect(assets).toContainText("/pieces/hall/wK.svg");

    // Searchable & grouped third-party software notices
    const software = page.getByTestId("about-software-section");
    await expect(page.getByTestId("about-cargo-group")).toBeVisible();
    await expect(page.getByTestId("about-npm-group")).toBeVisible();

    const search = page.getByTestId("about-software-search");
    await search.fill("cozy-chess");
    await expect(page.getByTestId("about-cargo-group")).toContainText(
      "cozy-chess",
    );
    await expect(page.getByTestId("about-npm-group")).toHaveCount(0);

    await page.getByTestId("about-filter-npm").click();
    await search.fill("react");
    await expect(page.getByTestId("about-npm-group")).toContainText("react");
    await expect(page.getByTestId("about-cargo-group")).toHaveCount(0);

    // No horizontal overflow at desktop or mobile viewports
    for (const vp of [
      { width: 1440, height: 900 },
      { width: 390, height: 844 },
      { width: 320, height: 568 },
    ]) {
      await page.setViewportSize(vp);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth,
      );
      expect(overflow, `${theme} ${vp.width}px overflow`).toBeLessThanOrEqual(
        1,
      );
    }

    expect(consoleErrors, `${theme} console errors`).toEqual([]);
    expect(pageErrors, `${theme} page errors`).toEqual([]);
  });
}

test("Settings links to /about notices screen", async ({ page }) => {
  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "SIGNED_OUT" }),
    }),
  );

  await page.goto("/settings");
  const link = page.getByRole("link", { name: "Open-source notices & about" });
  await expect(link).toBeVisible();
  await link.click();
  await expect(page).toHaveURL(/\/about$/);
  await expect(page.getByTestId("about-engine-section")).toBeVisible();
});

test("/about shows an alert on /notices.json HTTP 500 and recovers on Try again", async ({
  page,
}) => {
  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "SIGNED_OUT" }),
    }),
  );

  let shouldFail = true;
  await page.route("**/notices.json", async (route) => {
    if (shouldFail) {
      await route.fulfill({
        status: 500,
        contentType: "text/plain",
        body: "Internal Server Error",
      });
      return;
    }
    await route.continue();
  });

  await page.goto("/about");
  const alert = page.getByRole("alert");
  await expect(alert).toBeVisible();
  await expect(alert).toContainText("500");

  shouldFail = false;
  await alert.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByTestId("about-engine-section")).toBeVisible();
  await expect(alert).toHaveCount(0);
});
