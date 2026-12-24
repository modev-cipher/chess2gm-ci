import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  buildDrillsTabHref,
  computeReviewCapWindow,
  nextDrillsTabIndex,
  normalizeDailyReviewCap,
  parseDrillsTab,
} from "./studyPrefs.ts";

describe("Wave 3 studyPrefs & Drills tab helpers", () => {
  it("clamps due reviews cleanly to the configured daily cap and calculates reserve", () => {
    const capped = computeReviewCapWindow(19, 12);
    assert.equal(capped.visibleCount, 12);
    assert.equal(capped.reserveCount, 7);
    assert.equal(capped.isCapped, true);
    assert.equal(
      capped.summaryText,
      "12 of 19 due today. The other 7 can wait.",
    );

    const uncapped = computeReviewCapWindow(5, 12);
    assert.equal(uncapped.visibleCount, 5);
    assert.equal(uncapped.reserveCount, 0);
    assert.equal(uncapped.isCapped, false);
    assert.equal(uncapped.summaryText, "5 due, within your cap of 12 a day");
  });

  it("handles Unlimited (null) daily review cap and zero due reviews", () => {
    const unlimited = computeReviewCapWindow(24, null);
    assert.equal(unlimited.visibleCount, 24);
    assert.equal(unlimited.reserveCount, 0);
    assert.equal(unlimited.isCapped, false);
    assert.equal(unlimited.summaryText, "24 due, no daily cap");

    const empty = computeReviewCapWindow(0, 8);
    assert.equal(empty.visibleCount, 0);
    assert.equal(empty.reserveCount, 0);
    assert.equal(empty.isCapped, false);
    assert.equal(empty.summaryText, "No reviews due right now");
  });

  it("normalizes daily review cap values safely with 12 as default", () => {
    assert.equal(normalizeDailyReviewCap(8), 8);
    assert.equal(normalizeDailyReviewCap(12), 12);
    assert.equal(normalizeDailyReviewCap(20), 20);
    assert.equal(normalizeDailyReviewCap(null), null);
    assert.equal(normalizeDailyReviewCap(99), 12);
    assert.equal(normalizeDailyReviewCap(undefined), 12);
  });

  it("parses Drills tab query parameter and #unseen-tests hash fallback", () => {
    assert.equal(parseDrillsTab(""), "drills");
    assert.equal(parseDrillsTab("?tab=lessons"), "lessons");
    assert.equal(parseDrillsTab("?tab=openings"), "openings");
    assert.equal(parseDrillsTab("?tab=benchmarks"), "benchmarks");
    assert.equal(parseDrillsTab("?tab=kept"), "kept");
    assert.equal(parseDrillsTab("?tab=invalid"), "drills");
    assert.equal(parseDrillsTab("", "#unseen-tests"), "benchmarks");
    assert.equal(parseDrillsTab("?tab=kept", "#unseen-tests"), "kept");
  });

  it("navigates Drills tabs with Left/Right/Home/End wrap-around and preserves fixtures param", () => {
    assert.equal(nextDrillsTabIndex(0, "ArrowRight", 5), 1);
    assert.equal(nextDrillsTabIndex(4, "ArrowRight", 5), 0);
    assert.equal(nextDrillsTabIndex(0, "ArrowLeft", 5), 4);
    assert.equal(nextDrillsTabIndex(3, "Home", 5), 0);
    assert.equal(nextDrillsTabIndex(1, "End", 5), 4);
    assert.equal(nextDrillsTabIndex(1, "Enter", 5), null);

    assert.equal(
      buildDrillsTabHref("openings", "?fixtures=train&tab=drills"),
      "/drills?fixtures=train&tab=openings",
    );
  });
});
