import assert from "node:assert/strict";
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { chromium } from "playwright";
import { HISTORIES } from "./histories.js";

const base = new URL(
  "/studies/progress-alignment/",
  process.env.CHESS2GM_STUDY_URL ?? "http://127.0.0.1:5199",
);
const browser = await chromium.launch();

for (const history of Object.values(HISTORIES)) {
  for (const game of Object.values(history.games)) {
    for (const metric of [game.rating, game.conversion]) {
      if (!metric || typeof metric === "string") continue;
      for (const record of [metric.baseline, metric.recent]) {
        assert(
          record.range[0] <= record.value && record.value <= record.range[1],
        );
        if (metric.unit === "rate") {
          const [wins, sample] = record.sample.match(/\d+/g).map(Number);
          assert.equal(record.value, Math.round((wins / sample) * 100));
        }
      }
      if (metric.delta)
        assert.equal(
          Number(metric.delta.replace("−", "-").split(" ")[0]),
          metric.recent.value - metric.baseline.value,
        );
    }
  }
  for (const record of Object.values(history.training)) {
    assert.equal(
      record.skillCounts.reduce((a, b) => a + b, 0),
      record.decision[1],
    );
    assert.equal(
      record.trend.reduce((a, b) => a + b[0], 0),
      record.decision[0],
    );
    assert.equal(
      record.trend.reduce((a, b) => a + b[1], 0),
      record.decision[1],
    );
    assert.equal(
      record.blind[1] - record.blind[0] + record.soundChanged,
      record.self[1],
    );
    assert.equal(
      record.self[0] + record.helped[0] + record.shown,
      record.self[1],
    );
  }
}
console.log(
  "PASS fixture arithmetic, sample reconciliation and repair cohorts",
);

const screenshots = process.env.CHESS2GM_STUDY_SCREENSHOTS;
if (screenshots) await mkdir(screenshots, { recursive: true });
const capture = async (page, name) => {
  if (screenshots)
    await page.screenshot({ path: join(screenshots, name + ".png") });
};
const body = (locator) => locator.innerText();
const full = (page, path = "") => page.goto(new URL(path, base).href);
const stage = (page, title) =>
  page.getByRole("heading", { name: title }).waitFor();
const press = (page, name) =>
  page.getByRole("button", { name, exact: true }).click();

try {
  const desktop = await browser.newPage({
    viewport: { width: 1440, height: 900 },
    colorScheme: "dark",
  });
  await full(desktop);
  assert.deepEqual(
    await desktop.locator(".ledger-section h2").allTextContents(),
    ["Real games", "Benchmark tests", "Training"],
  );
  assert.match(await body(desktop.locator("#games")), /Improved.*\+64 points/s);
  const plot = await desktop.locator(".plot-track").first().boundingBox();
  const axis = await desktop.locator(".plot-axis").boundingBox();
  assert(
    Math.abs(plot.x - axis.x) < 1 && Math.abs(plot.width - axis.width) < 1,
  );
  assert(
    await desktop.evaluate(async () => {
      await document.fonts.ready;
      return ["DM Mono", "Hanken Grotesk"].every((family) =>
        Array.from(document.fonts).some(
          (font) => font.family === family && font.status === "loaded",
        ),
      );
    }),
  );
  assert.match(
    await body(desktop.locator("#benchmarks")),
    /No reliable change yet/,
  );
  for (const count of ["31 of 48", "26 of 43"]) {
    const box = await desktop.getByText(count, { exact: true }).boundingBox();
    assert(box.y + box.height < 900);
  }
  await capture(desktop, "progress-desktop");

  const main = desktop.locator("main");
  const source = desktop.getByLabel("Game source");
  const mode = desktop.getByLabel("Benchmarks & training mode");
  const history = desktop.getByLabel("Sample history");
  await desktop.getByText("Game evidence", { exact: true }).click();
  assert.match(await body(desktop.locator("#games")), /49 of 80 games/);
  await desktop
    .getByText("Retention, transfer and maintenance", { exact: true })
    .click();
  assert.match(
    await body(desktop.locator("#details")),
    /8 of 11 held[\s\S]*4 of 7 held[\s\S]*2 of 3 held/,
  );
  await source.selectOption("blitz");
  assert.match(
    await body(desktop.locator("#games")),
    /Blitz rating.*No reliable change yet/s,
  );
  assert.equal(await desktop.locator("#details details[open]").count(), 1);
  const gamesBeforeMode = await body(desktop.locator("#games"));
  await mode.selectOption("strict");
  assert.equal(await body(desktop.locator("#games")), gamesBeforeMode);
  assert.match(await body(desktop.locator("#training")), /Strict OTB.*2 of 3/s);
  assert.doesNotMatch(await body(desktop.locator("#training")), /%|31 of 48/);
  await mode.selectOption("guided");
  assert.match(
    await body(desktop.locator("#benchmarks")),
    /One completed Guided form/,
  );
  assert.match(await body(desktop.locator("#training")), /15 of 21/);
  assert.match(
    await body(desktop.locator(".next-sheet")),
    /1 same-position review due/,
  );

  await history.selectOption("new");
  assert.match(
    await body(main),
    /Import rated games.*optional baseline opens after your calibration/s,
  );
  assert.equal(await desktop.locator(".delta, .rating-plot").count(), 0);
  await history.selectOption("sparse");
  assert.match(await body(main), /Only 6 rated games.*4 since/s);
  assert.doesNotMatch(await body(main), /%/);
  await press(desktop, "See benchmark baseline");
  await stage(desktop, "Optional benchmark baseline");
  await desktop.keyboard.press("Escape");
  assert.equal(
    await desktop.evaluate(() => document.activeElement.dataset.action),
    "benchmark",
  );

  await history.selectOption("variable");
  assert.equal(await desktop.locator(".delta").count(), 0);
  assert.match(await body(main), /No reliable change yet/);
  await desktop.getByText("Skill coverage and submitted lines").click();
  assert.match(
    await body(main),
    /13 of 18 decisions accepted.*8 of 16 decisions accepted.*10 of 14 decisions accepted/s,
  );
  assert.doesNotMatch(
    await body(desktop.locator("#training")),
    /decline|improved/i,
  );
  await history.selectOption("decline");
  assert.match(await body(main), /Declined.*−70 points.*Declined.*−12 items/s);
  await desktop.getByText("Game evidence", { exact: true }).click();
  assert.match(await body(main), /−30 percentage points/);
  await history.selectOption("mismatch");
  assert.match(
    await body(desktop.locator("#benchmarks")),
    /Conditions differ.*desktop.*phone/s,
  );
  assert.equal(await desktop.locator("#benchmarks .delta").count(), 0);
  await mode.selectOption("guided");
  assert.match(
    await body(desktop.locator("#benchmarks")),
    /No unseen matched form/,
  );
  await history.selectOption("interrupted");
  assert.match(
    await body(main),
    /Game import paused.*produced no score.*3 unfinished.*1 awaiting assessment.*2 abandoned/s,
  );
  await mode.selectOption("guided");
  assert.match(
    await body(desktop.locator("#benchmarks")),
    /too few assessed endgame items/,
  );
  assert.equal(await desktop.locator("#benchmarks .delta").count(), 0);
  await mode.selectOption("standard");
  const sample = await body(desktop.locator("#training"));
  await press(desktop, "Retry import");
  assert.match(
    await body(desktop.locator("#games")),
    /No additional games in this sample/,
  );
  assert.equal(await body(desktop.locator("#training")), sample);
  await press(desktop, "View review queue");
  await stage(desktop, "Review queue");
  await desktop.keyboard.press("Escape");
  assert.equal(
    await desktop.evaluate(() => document.activeElement.dataset.action),
    "review",
  );
  await press(desktop, "See next practice");
  await stage(desktop, "Next practice");
  await desktop.keyboard.press("Escape");
  await desktop.getByText("Practice time by skill").click();
  assert.equal(await desktop.getByRole("table").getByRole("row").count(), 7);
  console.log(
    "PASS seven Progress histories, separate filters, keyboard modal, evidence and recovery",
  );

  for (const [width, height] of [
    [320, 800],
    [390, 844],
    [834, 1194],
    [1440, 900],
    [1920, 1080],
  ]) {
    for (const colorScheme of ["dark", "light"]) {
      const page = await browser.newPage({
        viewport: { width, height },
        colorScheme,
        reducedMotion: "reduce",
      });
      const errors = [];
      page.on("pageerror", (error) => errors.push(error.message));
      await full(page);
      await page.keyboard.press("Tab");
      assert.equal(
        await page.evaluate(() => document.activeElement.textContent),
        "Skip to content",
      );
      await page.keyboard.press("Enter");
      await stage(page, "Progress");
      assert.equal(
        await page.evaluate(() => document.activeElement.id),
        "main",
      );
      const checks = await page.evaluate(() => {
        const rgb = (color) => color.match(/[\d.]+/g).map(Number);
        const composite = ([r, g, b, a = 1], background) =>
          [r, g, b].map((channel, i) => channel * a + background[i] * (1 - a));
        const luminance = (channels) =>
          channels
            .map((channel) => channel / 255)
            .map((channel) =>
              channel <= 0.04045
                ? channel / 12.92
                : ((channel + 0.055) / 1.055) ** 2.4,
            )
            .reduce(
              (sum, channel, i) => sum + channel * [0.2126, 0.7152, 0.0722][i],
              0,
            );
        const ratio = (first, second) => {
          const values = [luminance(first), luminance(second)].sort(
            (a, b) => a - b,
          );
          return (values[1] + 0.05) / (values[0] + 0.05);
        };
        const text = (selector, background) => {
          const foreground = getComputedStyle(document.querySelector(selector));
          const under = rgb(
            getComputedStyle(document.querySelector(background))
              .backgroundColor,
          );
          return ratio(
            rgb(foreground.color),
            composite(rgb(foreground.backgroundColor), under),
          );
        };
        const bounds = (selector) => {
          const target = document
            .querySelector(selector)
            .getBoundingClientRect();
          return [target.width, target.height];
        };
        return {
          contrasts: [
            text(".study-heading h1", "body"),
            text(".obs-context", "#benchmarks"),
            text("#games .result-status", "#games"),
            text(".guide-action", ".next-sheet"),
            text("#game-source", "#games"),
          ],
          targets: [
            "#scenario",
            "#game-source",
            "#mode",
            ".guide-action",
            "#games summary",
          ].map(bounds),
        };
      });
      for (const contrast of checks.contrasts)
        assert(contrast >= 4.5, "contrast " + contrast);
      for (const [w, h] of checks.targets)
        assert(w >= 24 && h >= 44, "target " + w + "×" + h);
      if (width === 390 && colorScheme === "light") {
        await page.evaluate(() => window.scrollTo(0, 0));
        await capture(page, "progress-mobile");
        if (screenshots)
          await page.screenshot({
            path: join(screenshots, "progress-mobile-full.png"),
            fullPage: true,
          });
      }
      const link = page.locator('.jump-nav a[href="#training"]');
      await link.focus();
      await page.keyboard.press("Enter");
      assert.equal(new URL(page.url()).hash, "#training");
      for (const fixture of Object.keys(HISTORIES)) {
        await page.getByLabel("Sample history").selectOption(fixture);
        for (const item of await page.locator("#details summary").all())
          await item.click();
        assert.equal(
          await page.evaluate(
            () => document.documentElement.scrollWidth - innerWidth,
          ),
          0,
          fixture + " " + width + " " + colorScheme,
        );
        if (width === 320) {
          await page.evaluate(
            () => (document.documentElement.style.fontSize = "200%"),
          );
          assert.equal(
            await page.evaluate(
              () => document.documentElement.scrollWidth - innerWidth,
            ),
            0,
            fixture + " 200% text on " + colorScheme,
          );
          await page.evaluate(
            () => (document.documentElement.style.fontSize = ""),
          );
        }
      }
      assert.deepEqual(errors, []);
      await page.close();
    }
  }
  console.log(
    "PASS reflow, navigation, selected text contrast and target sizes at five widths in both themes",
  );
  console.log("PASS 200% text at 320px across all seven histories");

  for (const [path, expected, revise] of [
    ["self-check.html?case=queen", "Recheck your analysis", null],
    ["self-check.html?case=rook", "Analysis receipt", null],
    ["self-check.html?case=queen&mode=strict", "Analysis receipt", /Line B/],
    [
      "self-check.html?case=rook&mode=strict",
      "Recheck your analysis",
      /Line A/,
    ],
    ["self-check.html?case=recovery", "The check was interrupted", null],
  ]) {
    const page = await browser.newPage({
      viewport: { width: 390, height: 844 },
      colorScheme: "dark",
    });
    await full(page, path);
    const originalBoard = await page.locator("#board").innerHTML();
    assert.equal(
      await page.getByRole("heading", { name: "Review your analysis" }).count(),
      0,
    );
    await press(page, "Submit Attempt 1");
    await stage(page, "Review your analysis");
    assert.doesNotMatch(
      await body(page.locator("#notebook")),
      /stalemate|where to look|receipt|interrupted/i,
    );
    await page.reload();
    await stage(page, "Review your analysis");
    if (revise) {
      await press(page, "Revise my analysis");
      await page.getByRole("radio", { name: revise }).check();
      await press(page, "Submit Attempt 2");
      assert.match(
        await body(page.locator("#notebook")),
        /Attempt 2 saved.*Attempt 1.*kept/s,
      );
    } else {
      await press(page, "Keep my analysis");
      assert.doesNotMatch(await body(page.locator("#notebook")), /Attempt 2/);
    }
    await stage(page, expected);
    if (path.includes("recovery")) {
      await page.reload();
      await stage(page, expected);
      await press(page, "Retry check");
      await stage(page, "Recheck your analysis");
      assert.doesNotMatch(await body(page.locator("#notebook")), /Attempt 2/);
    }
    if (path === "self-check.html?case=rook&mode=strict") {
      await press(page, "Revise my analysis");
      await page.getByRole("radio", { name: /Line B/ }).check();
      await press(page, "Submit Attempt 3");
      await stage(page, "Analysis receipt");
      assert.match(
        await body(page.locator("#notebook")),
        /Attempt 3 saved.*without a hint.*Attempt 1/is,
      );
    }
    if (
      await page.getByRole("heading", { name: "Recheck your analysis" }).count()
    ) {
      await press(page, "Ask where to look");
      await stage(page, "Look at the promotion");
      assert.doesNotMatch(
        await body(page.locator("#notebook")),
        /stalemate|receipt/i,
      );
    }
    assert.equal(await page.locator("#board").innerHTML(), originalBoard);
    await page.close();
  }
  await full(desktop, "self-check.html");
  await press(desktop, "Submit Attempt 1");
  await capture(desktop, "blind-self-check");
  console.log(
    "PASS blind handoff for sound, flawed, revised, resumed and interrupted scripted submissions",
  );
  console.log("Chromium " + browser.version());
} finally {
  await browser.close();
}
