import { useEffect, useState, type ReactNode } from "react";
import { START_FEN } from "../features/drills/openingNames";
import { fenPieces } from "../lib/domainClient";
import { motionAllowed } from "../lib/motion";
import { trackPieces } from "../lib/pieceIdentity";
import { Board, type PlacedPiece } from "./Board";
import { PlayIcon } from "./Icons";
import type { Position } from "./Scene";

interface TableState {
  fen: string | null;
  pieces: readonly PlacedPiece[];
  gone: readonly PlacedPiece[];
}

/** There is one board in the app. Its pieces stay on it from screen to screen, so a new position is played out, not swapped in. */
let onTable: TableState = { fen: null, pieces: [], gone: [] };
let nextPiece = 0;

function layOut(fen: string): TableState {
  const pieces = trackPieces(
    onTable.pieces,
    fenPieces(fen),
    () => `t${nextPiece++}`,
  );
  const kept = new Set(pieces.map((p) => p.id));
  onTable = {
    fen,
    pieces,
    gone: onTable.pieces.filter((p) => !kept.has(p.id)),
  };
  return onTable;
}

function usePiecesOnTable(fen: string): TableState {
  const [state, setState] = useState(() =>
    onTable.pieces.length > 0 && motionAllowed()
      ? { ...onTable, gone: [] }
      : layOut(fen),
  );
  useEffect(() => {
    if (onTable.fen === fen) return;
    if (!motionAllowed()) {
      setState(layOut(fen));
      return;
    }
    // Two frames: the old squares have to be on screen before the pieces can leave them.
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => setState(layOut(fen)));
    });
    return () => cancelAnimationFrame(frame);
  }, [fen]);
  return state;
}

export function TableBoard({
  position,
  label,
  caption,
  onPlay,
  onPhone = position ? "first" : "hidden",
}: {
  /** Nothing chosen yet: the pieces stand ready to start. */
  position: Position | null;
  label: string;
  caption?: ReactNode;
  /** Repeats the panel's start button, so it is left out for screen readers. */
  onPlay?: (() => void) | undefined;
  /** Where the board goes when there is one column. */
  onPhone?: "first" | "last" | "hidden";
}) {
  const fen = position?.fen ?? START_FEN;
  const table = usePiecesOnTable(fen);
  const [first] = useState(table);
  return (
    <div className="tb-stage" data-phone={onPhone}>
      <div
        className="tb-board"
        data-lamp=""
        data-moved={table !== first || undefined}
      >
        <Board
          key="table"
          fen={fen}
          placed={table.pieces}
          gone={table.gone}
          arrows={position?.arrows}
          check={position?.check}
          label={label}
        />
        {onPlay ? (
          <button
            type="button"
            className="tb-play"
            aria-hidden="true"
            tabIndex={-1}
            onClick={onPlay}
          >
            <span>
              <PlayIcon />
            </span>
          </button>
        ) : null}
      </div>
      {caption ? <p className="tb-cap">{caption}</p> : null}
    </div>
  );
}
