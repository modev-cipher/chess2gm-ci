import { useEffect, useRef, type KeyboardEvent } from "react";
import type { PieceMap } from "../board/board.types";

const PIECE_NAMES: Readonly<Record<string, string>> = {
  K: "King",
  Q: "Queen",
  R: "Rook",
  B: "Bishop",
  N: "Knight",
  P: "Pawn",
};

export interface DisambiguationChooserProps {
  readonly open: boolean;
  readonly to: string;
  readonly origins: readonly string[];
  readonly pieces: PieceMap;
  readonly onSelect: (origin: string) => void;
  readonly onCancel: () => void;
}

export function DisambiguationChooser({
  open,
  to,
  origins,
  pieces,
  onSelect,
  onCancel,
}: DisambiguationChooserProps) {
  const dialogRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (open) {
      dialogRef.current?.focus();
    }
  }, [open]);

  if (!open) return null;

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    }
  };

  return (
    <div
      ref={dialogRef}
      className="capture-chooser"
      role="dialog"
      aria-modal="true"
      aria-label={`Choose piece to move to ${to}`}
      tabIndex={-1}
      data-testid="disambiguation-chooser"
      onKeyDown={handleKeyDown}
    >
      <div className="capture-chooser-header">
        <span>Move to {to} from</span>
        <button
          type="button"
          className="capture-chooser-close"
          onClick={onCancel}
          aria-label="Cancel move choice"
        >
          Cancel
        </button>
      </div>
      <div className="capture-chooser-grid">
        {origins.map((origin) => {
          const code = pieces[origin];
          const pieceName = code
            ? (PIECE_NAMES[code[1] ?? ""] ?? "Piece")
            : "Piece";
          return (
            <button
              key={origin}
              type="button"
              className="capture-chooser-btn"
              data-origin-square={origin}
              onClick={() => onSelect(origin)}
            >
              <span>
                {pieceName} on {origin}
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
