import { test, expect } from "@playwright/test";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const CADDYFILE_PATH = path.resolve("deploy/Caddyfile");
const DIST_DIR = path.resolve("apps/web/dist");

interface ParsedCaddyPolicy {
  readonly securityHeaders: Record<string, string>;
  readonly securityHeadersDeferred: boolean;
  readonly cacheControl: {
    readonly immutable: string;
    readonly noCache: string;
  };
}

function parseCaddyPolicy(raw: string): ParsedCaddyPolicy {
  const headerBlockMatch = raw.match(/\bheader\s*\{([\s\S]*?)\n\t\}/);
  if (!headerBlockMatch) {
    throw new Error(
      "Could not locate main header { ... } block in deploy/Caddyfile",
    );
  }
  const block = headerBlockMatch[1]!;

  const readHeader = (name: string): string => {
    const pattern = new RegExp(`^\\s*${name}\\s+"([^"]*)"\\s*$`, "m");
    const match = block.match(pattern);
    if (!match || !match[1]) {
      throw new Error(`Missing header "${name}" in deploy/Caddyfile`);
    }
    return match[1];
  };

  const securityHeadersDeferred = /^\s*defer\s*$/m.test(block);
  if (!securityHeadersDeferred) {
    throw new Error(
      "Main header { ... } block in deploy/Caddyfile must include defer to replace upstream security headers",
    );
  }

  const csp = readHeader("Content-Security-Policy")
    .replaceAll("{$API_ORIGIN:}", "")
    .replace(/\s+;/g, ";")
    .replace(/\s{2,}/g, " ")
    .trim();

  const staticHandleMatch = raw.match(/\n\thandle\s*\{([\s\S]*?)\n\t\}/);
  if (!staticHandleMatch) {
    throw new Error(
      "Could not locate static handle { ... } in deploy/Caddyfile",
    );
  }
  const staticBlock = staticHandleMatch[1]!;

  const routeMatch = staticBlock.match(/\broute\s*\{([\s\S]*?)\n\t\t\}/);
  if (!routeMatch?.[1]) {
    throw new Error(
      "Missing route { ... } block inside static handle in deploy/Caddyfile",
    );
  }
  const routeBlock = routeMatch[1];

  const tryFilesIndex = routeBlock.search(
    /^\s*try_files\s+\{path\}\s+\/index\.html\s*$/m,
  );
  const noCacheMatch = routeBlock.match(
    /^\s*header\s+Cache-Control\s+"([^"]+)"\s*$/m,
  );
  const immutableMatcherIndex = routeBlock.search(
    /^\s*@immutable\s+path\s+\/assets\/\*\s*$/m,
  );
  const immutableHeaderMatch = routeBlock.match(
    /^\s*header\s+@immutable\s+Cache-Control\s+"([^"]+)"\s*$/m,
  );
  const fileServerIndex = routeBlock.search(/^\s*file_server\s*$/m);

  if (
    tryFilesIndex === -1 ||
    !noCacheMatch?.[1] ||
    noCacheMatch.index === undefined ||
    immutableMatcherIndex === -1 ||
    !immutableHeaderMatch?.[1] ||
    immutableHeaderMatch.index === undefined ||
    fileServerIndex === -1
  ) {
    throw new Error(
      "Missing try_files, default Cache-Control, @immutable path /assets/* Cache-Control, or file_server inside route block in deploy/Caddyfile",
    );
  }

  if (!(
    tryFilesIndex < noCacheMatch.index &&
    noCacheMatch.index < immutableHeaderMatch.index &&
    immutableMatcherIndex < immutableHeaderMatch.index &&
    immutableHeaderMatch.index < fileServerIndex
  )) {
    throw new Error(
      "Static route directive order in deploy/Caddyfile must be: try_files -> default Cache-Control -> @immutable Cache-Control -> file_server",
    );
  }

  return {
    securityHeaders: {
      "Content-Security-Policy": csp,
      "Strict-Transport-Security": readHeader("Strict-Transport-Security"),
      "X-Content-Type-Options": readHeader("X-Content-Type-Options"),
      "Referrer-Policy": readHeader("Referrer-Policy"),
      "X-Frame-Options": readHeader("X-Frame-Options"),
      "Permissions-Policy": readHeader("Permissions-Policy"),
      "Cross-Origin-Opener-Policy": readHeader("Cross-Origin-Opener-Policy"),
    },
    securityHeadersDeferred,
    cacheControl: {
      immutable: immutableHeaderMatch[1],
      noCache: noCacheMatch[1],
    },
  };
}

function contentTypeFor(filePath: string): string {
  switch (path.extname(filePath).toLowerCase()) {
    case ".html":
      return "text/html; charset=utf-8";
    case ".js":
    case ".mjs":
      return "application/javascript; charset=utf-8";
    case ".css":
      return "text/css; charset=utf-8";
    case ".json":
      return "application/json; charset=utf-8";
    case ".svg":
      return "image/svg+xml";
    case ".png":
      return "image/png";
    case ".webp":
      return "image/webp";
    case ".ico":
      return "image/x-icon";
    case ".woff2":
      return "font/woff2";
    case ".wasm":
      return "application/wasm";
    case ".txt":
      return "text/plain; charset=utf-8";
    default:
      return "application/octet-stream";
  }
}

function applySecurityHeaders(res: http.ServerResponse): void {
  // Mirrors Caddy's deferred header block replacing any upstream header value.
  for (const [name, value] of Object.entries(policy.securityHeaders)) {
    res.setHeader(name, value);
  }
}

const policy = parseCaddyPolicy(fs.readFileSync(CADDYFILE_PATH, "utf8"));

let server: http.Server | undefined;
let baseUrl: string;
let sampleAssetPath: string;

test.beforeAll(async () => {
  const indexHtmlPath = path.join(DIST_DIR, "index.html");
  if (!fs.existsSync(indexHtmlPath)) {
    throw new Error(
      "Missing apps/web/dist/index.html. Run 'npm run build:web' before running tests/browser/csp-headers.spec.ts.",
    );
  }

  const assetsDir = path.join(DIST_DIR, "assets");
  const assetFile = fs
    .readdirSync(assetsDir)
    .find((name) => name.endsWith(".js") || name.endsWith(".css"));
  if (!assetFile) {
    throw new Error(
      "Missing hashed files under apps/web/dist/assets. Run 'npm run build:web' first.",
    );
  }
  sampleAssetPath = `/assets/${assetFile}`;

  server = http.createServer((req, res) => {
    const reqUrl = new URL(req.url ?? "/", "http://127.0.0.1");
    let pathname: string;
    try {
      pathname = decodeURIComponent(reqUrl.pathname);
    } catch {
      res.writeHead(400, policy.securityHeaders);
      res.end("Bad Request");
      return;
    }

    if (pathname.startsWith("/metrics")) {
      res.writeHead(404, {
        ...policy.securityHeaders,
        "Content-Type": "text/plain; charset=utf-8",
      });
      res.end("Not Found");
      return;
    }

    if (pathname === "/api/session") {
      // Simulate upstream chess2gm-api setting security headers before Caddy's defer runs.
      res.setHeader("X-Content-Type-Options", "nosniff");
      res.setHeader("X-Frame-Options", "DENY");
      res.setHeader("Referrer-Policy", "no-referrer");
      res.setHeader("Content-Type", "application/json; charset=utf-8");
      res.setHeader("Cache-Control", "no-store");
      applySecurityHeaders(res);
      res.writeHead(200);
      res.end(JSON.stringify({ kind: "SIGNED_OUT" }));
      return;
    }

    if (pathname === "/api/health/live") {
      res.setHeader("X-Content-Type-Options", "nosniff");
      res.setHeader("X-Frame-Options", "DENY");
      res.setHeader("Referrer-Policy", "no-referrer");
      res.setHeader("Content-Type", "application/json; charset=utf-8");
      applySecurityHeaders(res);
      res.writeHead(200);
      res.end(
        JSON.stringify({
          status: "ok",
          service: "chess2gm-api",
          apiVersion: "1",
        }),
      );
      return;
    }

    if (pathname.startsWith("/api/") || pathname === "/webhooks/polar") {
      res.setHeader("X-Content-Type-Options", "nosniff");
      res.setHeader("X-Frame-Options", "DENY");
      res.setHeader("Referrer-Policy", "no-referrer");
      res.setHeader("Content-Type", "application/json; charset=utf-8");
      applySecurityHeaders(res);
      res.writeHead(404);
      res.end(JSON.stringify({ code: "NOT_FOUND", retryable: false }));
      return;
    }

    const relative = pathname === "/" ? "index.html" : pathname.slice(1);
    const candidate = path.resolve(DIST_DIR, relative);
    const insideDist =
      candidate === DIST_DIR || candidate.startsWith(DIST_DIR + path.sep);

    if (
      insideDist &&
      fs.existsSync(candidate) &&
      fs.statSync(candidate).isFile()
    ) {
      const headers: Record<string, string> = {
        ...policy.securityHeaders,
        "Content-Type": contentTypeFor(candidate),
        "Cache-Control": pathname.startsWith("/assets/")
          ? policy.cacheControl.immutable
          : policy.cacheControl.noCache,
      };
      res.writeHead(200, headers);
      fs.createReadStream(candidate).pipe(res);
      return;
    }

    // SPA fallback matches Caddyfile route { try_files {path} /index.html; header Cache-Control "no-cache"; ... }.
    res.writeHead(200, {
      ...policy.securityHeaders,
      "Content-Type": "text/html; charset=utf-8",
      "Cache-Control": policy.cacheControl.noCache,
    });
    fs.createReadStream(indexHtmlPath).pipe(res);
  });

  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => resolve());
  });
  const addr = server.address();
  if (!addr || typeof addr === "string") {
    throw new Error("Failed to bind in-process CSP test server");
  }
  baseUrl = `http://127.0.0.1:${addr.port}`;
});

test.afterAll(async () => {
  if (!server) {
    return;
  }
  const activeServer = server;
  activeServer.closeAllConnections?.();
  await new Promise<void>((resolve, reject) => {
    activeServer.close((err) => (err ? reject(err) : resolve()));
  });
});

test("serves exact Caddyfile security and Cache-Control headers and blocks /metrics", async ({
  request,
}) => {
  expect(policy.securityHeadersDeferred).toBe(true);
  expect(policy.cacheControl.noCache).toBe("no-cache");
  expect(policy.cacheControl.immutable).toBe(
    "public, max-age=31536000, immutable",
  );

  for (const target of [
    "/",
    "/index.html",
    "/settings",
    "/about",
    "/archive",
    "/theme-init.js",
    "/notices.json",
    "/assets/missing.js",
  ]) {
    const response = await request.get(`${baseUrl}${target}`);
    expect(response.status(), target).toBe(200);
    const headers = response.headers();
    for (const [name, expected] of Object.entries(policy.securityHeaders)) {
      expect(headers[name.toLowerCase()], `${target} ${name}`).toBe(expected);
    }
    expect(headers["cache-control"], `${target} Cache-Control`).toBe(
      policy.cacheControl.noCache,
    );
  }

  for (const apiPath of ["/api/health/live", "/api/session"]) {
    const response = await request.get(`${baseUrl}${apiPath}`);
    expect(response.status(), apiPath).toBe(200);
    const headerEntries = response.headersArray();
    for (const headerName of [
      "x-content-type-options",
      "x-frame-options",
      "referrer-policy",
    ]) {
      const matches = headerEntries.filter(
        (entry) => entry.name.toLowerCase() === headerName,
      );
      expect(matches, `${apiPath} duplicate ${headerName}`).toHaveLength(1);
      expect(matches[0]?.value, `${apiPath} ${headerName} value`).toBe(
        policy.securityHeaders[
          Object.keys(policy.securityHeaders).find(
            (key) => key.toLowerCase() === headerName,
          )!
        ],
      );
    }
  }

  const assetResponse = await request.get(`${baseUrl}${sampleAssetPath}`);
  expect(assetResponse.status()).toBe(200);
  expect(assetResponse.headers()["cache-control"]).toBe(
    policy.cacheControl.immutable,
  );
  expect(assetResponse.headers()["content-security-policy"]).toBe(
    policy.securityHeaders["Content-Security-Policy"],
  );

  for (const blocked of ["/metrics", "/metrics/internal"]) {
    const response = await request.get(`${baseUrl}${blocked}`);
    expect(response.status(), blocked).toBe(404);
  }
});

test("production dist and WASM worker run interactively with zero console or CSP violations", async ({
  page,
}) => {
  const consoleErrors: string[] = [];
  const pageErrors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") consoleErrors.push(msg.text());
  });
  page.on("pageerror", (err) => {
    pageErrors.push(err.message);
  });

  await page.addInitScript(() => {
    const violations: Array<{
      violatedDirective: string;
      effectiveDirective: string;
      blockedURI: string;
    }> = [];
    (
      window as unknown as {
        __cspViolations?: typeof violations;
      }
    ).__cspViolations = violations;
    document.addEventListener("securitypolicyviolation", (event) => {
      violations.push({
        violatedDirective: event.violatedDirective,
        effectiveDirective: event.effectiveDirective,
        blockedURI: event.blockedURI,
      });
    });
  });

  const readViolations = () =>
    page.evaluate(
      () =>
        (
          window as unknown as {
            __cspViolations?: Array<{
              violatedDirective: string;
              effectiveDirective: string;
              blockedURI: string;
            }>;
          }
        ).__cspViolations ?? [],
    );

  // 1. Home/Today
  await page.goto(`${baseUrl}/?fixture=1`);
  await expect(page.getByTestId("home-screen")).toBeVisible();

  // 2. Session workbench + legal move exercising the production WASM chess worker
  await page.getByTestId("home-resume-btn").click();
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);
  await expect(page.getByTestId("tree-navigator")).toBeVisible();
  expect(await readViolations(), "home/resume CSP violations").toEqual([]);

  await page.goto(
    `${baseUrl}/session/new?fixture=1&mode=STANDARD&preset=start`,
  );
  await expect(page).toHaveURL(/\/session\/run-fixture-\d+/);
  await page.locator('.c2gm-board-square[data-square="e2"]').click();
  await page.locator('.c2gm-board-square[data-square="e4"]').click();
  await expect(page.locator(".tree-line-node")).toHaveCount(1);

  // 3. Progress (inline style={{ width: ... }} bars must render cleanly)
  await page
    .getByRole("navigation", { name: "Primary" })
    .getByRole("link", { name: "Progress" })
    .click();
  await expect(page.getByTestId("progress-screen")).toBeVisible();
  const progressBars = page.locator(".progress-bar-fill");
  expect(await progressBars.count()).toBeGreaterThan(0);
  const firstBarStyle = await progressBars.first().getAttribute("style");
  expect(firstBarStyle).toContain("width:");

  // 4. Settings
  await page
    .getByRole("navigation", { name: "Primary" })
    .getByRole("link", { name: "Settings" })
    .click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Settings" }),
  ).toBeVisible();
  await expect(page.getByTestId("setting-sound")).toBeVisible();

  expect(await readViolations(), "fixture shell CSP violations").toEqual([]);

  // 5. /about (primary shell, fetches /notices.json from the production server)
  await page.goto(`${baseUrl}/about`);
  await expect(page.getByTestId("about-screen")).toBeVisible();
  await expect(page.getByTestId("about-engine-section")).toContainText(
    "Stockfish 19",
  );
  expect(await readViolations(), "/about CSP violations").toEqual([]);
  expect(consoleErrors, "console errors").toEqual([]);
  expect(pageErrors, "page errors").toEqual([]);
});

test("CSP blocks injected inline <script> and <style> elements", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const violations: Array<{
      violatedDirective: string;
      effectiveDirective: string;
    }> = [];
    (
      window as unknown as {
        __cspViolations?: typeof violations;
      }
    ).__cspViolations = violations;
    document.addEventListener("securitypolicyviolation", (event) => {
      violations.push({
        violatedDirective: event.violatedDirective,
        effectiveDirective: event.effectiveDirective,
      });
    });
  });

  await page.goto(`${baseUrl}/about`);
  await expect(page.getByTestId("about-screen")).toBeVisible();

  const result = await page.evaluate(async () => {
    const win = window as unknown as {
      __cspInlineRan?: boolean;
      __cspViolations?: Array<{
        violatedDirective: string;
        effectiveDirective: string;
      }>;
    };

    const script = document.createElement("script");
    script.textContent = "window.__cspInlineRan = true;";
    document.head.appendChild(script);

    const style = document.createElement("style");
    style.textContent = "body { outline: 9px solid red !important; }";
    document.head.appendChild(style);

    await new Promise((resolve) => setTimeout(resolve, 100));
    const bodyOutline = getComputedStyle(document.body);
    return {
      inlineRan: win.__cspInlineRan,
      outlineStyle: bodyOutline.outlineStyle,
      outlineWidth: bodyOutline.outlineWidth,
      violations: win.__cspViolations ?? [],
    };
  });

  expect(result.inlineRan).toBeUndefined();
  expect(result.outlineWidth).not.toBe("9px");
  expect(
    result.violations.some((v) =>
      `${v.violatedDirective} ${v.effectiveDirective}`.includes("script-src"),
    ),
    JSON.stringify(result.violations),
  ).toBe(true);
  expect(
    result.violations.some((v) =>
      `${v.violatedDirective} ${v.effectiveDirective}`.includes(
        "style-src-elem",
      ),
    ),
    JSON.stringify(result.violations),
  ).toBe(true);
});
