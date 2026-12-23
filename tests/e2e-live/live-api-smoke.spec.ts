import { test, expect } from "@playwright/test";
import { ReceiptEndpointResponseSchema } from "../../packages/contracts/src/index.ts";

test("live Web<->API stack (Still-Board UI): Today -> Session -> Blind/Self Check -> Pinpoint -> Sparring -> Receipt -> Keep -> Games Sync -> Archive -> Progress -> Settings Export", async ({
  page,
}) => {
  // 1. Today loads cleanly and creates a real Guest session against PostgreSQL
  await page.goto("/today");
  await expect(
    page.getByRole("heading", { level: 1, name: "Today" }),
  ).toBeVisible();
  const tryBtn = page.getByRole("button", {
    name: /Try a position|Start a blind calculation/i,
  });
  if (await tryBtn.isVisible()) {
    await tryBtn.click();
    await expect(
      page.getByRole("heading", {
        name: /Your first session|Today['’]s session|Deep workbench|Quick review/i,
      }),
    ).toBeVisible({ timeout: 15000 });
  }

  // 2. Start a real seeded calculation run against live Rust API + PostgreSQL
  await page.goto(
    "/session/new?positionId=pos-1&exerciseVersionId=e2e-ev-1&mode=STANDARD",
  );
  await expect(page).toHaveURL(/\/session\/(?!new)[^?]+/, { timeout: 15000 });
  const runUrl = new URL(page.url());
  const runId = decodeURIComponent(runUrl.pathname.replace("/session/", ""));
  expect(runId.length).toBeGreaterThan(0);

  // Play flawed candidate 1. e2e4 (rubric requires 1. d2d4) on the Still-Board and commit
  await page.locator('[data-sq="e2"]').click();
  await page.locator('[data-sq="e4"]').click();
  await expect(page.locator(".sb-cand")).toHaveCount(1);

  const commitBtn = page.getByRole("button", {
    name: /^(Commit|Commit calculation|Confirm and commit|Submit)$/i,
  });
  await commitBtn.click();
  // Standard mode shows single-candidate reminder once before confirm modal
  const confirmAgain = page.getByRole("button", {
    name: /^Confirm and commit$/i,
  });
  if (await confirmAgain.isVisible()) {
    await confirmAgain.click();
  }
  const commitNow = page.getByRole("button", { name: "Commit now" });
  if (await commitNow.isVisible()) {
    await commitNow.click();
  }

  // 3. Real AuditSupervisor completes -> Stage 1 Blind Check (neutral) -> Confirm
  const blindCheck = page.locator('[data-stage="BLIND_CHECK"]');
  await expect(blindCheck).toBeVisible({ timeout: 20000 });
  const blindText = await blindCheck.innerText();
  expect(blindText).not.toMatch(/correct|blunder|fault|win probability|cp/i);
  await page.getByRole("button", { name: "Confirm and see feedback" }).click();

  // 4. Stage 2 Self-Check (zero spoiler) -> Pip 1 Pinpoint (with real breakdownFaultId)
  const selfCheck = page.locator('[data-stage="SELF_CHECK"]');
  await expect(selfCheck).toBeVisible({ timeout: 15000 });
  const selfText = await selfCheck.innerText();
  expect(selfText).not.toMatch(/e2e4|d2d4|ply 1|MISSED_|breakdownNodeId/i);

  const pinpointBtn = page.getByTestId("self-check-request-help");
  await pinpointBtn.focus();
  // Verify a single tap does not bypass the 450ms hold-to-reveal guard
  await page.keyboard.press("h");
  await expect(page.locator('[data-stage="PINPOINT"]')).toHaveCount(0);
  // Hold 'h' past 450ms to reveal Pinpoint deliberately
  await page.keyboard.down("h");
  await page.waitForTimeout(550);
  await page.keyboard.up("h");
  await expect(page.locator('[data-stage="PINPOINT"]')).toBeVisible({
    timeout: 15000,
  });

  // 5. Escalate to Sparring ("Test my idea") -> proves F-01 sends real audit faultId
  await page.getByRole("button", { name: "Test my idea" }).click();
  await expect(page.locator('[data-stage="SPARRING"]')).toBeVisible({
    timeout: 15000,
  });

  // Play sound continuation 1... e7e5 from the n1 (after 1. e4) board -> real ChallengeEvaluator verifies & resolves
  await page.locator('[data-sq="e7"]').click();
  await page.locator('[data-sq="e5"]').click();
  const [attemptRes] = await Promise.all([
    page.waitForResponse(
      (res) =>
        res.request().method() === "POST" &&
        res.url().includes("/api/challenges/") &&
        res.url().endsWith("/attempts"),
    ),
    page.getByRole("button", { name: "Submit response" }).click(),
  ]);
  const attemptBody = await attemptRes.json();
  expect(
    attemptRes.status(),
    `Challenge attempt failed (${attemptRes.status()}): ${JSON.stringify(attemptBody)}`,
  ).toBe(200);
  expect(
    attemptBody,
    `Challenge attempt did not resolve run: ${JSON.stringify(attemptBody)}`,
  ).toMatchObject({
    verified: true,
    repaired: true,
    resolved: true,
  });

  // 6. Stage 5 Analysis Receipt renders cleanly
  const receipt = page.locator('[data-stage="RECEIPT"]');
  await expect(receipt).toBeVisible({ timeout: 20000 });
  await expect(receipt).toContainText(
    /Repaired with hint|Repaired with guidance|Assisted correction/i,
  );

  // 7. Direct GET /api/runs/{runId}/receipt parses cleanly via ReceiptEndpointResponseSchema
  const rawReceipt = await page.evaluate(async (id) => {
    const res = await fetch(`/api/runs/${encodeURIComponent(id)}/receipt`, {
      credentials: "include",
    });
    return { status: res.status, body: await res.json() };
  }, runId);
  expect(rawReceipt.status).toBe(200);
  const parsedReceipt = ReceiptEndpointResponseSchema.safeParse(
    rawReceipt.body,
  );
  expect(parsedReceipt.success).toBe(true);
  if (parsedReceipt.success) {
    expect(parsedReceipt.data.stage).toBe("RECEIPT");
    expect(parsedReceipt.data.resolution.outcome).toBe("ASSISTED_CORRECTION");
  }

  // 8. Real Keep round-trip against PostgreSQL
  await page
    .getByRole("button", { name: /Keep for review|Queue spaced retest/i })
    .click();
  await expect(
    page.getByRole("button", {
      name: /Kept for review|Kept in review deck/i,
    }),
  ).toBeVisible({ timeout: 10000 });

  // 9. Games Sync: import Chess.com handle -> real ImportWorker + GET /api/imports/active
  await page.goto("/games");
  await expect(
    page.getByRole("heading", { level: 1, name: "Games" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Chess.com" }).click();
  await page.locator("#games-username").fill("e2e_club");
  await page.getByRole("button", { name: "Import games" }).click();
  await expect(page.locator(".co-glist")).toBeVisible({ timeout: 20000 });

  const activeCheck = await page.evaluate(async () => {
    const res = await fetch("/api/imports/active", { credentials: "include" });
    return { status: res.status, body: await res.json() };
  });
  expect(activeCheck.status).toBe(200);
  expect(activeCheck.body.activeImport).toBeNull();

  // Verify totalPlies field on live GET /api/games and live /api/games/baselines
  const gamesWireCheck = await page.evaluate(async () => {
    const gRes = await fetch("/api/games?limit=10", { credentials: "include" });
    const bRes = await fetch("/api/games/baselines", {
      credentials: "include",
    });
    return {
      gamesStatus: gRes.status,
      gamesBody: await gRes.json(),
      baselinesStatus: bRes.status,
      baselinesBody: await bRes.json(),
    };
  });
  expect(gamesWireCheck.gamesStatus).toBe(200);
  expect(gamesWireCheck.gamesBody.games.length).toBeGreaterThanOrEqual(1);
  expect(typeof gamesWireCheck.gamesBody.games[0].totalPlies).toBe("number");
  expect(gamesWireCheck.gamesBody.games[0].totalPlies).toBeGreaterThanOrEqual(
    20,
  );
  expect(gamesWireCheck.baselinesStatus).toBe(200);
  expect(Array.isArray(gamesWireCheck.baselinesBody.baselines)).toBe(true);

  // 10. Archive & Progress against live Rust API
  await page.goto("/archive");
  await expect(page.getByTestId("archive-screen")).toBeVisible();
  await expect(page.getByTestId("archive-list")).toBeVisible();

  await page.goto("/progress");
  await expect(
    page.getByRole("heading", { level: 1, name: "Progress" }),
  ).toBeVisible();

  // 11. Settings: weekly target + 1-Click Export against live API
  await page.goto("/settings?tab=train");
  await expect(page.getByTestId("setting-weekly-target-5")).toBeVisible();
  const weeklyTargetResp = page.waitForResponse(
    (resp) =>
      resp.url().includes("/api/goals/weekly-target") &&
      resp.request().method() === "PUT" &&
      resp.status() === 200,
  );
  await page.getByTestId("setting-weekly-target-5").click();
  await weeklyTargetResp;

  await page.goto("/settings?tab=account");
  await expect(page.getByTestId("setting-export-data")).toBeVisible();
  const exportResp = page.waitForResponse(
    (resp) =>
      resp.url().includes("/api/account/export") &&
      resp.request().method() === "POST" &&
      (resp.status() === 200 || resp.status() === 201),
  );
  await page.getByTestId("setting-export-data").click();
  await exportResp;
});
