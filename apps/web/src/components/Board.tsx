import type { CSSProperties } from "react";
import { usePieceSet, type PieceSet } from "../features/capture/localStore";
import { lightOrder } from "../lib/bayer";
import { LockIcon } from "./Icons";

const FILES = "abcdefgh";

export interface BoardArrow {
  from: string;
  to: string;
  kind: "you" | "coach";
  delay?: number | undefined;
}

interface ParsedPiece {
  key: string;
  file: number;
  rank: number;
  src: string;
}

function parsePieces(fen: string, pieceSet: PieceSet): ParsedPiece[] {
  const placement = fen.split(" ")[0] ?? "";
  const rows = placement.split("/");
  const pieces: ParsedPiece[] = [];
  for (let r = 0; r < rows.length && r < 8; r += 1) {
    const row = rows[r] ?? "";
    let f = 0;
    for (const ch of row) {
      if (/\d/.test(ch)) {
        f += Number(ch);
        continue;
      }
      if (f >= 8) break;
      const upper = ch.toUpperCase();
      if (!"PNBRQK".includes(upper)) continue;
      const color = ch === upper ? "w" : "b";
      pieces.push({
        key: `${r}-${f}-${color}${upper}`,
        file: f,
        rank: r,
        src: `/pieces/${pieceSet}/${color}${upper}.svg`,
      });
      f += 1;
    }
  }
  return pieces;
}

/** A piece with a stable identity, so it slides when its square changes. */
export interface PlacedPiece {
  id: string;
  code: string;
  square: string;
}

function placePieces(
  placed: readonly PlacedPiece[],
  pieceSet: PieceSet,
): ParsedPiece[] {
  return placed.map((p) => ({
    key: p.id,
    file: FILES.indexOf(p.square[0] ?? "a"),
    rank: 8 - Number(p.square[1] ?? "1"),
    src: `/pieces/${pieceSet}/${p.code.charAt(0)}${p.code.charAt(1).toUpperCase()}.svg`,
  }));
}

function squareXY(sq: string): [number, number] | null {
  const fileChar = sq[0];
  const rankChar = sq[1];
  if (!fileChar || !rankChar) return null;
  const f = FILES.indexOf(fileChar);
  const rankNum = Number(rankChar);
  if (f < 0 || !Number.isInteger(rankNum) || rankNum < 1 || rankNum > 8) {
    return null;
  }
  const r = 8 - rankNum;
  return [f * 100 + 50, r * 100 + 50];
}

/** The head lands as the line reaches it. */
const HEAD_AFTER_MS = 210;

function ArrowShape({ arrow }: { arrow: BoardArrow }) {
  const start = squareXY(arrow.from);
  const end = squareXY(arrow.to);
  if (!start || !end) return null;
  const [x1, y1] = start;
  const [x2, y2] = end;
  const len = Math.hypot(x2 - x1, y2 - y1);
  if (len === 0) return null;
  const ux = (x2 - x1) / len;
  const uy = (y2 - y1) / len;
  const sx = x1 + ux * 28;
  const sy = y1 + uy * 28;
  const ex = x2 - ux * 46;
  const ey = y2 - uy * 46;
  const hx = x2 - ux * 8;
  const hy = y2 - uy * 8;
  const px = -uy;
  const py = ux;
  const head = `${hx},${hy} ${ex - px * 26 + ux * 4},${ey - py * 26 + uy * 4} ${ex + px * 26 + ux * 4},${ey + py * 26 + uy * 4}`;
  const delay = arrow.delay ?? 0;

  return (
    <g>
      <line
        className="ar case draw"
        x1={sx}
        y1={sy}
        x2={ex}
        y2={ey}
        pathLength={1}
        style={delay ? { animationDelay: `${delay}ms` } : undefined}
      />
      <polygon
        className="ah case fade"
        points={head}
        style={{ animationDelay: `${delay + HEAD_AFTER_MS}ms` }}
      />
      <line
        className={`ar ${arrow.kind} draw`}
        x1={sx}
        y1={sy}
        x2={ex}
        y2={ey}
        pathLength={1}
        style={delay ? { animationDelay: `${delay}ms` } : undefined}
      />
      <polygon
        className={`ah ${arrow.kind} fade`}
        points={head}
        style={{ animationDelay: `${delay + HEAD_AFTER_MS}ms` }}
      />
    </g>
  );
}

const COORDS = Array.from({ length: 8 }, (_, i) => ({
  index: i,
  fileLabel: FILES[i] ?? "",
  rankLabel: String(8 - i),
}));

export function Board({
  fen,
  placed,
  pieceSet: pieceSetOverride,
  gone = [],
  check,
  arrows = [],
  veiled = false,
  veilTitle = "",
  veilSide = "White to move",
  veilNote = "",
  label,
}: {
  fen: string;
  placed?: readonly PlacedPiece[] | undefined;
  /** Pieces that have just left the board, shown while they fade. */
  gone?: readonly PlacedPiece[] | undefined;
  pieceSet?: PieceSet | undefined;
  /** The square of a king in check. */
  check?: string | undefined;
  arrows?: readonly BoardArrow[] | undefined;
  veiled?: boolean | undefined;
  veilTitle?: string | undefined;
  veilSide?: string | undefined;
  veilNote?: string | undefined;
  label: string;
}) {
  const preferred = usePieceSet();
  const pieceSet = pieceSetOverride ?? preferred;
  const pieces = veiled
    ? []
    : placed
      ? placePieces(placed, pieceSet)
      : parsePieces(fen, pieceSet);

  const checkAt = check ? squareXY(check) : null;

  return (
    <div
      className={veiled ? "bd veiled" : placed ? "bd is-live" : "bd"}
      role="img"
      aria-label={label}
    >
      <div className="bd-in is-painted">
        {checkAt ? (
          <i
            className="bd-check"
            style={
              {
                "--f": (checkAt[0] - 50) / 100,
                "--r": (checkAt[1] - 50) / 100,
              } as CSSProperties
            }
          />
        ) : null}
        {placePieces(gone, pieceSet).map((pc) => (
          <span
            key={pc.key}
            className="pc is-gone"
            style={{ "--f": pc.file, "--r": pc.rank } as CSSProperties}
          >
            <img src={pc.src} alt="" draggable={false} />
          </span>
        ))}
        {pieces.map((pc) => (
          <span
            key={pc.key}
            className="pc"
            style={
              {
                "--f": pc.file,
                "--r": pc.rank,
                "--o": lightOrder(pc.file, pc.rank),
              } as CSSProperties
            }
          >
            <img src={pc.src} alt="" draggable={false} />
          </span>
        ))}
        {arrows.length > 0 ? (
          <svg className="arrows" viewBox="0 0 800 800" aria-hidden="true">
            {arrows.map((arrow) => (
              <ArrowShape
                key={`${arrow.from}-${arrow.to}-${arrow.kind}`}
                arrow={arrow}
              />
            ))}
          </svg>
        ) : null}
      </div>
      {COORDS.map((c) => (
        <span key={`f-${c.index}`} className="co f" data-co-idx={c.index}>
          {c.fileLabel}
        </span>
      ))}
      {COORDS.map((c) => (
        <span key={`r-${c.index}`} className="co r" data-co-idx={c.index}>
          {c.rankLabel}
        </span>
      ))}
      {veiled ? (
        <div className="veil-label">
          <div className="veil-card">
            <b>{veilTitle}</b>
            <span className={veilSide.startsWith("Black") ? "black" : ""}>
              {veilSide}
            </span>
          </div>
        </div>
      ) : null}
      {veilNote ? (
        <div className="veil-label">
          <span className="veil-note">
            <LockIcon />
            {veilNote}
          </span>
        </div>
      ) : null}
    </div>
  );
}
