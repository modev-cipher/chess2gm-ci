import { useEffect, useState } from "react";
import { fenMoveNumber, fenTurn, formatMoveSan } from "../../lib/domainClient";

export const START_FEN =
  "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const START_BOARD = START_FEN.split(" ")[0];

export function fromLine(rootFen: string): string {
  if (rootFen.split(" ")[0] === START_BOARD) return "From the start position";
  const side = fenTurn(rootFen) === "w" ? "White" : "Black";
  return `Move ${fenMoveNumber(rootFen)}, ${side} to play`;
}

const moveKey = (fen: string, uci: string) => `${fen}|${uci}`;

/** Players read "Nf3", not "g1f3". Falls back to the raw move until the name arrives. */
export function useMoveNames(
  moves: readonly { fen: string; uci: string }[],
): (fen: string, uci: string) => string {
  const [names, setNames] = useState<Readonly<Record<string, string>>>({});
  useEffect(() => {
    let live = true;
    const missing = moves.filter((m) => !(moveKey(m.fen, m.uci) in names));
    if (missing.length === 0) return;
    void Promise.all(
      missing.map(async (m) => {
        const san = await formatMoveSan(m.fen, m.uci).catch(() => m.uci);
        return [moveKey(m.fen, m.uci), san] as const;
      }),
    ).then((found) => {
      if (live) setNames((prev) => ({ ...prev, ...Object.fromEntries(found) }));
    });
    return () => {
      live = false;
    };
  }, [moves, names]);
  return (fen, uci) => names[moveKey(fen, uci)] ?? uci;
}
