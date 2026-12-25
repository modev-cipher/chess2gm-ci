import { test, expect } from "@playwright/test";

test("home renders resumable session first, enforces Quick Review daily cap + overflow reserve, and supports plan override", async ({
  page,
}) => {
  await page.goto("/?fixture=1");
  await expect(page.getByTestId("home-screen")).toBeVisible();

  // Resumable session offered first above front doors
  const resumable = page.getByTestId("home-resumable-session");
  await expect(resumable).toBeVisible();
  await expect(page.getByTestId("home-resumable-progress")).toHaveText("1 / 4");

  const resumableBox = await resumable.boundingBox();
  const quickBox = await page.getByTestId("home-quick-review").boundingBox();
  expect(resumableBox).not.toBeNull();
  expect(quickBox).not.toBeNull();
  expect(resumableBox!.y).toBeLessThan(quickBox!.y);

  // Quick Review daily cap (12) + overflow reserve (+3)
  await expect(page.getByTestId("home-quick-due-count")).toHaveText("12 due");
  await expect(page.getByTestId("home-quick-overflow")).toContainText(
    "+3 in reserve",
  );

  // Archiving one due item reduces reserve from +3 to +2 while keeping 12 active
  await page.getByTestId("home-archive-item-item-rev-1").click();
  await expect(page.getByTestId("home-quick-overflow")).toContainText(
    "+2 in reserve",
  );

  // Plan reasons stay free of upcoming theme spoilers and support override + reset
  const reasonsCard = page.getByTestId("home-plan-reasons");
  await expect(reasonsCard).toBeVisible();
  const reasonsText = await reasonsCard.innerText();
  expect(reasonsText).not.toMatch(/rook_endgame_activity|intermezzo|fork/i);

  await page.getByTestId("home-override-skill-ENDGAME").click();
  await page.getByTestId("home-override-depth-DEEP_ANALYSIS").click();
  await page.getByTestId("home-plan-override-btn").click();

  await expect(page.getByTestId("home-plan-override-summary")).toContainText(
    /Endgame.*Deep Analysis/,
  );

  await page.getByTestId("home-plan-reset-btn").click();
  await expect(page.getByTestId("home-plan-override-summary")).toHaveCount(0);
});

test("home resumes unfinished daily session and closes to session summary", async ({
  page,
}) => {
  await page.goto("/?fixture=1");
  await page.getByTestId("home-resume-btn").click();
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  await page.getByRole("link", { name: "Today" }).click();
  await page.getByTestId("home-end-session-btn").click();
  await expect(page).toHaveURL(/\/sessions\/sess-fixture-daily-1\/summary/);
  await expect(page.getByTestId("session-summary-screen")).toBeVisible();
  await expect(
    page.getByTestId("summary-open-receipt-run-fixture-arch-1"),
  ).toBeVisible();
});

test("home starts Quick Review and Deep Workbench runs", async ({ page }) => {
  await page.goto("/?fixture=1");
  await page.getByTestId("home-start-quick-btn").click();
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);
  await expect(page.getByTestId("tree-navigator")).toBeVisible();

  await page.goto("/?fixture=1");
  await expect(page.getByTestId("home-deep-workbench")).toBeVisible();
  await page.getByTestId("home-start-deep-btn").click();
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);
  await expect(page.getByTestId("tree-navigator")).toBeVisible();
});

test("ME-01: Progress benchmark section does not render circular link back to Today", async ({
  page,
}) => {
  await page.goto("/progress?fixture=1");
  await expect(page.getByTestId("progress-benchmarks")).toBeVisible();
  await expect(page.getByTestId("progress-start-benchmark-link")).toHaveCount(
    0,
  );
});
