import type { ReactNode } from "react";
import { CheckIcon, NextIcon, RepeatIcon } from "./Icons";
import { List, ListRow } from "./ListRow";
import { Scene } from "./Scene";

/** The top line of every page, always in the same place: its name, what it can show, and one tool. */
export function PageHead({
  title,
  id,
  sub,
  views,
  tool,
}: {
  title: string;
  id?: string | undefined;
  sub?: ReactNode;
  views?: ReactNode;
  tool?: ReactNode;
}) {
  return (
    <header className="co-head">
      <h1 className="co-h1" id={id}>
        {title}
      </h1>
      {sub ? <p className="co-sub">{sub}</p> : null}
      {views}
      {tool ? <div className="co-tool">{tool}</div> : null}
    </header>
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
  /** Only for finished positions: the others stay unseen until they start. */
  fen?: string | null | undefined;
  caption?: string | undefined;
  /** Right on the first try, which deserves its gold. */
  won?: boolean | undefined;
  onOpen?: (() => void) | undefined;
  busy?: boolean | undefined;
}

function slotStatus(slot: SlotView, isNext: boolean): string {
  if (slot.finished) return "finished";
  if (isNext) return slot.kind === "Review" ? "next, review" : "next";
  if (slot.kind === "Review") return "review";
  return "not started";
}

function slotWords(slot: SlotView, isNext: boolean): string {
  if (slot.won) return "Sound, start to finish";
  if (slot.caption) return slot.caption;
  if (slot.finished) return "Done";
  if (slot.kind === null) return isNext ? "Next" : "Not started";
  return isNext ? `Next, ${slot.kind.toLowerCase()}` : slot.kind;
}

const SHOWN = 5;

/** The positions of a session as steps. One that is not finished shows its number, never its board. */
export function PositionList({
  slots,
  nextIndex,
  label,
  onPeek,
  limit = SHOWN,
}: {
  slots: SlotView[];
  nextIndex: number;
  label: string;
  onPeek?: ((slot: SlotView) => void) | undefined;
  limit?: number;
}) {
  const start = Math.max(0, Math.min(nextIndex - 1, slots.length - limit));
  const shown = slots.slice(start, start + limit);
  const more = slots.length - start - shown.length;
  return (
    <>
      <List label={label}>
        {shown.map((slot, offset) => {
          const i = start + offset;
          const isNext = !slot.finished && i === nextIndex;
          const name = `Position ${i + 1}, ${slotStatus(slot, isNext)}`;
          return (
            <ListRow
              key={i}
              lead={
                slot.finished && slot.fen ? (
                  <Scene position={{ fen: slot.fen }} />
                ) : (
                  <span
                    className="tile is-num"
                    data-next={isNext || undefined}
                    data-done={slot.finished || undefined}
                  >
                    {slot.finished ? <CheckIcon /> : i + 1}
                  </span>
                )
              }
              title={`Position ${i + 1}`}
              sub={
                <>
                  {slot.kind === "Review" && !slot.finished ? (
                    <RepeatIcon />
                  ) : null}
                  {slotWords(slot, isNext)}
                </>
              }
              value={
                slot.won ? (
                  <span className="won">
                    <CheckIcon /> First try
                  </span>
                ) : null
              }
              picked={isNext}
              label={
                slot.onOpen
                  ? slot.finished
                    ? `${name}. Open its receipt`
                    : `${name}. Open`
                  : undefined
              }
              hint={slot.onOpen ? "open" : undefined}
              onPress={slot.onOpen}
              disabled={slot.busy}
              onPeek={onPeek ? () => onPeek(slot) : undefined}
            />
          );
        })}
      </List>
      {more > 0 ? <p className="rws-more">And {more} more</p> : null}
    </>
  );
}
