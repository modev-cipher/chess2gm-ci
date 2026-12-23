import { test, expect } from "@playwright/test";

test("tree navigator builds three branches, switches siblings, declares evals, prunes with Escape cancel, and restores from saved draft", async ({
  page,
}) => {
  await page.goto("/session/new?fixture=1&mode=GUIDED&preset=start");
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  // Branch 1: 1. e2e4 e7e5
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  await page.locator('.c2gm-board-square[data-square="e7"]').click();
  await page.locator('.c2gm-board-square[data-square="e5"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(2);

  // Declare UNCLEAR verdict via EvalPicker keyboard navigation
  const unclearBtn = page.getByTestId("eval-option-UNCLEAR");
  await page.getByTestId("eval-option-=").focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(unclearBtn).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(unclearBtn).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByTestId("tree-node-eval-n2")).toHaveText("UNCLEAR");

  // Branch 2: fork back to root -> 1. d2d4 (SAN: d4)
  await page.getByTestId("tree-fork-root").click();
  await page.locator('.c2gm-board-square[data-square="d2"]').click();
  await page.locator('.c2gm-board-square[data-square="d4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);
  await expect(page.locator(".tree-line-node").first()).toContainText(
    /d4|d2d4/,
  );

  // Branch 3: fork back to root -> 1. c2c4 (SAN: c4)
  await page.getByTestId("tree-fork-root").click();
  await page.locator('.c2gm-board-square[data-square="c2"]').click();
  await page.locator('.c2gm-board-square[data-square="c4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);
  await expect(page.locator(".tree-line-node").first()).toContainText(
    /c4|c2c4/,
  );
  await expect(page.getByTestId("tree-sibling-badge-n4")).toHaveText("3/3");

  // Keyboard sibling navigation switches across the 3 branches
  const nav = page.getByTestId("tree-navigator");
  await nav.focus();
  await page.keyboard.press("ArrowUp");
  await expect(page.locator(".tree-line-node").first()).toContainText(
    /d4|d2d4/,
  );
  await expect(page.getByTestId("tree-sibling-badge-n3")).toHaveText("2/3");

  await page.keyboard.press("ArrowUp");
  await expect(page.locator(".tree-line-node").first()).toContainText(
    /e4|e2e4/,
  );
  await expect(page.locator(".tree-line-node")).toHaveCount(1);
  await page.keyboard.press("ArrowRight");
  await expect(page.locator(".tree-line-node")).toHaveCount(2);
  await expect(page.getByTestId("tree-node-eval-n2")).toHaveText("UNCLEAR");

  // Commit ply-1 candidate e2e4 (n1) — displays SAN in Guided mode
  await page.getByTestId("tree-commit-candidate-n1").click();
  await expect(page.getByTestId("commit-candidate-summary")).toContainText(
    "e4",
  );

  // Prune confirmation cancelled by Escape leaves branch untouched
  await page.getByTestId("tree-candidate-n4").locator("button").first().click();
  await page.getByTestId("tree-node-prune-n4").click();
  await expect(page.getByTestId("tree-prune-confirm")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("tree-prune-confirm")).toHaveCount(0);
  await expect(page.getByTestId("tree-candidate-n4")).toHaveCount(1);

  // Confirm prune of branch n4 (c2c4)
  await page.getByTestId("tree-node-prune-n4").click();
  await page.getByTestId("tree-prune-confirm-btn").click();
  await expect(page.getByTestId("tree-candidate-n4")).toHaveCount(0);

  // Navigator never reveals engine scores or legality fields
  const navText = await nav.innerText();
  expect(navText).not.toMatch(
    /strictlyLegal|GHOST_ORIGIN|strictFen|centipawn/i,
  );

  // Save draft and reload page; verify restored branches, verdict, and pointer
  await page.getByTestId("draft-save-now").click();
  await expect(page.getByTestId("draft-sync-status")).toContainText(
    "Draft saved",
  );
  await page.reload();
  await expect(page.getByTestId("tree-candidate-n1")).toHaveCount(1);
  await expect(page.getByTestId("tree-candidate-n3")).toHaveCount(1);
  await expect(page.getByTestId("tree-candidate-n4")).toHaveCount(0);
  await expect(page.getByTestId("commit-candidate-summary")).toContainText(
    "e2e4",
  );

  await page.getByTestId("tree-candidate-n1").locator("button").first().click();
  await page.getByTestId("tree-step-forward").click();
  await expect(page.getByTestId("tree-node-eval-n2")).toHaveText("UNCLEAR");
});

test("tree navigator stays responsive on long lines with windowing (> 40 plies)", async ({
  page,
}) => {
  await page.goto("/session/new?fixture=1&mode=STRICT_OTB&preset=start");
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  // Enter 42 plies via alternating coordinates in Strict OTB
  for (let i = 0; i < 42; i++) {
    const from = i % 2 === 0 ? "g1" : "g8";
    const to = i % 2 === 0 ? "f3" : "f6";
    const backFrom = i % 2 === 0 ? "f3" : "f6";
    const backTo = i % 2 === 0 ? "g1" : "g8";
    if (i % 4 < 2) {
      await page.locator(`.c2gm-board-square[data-square="${from}"]`).click();
      await page.locator(`.c2gm-board-square[data-square="${to}"]`).click();
    } else {
      await page
        .locator(`.c2gm-board-square[data-square="${backFrom}"]`)
        .click();
      await page.locator(`.c2gm-board-square[data-square="${backTo}"]`).click();
    }
  }

  await expect(page.getByTestId("tree-node-count")).toContainText("42 moves");
  await expect(page.getByTestId("tree-window-bar")).toBeVisible();
  await expect(page.locator(".tree-line-node")).toHaveCount(40);
  const startMs = Date.now();
  await page.getByTestId("tree-step-back").click();
  const elapsed = Date.now() - startMs;
  expect(elapsed).toBeLessThan(1000);
});
