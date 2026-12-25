export interface Milestone {
  at: number;
  /** Behind the player since their baseline, already behind them then, or still ahead. */
  state: "passed" | "before" | "ahead";
  isGoal: boolean;
}

export interface MilestoneRoad {
  low: number;
  high: number;
  marks: Milestone[];
  /** The nearest thing to reach. The goal itself, once it is the next mark. */
  next: Milestone | null;
  /** The highest mark passed since the baseline. */
  latest: Milestone | null;
}

const MOST_MARKS = 5;

/**
 * Round marks between a baseline and a goal. A far goal gets nearer ones on the
 * way, and near the end only the goal is left to aim for.
 */
export function milestoneRoad(
  was: number,
  now: number,
  goal: number | null,
  step: number,
): MilestoneRoad {
  const floor = Math.min(was, now);
  const target = goal !== null && goal > floor ? goal : null;
  const reach = Math.max(was, now, target ?? 0);
  let size = step;
  while ((reach - floor) / size > MOST_MARKS) size *= 2;

  const low = Math.floor(floor / size) * size;
  const last =
    target !== null && target >= now
      ? target
      : (Math.floor(Math.max(was, now) / size) + 1) * size;
  const marks: Milestone[] = [];
  const add = (at: number) =>
    marks.push({
      at,
      state: at <= was ? "before" : at <= now ? "passed" : "ahead",
      isGoal: at === target,
    });
  for (let at = low + size; at < last; at += size) {
    if (at === target || last - at >= size * 0.4) add(at);
  }
  add(last);
  if (target !== null && !marks.some((mark) => mark.isGoal)) {
    add(target);
    marks.sort((a, b) => a.at - b.at);
  }

  return {
    low,
    high: Math.max(last, was, now),
    marks,
    next: marks.find((mark) => mark.state === "ahead") ?? null,
    latest: marks.filter((mark) => mark.state === "passed").at(-1) ?? null,
  };
}
