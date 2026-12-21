import type { ReactNode } from "react";
import { ASSISTANCE_MODES, modeLabel } from "../lib/format";
import type { AssistanceMode } from "../lib/router";
import { CheckIcon, NextIcon, RepeatIcon } from "./Icons";

export function PageHead({
  title,
  sub,
  tool,
}: {
  title: string;
  sub?: ReactNode;
  tool?: ReactNode;
}) {
  return (
    <header className="co-head">
      <div>
        <h1 className="co-h1">{title}</h1>
        {sub ? <p className="co-sub">{sub}</p> : null}
      </div>
      {tool ? <div className="co-tool">{tool}</div> : null}
    </header>
  );
}

export function SectionTitle({
  id,
  title,
  aside,
}: {
  id?: string | undefined;
  title: string;
  aside?: ReactNode;
}) {
  return (
    <div className="co-sec-h">
      <h2 id={id}>{title}</h2>
      {aside ? <div className="co-sec-aside">{aside}</div> : null}
    </div>
  );
}

export function ModeSeg({
  value,
  onChange,
  label,
  fill = false,
  disabled = false,
}: {
  value: AssistanceMode;
  onChange: (mode: AssistanceMode) => void;
  label: string;
  fill?: boolean;
  disabled?: boolean;
}) {
  return (
    <div
      className={fill ? "seg co-seg fill" : "seg co-seg"}
      role="group"
      aria-label={label}
    >
      {ASSISTANCE_MODES.map((m) => (
        <button
          key={m}
          type="button"
          aria-pressed={value === m}
          disabled={disabled}
          onClick={() => onChange(m)}
        >
          {modeLabel(m)}
        </button>
      ))}
    </div>
  );
}

export function ProChip() {
  return <span className="co-chip">Pro</span>;
}

export function Chevron() {
  return (
    <span className="co-chev" aria-hidden="true">
      <NextIcon />
    </span>
  );
}

export interface SlotView {
  kind: "New" | "Review" | null;
  finished: boolean;
  onOpen?: (() => void) | undefined;
  busy?: boolean | undefined;
}

function slotStatus(slot: SlotView, isNext: boolean): string {
  if (slot.finished) return "finished";
  if (isNext) return slot.kind === "Review" ? "next, review" : "next";
  if (slot.kind === "Review") return "review";
  return "not started";
}

export function FaceDownSlots({
  slots,
  nextIndex,
  label,
}: {
  slots: SlotView[];
  nextIndex: number;
  label: string;
}) {
  return (
    <ol className="co-pack" aria-label={label}>
      {slots.map((slot, i) => {
        const isNext = !slot.finished && i === nextIndex;
        const classes = ["co-slot"];
        if (isNext) classes.push("next");
        if (slot.finished) classes.push("done");
        if (slot.kind === "Review" && !slot.finished) classes.push("rev");
        const inner = (
          <>
            {slot.finished ? (
              <span className="co-slot-done" aria-hidden="true">
                <CheckIcon />
              </span>
            ) : (
              <b className="co-slot-n" aria-hidden="true">
                {String(i + 1).padStart(2, "0")}
              </b>
            )}
            {slot.kind === "Review" && !slot.finished ? (
              <span className="co-slot-rev" aria-hidden="true">
                <RepeatIcon />
              </span>
            ) : null}
          </>
        );
        const name = `Position ${i + 1}, ${slotStatus(slot, isNext)}`;
        return (
          <li key={i}>
            {slot.onOpen ? (
              <button
                type="button"
                className={classes.join(" ")}
                aria-label={
                  slot.finished ? `${name}. Open its receipt` : `${name}. Open`
                }
                disabled={slot.busy}
                onClick={slot.onOpen}
              >
                {inner}
              </button>
            ) : (
              <div className={classes.join(" ")}>
                {inner}
                <span className="sr-only">{name}</span>
              </div>
            )}
          </li>
        );
      })}
    </ol>
  );
}

export function WeekStrip({
  activeDays,
  targetDays,
}: {
  activeDays: number;
  targetDays: number;
}) {
  const active = Math.max(0, Math.min(7, activeDays));
  const target = Math.max(1, Math.min(7, targetDays));
  return (
    <span
      className="co-week"
      role="img"
      aria-label={`${activeDays} of ${targetDays} training days this week`}
    >
      {Array.from({ length: 7 }, (_, i) => (
        <i
          key={i}
          className={
            [i < active ? "on" : "", i === target - 1 ? "goal" : ""]
              .filter(Boolean)
              .join(" ") || undefined
          }
        />
      ))}
    </span>
  );
}
