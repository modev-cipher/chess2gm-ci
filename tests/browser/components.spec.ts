import { expect, test } from "@playwright/test";

const WIDTHS = [320, 390, 600, 768, 1024, 1280] as const;

const SCREENS: Record<string, string> = {
  landing: "/",
  today: "/today?fixtures=signed",
  "today, guest": "/today?fixtures=guest",
  drills: "/drills?fixtures=signed",
  openings: "/drills?tab=openings&fixtures=signed",
  benchmarks: "/drills?tab=benchmarks&fixtures=signed",
  lessons: "/drills?tab=lessons&fixtures=signed",
  kept: "/drills?tab=kept&fixtures=signed",
  games: "/games?fixtures=signed",
  "games, first import": "/games",
  progress: "/progress?fixtures=signed",
  "settings, board": "/settings?fixtures=signed",
  "settings, training": "/settings?tab=train&fixtures=signed",
  "settings, comfort": "/settings?tab=comfort&fixtures=signed",
  plan: "/plan?fixtures=signed",
  start: "/start?fixtures=start",
  about: "/about",
  summary: "/session/summary?fixtures=summary",
  workbench: "/session/new?fixtures=workbench-standard",
  "strict workbench": "/session/new?fixtures=workbench-strict",
  "self-check": "/session/new?fixtures=self-check",
  receipt: "/session/new?fixtures=receipt",
};

for (const [name, path] of Object.entries(SCREENS)) {
  test(`${name}: no control cuts off its words, and text boxes share one shape`, async ({
    page,
  }) => {
    await page.route(
      (url) => url.pathname === "/api/session",
      (route) =>
        route.fulfill({
          status: 401,
          contentType: "application/json",
          body: JSON.stringify({ code: "SESSION_REQUIRED", message: "" }),
        }),
    );
    await page.goto(path);
    await expect(page.locator("main, .sb-desk").first()).toBeVisible();
    await page.evaluate(() => document.fonts.ready);

    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 900 });
      const problems = await page.evaluate(() => {
        const found: string[] = [];
        const shown = (el: Element) => {
          const box = el.getBoundingClientRect();
          return (
            box.width > 2 && box.height > 2 && !el.closest(".sr-only, .bd")
          );
        };
        const measure = document.createElement("canvas").getContext("2d")!;

        const fields = document.querySelectorAll<HTMLInputElement>(
          "input:not([type=range]):not([type=file]), textarea",
        );
        for (const field of fields) {
          if (!shown(field)) continue;
          const style = getComputedStyle(field);
          measure.font = style.font;
          const needs = measure.measureText(field.placeholder).width;
          const has =
            field.clientWidth -
            parseFloat(style.paddingLeft) -
            parseFloat(style.paddingRight);
          if (needs > has + 1) {
            found.push(`placeholder "${field.placeholder}" is cut off`);
          }
          if (!field.closest(".c-dock") && style.borderRadius !== "13px") {
            found.push(`text box ${field.className} has its own corners`);
          }
        }

        const labels = document.querySelectorAll(
          "button, a, select, output, h1, h2, h3",
        );
        for (const el of labels) {
          if (!shown(el)) continue;
          const box = el.getBoundingClientRect();
          const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
          while (walker.nextNode()) {
            const text = walker.currentNode;
            if (
              !text.textContent?.trim() ||
              text.parentElement?.closest(".sr-only")
            ) {
              continue;
            }
            const range = document.createRange();
            range.selectNodeContents(text);
            const words = range.getBoundingClientRect();
            if (
              words.width > 0 &&
              (words.right > box.right + 1.5 || words.left < box.left - 1.5)
            ) {
              found.push(`"${text.textContent.trim()}" spills out`);
            }
          }
        }

        const groups = document.querySelectorAll(
          ".c-dock, .c-choice, .co-card, .pn, .pn-h, .pn-f, .rw-line, .rw-b, .co-panel-actions, .row-actions, .sb-nb",
        );
        for (const group of groups) {
          if (!shown(group)) continue;
          const box = group.getBoundingClientRect();
          for (const child of group.children) {
            if (!shown(child)) continue;
            if (child.getBoundingClientRect().right > box.right + 1.5) {
              found.push(`${child.className} is wider than ${group.className}`);
            }
          }
        }

        if (document.documentElement.scrollWidth > window.innerWidth + 1) {
          found.push("the page scrolls sideways");
        }
        return [...new Set(found)];
      });
      expect.soft(problems, `${name} at ${width}px`).toEqual([]);
    }
  });
}
