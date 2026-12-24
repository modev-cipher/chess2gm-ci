import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type FocusEvent,
  type KeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from "react";
import type {
  BoardOrientation,
  BoardOverlay,
  BoardProps,
  BoardTheme,
  PieceCode,
  PieceMap,
  PieceSet,
} from "./board.types";
import {
  createBoardInputState,
  reduceBoardInput,
  squareFromPoint,
  type BoardInputAction,
  type BoardInputState,
} from "./input.state";

const FILES = ["a", "b", "c", "d", "e", "f", "g", "h"] as const;
const RANKS = ["1", "2", "3", "4", "5", "6", "7", "8"] as const;

const VALID_PIECE_CODES = new Set<string>([
  "wK",
  "wQ",
  "wR",
  "wB",
  "wN",
  "wP",
  "bK",
  "bQ",
  "bR",
  "bB",
  "bN",
  "bP",
]);

const warnedInvalidPieceCodes = new Set<string>();
const EMPTY_OVERLAYS: readonly BoardOverlay[] = [];

export function isPieceCode(code: string): code is PieceCode {
  return VALID_PIECE_CODES.has(code);
}

function resolvePieceCode(code: string | undefined): PieceCode | null {
  if (!code) return null;
  if (isPieceCode(code)) return code;
  if (!warnedInvalidPieceCodes.has(code)) {
    warnedInvalidPieceCodes.add(code);
    console.warn(`[Board] Ignoring invalid piece code: "${code}"`);
  }
  return null;
}

function parseSquare(
  square: string,
): { readonly fileIndex: number; readonly rankIndex: number } | null {
  if (square.length !== 2) return null;
  const fileIndex = square.charCodeAt(0) - 97;
  const rankIndex = square.charCodeAt(1) - 49;
  if (fileIndex < 0 || fileIndex > 7 || rankIndex < 0 || rankIndex > 7) {
    return null;
  }
  return { fileIndex, rankIndex };
}

function squareToGrid(
  square: string,
  orientation: BoardOrientation,
): { readonly col: number; readonly row: number } | null {
  const parsed = parseSquare(square);
  if (!parsed) return null;
  return {
    col: orientation === "white" ? parsed.fileIndex : 7 - parsed.fileIndex,
    row: orientation === "white" ? 7 - parsed.rankIndex : parsed.rankIndex,
  };
}

interface SquareCell {
  readonly square: string;
  readonly isLight: boolean;
}

function getOrderedSquares(orientation: BoardOrientation): SquareCell[] {
  const cells: SquareCell[] = [];
  for (let row = 0; row < 8; row++) {
    for (let col = 0; col < 8; col++) {
      const fileIndex = orientation === "white" ? col : 7 - col;
      const rankIndex = orientation === "white" ? 7 - row : row;
      const file = FILES[fileIndex]!;
      const rank = RANKS[rankIndex]!;
      cells.push({
        square: `${file}${rank}`,
        isLight: (fileIndex + rankIndex) % 2 === 1,
      });
    }
  }
  return cells;
}

const PIECE_LABELS: Readonly<Record<string, string>> = {
  wK: "white king",
  wQ: "white queen",
  wR: "white rook",
  wB: "white bishop",
  wN: "white knight",
  wP: "white pawn",
  bK: "black king",
  bQ: "black queen",
  bR: "black rook",
  bB: "black bishop",
  bN: "black knight",
  bP: "black pawn",
};

function squareAriaLabel(square: string, rawCode: string | undefined): string {
  const code = resolvePieceCode(rawCode);
  return code ? `${square}, ${PIECE_LABELS[code] ?? code}` : `${square}, empty`;
}

interface BoardSquaresLayerProps {
  readonly orientation: BoardOrientation;
  readonly theme: BoardTheme;
  readonly pieces: PieceMap;
  readonly interactive: boolean;
  readonly focusedSquare: string;
  readonly gridRef: RefObject<HTMLDivElement | null>;
  readonly onSquareFocus: (square: string) => void;
  readonly onSquareKeyDown: (event: KeyboardEvent<HTMLButtonElement>) => void;
  readonly onSquareActivateFallback: (square: string) => void;
}

const BoardSquaresLayer = memo(
  function BoardSquaresLayer({
    orientation,
    theme,
    pieces,
    interactive,
    focusedSquare,
    gridRef,
    onSquareFocus,
    onSquareKeyDown,
    onSquareActivateFallback,
  }: BoardSquaresLayerProps) {
    const squares = useMemo(
      () => getOrderedSquares(orientation),
      [orientation],
    );

    if (!interactive) {
      return (
        <div
          className="c2gm-board-grid"
          aria-hidden="true"
          style={{ backgroundImage: `url(/boards/${theme}.svg)` }}
        >
          {squares.map((cell) => (
            <div
              key={cell.square}
              className={`c2gm-board-square ${cell.isLight ? "is-light" : "is-dark"}`}
              data-square={cell.square}
              data-square-color={cell.isLight ? "light" : "dark"}
            />
          ))}
        </div>
      );
    }

    return (
      <div
        ref={gridRef}
        className="c2gm-board-grid"
        style={{ backgroundImage: `url(/boards/${theme}.svg)` }}
      >
        {squares.map((cell) => (
          <button
            key={cell.square}
            type="button"
            className={`c2gm-board-square c2gm-board-square-btn ${cell.isLight ? "is-light" : "is-dark"}`}
            data-square={cell.square}
            data-square-color={cell.isLight ? "light" : "dark"}
            tabIndex={cell.square === focusedSquare ? 0 : -1}
            aria-label={squareAriaLabel(cell.square, pieces[cell.square])}
            onFocus={(_event: FocusEvent<HTMLButtonElement>) =>
              onSquareFocus(cell.square)
            }
            onKeyDown={onSquareKeyDown}
            onClick={(event) => {
              if (event.detail === 0) {
                onSquareActivateFallback(cell.square);
              }
            }}
          />
        ))}
      </div>
    );
  },
  (prev, next) =>
    prev.orientation === next.orientation &&
    prev.theme === next.theme &&
    prev.interactive === next.interactive &&
    prev.focusedSquare === next.focusedSquare &&
    (!prev.interactive || samePieces(prev.pieces, next.pieces)),
);

interface RootPiecesLayerProps {
  readonly pieces: PieceMap;
  readonly orientation: BoardOrientation;
  readonly pieceSet: PieceSet;
}

function samePieces(a: PieceMap, b: PieceMap): boolean {
  if (a === b) return true;
  const aKeys = Object.keys(a);
  const bKeys = Object.keys(b);
  if (aKeys.length !== bKeys.length) return false;
  for (const key of aKeys) {
    if (a[key] !== b[key]) return false;
  }
  return true;
}

const RootPiecesLayer = memo(
  function RootPiecesLayer({
    pieces,
    orientation,
    pieceSet,
  }: RootPiecesLayerProps) {
    const entries = Object.entries(pieces).sort(([a], [b]) =>
      a.localeCompare(b),
    );

    return (
      <div className="c2gm-root-pieces" aria-hidden="true">
        {entries.map(([square, rawCode]) => {
          const code = resolvePieceCode(rawCode);
          if (!code) return null;
          const pos = squareToGrid(square, orientation);
          if (!pos) return null;
          return (
            <img
              key={square}
              className="c2gm-root-piece"
              data-root-piece={square}
              data-piece={code}
              src={`/pieces/${pieceSet}/${code}.svg`}
              alt=""
              draggable={false}
              style={{
                left: `${pos.col * 12.5}%`,
                top: `${pos.row * 12.5}%`,
              }}
            />
          );
        })}
      </div>
    );
  },
  (prev, next) =>
    prev.orientation === next.orientation &&
    prev.pieceSet === next.pieceSet &&
    samePieces(prev.pieces, next.pieces),
);

interface BoardOverlaysLayerProps {
  readonly overlays: readonly BoardOverlay[];
  readonly orientation: BoardOrientation;
  readonly pieceSet: PieceSet;
}

function BoardOverlaysLayer({
  overlays,
  orientation,
  pieceSet,
}: BoardOverlaysLayerProps) {
  if (overlays.length === 0) {
    return null;
  }

  const highlights = overlays.filter(
    (item): item is Extract<BoardOverlay, { kind: "highlight" }> =>
      item.kind === "highlight",
  );
  const ghosts = overlays.filter(
    (item): item is Extract<BoardOverlay, { kind: "ghost" }> =>
      item.kind === "ghost",
  );
  const arrows = overlays.filter(
    (item): item is Extract<BoardOverlay, { kind: "arrow" }> =>
      item.kind === "arrow",
  );

  return (
    <div className="c2gm-board-overlays" aria-hidden="true">
      {highlights.map((item, index) => {
        const pos = squareToGrid(item.square, orientation);
        if (!pos) return null;
        return (
          <div
            key={`hl-${item.square}-${item.tone}-${index}`}
            className="c2gm-overlay-highlight"
            data-overlay="highlight"
            data-square={item.square}
            data-tone={item.tone}
            style={{
              left: `${pos.col * 12.5}%`,
              top: `${pos.row * 12.5}%`,
            }}
          />
        );
      })}
      {ghosts.map((item, index) => {
        const code = resolvePieceCode(item.piece);
        if (!code) return null;
        const pos = squareToGrid(item.square, orientation);
        if (!pos) return null;
        return (
          <img
            key={`ghost-${item.square}-${code}-${index}`}
            className="c2gm-overlay-ghost"
            data-overlay="ghost"
            data-square={item.square}
            data-piece={code}
            src={`/pieces/${pieceSet}/${code}.svg`}
            alt=""
            draggable={false}
            style={{
              left: `${pos.col * 12.5}%`,
              top: `${pos.row * 12.5}%`,
            }}
          />
        );
      })}
      {arrows.length > 0 ? (
        <svg className="c2gm-overlay-arrows" viewBox="0 0 8 8">
          {arrows.map((arrow, index) => {
            const fromPos = squareToGrid(arrow.from, orientation);
            const toPos = squareToGrid(arrow.to, orientation);
            if (!fromPos || !toPos) return null;
            const x1 = fromPos.col + 0.5;
            const y1 = fromPos.row + 0.5;
            const x2 = toPos.col + 0.5;
            const y2 = toPos.row + 0.5;
            const dx = x2 - x1;
            const dy = y2 - y1;
            const len = Math.hypot(dx, dy);
            if (len === 0) return null;
            const ux = dx / len;
            const uy = dy / len;
            const px = -uy;
            const py = ux;
            const startX = x1 + ux * 0.18;
            const startY = y1 + uy * 0.18;
            const endX = x2 - ux * 0.24;
            const endY = y2 - uy * 0.24;
            const headBaseX = x2 - ux * 0.3;
            const headBaseY = y2 - uy * 0.3;
            const points = [
              `${x2},${y2}`,
              `${headBaseX + px * 0.17},${headBaseY + py * 0.17}`,
              `${headBaseX - px * 0.17},${headBaseY - py * 0.17}`,
            ].join(" ");
            const labelX = x1 + dx * 0.45;
            const labelY = y1 + dy * 0.45;
            return (
              <g
                key={`arrow-${arrow.from}-${arrow.to}-${arrow.tone}-${index}`}
                className={
                  arrow.faded
                    ? "c2gm-overlay-arrow is-faded"
                    : "c2gm-overlay-arrow"
                }
                data-overlay="arrow"
                data-from={arrow.from}
                data-to={arrow.to}
                data-tone={arrow.tone}
                {...(arrow.faded ? { "data-faded": "true" } : {})}
              >
                <line x1={startX} y1={startY} x2={endX} y2={endY} />
                <polygon points={points} />
                {arrow.label ? (
                  <g className="c2gm-overlay-arrow-label">
                    <circle cx={labelX} cy={labelY} r={0.18} />
                    <text x={labelX} y={labelY}>
                      {arrow.label}
                    </text>
                  </g>
                ) : null}
              </g>
            );
          })}
        </svg>
      ) : null}
    </div>
  );
}

export function Board({
  pieces,
  orientation = "white",
  pieceSet = "hall",
  theme = "wood",
  overlays = EMPTY_OVERLAYS,
  label = "Chess position",
  showCoordinates = true,
  className,
  dimmed = false,
  interactive,
  onInput,
}: BoardProps) {
  const isInteractive = interactive ?? onInput !== undefined;
  const surfaceRef = useRef<HTMLDivElement | null>(null);
  const gridRef = useRef<HTMLDivElement | null>(null);
  const inputStateRef = useRef<BoardInputState>(createBoardInputState());
  const [focusedSquare, setFocusedSquare] = useState<string>(
    inputStateRef.current.focusedSquare,
  );
  const focusedSquareRef = useRef(focusedSquare);
  focusedSquareRef.current = focusedSquare;
  const shouldMoveDomFocusRef = useRef(false);
  const onInputRef = useRef(onInput);
  onInputRef.current = onInput;
  const orientationRef = useRef(orientation);
  orientationRef.current = orientation;

  const dispatchInput = useCallback((action: BoardInputAction) => {
    const { state: nextState, event } = reduceBoardInput(
      inputStateRef.current,
      action,
    );
    inputStateRef.current = nextState;
    if (nextState.focusedSquare !== focusedSquareRef.current) {
      focusedSquareRef.current = nextState.focusedSquare;
      setFocusedSquare(nextState.focusedSquare);
    }
    if (event) {
      onInputRef.current?.(event);
    }
  }, []);

  useEffect(() => {
    if (!isInteractive || !shouldMoveDomFocusRef.current) return;
    shouldMoveDomFocusRef.current = false;
    const targetButton = gridRef.current?.querySelector<HTMLButtonElement>(
      `[data-square="${focusedSquare}"]`,
    );
    targetButton?.focus();
  }, [focusedSquare, isInteractive]);

  useEffect(() => {
    if (!isInteractive) {
      inputStateRef.current = createBoardInputState(
        inputStateRef.current.focusedSquare,
      );
      return;
    }

    const squareAtClientPoint = (clientX: number, clientY: number) => {
      const surface = surfaceRef.current;
      if (!surface) return null;
      return squareFromPoint(
        surface.getBoundingClientRect(),
        clientX,
        clientY,
        orientationRef.current,
      );
    };

    const handlePointerMove = (event: PointerEvent) => {
      if (inputStateRef.current.activePointerId !== event.pointerId) return;
      dispatchInput({
        type: "POINTER_MOVE",
        pointerId: event.pointerId,
        square: squareAtClientPoint(event.clientX, event.clientY),
        timestampMs: Math.round(event.timeStamp),
      });
    };

    const handlePointerUp = (event: PointerEvent) => {
      if (inputStateRef.current.activePointerId !== event.pointerId) return;
      dispatchInput({
        type: "POINTER_UP",
        pointerId: event.pointerId,
        square: squareAtClientPoint(event.clientX, event.clientY),
        timestampMs: Math.round(event.timeStamp),
      });
    };

    const handlePointerCancel = (event: PointerEvent) => {
      if (inputStateRef.current.activePointerId !== event.pointerId) return;
      dispatchInput({
        type: "POINTER_CANCEL",
        pointerId: event.pointerId,
        timestampMs: Math.round(event.timeStamp),
      });
    };

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    window.addEventListener("pointercancel", handlePointerCancel);
    return () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      window.removeEventListener("pointercancel", handlePointerCancel);
    };
  }, [dispatchInput, isInteractive]);

  const handleSurfacePointerDown = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      if (!isInteractive) return;
      if (event.pointerType === "mouse" && event.button !== 0) return;
      const surface = surfaceRef.current;
      if (!surface) return;
      const square = squareFromPoint(
        surface.getBoundingClientRect(),
        event.clientX,
        event.clientY,
        orientationRef.current,
      );
      if (!square) return;
      const wasActive = inputStateRef.current.activePointerId !== null;
      dispatchInput({
        type: "POINTER_DOWN",
        pointerId: event.pointerId,
        square,
        timestampMs: Math.round(event.timeStamp),
      });
      if (
        !wasActive &&
        inputStateRef.current.activePointerId === event.pointerId
      ) {
        try {
          surface.setPointerCapture(event.pointerId);
        } catch {
          // Synthetic pointer events without an active browser pointer ID cannot be captured.
        }
      }
    },
    [dispatchInput, isInteractive],
  );

  const handleSurfacePointerCancel = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      if (!isInteractive) return;
      if (inputStateRef.current.activePointerId !== event.pointerId) return;
      dispatchInput({
        type: "POINTER_CANCEL",
        pointerId: event.pointerId,
        timestampMs: Math.round(event.timeStamp),
      });
    },
    [dispatchInput, isInteractive],
  );

  const handleSquareFocus = useCallback(
    (square: string) => {
      dispatchInput({ type: "FOCUS_SQUARE", square });
    },
    [dispatchInput],
  );

  const handleSquareKeyDown = useCallback(
    (event: KeyboardEvent<HTMLButtonElement>) => {
      if (
        !event.altKey &&
        !event.ctrlKey &&
        !event.metaKey &&
        (event.key === "ArrowUp" ||
          event.key === "ArrowDown" ||
          event.key === "ArrowLeft" ||
          event.key === "ArrowRight")
      ) {
        event.preventDefault();
        shouldMoveDomFocusRef.current = true;
        dispatchInput({
          type: "KEY_DOWN",
          key: event.key,
          orientation: orientationRef.current,
          timestampMs: Math.round(event.timeStamp),
        });
        return;
      }

      if (
        event.key === "Enter" ||
        event.key === " " ||
        event.key === "Escape"
      ) {
        event.preventDefault();
        dispatchInput({
          type: "KEY_DOWN",
          key: event.key,
          orientation: orientationRef.current,
          timestampMs: Math.round(event.timeStamp),
        });
      }
    },
    [dispatchInput],
  );

  const handleSquareActivateFallback = useCallback(
    (square: string) => {
      dispatchInput({ type: "FOCUS_SQUARE", square });
      dispatchInput({
        type: "KEY_DOWN",
        key: "Enter",
        orientation: orientationRef.current,
        timestampMs: Math.round(performance.now()),
      });
    },
    [dispatchInput],
  );

  const rankLabels =
    orientation === "white"
      ? ["8", "7", "6", "5", "4", "3", "2", "1"]
      : ["1", "2", "3", "4", "5", "6", "7", "8"];
  const fileLabels =
    orientation === "white"
      ? ["a", "b", "c", "d", "e", "f", "g", "h"]
      : ["h", "g", "f", "e", "d", "c", "b", "a"];

  const boardClasses = ["c2gm-board", dimmed ? "is-dimmed" : null, className]
    .filter(Boolean)
    .join(" ");

  return (
    <div
      className={boardClasses}
      data-orientation={orientation}
      data-piece-set={pieceSet}
      data-board-theme={theme}
      data-interactive={isInteractive ? "true" : "false"}
      {...(dimmed ? { "data-dimmed": "true" } : {})}
      role={isInteractive ? "group" : "img"}
      aria-label={label}
    >
      <div className="c2gm-board-frame">
        <div
          ref={surfaceRef}
          className="c2gm-board-surface"
          onPointerDown={handleSurfacePointerDown}
          onPointerCancel={handleSurfacePointerCancel}
        >
          <BoardSquaresLayer
            orientation={orientation}
            theme={theme}
            pieces={pieces}
            interactive={isInteractive}
            focusedSquare={focusedSquare}
            gridRef={gridRef}
            onSquareFocus={handleSquareFocus}
            onSquareKeyDown={handleSquareKeyDown}
            onSquareActivateFallback={handleSquareActivateFallback}
          />
          <RootPiecesLayer
            pieces={pieces}
            orientation={orientation}
            pieceSet={pieceSet}
          />
          <BoardOverlaysLayer
            overlays={overlays}
            orientation={orientation}
            pieceSet={pieceSet}
          />
        </div>
        {showCoordinates ? (
          <>
            <div
              className="c2gm-board-ranks"
              data-testid="board-ranks"
              aria-hidden="true"
            >
              {rankLabels.map((r) => (
                <span key={r}>{r}</span>
              ))}
            </div>
            <div
              className="c2gm-board-files"
              data-testid="board-files"
              aria-hidden="true"
            >
              {fileLabels.map((f) => (
                <span key={f}>{f}</span>
              ))}
            </div>
          </>
        ) : null}
      </div>
    </div>
  );
}
