import { expect, test, type Page } from "@playwright/test";

const moving = (page: Page) => page.locator("html[data-nav]");

async function openDemo(page: Page, path: string): Promise<void> {
  await page.addInitScript(() =>
    window.localStorage.setItem("chess2gm.demo", "on"),
  );
  await page.goto(path);
  await expect(page.locator("h1")).toBeVisible();
  await expect(moving(page)).toHaveCount(0);
}

/** Waits for the content that makes the page tall enough, then scrolls. */
async function scrollDown(page: Page, top: number): Promise<void> {
  await expect
    .poll(() =>
      page.evaluate((y) => {
        window.scrollTo({ top: y, behavior: "instant" });
        return window.scrollY;
      }, top),
    )
    .toBe(top);
}

async function middleOf(page: Page, name: string): Promise<[number, number]> {
  const box = await page
    .getByRole("navigation", { name: "Primary" })
    .getByRole("link", { name })
    .boundingBox();
  expect(box).not.toBeNull();
  return [box!.x + box!.width / 2, box!.y + box!.height / 2];
}

test("a second press lands even while the first screen is still arriving", async ({
  page,
}) => {
  await openDemo(page, "/today");
  const drills = await middleOf(page, "Drills");
  const progress = await middleOf(page, "Progress");
  await page.mouse.click(...drills);
  await expect(moving(page)).toHaveCount(1);
  await page.mouse.click(...progress, { delay: 40 });
  await expect(page).toHaveURL(/\/progress$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Progress");
});

test("Back returns to where the page was scrolled", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 500 });
  await openDemo(page, "/progress");
  await scrollDown(page, 320);
  const archive = page
    .getByRole("navigation", { name: "Primary" })
    .getByRole("link", { name: "Archive" });
  await archive.click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Archive");
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0);
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Progress");
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(320);
});

test("Back waits for slow content, and gives way when the player scrolls", async ({
  page,
}) => {
  await page.addInitScript(() => {
    let real = window.fetch;
    const wait = { ms: 0 };
    Object.assign(window, { wait });
    Object.defineProperty(window, "fetch", {
      set: (next: typeof fetch) => (real = next),
      get:
        () =>
        async (...args: Parameters<typeof fetch>) => {
          await new Promise((resolve) => setTimeout(resolve, wait.ms));
          return real.apply(window, args);
        },
    });
  });
  const slow = (ms: number) =>
    page.evaluate((value) => {
      (window as unknown as { wait: { ms: number } }).wait.ms = value;
    }, ms);
  const scrolled = () => page.evaluate(() => window.scrollY);
  const leave = async () => {
    await slow(0);
    await scrollDown(page, 320);
    await page
      .getByRole("navigation", { name: "Primary" })
      .getByRole("link", { name: "Archive" })
      .click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Archive");
    await expect.poll(scrolled).toBe(0);
    await slow(900);
    await page.goBack();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(
      "Progress",
    );
  };
  await page.setViewportSize({ width: 1280, height: 500 });
  await openDemo(page, "/progress");

  await leave();
  await expect.poll(scrolled).toBe(320);

  await leave();
  await page.mouse.move(640, 300);
  await page.mouse.wheel(0, -40);
  await expect(page.locator(".hr")).toBeVisible();
  await page.waitForTimeout(400);
  expect(await scrolled()).toBeLessThan(320);
});

test("a quick Back is not undone by the screen it left", async ({ page }) => {
  await page.addInitScript(() =>
    Object.defineProperty(PopStateEvent.prototype, "hasUAVisualTransition", {
      get: () => true,
    }),
  );
  await page.setViewportSize({ width: 1280, height: 500 });
  await openDemo(page, "/progress");
  await scrollDown(page, 320);
  await page.evaluate(async () => {
    const busy = document.createElement("i");
    busy.setAttribute("aria-busy", "true");
    document.querySelector<HTMLElement>('nav a[href^="/archive"]')!.click();
    while (!location.pathname.startsWith("/archive"))
      await new Promise(requestAnimationFrame);
    while (document.querySelector("h1")?.textContent !== "Archive")
      await new Promise((resolve) => setTimeout(resolve, 2));
    document.querySelector(".scr")!.append(busy);
    history.back();
  });
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Progress");
  await page.waitForTimeout(700);
  expect(await page.evaluate(() => window.scrollY)).toBe(320);
});

test("Back by swipe also returns to where the page was scrolled", async ({
  page,
}) => {
  await page.addInitScript(() =>
    Object.defineProperty(PopStateEvent.prototype, "hasUAVisualTransition", {
      get: () => true,
    }),
  );
  await page.setViewportSize({ width: 1280, height: 500 });
  await openDemo(page, "/progress");
  await scrollDown(page, 320);
  await page
    .getByRole("navigation", { name: "Primary" })
    .getByRole("link", { name: "Archive" })
    .click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Archive");
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0);
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Progress");
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(320);
});

test("a reload keeps the place, and an address can open at one of its parts", async ({
  page,
}) => {
  const scrolled = () => page.evaluate(() => window.scrollY);
  await page.setViewportSize({ width: 1280, height: 500 });
  await openDemo(page, "/progress");
  await scrollDown(page, 320);
  await page.reload();
  await expect(page.locator(".hr")).toBeVisible();
  await expect.poll(scrolled).toBe(320);

  await page.goto("/progress#pf-train-h");
  const part = page.locator("#pf-train-h");
  await expect(part).toBeInViewport();
  expect(await scrolled()).toBeGreaterThan(0);
});

test("a link to a part of the page works, and Back undoes it", async ({
  page,
}) => {
  const scrolled = () => page.evaluate(() => window.scrollY);
  await page.route(
    (url) => url.pathname.startsWith("/api/"),
    (route) => route.fulfill({ status: 500 }),
  );
  await page.setViewportSize({ width: 1280, height: 700 });
  await page.goto("/");
  const link = page.getByRole("link", { name: "How it works" }).first();
  await link.hover();
  const start = await scrolled();
  await link.click();
  await expect(page).toHaveURL(/#how-it-works$/);
  await expect.poll(scrolled).toBeGreaterThan(300);
  const part = await scrolled();
  await page.goBack();
  await expect.poll(scrolled).toBe(start);

  // Opened in a new tab, the same link leaves this page and its Back alone.
  const [other] = await Promise.all([
    page.context().waitForEvent("page"),
    link.click({ modifiers: ["ControlOrMeta"] }),
  ]);
  await other.close();
  expect(await scrolled()).toBe(start);
  await page.goForward();
  await expect.poll(scrolled).toBe(part);
});

test("leaving a screen before it has settled does not remember the old height for it", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 500 });
  await openDemo(page, "/progress");
  await scrollDown(page, 320);
  await page.evaluate(async () => {
    const go = (name: string) =>
      document.querySelector<HTMLElement>(`nav a[href^="/${name}"]`)!.click();
    go("games");
    while (!location.pathname.startsWith("/games"))
      await new Promise(requestAnimationFrame);
    while (document.querySelector("h1")?.textContent !== "Games")
      await new Promise((resolve) => setTimeout(resolve, 1));
    go("archive");
  });
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Archive");
  await expect(moving(page)).toHaveCount(0);
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Games");
  await page.waitForTimeout(500);
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
});

test("with motion off, screens change at once", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openDemo(page, "/today");
  await page.evaluate(() => {
    const seen = { moved: false };
    Object.assign(window, { seen });
    new MutationObserver(() => {
      if (document.documentElement.dataset.nav) seen.moved = true;
    }).observe(document.documentElement, { attributes: true });
  });
  await page
    .getByRole("navigation", { name: "Primary" })
    .getByRole("link", { name: "Games" })
    .click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Games");
  expect(
    await page.evaluate(
      () => (window as unknown as { seen: { moved: boolean } }).seen.moved,
    ),
  ).toBe(false);
});

test("nobody sees the signed-out page while their session is being looked up", async ({
  page,
}) => {
  let answer = () => {};
  const asked = new Promise<void>((resolve) => {
    answer = resolve;
  });
  await page.route("**/api/session", async (route) => {
    await asked;
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "SIGNED_OUT" }),
    });
  });
  await page.goto("/today");
  await expect(page.locator('.scr[aria-busy="true"]')).toBeAttached();
  await expect(page.getByRole("button", { name: "Sign in" })).toHaveCount(0);
  answer();
  await expect(
    page.getByRole("button", { name: "Sign in" }).first(),
  ).toBeVisible();
});

test("the phone's navigation stays on screen, on a long page and while screens change", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await openDemo(page, "/today");
  const dock = page.getByRole("navigation", { name: "Mobile navigation" });
  await expect(dock).toBeInViewport({ ratio: 1 });
  await dock.getByRole("link", { name: "Progress" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Progress");
  await expect(dock).toBeInViewport({ ratio: 1 });
});

test("pieces keep their identity, so the opening editor's board does not blink", async ({
  page,
}) => {
  await openDemo(page, "/drills?tab=openings");
  const board = page.locator(".bd-wb");
  await expect(board.locator(".pc")).toHaveCount(32);
  await board
    .locator(".pc")
    .evaluateAll((pieces) =>
      pieces.forEach((el) => el.setAttribute("data-known", "")),
    );
  await board.locator('[data-sq="g1"]').click();
  await board.locator('[data-sq="f3"]').click();
  await expect(board.locator(".pc")).toHaveCount(32);
  await expect(board.locator(".pc:not([data-known])")).toHaveCount(0);
});

test("one board stays on the table, and its pieces walk to the next position", async ({
  page,
}) => {
  await openDemo(page, "/drills");
  const board = page.locator(".tb-board .bd");
  await board
    .locator(".pc")
    .evaluateAll((pieces) =>
      pieces.forEach((el) => el.setAttribute("data-known", "")),
    );
  await page.locator("#d-FIND_THE_WIN").hover();
  await expect(board.locator(".pc:not(.is-gone)")).toHaveCount(17);
  await expect(board.locator("[data-known]:not(.is-gone)")).toHaveCount(17);
});

test("a gain is played out once, then simply stands there", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const shown: string[] = [];
    Object.assign(window, { shown, arrived: false });
    new MutationObserver(() =>
      Object.assign(window, { arrived: true }),
    ).observe(document, {
      attributes: true,
      attributeFilter: ["data-arriving"],
      subtree: true,
    });
    const watch = () => {
      const figure = document.querySelector(".hr-n b")?.textContent;
      if (figure && figure !== shown.at(-1)) shown.push(figure);
      requestAnimationFrame(watch);
    };
    requestAnimationFrame(watch);
  });
  await openDemo(page, "/progress");
  const hero = page.locator(".hr");
  const arrived = () =>
    page.evaluate(() => (window as unknown as { arrived: boolean }).arrived);
  await expect.poll(arrived).toBe(true);
  await expect(hero).not.toHaveAttribute("data-arriving", "true");
  await expect(hero).toContainText("You passed 1550.");
  const figures = await page.evaluate(() =>
    (window as unknown as { shown: string[] }).shown.map(Number),
  );
  expect(figures).toEqual([...figures].sort((a, b) => a - b));
  await page.reload();
  await expect(hero.locator("b").first()).toHaveText("1576");
  await expect(hero).not.toHaveAttribute("data-arriving", "true");
  expect(await arrived()).toBe(false);
});

/** Where the landing knight stands: -1 left of the board, 1 right of it, 0 over it. */
const knightSide = (page: Page) =>
  page.evaluate(() => {
    delete document.documentElement.dataset.light;
    const knight = document.querySelector(".hk-jump")!.getBoundingClientRect();
    const board = document.querySelector(".lh-board")!.getBoundingClientRect();
    if (knight.right <= board.left) return -1;
    return knight.left >= board.right ? 1 : 0;
  });

test("the landing knight stands on the side of the horizon its line has reached", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1000, height: 568 });
  await page.goto("/");
  await page.getByRole("button", { name: "Rxd1#" }).click();
  await expect.poll(() => knightSide(page)).toBe(1);
  await page.getByRole("button", { name: "Qxb7" }).click();
  await expect.poll(() => knightSide(page)).toBe(-1);
});

test("with reduced motion the knight is already there, without waiting", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1000, height: 568 });
  await page.goto("/");
  await page.getByRole("button", { name: "Qxb7" }).click();
  await expect.poll(() => knightSide(page)).toBe(-1);
  const side = await page.evaluate(async () => {
    [...document.querySelectorAll<HTMLElement>(".lh-side button")]
      .at(-1)!
      .click();
    for (let i = 0; i < 3; i++) {
      await new Promise((next) => requestAnimationFrame(next));
    }
    return document.querySelector(".hk-jump")!.getBoundingClientRect().left;
  });
  const board = await page.locator(".lh-board").boundingBox();
  expect(side).toBeGreaterThanOrEqual(board!.x + board!.width);
});
