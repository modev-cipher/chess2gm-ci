import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  classifyOutcomeTone,
  dayLabel,
  formatIsoTimestamp,
  isInView,
  summarizeSyncHealth,
} from "./archiveHelpers.ts";

describe("dayLabel", () => {
  const now = new Date(2026, 0, 1, 0, 30);
  const at = (...parts) => new Date(...parts).toISOString();

  it("counts days on the player's own calendar, across midnight and New Year", () => {
    assert.equal(dayLabel(at(2026, 0, 1, 0, 5), now), "Today");
    assert.equal(dayLabel(at(2025, 11, 31, 23, 55), now), "Yesterday");
    assert.equal(dayLabel(at(2025, 11, 30, 12), now), "30 Dec 2025");
  });

  it("shows an unreadable date as it came", () => {
    assert.equal(dayLabel("soon", now), "soon");
  });
});

describe("isInView", () => {
  it("puts every outcome in All and in at most one other view", () => {
    const views = ["first", "corrected", "shown"];
    for (const outcome of [
      "INITIAL_SUCCESS",
      "UNASSISTED_CORRECTION",
      "GIVEN_UP",
      "CLOSED_NOT_ASSESSED",
    ]) {
      assert.ok(isInView(outcome, "all"));
      assert.ok(views.filter((view) => isInView(outcome, view)).length <= 1);
    }
  });
});

describe("classifyOutcomeTone", () => {
  it("maps success outcomes to up tone", () => {
    assert.equal(classifyOutcomeTone("INITIAL_SUCCESS"), "up");
    assert.equal(classifyOutcomeTone("INITIAL_ASSISTED_SUCCESS"), "up");
  });

  it("maps correction outcomes to coach tone", () => {
    assert.equal(classifyOutcomeTone("UNASSISTED_CORRECTION"), "coach");
    assert.equal(classifyOutcomeTone("ASSISTED_CORRECTION"), "coach");
  });

  it("maps unresolved failure outcomes to down tone", () => {
    assert.equal(classifyOutcomeTone("GIVEN_UP"), "down");
    assert.equal(classifyOutcomeTone("CLOSED_WITHOUT_CORRECTION"), "down");
    assert.equal(classifyOutcomeTone("ABANDONED"), "down");
  });

  it("maps non-assessed closures to neutral tone", () => {
    assert.equal(classifyOutcomeTone("CLOSED_NOT_ASSESSED"), "neutral");
  });
});

describe("formatIsoTimestamp", () => {
  it("returns original string when date is invalid", () => {
    assert.equal(formatIsoTimestamp("not-a-date"), "not-a-date");
  });

  it("formats valid ISO timestamps cleanly", () => {
    const out = formatIsoTimestamp("2026-11-24T19:00:00Z");
    assert.ok(out.length > 0);
    assert.notEqual(out, "2026-11-24T19:00:00Z");
  });
});

describe("summarizeSyncHealth", () => {
  const baseAccount = { platform: "LICHESS", handle: "player_one" };

  it("reports active syncing and disables resync during running import", () => {
    const out = summarizeSyncHealth({
      importState: "RUNNING",
      importFetched: 12,
      importMax: 50,
      analyzingCount: 0,
      latestGamePlayedAt: "2026-11-24T19:00:00Z",
      dailyImportsUsed: 1,
      dailyImportsLimit: 20,
      primaryAccount: baseAccount,
    });
    assert.equal(out.tone, "active");
    assert.equal(out.statusLabel, "Syncing, 12 of up to 50");
    assert.equal(out.canResync, false);
    assert.equal(out.budgetLabel, "1 of 20 imports today");
  });

  it("reports analyzing count when engine analysis is in progress", () => {
    const out = summarizeSyncHealth({
      importState: null,
      importFetched: 0,
      importMax: 20,
      analyzingCount: 3,
      latestGamePlayedAt: "2026-11-24T19:00:00Z",
      dailyImportsUsed: 2,
      dailyImportsLimit: 20,
      primaryAccount: baseAccount,
    });
    assert.equal(out.tone, "analyzing");
    assert.equal(out.statusLabel, "Analyzing 3 games");
    assert.equal(out.canResync, true);
  });

  it("reports daily sync limit reached and blocks resync when quota exhausted", () => {
    const out = summarizeSyncHealth({
      importState: null,
      importFetched: 0,
      importMax: 20,
      analyzingCount: 0,
      latestGamePlayedAt: "2026-11-24T19:00:00Z",
      dailyImportsUsed: 3,
      dailyImportsLimit: 3,
      primaryAccount: baseAccount,
    });
    assert.equal(out.tone, "warn");
    assert.equal(out.quotaExhausted, true);
    assert.equal(out.canResync, false);
  });

  it("reports ready with resync enabled when account is linked and quota remains", () => {
    const out = summarizeSyncHealth({
      importState: null,
      importFetched: 0,
      importMax: 20,
      analyzingCount: 0,
      latestGamePlayedAt: "2026-11-24T19:00:00Z",
      dailyImportsUsed: 1,
      dailyImportsLimit: 20,
      primaryAccount: baseAccount,
    });
    assert.equal(out.tone, "ready");
    assert.equal(out.statusLabel, "Up to date");
    assert.equal(out.canResync, true);
  });
});
