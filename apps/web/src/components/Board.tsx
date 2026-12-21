import { usePieceSet, type PieceSet } from "../features/capture/localStore";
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
        className={`ar ${arrow.kind} draw`}
        x1={sx}
        y1={sy}
        x2={ex}
        y2={ey}
        style={delay ? { animationDelay: `${delay}ms` } : undefined}
      />
      <polygon
        className={`ah ${arrow.kind} fade`}
        points={head}
        style={{ animationDelay: `${delay + 700}ms` }}
      />
    </g>
  );
}

const SQUARES = Array.from({ length: 64 }, (_, index) => {
  const r = Math.floor(index / 8);
  const f = index % 8;
  return { key: `${r}-${f}`, dark: (r + f) % 2 === 1 };
});

const COORDS = Array.from({ length: 8 }, (_, i) => ({
  index: i,
  fileLabel: FILES[i] ?? "",
  rankLabel: String(8 - i),
  offset: `calc(4.2% + ${(i + 0.5) * 11.575}%)`,
}));

export function Board({
  fen,
  arrows = [],
  veiled = false,
  veilTitle = "",
  veilSide = "White to move",
  veilNote = "",
  label,
}: {
  fen: string;
  arrows?: BoardArrow[] | undefined;
  veiled?: boolean | undefined;
  veilTitle?: string | undefined;
  veilSide?: string | undefined;
  veilNote?: string | undefined;
  label: string;
}) {
  const pieceSet = usePieceSet();
  const pieces = veiled ? [] : parsePieces(fen, pieceSet);

  return (
    <div className={veiled ? "bd veiled" : "bd"} role="img" aria-label={label}>
      <div className="bd-in">
        {SQUARES.map((sq) => (
          <i key={sq.key} className={sq.dark ? "sq d" : "sq l"} />
        ))}
        {pieces.map((pc) => (
          <span
            key={pc.key}
            className="pc"
            style={{ left: `${pc.file * 12.5}%`, top: `${pc.rank * 12.5}%` }}
          >
            <img src={pc.src} alt="" draggable={false} />
          </span>
        ))}
      </div>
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
      {COORDS.map((c) => (
        <span key={`f-${c.index}`} className="co f" style={{ left: c.offset }}>
          {c.fileLabel}
        </span>
      ))}
      {COORDS.map((c) => (
        <span key={`r-${c.index}`} className="co r" style={{ top: c.offset }}>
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
