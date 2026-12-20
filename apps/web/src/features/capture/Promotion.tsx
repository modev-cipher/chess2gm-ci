import { useEffect, useRef, type KeyboardEvent } from "react";
import type { BoardOrientation } from "../board/board.types";
import type { PromotionPiece } from "./entry.assisted";

const PIECE_INFO: Readonly<
  Record<PromotionPiece, { readonly label: string; readonly letter: string }>
> = {
  q: { label: "Queen", letter: "Q" },
  r: { label: "Rook", letter: "R" },
  b: { label: "Bishop", letter: "B" },
  n: { label: "Knight", letter: "N" },
};

export interface PromotionChooserProps {
  readonly open: boolean;
  readonly color: "w" | "b";
  readonly square: string;
  readonly orientation?: BoardOrientation;
  readonly choices: readonly PromotionPiece[];
  readonly onSelect: (piece: PromotionPiece) => void;
  readonly onCancel: () => void;
}

function computePromotionAnchor(
  square: string,
  orientation: BoardOrientation,
): { readonly leftPct: number; readonly topPct: number } {
  const fileIndex = square.length >= 2 ? square.charCodeAt(0) - 97 : -1;
  const rankIndex = square.length >= 2 ? square.charCodeAt(1) - 49 : -1;
  const valid =
    fileIndex >= 0 && fileIndex <= 7 && rankIndex >= 0 && rankIndex <= 7;
  const col = valid ? (orientation === "white" ? fileIndex : 7 - fileIndex) : 3;
  const row = valid ? (orientation === "white" ? 7 - rankIndex : rankIndex) : 0;
  return {
    leftPct: Math.max(8, Math.min(76, col * 12.5)),
    topPct: Math.max(4, Math.min(72, row * 12.5)),
  };
}

export function PromotionChooser({
  open,
  color,
  square,
  orientation = "white",
  choices,
  onSelect,
  onCancel,
}: PromotionChooserProps) {
  const dialogRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (open) {
      dialogRef.current?.focus();
    }
  }, [open]);

  if (!open) return null;

  const anchor = computePromotionAnchor(square, orientation);

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    }
  };

  return (
    <div
      ref={dialogRef}
      className="capture-chooser capture-chooser-anchored"
      role="dialog"
      aria-modal="true"
      aria-label={`Choose promotion piece for ${square}`}
      tabIndex={-1}
      data-testid="promotion-chooser"
      data-color={color}
      data-align={anchor.leftPct > 55 ? "end" : "start"}
      style={{
        left: `${anchor.leftPct}%`,
        top: `${anchor.topPct}%`,
      }}
      onKeyDown={handleKeyDown}
    >
      <div className="capture-chooser-header">
        <span>Promote on {square}</span>
        <button
          type="button"
          className="capture-chooser-close"
          onClick={onCancel}
          aria-label="Cancel promotion"
        >
          Cancel
        </button>
      </div>
      <div className="capture-chooser-grid">
        {choices.map((piece) => {
          const info = PIECE_INFO[piece];
          return (
            <button
              key={piece}
              type="button"
              className="capture-chooser-btn"
              data-promotion-piece={piece}
              onClick={() => onSelect(piece)}
            >
              <span className="capture-chooser-glyph" aria-hidden="true">
                {info.letter}
              </span>
              <span>{info.label}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
