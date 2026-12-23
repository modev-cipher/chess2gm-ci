import { useMemo } from "react";
import {
  computeMaterialState,
  type BoardSide,
  type MaterialPieceKind,
} from "./materialState";

function MonochromePieceGlyph({ kind }: { kind: MaterialPieceKind }) {
  switch (kind) {
    case "q":
      return (
        <svg viewBox="0 0 20 20" aria-hidden="true">
          <path
            d="M3.2 7.2 5.4 14h9.2l2.2-6.8-3.5 3.1L10 5.4 6.7 10.3 3.2 7.2Z"
            fill="currentColor"
          />
          <circle cx="3.2" cy="5.8" r="1.15" fill="currentColor" />
          <circle cx="10" cy="4.2" r="1.2" fill="currentColor" />
          <circle cx="16.8" cy="5.8" r="1.15" fill="currentColor" />
          <rect
            x="4.6"
            y="15"
            width="10.8"
            height="2"
            rx="0.8"
            fill="currentColor"
          />
        </svg>
      );
    case "r":
      return (
        <svg viewBox="0 0 20 20" aria-hidden="true">
          <path
            d="M5 4.2h2.3v2h1.6v-2h2.2v2h1.6v-2H15v3.6l-1.4 1.2v5H6.4V9L5 7.8V4.2Z"
            fill="currentColor"
          />
          <rect
            x="4.8"
            y="15"
            width="10.4"
            height="2"
            rx="0.8"
            fill="currentColor"
          />
        </svg>
      );
    case "b":
      return (
        <svg viewBox="0 0 20 20" aria-hidden="true">
          <circle cx="10" cy="4.4" r="1.35" fill="currentColor" />
          <path
            d="M10 6.2c-2.3 1.4-3.6 3.5-3.6 5.6 0 1 .4 1.8 1 2.4h5.2c.6-.6 1-1.4 1-2.4 0-2.1-1.3-4.2-3.6-5.6Z"
            fill="currentColor"
          />
          <rect
            x="5"
            y="15"
            width="10"
            height="2"
            rx="0.8"
            fill="currentColor"
          />
        </svg>
      );
    case "n":
      return (
        <svg viewBox="0 0 20 20" aria-hidden="true">
          <path
            d="M13.8 14.2H6.5c.2-2.2 1.8-3.6 2.9-4.7l-1.7.4-.9-1.2 1.2-2.7L9.6 4.4l.7 1c1.9.3 3.6 1.8 4 4.3.2 1.5-.1 3-.5 4.5Z"
            fill="currentColor"
          />
          <rect
            x="5"
            y="15"
            width="10"
            height="2"
            rx="0.8"
            fill="currentColor"
          />
        </svg>
      );
    case "p":
      return (
        <svg viewBox="0 0 20 20" aria-hidden="true">
          <circle cx="10" cy="6.6" r="2.35" fill="currentColor" />
          <path
            d="M7.6 9.5h4.8l-.8 1.5c.8.8 1.4 1.9 1.6 3.2H6.8c.2-1.3.8-2.4 1.6-3.2l-.8-1.5Z"
            fill="currentColor"
          />
          <rect
            x="5.4"
            y="15"
            width="9.2"
            height="2"
            rx="0.8"
            fill="currentColor"
          />
        </svg>
      );
  }
}

const PIECE_NAMES: Readonly<Record<MaterialPieceKind, string>> = {
  q: "queen",
  r: "rook",
  b: "bishop",
  n: "knight",
  p: "pawn",
};

export function MaterialStrip({
  fen,
  side,
  position,
  fenSource = "root",
}: {
  fen: string;
  side: BoardSide;
  position: "top" | "bottom";
  fenSource?: "root" | "live" | undefined;
}) {
  const summary = useMemo(() => computeMaterialState(fen)[side], [fen, side]);

  const sideLabel = side === "w" ? "White" : "Black";
  const hasContent = summary.captured.length > 0 || summary.advantage > 0;
  const ariaParts: string[] = [`${sideLabel} material`];
  if (summary.captured.length > 0) {
    ariaParts.push(
      `captured ${summary.captured.map((k) => PIECE_NAMES[k]).join(", ")}`,
    );
  }
  if (summary.advantage > 0) {
    ariaParts.push(`ahead by ${summary.advantage}`);
  }

  return (
    <div
      className={
        hasContent
          ? `mat-strip mat-strip-${position}`
          : `mat-strip mat-strip-${position} is-empty`
      }
      data-testid={`material-strip-${position}`}
      data-side={side}
      data-fen-source={fenSource}
      aria-label={ariaParts.join(": ")}
    >
      <span className="mat-side">
        <i
          className={side === "w" ? "mat-disc is-w" : "mat-disc is-b"}
          aria-hidden="true"
        />
        <span className="mat-side-name">{sideLabel}</span>
      </span>
      <span className="mat-pieces" aria-hidden="true">
        {summary.captured.map((kind, idx) => {
          const prev = idx > 0 ? summary.captured[idx - 1] : null;
          const tight = prev === kind;
          return (
            <span
              key={`${kind}-${idx}`}
              className={tight ? "mat-glyph is-grouped" : "mat-glyph"}
              data-piece={kind}
            >
              <MonochromePieceGlyph kind={kind} />
            </span>
          );
        })}
      </span>
      {summary.advantage > 0 ? (
        <span className="mat-adv" data-testid={`material-adv-${position}`}>
          +{summary.advantage}
        </span>
      ) : null}
    </div>
  );
}
