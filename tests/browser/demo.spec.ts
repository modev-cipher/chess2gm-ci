import { expect, test, type Page } from "@playwright/test";

const isApiCall = (url: URL) => url.pathname.startsWith("/api/");

async function openDemo(page: Page): Promise<string[]> {
  const served: string[] = [];
  await page.route(isApiCall, (route) => {
    served.push(route.request().url());
    return route.fulfill({
      status: 500,
      json: { error: { code: "REAL_SERVER", retryable: false } },
    });
  });
  await page.addInitScript(() =>
    window.localStorage.setItem("chess2gm.demo", "on"),
  );
  await page.goto("/today");
  return served;
}

async function play(page: Page, move: string, name: string): Promise<void> {
  await page.locator(`[data-sq="${move.slice(0, 2)}"]`).click();
  await page.locator(`[data-sq="${move.slice(2)}"]`).click();
  await expect(page.getByText(`After ${name}`)).toBeVisible();
}

async function commit(page: Page): Promise<void> {
  await page.getByRole("button", { name: /^Commit/ }).click();
  await page.getByRole("button", { name: "Commit now" }).click();
}

test("a tester can see every screen filled in, without the server", async ({
  page,
}) => {
  const served = await openDemo(page);
  const screens: ReadonlyArray<readonly [string, RegExp]> = [
    ["/today", /Your games/],
    ["/games", /3 positions to calculate/],
    ["/drills", /3 positions waiting/],
    ["/drills?tab=lessons", /The smothered mate/],
    ["/drills/repertoire", /Your openings/],
    ["/progress", /You passed 1550/],
    ["/archive", /Solution shown/],
    ["/plan", /Checked positions/],
    ["/session/demo-1", /You stopped before White’s move 17/],
  ];
  for (const [path, words] of screens) {
    await page.goto(path);
    await expect(page.getByText(words).first()).toBeVisible();
    await expect(
      page.getByText(/could not load|did not match|not part of the demo/i),
    ).toHaveCount(0);
  }
  expect(served).toEqual([]);
});

test("Continue resumes the session, and a line that stops short needs a second look", async ({
  page,
}) => {
  await openDemo(page);
  await expect(
    page.getByRole("button", { name: /^Position 1, finished/ }),
  ).toBeVisible();
  await page.getByRole("button", { name: /^Position 1, finished/ }).click();
  await expect(page.getByText("Position 1 of 4, resolved")).toBeVisible();
  await page.getByRole("button", { name: "Back to Today" }).click();

  await page.getByRole("button", { name: "Continue", exact: true }).click();
  await expect(page.getByText("2 of 4")).toBeVisible();

  await play(page, "d3d8", "Qd8+");
  await play(page, "e8d8", "Kxd8");
  await commit(page);
  await page.getByRole("button", { name: "Edit and try again" }).click();
  await play(page, "d2g5", "Bg5+");
  await commit(page);
  await expect(page.getByTestId("receipt-outcome-chip")).toHaveAttribute(
    "data-outcome",
    "UNASSISTED_CORRECTION",
  );
  await expect(page.getByTestId("divergence-callout")).toHaveText(
    "You stopped before White’s move 10",
  );

  await page.getByRole("button", { name: "Next position" }).click();
  await expect(page.getByText("3 of 4")).toBeVisible();
  await page.goto("/today");
  await expect(
    page.getByRole("button", { name: /^Position 2, finished/ }),
  ).toBeVisible();
});

test("the first hint opens in the demo", async ({ page }) => {
  await openDemo(page);
  await page.getByRole("button", { name: "Continue", exact: true }).click();
  await play(page, "d3d8", "Qd8+");
  await commit(page);
  await expect(page.locator('[data-stage="SELF_CHECK"]')).toBeVisible();
  await page.keyboard.down("h");
  await expect(page.locator('[data-stage="PINPOINT"]')).toBeVisible();
  await page.keyboard.up("h");
  await expect(
    page.getByText("Look one move further from here.").first(),
  ).toBeVisible();
});

test("without the demo switched on, the app asks the real server", async ({
  page,
}) => {
  const asked = page.waitForRequest((request) =>
    isApiCall(new URL(request.url())),
  );
  await page.goto("/today");
  await asked;
  await expect(page.getByText("Demo", { exact: true })).toHaveCount(0);
});

test("an old receipt never touches a session started in another tab", async ({
  page,
}) => {
  await openDemo(page);
  await page.getByRole("button", { name: "Continue", exact: true }).click();
  await play(page, "d3d8", "Qd8+");
  await play(page, "e8d8", "Kxd8");
  await play(page, "d2g5", "Bg5+");
  await commit(page);
  await expect(page.locator('[data-stage="RECEIPT"]')).toBeVisible();
  await page.reload();
  await expect(page.locator('[data-stage="RECEIPT"]')).toBeVisible();

  const queue = () =>
    page.evaluate(() => {
      const key = Object.keys(localStorage).find((k) =>
        k.includes("session-queue"),
      )!;
      return { key, value: localStorage.getItem(key)! };
    });
  const { key, value } = await queue();
  const other = JSON.parse(value);
  const session = other.entries
    ? other
    : (other.data ?? other.value ?? other.payload);
  session.entries[session.currentIndex].runId = null;
  const started = JSON.stringify(other);
  await page.evaluate(([k, v]) => localStorage.setItem(k!, v!), [key, started]);
  await page.getByRole("button", { name: "Next position" }).click();
  await expect(page).toHaveURL(/\/today$/);
  expect((await queue()).value).toBe(started);
});

test("Progress shows how sure it is", async ({ page }) => {
  await openDemo(page);
  await page.goto("/progress");
  await expect(page.getByText("likely 1555–1597")).toBeVisible();
  await expect(
    page.getByText("96 games since, 84 in your baseline of 1512."),
  ).toBeVisible();
  await expect(page.locator(".hr-range")).toBeVisible();
});
