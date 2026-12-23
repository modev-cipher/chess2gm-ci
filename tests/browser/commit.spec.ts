import { test, expect } from "@playwright/test";

test("commit flow in fixture mode: save, reload, commit, operational received state only", async ({
  page,
}) => {
  await page.goto("/session/new?fixture=1&mode=STRICT_OTB&preset=start");
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);

  // Commit disabled before choosing a candidate
  await expect(page.getByTestId("commit-submit")).toBeDisabled();

  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  await page.getByTestId("tree-commit-candidate-n1").click();
  await expect(page.getByTestId("commit-submit")).toBeEnabled();
  await page.getByTestId("draft-save-now").click();
  await expect(page.getByTestId("draft-sync-status")).toContainText(
    "Draft saved",
  );

  // Reload and commit (STRICT_OTB masks committed move notation pre-commit)
  await page.reload();
  await expect(page.getByTestId("commit-candidate-summary")).toContainText(
    "•••",
  );
  await expect(page.getByTestId("commit-candidate-summary")).not.toContainText(
    "e2e4",
  );
  await page.getByTestId("commit-submit").click();

  const received = page.getByTestId("commit-received");
  await expect(received).toBeVisible();
  await expect(received).toContainText("Submission received");
  const bodyText = await received.innerText();
  expect(bodyText).not.toMatch(/correct|blunder|fault|grade|score/i);
});

test("HTTP API commit handles dropped response replay with identical idempotencyKey, 409 STALE_SUBMISSION, and 503 admission failure", async ({
  page,
}) => {
  const seenKeys: Array<{
    readonly idempotencyKey: string;
    readonly submissionId: string;
  }> = [];
  let scenario: "DROP_THEN_REPLAY" | "STALE_409" | "UNAVAILABLE_503_THEN_OK" =
    "DROP_THEN_REPLAY";

  await page.route("**/api/session", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ kind: "GUEST", principalId: "guest-commit-1" }),
    }),
  );

  await page.route("**/api/runs/run-http-commit-*/draft", async (route) => {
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
        draftId: "draft-http-commit",
        revision: 1,
        forked: false,
      }),
    });
  });

  await page.route("**/api/runs/run-http-commit-*/review", async (route) => {
    await route.fulfill({
      status: 404,
      contentType: "application/json",
      body: JSON.stringify({
        error: { code: "NOT_FOUND", retryable: false },
      }),
    });
  });

  await page.route(
    "**/api/runs/run-http-commit-*/submissions",
    async (route) => {
      const body = JSON.parse(route.request().postData() ?? "{}");
      seenKeys.push({
        idempotencyKey: body.idempotencyKey,
        submissionId: body.submissionId,
      });

      if (scenario === "DROP_THEN_REPLAY") {
        if (seenKeys.length === 1) {
          await route.abort("failed");
          return;
        }
        await route.fulfill({
          status: 202,
          contentType: "application/json",
          body: JSON.stringify({
            submissionId: body.submissionId,
            jobId: "job-replay-1",
            attemptIndex: 1,
            duplicate: true,
          }),
        });
        return;
      }

      if (scenario === "STALE_409") {
        await route.fulfill({
          status: 409,
          contentType: "application/json",
          body: JSON.stringify({
            error: { code: "STALE_SUBMISSION", retryable: false },
          }),
        });
        return;
      }

      if (seenKeys.length === 1) {
        await route.fulfill({
          status: 503,
          contentType: "application/json",
          body: JSON.stringify({
            error: { code: "ADMISSION_UNAVAILABLE", retryable: true },
          }),
        });
        return;
      }
      await route.fulfill({
        status: 202,
        contentType: "application/json",
        body: JSON.stringify({
          submissionId: body.submissionId,
          jobId: "job-503-recover",
          attemptIndex: 1,
          duplicate: false,
        }),
      });
    },
  );

  // 1. Dropped response replay
  await page.goto(
    "/session/run-http-commit-1?mode=STRICT_OTB&preset=start&shell=legacy",
  );
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();
  await page.getByTestId("commit-submit").click();

  await expect(page.getByTestId("commit-retry-error")).toBeVisible();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  await page.getByTestId("commit-retry").click();
  await expect(page.getByTestId("commit-received")).toBeVisible();
  expect(seenKeys.length).toBe(2);
  expect(seenKeys[1]).toEqual(seenKeys[0]);

  // 2. 409 STALE_SUBMISSION keeps draft
  seenKeys.length = 0;
  scenario = "STALE_409";
  await page.goto(
    "/session/run-http-commit-2?mode=STRICT_OTB&preset=start&shell=legacy",
  );
  await page.locator('.c2gm-board-square[data-square="d2"]').click();
  await page.locator('.c2gm-board-square[data-square="d4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();
  await page.getByTestId("commit-submit").click();

  await expect(page.getByTestId("commit-stale-error")).toBeVisible();
  await expect(page.getByTestId("commit-stale-error")).toContainText(
    "Another device or tab committed first",
  );
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  // 3. 503 admission failure keeps draft and retries with same key
  seenKeys.length = 0;
  scenario = "UNAVAILABLE_503_THEN_OK";
  await page.goto(
    "/session/run-http-commit-3?mode=STRICT_OTB&preset=start&shell=legacy",
  );
  await page.locator('.c2gm-board-square[data-square="c2"]').click();
  await page.locator('.c2gm-board-square[data-square="c4"]').click();
  await page.getByTestId("tree-commit-candidate-n1").click();
  await page.getByTestId("commit-submit").click();

  await expect(page.getByTestId("commit-retry-error")).toBeVisible();
  await page.getByTestId("commit-retry").click();
  await expect(page.getByTestId("commit-received")).toBeVisible();
  expect(seenKeys.length).toBe(2);
  expect(seenKeys[1]).toEqual(seenKeys[0]);
});
