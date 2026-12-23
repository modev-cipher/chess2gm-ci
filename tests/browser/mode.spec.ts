import { test, expect } from "@playwright/test";

test("mode stays fixed per run, mode change prompts and starts a linked run keeping old draft", async ({
  page,
}) => {
  await page.goto("/session/new?fixture=1&mode=STANDARD&preset=start");
  await expect(page).toHaveURL(/\/session\/(run-fixture-\d+)/);
  const initialUrl = page.url();
  const initialRunId = new URL(initialUrl).pathname.split("/").pop()!;

  await expect(page.getByTestId("mode-chip")).toHaveAttribute(
    "data-locked",
    "false",
  );

  // Enter move -> mode becomes fixed for this run
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);
  await expect(page.getByTestId("mode-chip")).toHaveAttribute(
    "data-locked",
    "true",
  );
  await expect(page.getByTestId("mode-chip-locked")).toHaveText(
    "Fixed for this run",
  );

  // Choosing another mode asks confirmation; cancelling leaves run untouched
  await page.getByTestId("mode-switch-GUIDED").click();
  await expect(page.getByTestId("mode-change-confirm")).toBeVisible();
  await page.getByTestId("mode-change-cancel-btn").click();
  await expect(page.getByTestId("mode-change-confirm")).toHaveCount(0);
  expect(page.url()).toContain(initialRunId);
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  // Confirming starts a new linked run in Guided and leaves old draft intact
  await page.getByTestId("mode-switch-GUIDED").click();
  await page.getByTestId("mode-change-confirm-btn").click();

  await expect(page).not.toHaveURL(new RegExp(`/session/${initialRunId}`));
  await expect(page.getByTestId("mode-chip")).toHaveAttribute(
    "data-mode",
    "GUIDED",
  );
  await expect(page.locator(".tree-line-node")).toHaveCount(0);

  // Navigate back to original run and verify old draft is still there
  await page.goBack();
  await expect(page).toHaveURL(new RegExp(`/session/${initialRunId}`));
  await expect(page.getByTestId("mode-chip")).toHaveAttribute(
    "data-mode",
    "STANDARD",
  );
  await expect(page.locator(".tree-line-node")).toHaveCount(1);
  await expect(page.locator(".tree-line-node").first()).toContainText("e2e4");
});

test("Standard shows pre-commit reminder once; Strict accepts fast single-candidate commit silently", async ({
  page,
}) => {
  // 1. Standard: reminder appears once for single-candidate commit
  await page.goto("/session/new?fixture=1&mode=STANDARD&preset=start");
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();

  await page.getByTestId("commit-submit").click();
  const reminder = page.getByTestId("pre-commit-reminder");
  await expect(reminder).toBeVisible();
  await expect(reminder).toContainText(
    "Have you checked the opponent's best reply?",
  );

  // Cancel reminder -> returns to editing without submitting
  await page.getByTestId("reminder-cancel").click();
  await expect(reminder).toHaveCount(0);
  await expect(page.getByTestId("commit-received")).toHaveCount(0);

  // Second commit in the same run does NOT repeat the reminder
  await page.getByTestId("commit-submit").click();
  await expect(page.getByTestId("pre-commit-reminder")).toHaveCount(0);
  await expect(page.getByTestId("commit-received")).toBeVisible();

  // 2. Strict OTB: fast single-candidate commit shows NO prompt or dialog
  await page.goto("/session/new?fixture=1&mode=STRICT_OTB&preset=start");
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();
  await page.getByTestId("commit-submit").click();

  await expect(page.getByTestId("pre-commit-reminder")).toHaveCount(0);
  await expect(page.getByTestId("commit-received")).toBeVisible();
});
