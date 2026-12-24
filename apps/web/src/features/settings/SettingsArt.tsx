import { useId } from "react";
import {
  usePieceSet,
  type BoardCoordsMode,
  type BoardSurfaceType,
  type MoveInputPref,
} from "../capture/localStore";
import type { AssistanceMode } from "../../lib/router";
import { assistanceSpec } from "../capture/visualPolicy";

const COLS = 4;
const ROWS = 3;

const CORNER_CELLS = Array.from({ length: COLS * ROWS }, (_, index) => {
  const row = Math.floor(index / COLS);
  const col = index % COLS;
  return { key: `${row}-${col}`, row, col, dark: (row + col) % 2 === 0 };
});

function CornerSquares() {
  const size = 20;
  return (
    <>
      {CORNER_CELLS.map((cell) => (
        <rect
          key={cell.key}
          className={cell.dark ? "v-d" : "v-l"}
          x={8 + cell.col * size}
          y={8 + cell.row * size}
          width={size}
          height={size}
        />
      ))}
    </>
  );
}

const SQ = 16;
const BOARD_X = 16;
const BOARD_Y = 12;
const FILES = ["a", "b", "c", "d"] as const;
const RANKS = ["3", "2", "1"] as const;
const TEXTURES: Partial<Record<BoardSurfaceType, string>> = {
  wood: "/boards/wood.svg",
  ebony: "/boards/ebony.svg",
};

export function CoordsArt({
  mode,
  boardType,
}: {
  mode: BoardCoordsMode;
  boardType: BoardSurfaceType;
}) {
  const uid = `c${useId().replace(/[^A-Za-z0-9_-]/g, "")}`;
  const texture = TEXTURES[boardType];
  return (
    <svg className="v-art" viewBox="0 0 96 72" aria-hidden="true">
      <defs>
        <linearGradient id={`${uid}-fr`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" className="v-fa" />
          <stop offset="1" className="v-fb" />
        </linearGradient>
        <clipPath id={`${uid}-sq`}>
          <rect x={BOARD_X} y={BOARD_Y} width={COLS * SQ} height={ROWS * SQ} />
        </clipPath>
      </defs>
      {mode === "frame" ? (
        <rect
          x="4"
          y="0"
          width="88"
          height="72"
          rx="5"
          fill={`url(#${uid}-fr)`}
        />
      ) : null}
      {texture ? (
        <image
          href={texture}
          x={BOARD_X}
          y={BOARD_Y + ROWS * SQ - 8 * SQ}
          width={8 * SQ}
          height={8 * SQ}
          preserveAspectRatio="none"
          clipPath={`url(#${uid}-sq)`}
        />
      ) : (
        CORNER_CELLS.map((cell) => (
          <rect
            key={cell.key}
            className={cell.dark ? "v-d" : "v-l"}
            x={BOARD_X + cell.col * SQ}
            y={BOARD_Y + cell.row * SQ}
            width={SQ}
            height={SQ}
          />
        ))
      )}
      {mode === "frame" ? (
        <>
          {RANKS.map((rank, row) => (
            <text
              key={rank}
              className="v-co"
              x="10"
              y={BOARD_Y + row * SQ + SQ / 2 + 3}
            >
              {rank}
            </text>
          ))}
          {FILES.map((file, col) => (
            <text
              key={file}
              className="v-co"
              x={BOARD_X + col * SQ + SQ / 2}
              y="69"
            >
              {file}
            </text>
          ))}
        </>
      ) : mode === "inside" ? (
        <>
          {RANKS.map((rank, row) => (
            <text
              key={rank}
              className={`v-in ${row % 2 === 0 ? "d" : "l"}`}
              x={BOARD_X + 2}
              y={BOARD_Y + row * SQ + 7}
            >
              {rank}
            </text>
          ))}
          {FILES.map((file, col) => (
            <text
              key={file}
              className={`v-in end ${col % 2 === 0 ? "d" : "l"}`}
              x={BOARD_X + (col + 1) * SQ - 2}
              y={BOARD_Y + ROWS * SQ - 2}
            >
              {file}
            </text>
          ))}
        </>
      ) : null}
    </svg>
  );
}

export function MoveInputArt({ mode }: { mode: MoveInputPref }) {
  return (
    <svg className="v-art" viewBox="0 0 96 72" aria-hidden="true">
      <CornerSquares />
      {mode === "both" ? (
        <>
          <circle className="v-pc" cx="18" cy="58" r="6" />
          <path className="v-ln" d="M18 58 Q40 30 58 20" />
          <circle className="v-ring" cx="58" cy="18" r="8" />
        </>
      ) : mode === "click" ? (
        <>
          <circle className="v-ring" cx="18" cy="58" r="8" />
          <text className="v-n" x="18" y="62">
            1
          </text>
          <circle className="v-ring" cx="58" cy="18" r="8" />
          <text className="v-n" x="58" y="22">
            2
          </text>
        </>
      ) : (
        <>
          <circle className="v-pc ghost" cx="18" cy="58" r="6" />
          <path className="v-ln" d="M18 58 Q40 30 58 20" />
          <circle className="v-pc" cx="58" cy="18" r="7" />
        </>
      )}
    </svg>
  );
}

const KNIGHT_AT = [8, 48] as const;
const KNIGHT_MOVES = [
  [38, 18],
  [58, 38],
] as const;

function Knight({ x, y, ghost }: { x: number; y: number; ghost?: boolean }) {
  const pieces = usePieceSet();
  return (
    <image
      href={`/pieces/${pieces}/wN.svg`}
      x={x}
      y={y}
      width={20}
      height={20}
      opacity={ghost ? 0.4 : 1}
    />
  );
}

/** What the board does for you in each mode, shown with one knight and the squares it can really reach. */
export function ModeArt({ mode }: { mode: AssistanceMode }) {
  const visual = assistanceSpec(mode).visual;
  const target = KNIGHT_MOVES[1];
  return (
    <svg className="v-art" viewBox="0 0 96 72" aria-hidden="true">
      {visual.legalDestDots ? (
        <>
          <CornerSquares />
          <Knight x={KNIGHT_AT[0]} y={KNIGHT_AT[1]} />
          {KNIGHT_MOVES.map(([x, y]) => (
            <circle key={x} className="v-dot" cx={x} cy={y} r="3.6" />
          ))}
        </>
      ) : visual.transientTraceMs > 0 ? (
        <>
          <CornerSquares />
          <Knight x={KNIGHT_AT[0]} y={KNIGHT_AT[1]} />
          <path
            className="v-trace"
            d={`M${KNIGHT_AT[0] + 16} ${KNIGHT_AT[1] + 7}L${target[0] - 9} ${target[1] + 5}`}
          />
          <circle className="v-trace-end" cx={target[0]} cy={target[1]} r="5" />
        </>
      ) : (
        <>
          <rect
            className="v-field"
            x="6"
            y="18"
            width="84"
            height="36"
            rx="8"
          />
          <text className="v-txt" x="48" y="42" textAnchor="middle">
            Nb1–c3
          </text>
        </>
      )}
    </svg>
  );
}

export type SettingsIconName =
  "motion" | "eye" | "sound" | "haptic" | "target" | "streak" | "tap" | "clock";

export function SettingsIcon({ name }: { name: SettingsIconName }) {
  return (
    <svg className="v-ico" viewBox="0 0 60 48" aria-hidden="true">
      {name === "motion" ? (
        <>
          <path d="M6 34 C18 34 18 14 30 14 S42 34 54 34" />
          <circle cx="54" cy="34" r="4" className="f" />
        </>
      ) : null}
      {name === "eye" ? (
        <>
          <path d="M6 24 Q30 2 54 24 Q30 46 6 24Z" />
          <circle cx="30" cy="24" r="7" />
          <circle cx="30" cy="24" r="2.6" className="f" />
        </>
      ) : null}
      {name === "sound" ? (
        <>
          <path d="M10 18h8l10-8v28l-10-8h-8z" className="f" />
          <path d="M36 16 q6 8 0 16M42 10 q12 14 0 28" />
        </>
      ) : null}
      {name === "haptic" ? (
        <>
          <rect x="20" y="6" width="20" height="36" rx="4" />
          <path d="M12 16v16M48 16v16M6 20v8M54 20v8" />
        </>
      ) : null}
      {name === "target" ? (
        <>
          <circle cx="30" cy="24" r="18" />
          <circle cx="30" cy="24" r="10" />
          <circle cx="30" cy="24" r="3" className="f" />
        </>
      ) : null}
      {name === "streak" ? (
        <>
          <circle cx="8" cy="24" r="4" className="f" />
          <circle cx="20" cy="24" r="4" className="f" />
          <circle cx="32" cy="24" r="4" />
          <circle cx="44" cy="24" r="4" className="f" />
          <circle cx="56" cy="24" r="4" />
          <path d="M4 38h56" />
        </>
      ) : null}
      {name === "tap" ? (
        <>
          <rect x="8" y="8" width="18" height="18" className="f" />
          <rect x="34" y="22" width="18" height="18" rx="3" />
          <path d="M43 31h.1" strokeWidth="5" />
        </>
      ) : null}
      {name === "clock" ? (
        <>
          <circle cx="30" cy="24" r="16" />
          <path d="M30 14v10l7 5" />
        </>
      ) : null}
    </svg>
  );
}
