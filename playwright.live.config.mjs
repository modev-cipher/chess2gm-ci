import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "tests/e2e-live",
  fullyParallel: false,
  timeout: 90000,
  use: { baseURL: "http://127.0.0.1:5173" },
  projects: [{ name: "chromium", use: { browserName: "chromium" } }],
  reporter: "list",
});
