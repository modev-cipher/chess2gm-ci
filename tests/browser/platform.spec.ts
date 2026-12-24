import { test, expect, type Page } from "@playwright/test";

/** The older shell puts a fresh board down when the draft answer arrives, so moves wait for the last of its loading calls. */
async function openRun(page: Page, runId: string): Promise<void> {
  const loaded = page.waitForResponse((response) =>
    response.url().includes(`/api/runs/${runId}/review`),
  );
  await page.goto(`/session/${runId}?mode=STANDARD&preset=start&shell=legacy`);
  await loaded;
}

test("IndexedDbLocalRepository persists drafts across page reload", async ({
  page,
}) => {
  await page.goto("/session/new?fixture=1&mode=GUIDED&preset=start");
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  // Enter e2e4 and wait for draft to save
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);
  await page.getByTestId("draft-save-now").click();
  await expect(page.getByTestId("draft-sync-status")).toContainText(
    /Draft saved|rev 1/,
  );

  // Reload clears in-memory fixture state; draft restores from IndexedDB
  await page.reload();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);
  await expect(page.locator(".tree-line-node").first()).toContainText("e2e4");
});

test("Checkpoint verifies immediately in Guided and stays neutral in Standard", async ({
  page,
}) => {
  // 1. Guided: verifies delta pass and fail
  await page.goto("/session/new?fixture=1&mode=GUIDED&preset=start");
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  await page.getByTestId("checkpoint-moved-from").fill("e2");
  await page.getByTestId("checkpoint-moved-to").fill("e4");
  await page.getByTestId("checkpoint-add-moved").click();
  await page.getByTestId("checkpoint-pawn-file-e").click();
  await page.getByTestId("checkpoint-submit").click();

  const guidedPass = page.getByTestId("checkpoint-result");
  await expect(guidedPass).toBeVisible();
  await expect(guidedPass).toHaveAttribute("data-checkpoint-passed", "true");
  await expect(guidedPass).toContainText("matches position");

  // Incorrect delta in Guided fails clearly
  await page.getByRole("button", { name: "Remove e2 to e4" }).click();
  await page.getByTestId("checkpoint-moved-from").fill("e2");
  await page.getByTestId("checkpoint-moved-to").fill("e3");
  await page.getByTestId("checkpoint-submit").click();
  await expect(guidedPass).toHaveAttribute("data-checkpoint-passed", "false");
  await expect(guidedPass).toContainText("does not match");

  // 2. Standard: records checkpoint without revealing pass/fail
  await page.goto("/session/new?fixture=1&mode=STANDARD&preset=start");
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  await page.getByTestId("checkpoint-moved-from").fill("e2");
  await page.getByTestId("checkpoint-moved-to").fill("e4");
  await page.getByTestId("checkpoint-pawn-file-e").click();
  await page.getByTestId("checkpoint-submit").click();

  const stdResult = page.getByTestId("checkpoint-result");
  await expect(stdResult).toBeVisible();
  await expect(stdResult).toHaveText("Checkpoint recorded.");
  await expect(stdResult).toHaveAttribute("data-checkpoint-recorded", "true");
  const passedAttr = await stdResult.getAttribute("data-checkpoint-passed");
  expect(passedAttr).toBeNull();
});

test("HttpApiAdapter handles session, draft, and checkpoint HTTP wire contracts", async ({
  page,
}) => {
  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "GUEST", principalId: "guest-http-1" }),
    }),
  );
  await page.route("**/api/runs/run-http-cp/draft", async (route) => {
    if (route.request().method() === "GET") {
      await route.fulfill({
        status: 404,
        contentType: "application/json",
        body: JSON.stringify({
          error: { code: "NOT_FOUND", retryable: false },
        }),
      });
      return;
    }
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        draftId: "draft-http-1",
        revision: 1,
        forked: false,
      }),
    });
  });
  await page.route("**/api/runs/run-http-cp/checkpoints", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ checkpointId: "cp-http-1", recorded: true }),
    }),
  );

  await openRun(page, "run-http-cp");
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  await page.getByTestId("checkpoint-moved-from").fill("e2");
  await page.getByTestId("checkpoint-moved-to").fill("e4");
  await page.getByTestId("checkpoint-pawn-file-e").click();
  await page.getByTestId("checkpoint-submit").click();

  await expect(page.getByTestId("checkpoint-result")).toHaveText(
    "Checkpoint recorded.",
  );
});

test("Retried draft save after lost response reuses commandKey without forking", async ({
  page,
}) => {
  const seenSaves: Array<{
    commandKey: string;
    expectedRevision: number;
    draftId: string | null;
  }> = [];

  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "GUEST", principalId: "guest-http-retry" }),
    }),
  );

  await page.route("**/api/runs/run-http-retry/draft", async (route) => {
    if (route.request().method() === "GET") {
      await route.fulfill({
        status: 404,
        contentType: "application/json",
        body: JSON.stringify({
          error: { code: "NOT_FOUND", retryable: false },
        }),
      });
      return;
    }
    const payload = route.request().postDataJSON() as {
      commandKey: string;
      expectedRevision: number;
      draftId: string | null;
    };
    seenSaves.push({
      commandKey: payload.commandKey,
      expectedRevision: payload.expectedRevision,
      draftId: payload.draftId,
    });
    if (seenSaves.length === 1) {
      await route.abort("failed");
      return;
    }
    const sameKey = seenSaves[0]!.commandKey === payload.commandKey;
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        draftId: "draft-retry-1",
        revision: 1,
        forked: !sameKey,
      }),
    });
  });

  await openRun(page, "run-http-retry");
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  await expect(page.getByTestId("draft-sync-status")).toContainText(/offline/i);
  await page.getByTestId("draft-save-now").click();

  await expect(page.getByTestId("draft-sync-status")).toContainText(
    "Draft saved (rev 1)",
  );
  expect(seenSaves.length).toBeGreaterThanOrEqual(2);
  expect(seenSaves[1]!.commandKey).toBe(seenSaves[0]!.commandKey);
  expect(seenSaves[1]!.expectedRevision).toBe(0);
  await expect(page.getByTestId("session-conflict-notice")).toHaveCount(0);
});

test("Local storage failure shows explicit device-storage notice", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, "indexedDB", {
      configurable: true,
      get() {
        return {
          open() {
            throw new DOMException("Storage disabled", "SecurityError");
          },
        };
      },
    });
  });

  await page.goto("/session/new?fixture=1&mode=GUIDED&preset=start");
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  const notice = page.getByTestId("local-storage-notice");
  await expect(notice).toBeVisible();
  await expect(notice).toContainText("not saved on this device");
});
