import type { CSSProperties } from "react";
import { Board, type BoardArrow } from "./Board";

const FILES = "abcdefgh";

export interface Position {
  fen: string;
  arrows?: readonly BoardArrow[] | undefined;
  /** The square of a king in check. */
  check?: string | undefined;
}

/** The part of the board a move happens in, for a picture of that move. */
export function closeUp(uci: string, size = 4): { from: string; size: number } {
  const middle = (a: number, b: number) =>
    Math.max(0, Math.min(8 - size, Math.round((a + b - size + 1) / 2)));
  const file = (i: number) => FILES.indexOf(uci[i] ?? "a");
  const row = (i: number) => 8 - Number(uci[i] ?? "8");
  const left = middle(file(0), file(2));
  const top = middle(row(1), row(3));
  return { from: `${FILES[left]}${8 - top}`, size };
}

/**
 * A close-up of a real position, on the board and with the pieces the player
 * chose. `from` is the top-left square and `size` how many squares are shown.
 */
export function Scene({
  position,
  from = "a8",
  size = 8,
  className,
}: {
  position: Position;
  from?: string;
  size?: number;
  className?: string | undefined;
}) {
  const left = FILES.indexOf(from[0] ?? "a");
  const top = 8 - Number(from[1] ?? "8");
  return (
    <span
      className={className ? `sc ${className}` : "sc"}
      aria-hidden="true"
      style={{ "--sc-n": size, "--sc-x": left, "--sc-y": top } as CSSProperties}
    >
      <Board {...position} label="" />
    </span>
  );
}
