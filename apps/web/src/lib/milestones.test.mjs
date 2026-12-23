import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { milestoneRoad } from "./milestones.ts";

const at = (road) => road.marks.map((mark) => mark.at);

describe("milestoneRoad", () => {
  it("puts round marks between the baseline and the goal", () => {
    const road = milestoneRoad(1512, 1576, 1700, 50);
    assert.deepEqual(at(road), [1550, 1600, 1650, 1700]);
    assert.equal(road.latest?.at, 1550);
    assert.equal(road.next?.at, 1600);
    assert.equal(road.next?.isGoal, false);
  });

  it("aims for the goal itself once nothing round lies before it", () => {
    const road = milestoneRoad(1512, 1660, 1700, 50);
    assert.equal(road.next?.at, 1700);
    assert.equal(road.next?.isGoal, true);
  });

  it("does not crowd a goal with a mark right beside it", () => {
    assert.deepEqual(at(milestoneRoad(1512, 1576, 1610, 50)), [1550, 1610]);
  });

  it("celebrates nothing after a loss, and still shows a way up", () => {
    const road = milestoneRoad(1576, 1530, null, 50);
    assert.equal(road.latest, null);
    assert.equal(road.next?.at, 1600);
  });

  it("keeps a goal already reached and gives the next mark after it", () => {
    const road = milestoneRoad(1512, 1712, 1700, 50);
    assert.ok(
      road.marks.some((mark) => mark.isGoal && mark.state === "passed"),
    );
    assert.ok((road.next?.at ?? 0) > 1712);
  });

  it("widens the steps on a long road", () => {
    const road = milestoneRoad(900, 1000, 2000, 50);
    assert.ok(road.marks.length <= 6);
    assert.equal(road.marks.at(-1)?.at, 2000);
  });

  it("never puts the player off the end of the road", () => {
    for (const [was, now, goal] of [
      [1500, 1500, null],
      [1500, 1550, 1550],
      [1500, 1700, 1600],
      [1600, 1500, 1550],
    ]) {
      const road = milestoneRoad(was, now, goal, 50);
      assert.ok(road.low <= Math.min(was, now), `${was} ${now} ${goal}`);
      assert.ok(road.high >= Math.max(was, now), `${was} ${now} ${goal}`);
      assert.ok(road.high > road.low);
    }
  });
});
