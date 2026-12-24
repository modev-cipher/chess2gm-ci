import { test, expect, type Locator, type Page } from "@playwright/test";

async function holdButton(page: Page, locator: Locator, ms: number) {
  await locator.scrollIntoViewIfNeeded();
  const box = await locator.boundingBox();
  expect(box).not.toBeNull();
  const cx = box!.x + box!.width / 2;
  const cy = box!.y + box!.height / 2;
  await page.mouse.move(cx, cy);
  await page.mouse.down();
  await page.waitForTimeout(ms);
  await page.mouse.up();
}

test("450ms hold pinpoint -> ochre divergence -> sparring wrong/sound-alt/repair -> receipt keep & test-my-idea", async ({
  page,
}) => {
  await page.goto(
    "/session/new?fixture=1&mode=STANDARD&preset=start&scenario=flawed",
  );
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();

  await page.getByTestId("commit-submit").click();
  await page.getByTestId("reminder-confirm").click();

  await expect(page.getByTestId("review-blind-check")).toBeVisible();
  await page.getByTestId("blind-check-confirm").click();
  await expect(page.getByTestId("review-self-check")).toBeVisible();

  // Short tap (<450ms) on Pinpoint does NOT escalate
  const pinpointBtn = page.getByTestId("hint-pinpoint-btn");
  await holdButton(page, pinpointBtn, 120);
  await expect(page.getByTestId("review-self-check")).toBeVisible();
  await expect(page.getByTestId("review-pinpoint")).toHaveCount(0);

  // Full >=450ms press-and-hold escalates to Pip 1 Pinpoint with ochre divergence highlight
  await holdButton(page, pinpointBtn, 520);
  const pinpoint = page.getByTestId("review-pinpoint");
  await expect(pinpoint).toBeVisible();
  await expect(pinpoint).toHaveAttribute("data-tier", "PINPOINT");
  await expect(page.getByTestId("hint-ladder")).toHaveAttribute(
    "data-rung",
    "1",
  );
  await expect(pinpoint.locator('[data-divergence-ply="true"]')).toBeVisible();

  // Hold Pip 2 Geometric Nudge -> coach square highlights appear on board
  await holdButton(page, page.getByTestId("hint-geometric-btn"), 520);
  await expect(pinpoint).toHaveAttribute("data-tier", "GEOMETRIC_HINT");
  await expect(page.getByTestId("hint-ladder")).toHaveAttribute(
    "data-rung",
    "2",
  );
  await expect(
    page.locator('[data-overlay="highlight"][data-tone="coach"]'),
  ).toHaveCount(2);

  // Hold Pip 3 Sparring -> enters interactive sparring board
  await holdButton(page, page.getByTestId("hint-sparring-btn"), 520);
  await expect(page.getByTestId("review-sparring")).toBeVisible();
  await expect(page.getByTestId("hint-ladder")).toHaveAttribute(
    "data-rung",
    "3",
  );

  // Play move on sparring board -> board dims & Escape returns to root
  await page.locator('.c2gm-board-square[data-square="a2"]').click();
  await page.locator('.c2gm-board-square[data-square="a3"]').click();
  await expect(page.locator('.c2gm-board[data-dimmed="true"]')).toHaveCount(1);
  await expect(page.getByTestId("return-to-root-btn")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("return-to-root-btn")).toHaveCount(0);
  await expect(page.getByTestId("sparring-empty")).toBeVisible();

  // Wrong continuation keeps challenge open
  await page.locator('.c2gm-board-square[data-square="a2"]').click();
  await page.locator('.c2gm-board-square[data-square="a3"]').click();
  await page.getByTestId("sparring-submit").click();
  await expect(page.getByTestId("sparring-feedback")).toContainText(
    "leaves the fault unresolved",
  );
  await expect(page.getByTestId("review-sparring")).toBeVisible();

  // Sound alternative gives non-punitive feedback
  await page.locator('.c2gm-board-square[data-square="d2"]').click();
  await page.locator('.c2gm-board-square[data-square="d4"]').click();
  await page.getByTestId("sparring-submit").click();
  await expect(page.getByTestId("sparring-feedback")).toContainText(
    "Try again — sound move, look for a stronger continuation.",
  );

  // Winning repair resolves to Assisted Correction receipt
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("sparring-submit").click();

  const receipt = page.getByTestId("analysis-receipt");
  await expect(receipt).toBeVisible();
  await expect(page.getByTestId("receipt-outcome-chip")).toContainText(
    "Assisted correction",
  );

  // Inspecting critical line ply dims board and Escape returns to root
  await page.getByTestId("receipt-best-ply-1").click();
  await expect(page.locator('.c2gm-board[data-dimmed="true"]')).toHaveCount(1);
  await expect(page.getByTestId("return-to-root-btn")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("return-to-root-btn")).toHaveCount(0);

  // Keep -> Mastered/Archive toggle
  await page.getByTestId("receipt-keep-btn").click();
  await expect(page.getByTestId("receipt-archive-btn")).toBeVisible();
  await page.getByTestId("receipt-archive-btn").click();
  await expect(page.getByTestId("receipt-keep-btn")).toBeVisible();

  // Post-receipt "Test My Idea" sideline sandbox does not mutate Attempt 1
  await page.getByTestId("receipt-test-idea-btn").click();
  await expect(page.getByTestId("sparring-sandbox")).toBeVisible();
  await page.locator('.c2gm-board-square[data-square="g1"]').click();
  await page.locator('.c2gm-board-square[data-square="f3"]').click();
  await expect(page.getByTestId("sparring-moves")).toContainText("Nf3");
  await page.getByTestId("sparring-close-sandbox").click();
  await expect(page.getByTestId("sparring-sandbox")).toHaveCount(0);
  await expect(page.getByTestId("receipt-outcome-chip")).toContainText(
    "Assisted correction",
  );
});
