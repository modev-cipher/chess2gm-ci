import { useState } from "react";
import { Board } from "./Board";
import type {
  BoardOrientation,
  BoardOverlay,
  BoardTheme,
  PieceMap,
  PieceSet,
} from "./board.types";

const STARTING_PIECES: PieceMap = {
  a1: "wR",
  b1: "wN",
  c1: "wB",
  d1: "wQ",
  e1: "wK",
  f1: "wB",
  g1: "wN",
  h1: "wR",
  a2: "wP",
  b2: "wP",
  c2: "wP",
  d2: "wP",
  e2: "wP",
  f2: "wP",
  g2: "wP",
  h2: "wP",
  a7: "bP",
  b7: "bP",
  c7: "bP",
  d7: "bP",
  e7: "bP",
  f7: "bP",
  g7: "bP",
  h7: "bP",
  a8: "bR",
  b8: "bN",
  c8: "bB",
  d8: "bQ",
  e8: "bK",
  f8: "bB",
  g8: "bN",
  h8: "bR",
};

const OVERLAY_PRESETS: Readonly<Record<string, readonly BoardOverlay[]>> = {
  none: [],
  sample: [
    { kind: "highlight", square: "e2", tone: "you" },
    { kind: "highlight", square: "e4", tone: "you" },
    { kind: "ghost", square: "f3", piece: "wN" },
    { kind: "arrow", from: "e2", to: "e4", tone: "you", label: "1" },
    { kind: "arrow", from: "g1", to: "f3", tone: "coach", label: "2" },
  ],
  alternate: [
    { kind: "highlight", square: "d2", tone: "coach" },
    { kind: "highlight", square: "d4", tone: "ok" },
    { kind: "ghost", square: "c4", piece: "wB" },
    { kind: "arrow", from: "d2", to: "d4", tone: "best" },
  ],
};

export function BoardPreviewPage() {
  const [pieceSet, setPieceSet] = useState<PieceSet>("hall");
  const [orientation, setOrientation] = useState<BoardOrientation>("white");
  const [theme, setTheme] = useState<BoardTheme>("wood");
  const [overlayKey, setOverlayKey] = useState<"none" | "sample" | "alternate">(
    "none",
  );
  const [includeInvalidPiece, setIncludeInvalidPiece] = useState(false);

  const displayedPieces: PieceMap = includeInvalidPiece
    ? { ...STARTING_PIECES, e4: "xZ" as unknown as PieceMap[string] }
    : STARTING_PIECES;

  return (
    <section className="page-section" aria-labelledby="board-preview-heading">
      <div className="page-header">
        <h1 id="board-preview-heading">Board renderer preview</h1>
        <p className="page-lead">
          Fixed-root board component with original piece sets and non-mutating
          overlay layer.
        </p>
      </div>

      <div className="board-preview-layout">
        <Board
          pieces={displayedPieces}
          orientation={orientation}
          pieceSet={pieceSet}
          theme={theme}
          overlays={OVERLAY_PRESETS[overlayKey] ?? []}
          label={`Chess starting position, ${orientation} orientation, ${pieceSet} piece set`}
        />

        <div className="board-preview-controls">
          <fieldset className="control-group">
            <legend>Piece set</legend>
            <div className="control-row">
              {(["hall", "club", "book"] as const).map((set) => (
                <button
                  key={set}
                  type="button"
                  className="control-btn"
                  aria-pressed={pieceSet === set}
                  onClick={() => setPieceSet(set)}
                >
                  {set[0]!.toUpperCase() + set.slice(1)}
                </button>
              ))}
            </div>
          </fieldset>

          <fieldset className="control-group">
            <legend>Orientation</legend>
            <div className="control-row">
              {(["white", "black"] as const).map((side) => (
                <button
                  key={side}
                  type="button"
                  className="control-btn"
                  aria-pressed={orientation === side}
                  onClick={() => setOrientation(side)}
                >
                  {side[0]!.toUpperCase() + side.slice(1)}
                </button>
              ))}
            </div>
          </fieldset>

          <fieldset className="control-group">
            <legend>Board surface</legend>
            <div className="control-row">
              {(["wood", "ebony"] as const).map((surface) => (
                <button
                  key={surface}
                  type="button"
                  className="control-btn"
                  aria-pressed={theme === surface}
                  onClick={() => setTheme(surface)}
                >
                  {surface[0]!.toUpperCase() + surface.slice(1)}
                </button>
              ))}
            </div>
          </fieldset>

          <fieldset className="control-group">
            <legend>Overlays</legend>
            <div className="control-row">
              {(
                [
                  { id: "none", label: "No overlays" },
                  { id: "sample", label: "Sample overlays" },
                  { id: "alternate", label: "Alternate overlays" },
                ] as const
              ).map((preset) => (
                <button
                  key={preset.id}
                  type="button"
                  className="control-btn"
                  aria-pressed={overlayKey === preset.id}
                  onClick={() => setOverlayKey(preset.id)}
                >
                  {preset.label}
                </button>
              ))}
            </div>
          </fieldset>

          <fieldset className="control-group">
            <legend>Diagnostics</legend>
            <div className="control-row">
              <button
                type="button"
                className="control-btn"
                aria-pressed={includeInvalidPiece}
                onClick={() => setIncludeInvalidPiece((prev) => !prev)}
              >
                Include invalid piece code
              </button>
            </div>
          </fieldset>
        </div>
      </div>
    </section>
  );
}
