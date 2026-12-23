import { test, expect } from "@playwright/test";

test("sound, haptics, and study theme switches persist across reload", async ({
  page,
}) => {
  await page.goto("/settings?tab=comfort");

  const lightBtn = page.getByTestId("setting-theme-light");
  const darkBtn = page.getByTestId("setting-theme-dark");
  const soundSwitch = page.getByTestId("setting-sound");
  const hapticsSwitch = page.getByTestId("setting-haptics");

  // Audio OFF default (Text-First) and Haptics ON default
  await expect(soundSwitch).toHaveAttribute("aria-checked", "false");
  await expect(hapticsSwitch).toHaveAttribute("aria-checked", "true");
  await expect(page.getByRole("status")).toHaveCount(0);

  await soundSwitch.click();
  await hapticsSwitch.click();
  await lightBtn.click();
  await expect(soundSwitch).toHaveAttribute("aria-checked", "true");
  await expect(hapticsSwitch).toHaveAttribute("aria-checked", "false");
  await expect(lightBtn).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");

  await page.reload();
  await expect(soundSwitch).toHaveAttribute("aria-checked", "true");
  await expect(hapticsSwitch).toHaveAttribute("aria-checked", "false");
  await expect(lightBtn).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");

  await soundSwitch.click();
  await darkBtn.click();
  await page.reload();
  await expect(soundSwitch).toHaveAttribute("aria-checked", "false");
  await expect(hapticsSwitch).toHaveAttribute("aria-checked", "false");
  await expect(darkBtn).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("html")).not.toHaveAttribute("data-theme", "light");
});

test("settings works for session and shows honest notice when localStorage throws", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, "localStorage", {
      configurable: true,
      get() {
        throw new Error("Storage disabled");
      },
    });
  });

  await page.goto("/settings?tab=comfort");

  await expect(page.getByRole("status")).toContainText(
    "Browser storage is unavailable",
  );

  const soundSwitch = page.getByTestId("setting-sound");
  await expect(soundSwitch).toHaveAttribute("aria-checked", "false");
  await soundSwitch.click();
  await expect(soundSwitch).toHaveAttribute("aria-checked", "true");
});
