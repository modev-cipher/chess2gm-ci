import { useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { HintButton } from "../../components/HintButton";
import {
  CheckIcon,
  DownVerdictIcon,
  FlatVerdictIcon,
  UpVerdictIcon,
} from "../../components/Icons";
import type { Status } from "../../dev/fixtures";
import { pluralize } from "../../lib/format";
import { pulse } from "../../lib/light";
import { milestoneRoad, type Milestone } from "../../lib/milestones";
import { motionAllowed } from "../../lib/motion";

const SEEN_KEY = "c2gm:progress-seen";
const COUNT_MS = 1100;

/** A result is new once. After that it is simply where the player stands. */
function firstSight(result: string): boolean {
  try {
    if (window.localStorage.getItem(SEEN_KEY) === result) return false;
    window.localStorage.setItem(SEEN_KEY, result);
    return true;
  } catch {
    return false;
  }
}

/** Counts from the old figure to the new one, for a gain the player has not seen yet. */
function useArrival(from: number, to: number, result: string) {
  const [shown, setShown] = useState(to);
  const [arriving, setArriving] = useState(false);
  const card = useRef<HTMLElement>(null);
  const played = useRef<string | null>(null);

  useLayoutEffect(() => {
    if (to <= from || !motionAllowed()) return;
    if (played.current !== result && !firstSight(result)) return;
    played.current = result;
    let frame = 0;
    const start = performance.now();
    setArriving(true);
    setShown(from);
    const tick = (now: number) => {
      const t = Math.min(1, (now - start) / COUNT_MS);
      setShown(Math.round(from + (to - from) * (1 - (1 - t) ** 3)));
      if (t < 1) {
        frame = requestAnimationFrame(tick);
        return;
      }
      setArriving(false);
      pulse(card.current, "player");
    };
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      setShown(to);
      setArriving(false);
    };
  }, [from, to, result]);

  return { shown: arriving ? shown : to, arriving, card };
}

function Verdict({ status }: { status: Status }) {
  if (status === "up") return <UpVerdictIcon />;
  if (status === "down") return <DownVerdictIcon />;
  return <FlatVerdictIcon />;
}

function markLabel(mark: Milestone, suffix: string): string {
  return `${mark.at}${suffix}${mark.isGoal ? " goal" : ""}`;
}

export function ProgressHero({
  source,
  was,
  now,
  goal,
  step,
  suffix = "",
  unit,
  range = null,
  sample,
  status,
  word,
  tip,
  period,
  example = false,
}: {
  source: string;
  was: number;
  now: number;
  goal: number | null;
  /** The distance between two milestones. */
  step: number;
  suffix?: string;
  unit: string;
  /** Where the true figure most likely lies. It is always drawn: an estimate alone looks more certain than it is. */
  range?: readonly [number, number] | null;
  sample: { before: number; after: number; of: "game" | "move" };
  status: Status;
  word: string;
  tip: string;
  period: string | null;
  /** Sample figures: nothing to celebrate, and nothing to remember. */
  example?: boolean;
}) {
  const gained = status === "up";
  const { shown, arriving, card } = useArrival(
    gained && !example ? was : now,
    now,
    `${source}|${now}`,
  );
  const road = milestoneRoad(was, now, goal, step);
  const low = Math.min(road.low, range?.[0] ?? road.low);
  const high = Math.max(road.high, range?.[1] ?? road.high);
  const at = (value: number) =>
    Math.max(0, Math.min(1, (value - low) / (high - low)));
  const delta = now - was;
  const since = period ? ` since ${period}` : "";

  return (
    <section
      ref={card}
      className="pn hr"
      data-status={status}
      data-arriving={arriving || undefined}
      aria-labelledby="pf-hero-h"
    >
      <p className="hr-src">{source}</p>
      <h2 className="pf-rating hr-n" id="pf-hero-h">
        <span className="sr-only">
          {now}
          {suffix}
        </span>
        <b aria-hidden="true">
          {shown}
          {suffix}
        </b>
        <HintButton className="hr-pill" tip={tip}>
          <Verdict status={status} />
          <span>
            {gained || status === "down"
              ? `${delta < 0 ? "−" : "+"}${Math.abs(delta)}${since}`
              : `${word}${since}`}
          </span>
        </HintButton>
      </h2>

      <p className="hr-fact">
        {range ? (
          <span className="sr-only">
            Likely {range[0]} to {range[1]}.{" "}
          </span>
        ) : null}
        {pluralize(sample.after, sample.of, `${sample.of}s`)} since,{" "}
        {sample.before} in your baseline of {was}
        {suffix}.
      </p>

      <div className="hr-road">
        <div className="hr-track" aria-hidden="true">
          <i
            className="hr-was"
            style={{ "--to": Math.min(at(was), at(shown)) } as CSSProperties}
          />
          <i
            className="hr-gain"
            style={
              {
                "--from": Math.min(at(was), at(shown)),
                "--to": Math.max(at(was), at(shown)),
              } as CSSProperties
            }
          />
          {range ? (
            <span
              className="hr-range"
              style={
                {
                  "--from": at(range[0]),
                  "--to": at(range[1]),
                } as CSSProperties
              }
            >
              <small>
                likely {range[0]}–{range[1]}
              </small>
            </span>
          ) : null}
          {road.marks.map((mark) => (
            <span
              key={mark.at}
              className="hr-mark"
              data-state={
                mark.state === "passed" && gained && mark.at <= shown
                  ? "passed"
                  : mark.state === "ahead"
                    ? mark === road.next
                      ? "next"
                      : "ahead"
                    : mark.state === "passed" && mark.at > shown
                      ? "ahead"
                      : "before"
              }
              style={{ "--at": at(mark.at) } as CSSProperties}
            >
              <i>
                {mark.state === "passed" && gained && mark.at <= shown ? (
                  <CheckIcon />
                ) : null}
              </i>
              <small>{markLabel(mark, suffix)}</small>
            </span>
          ))}
          <i
            className="hr-here"
            style={{ "--at": at(shown) } as CSSProperties}
          />
        </div>
      </div>

      <p className="hr-say">
        {gained && road.latest ? (
          <span className="hr-won">
            {road.latest.isGoal
              ? `You reached your goal of ${road.latest.at}${suffix}.`
              : `You passed ${road.latest.at}${suffix}.`}
          </span>
        ) : null}
        {road.next ? (
          <span>
            <b>
              {road.next.at - now} {unit}
            </b>{" "}
            to{" "}
            {road.next.isGoal
              ? `your goal, ${road.next.at}${suffix}`
              : `${road.next.at}${suffix}`}
          </span>
        ) : null}
      </p>
    </section>
  );
}
