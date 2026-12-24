import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import test from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";

registerHooks({
  resolve(specifier, context, nextResolve) {
    try {
      return nextResolve(specifier, context);
    } catch (err) {
      if (
        (specifier.startsWith("./") || specifier.startsWith("../")) &&
        context.parentURL &&
        !specifier.endsWith(".ts") &&
        !specifier.endsWith(".js")
      ) {
        const candidateUrl = new URL(`${specifier}.ts`, context.parentURL);
        if (existsSync(fileURLToPath(candidateUrl))) {
          return nextResolve(candidateUrl.href, context);
        }
      }
      throw err;
    }
  },
});

const { assistanceSpec } = await import(
  pathToFileURL(
    fileURLToPath(
      new URL(
        "../apps/web/src/features/capture/visualPolicy.ts",
        import.meta.url,
      ),
    ),
  ).href
);
const {
  clearPrincipalLocalState,
  loadLocalDraft,
  saveLocalDraft,
  setActivePrincipalScope,
} = await import(
  pathToFileURL(
    fileURLToPath(
      new URL(
        "../apps/web/src/features/capture/localStore.ts",
        import.meta.url,
      ),
    ),
  ).href
);
const { formatNotation } = await import(
  pathToFileURL(
    fileURLToPath(new URL("../apps/web/src/lib/format.ts", import.meta.url)),
  ).href
);
const { parseRoute } = await import(
  pathToFileURL(
    fileURLToPath(new URL("../apps/web/src/lib/router.ts", import.meta.url)),
  ).href
);

function installMemoryStorage() {
  const store = new Map();
  const storage = {
    get length() {
      return store.size;
    },
    key(i) {
      return Array.from(store.keys())[i] ?? null;
    },
    getItem(k) {
      return store.has(k) ? store.get(k) : null;
    },
    setItem(k, v) {
      store.set(String(k), String(v));
    },
    removeItem(k) {
      store.delete(String(k));
    },
    clear() {
      store.clear();
    },
  };
  const prevWindow = globalThis.window;
  globalThis.window = {
    localStorage: storage,
    dispatchEvent() {},
    addEventListener() {},
    removeEventListener() {},
  };
  return {
    storage,
    restore() {
      if (prevWindow === undefined) {
        delete globalThis.window;
      } else {
        globalThis.window = prevWindow;
      }
    },
  };
}

test("router parseRoute handles malformed URI encodings and reconciles Archive/Summary/Auth routes", () => {
  assert.doesNotThrow(() => parseRoute("/session/%E0%A4%A"));
  const badSession = parseRoute("/session/%E0%A4%A");
  assert.equal(badSession.route, null);
  assert.equal(badSession.runId, null);

  const validSession = parseRoute("/session/run%2042");
  assert.equal(validSession.route, "/session");
  assert.equal(validSession.runId, "run 42");

  const archive = parseRoute("/archive");
  assert.equal(archive.route, "/archive");

  const summary = parseRoute("/sessions/ses-9/summary");
  assert.equal(summary.route, "/sessions/summary");
  assert.equal(summary.sessionId, "ses-9");

  const authMagic = parseRoute("/auth/magic-link/complete");
  assert.equal(authMagic.route, "/auth/complete");
  assert.equal(authMagic.authProvider, "magic-link");

  const rep = parseRoute("/drills/repertoire");
  assert.equal(rep.route, "/drills/repertoire");
});

test("visualPolicy assistanceSpec derives all flags from canonical AssistancePolicy contract", () => {
  const guided = assistanceSpec("GUIDED");
  assert.equal(guided.legality, "REQUIRED");
  assert.equal(guided.visual.legalDestDots, true);
  assert.equal(guided.visual.ghostPieces, true);
  assert.equal(guided.visual.maskNotation, false);
  assert.equal(guided.allowsEvalBarDrill, true);
  assert.equal(guided.checkpointMode, "VERIFIED_ANCHORS");

  const standard = assistanceSpec("STANDARD");
  assert.equal(standard.legality, "REQUIRED");
  assert.equal(standard.visual.legalDestDots, false);
  assert.equal(standard.visual.transientTraceMs, 600);
  assert.equal(standard.visual.maskNotation, false);
  assert.equal(standard.allowsEvalBarDrill, true);
  assert.equal(standard.checkpointMode, "SILENT_ANCHOR");

  const strict = assistanceSpec("STRICT_OTB");
  assert.equal(strict.legality, "RELAXED");
  assert.equal(strict.visual.legalDestDots, false);
  assert.equal(strict.visual.transientTraceMs, 0);
  assert.equal(strict.visual.maskNotation, true);
  assert.equal(strict.visual.strictSquareCuesOnly, true);
  assert.equal(strict.allowsEvalBarDrill, false);
  assert.equal(strict.requireExplicitCoordinates, true);
  assert.equal(strict.checkpointMode, "NONE");
});

test("localStore isolates drafts by principal scope and wipes cleanly on sign-out/erasure", () => {
  const env = installMemoryStorage();
  try {
    setActivePrincipalScope("principal-a");
    saveLocalDraft({
      runId: "run-1",
      draftId: "draft-a",
      revision: 1,
      snapshot: "{}",
      dirty: true,
      savedAtMs: Date.now(),
    });
    assert.equal(loadLocalDraft("run-1")?.draftId, "draft-a");

    setActivePrincipalScope("principal-b");
    assert.equal(loadLocalDraft("run-1"), null);
    saveLocalDraft({
      runId: "run-1",
      draftId: "draft-b",
      revision: 2,
      snapshot: "{}",
      dirty: false,
      savedAtMs: Date.now(),
    });
    assert.equal(loadLocalDraft("run-1")?.draftId, "draft-b");

    clearPrincipalLocalState("principal-a", { broadcast: false });
    setActivePrincipalScope("principal-a");
    assert.equal(loadLocalDraft("run-1"), null);

    setActivePrincipalScope("principal-b");
    assert.equal(loadLocalDraft("run-1")?.draftId, "draft-b");
  } finally {
    setActivePrincipalScope(null);
    env.restore();
  }
});

test("formatNotation converts piece letters to figurines only when figurine style is selected", () => {
  assert.equal(formatNotation("Nf3", "figurine"), "♘f3");
  assert.equal(formatNotation("exd8=Q+", "figurine"), "exd8=♕+");
  assert.equal(formatNotation("O-O", "figurine"), "O-O");
  assert.equal(formatNotation("Nf3", "letters"), "Nf3");
  assert.equal(formatNotation("exd8=Q+", "letters"), "exd8=Q+");
});

test("AuthComplete magic-link is prefetch-safe (explicit POST button, URL scrubbing) and CSP has zero inline scripts", () => {
  const authCompleteSrc = readFileSync(
    "apps/web/src/screens/AuthComplete.tsx",
    "utf8",
  );
  assert.match(authCompleteSrc, /history\.replaceState/);
  assert.match(authCompleteSrc, /Complete Sign-In|Complete sign-in/i);
  assert.ok(
    !/useEffect\([\s\S]{0,600}completeMagicLink/.test(authCompleteSrc),
    "magic-link completion must not auto-POST inside useEffect on GET mount",
  );

  const indexHtml = readFileSync("apps/web/index.html", "utf8");
  assert.match(indexHtml, /<script src="\/theme-init\.js"><\/script>/);
  const inlineScripts = indexHtml.match(/<script(?![^>]*\bsrc=)[^>]*>/gi);
  assert.equal(
    inlineScripts,
    null,
    "index.html must not contain inline <script> blocks (Tauri CSP parity)",
  );

  for (const file of [
    "apps/web/src/features/session/DiscoveryPanels.tsx",
    "apps/web/src/features/session/ReceiptPanel.tsx",
  ]) {
    const src = readFileSync(file, "utf8");
    assert.ok(
      !/\bAI Coach\b/i.test(src) && !/\bCoach\b/.test(src),
      `${file} must not use forbidden Coach/AI Coach copy`,
    );
  }
});
