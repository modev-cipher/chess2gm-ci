import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import {
  useWorkbenchPrefs,
  type PieceSet,
} from "../features/capture/localStore";
import {
  assistanceSpec,
  type VisualAssistancePolicy,
} from "../features/capture/visualPolicy";
import { lightOrder } from "../lib/bayer";
import { fenPieces, fenTurn, type LegalMoverOption } from "../lib/domainClient";
import { trackPieces, type TrackedPiece } from "../lib/pieceIdentity";
import type { AssistanceMode } from "../lib/router";

const FILES = "abcdefgh";
const REVEAL_MS = 640;
/** A board for trying moves on, with no position of its own to lay out. */
const NO_POSITION = "board";

function at(file: number, row: number): CSSProperties {
  return {
    "--f": file,
    "--r": row,
    "--o": lightOrder(file, row),
  } as CSSProperties;
}

/** Gives every piece a name that lasts for the whole position, and says when a new position is being laid out. */
function useTrackedPieces(pieces: Map<string, string>, positionKey: string) {
  const known = useRef<{ key: string; pieces: TrackedPiece[] }>({
    key: "",
    pieces: [],
  });
  const count = useRef(0);
  const [laidOut, setLaidOut] = useState("");

  const tracked = useMemo(
    () =>
      trackPieces(
        known.current.key === positionKey ? known.current.pieces : [],
        pieces,
        () => `p${count.current++}`,
      ),
    [pieces, positionKey],
  );

  useEffect(() => {
    known.current = { key: positionKey, pieces: tracked };
  }, [tracked, positionKey]);

  const revealing = positionKey !== NO_POSITION && laidOut !== positionKey;
  useEffect(() => {
    if (!revealing) return;
    const timer = window.setTimeout(() => setLaidOut(positionKey), REVEAL_MS);
    return () => window.clearTimeout(timer);
  }, [revealing, positionKey]);

  return { tracked, revealing };
}

export interface GuidedArrow {
  from: string;
  to: string;
  kind: "you" | "coach" | "alt";
  badge?: string | undefined;
}

export interface GhostOverlay {
  square: string;
  piece: string;
  kind: "moved" | "captured";
}

export interface BoardTraceCue {
  from: string;
  to: string;
  key: number;
}

interface SquareItem {
  sq: string;
  file: number;
  rank: number;
  dark: boolean;
}

const BOARD_SQUARES: readonly SquareItem[] = Array.from(
  { length: 64 },
  (_, index) => {
    const r = Math.floor(index / 8);
    const f = index % 8;
    return {
      sq: `${FILES[f]}${8 - r}`,
      file: f,
      rank: r,
      dark: (r + f) % 2 === 1,
    };
  },
);

function pieceSrc(pc: string, pieceSet: PieceSet): string {
  if (pc.length < 2) return "";
  return `/pieces/${pieceSet}/${pc[0]!.toLowerCase()}${pc[1]!.toUpperCase()}.svg`;
}

function toBoardPercent(
  sq: string,
  flipped: boolean,
): {
  vf: number;
  vr: number;
  filePct: number;
  rankPct: number;
  cx: number;
  cy: number;
} | null {
  if (sq.length < 2) return null;
  const f = FILES.indexOf(sq[0]!);
  const rankNum = Number(sq[1]);
  if (f < 0 || !Number.isInteger(rankNum) || rankNum < 1 || rankNum > 8) {
    return null;
  }
  const r = 8 - rankNum;
  const vf = flipped ? 7 - f : f;
  const vr = flipped ? 7 - r : r;
  return {
    vf,
    vr,
    filePct: vf * 12.5,
    rankPct: vr * 12.5,
    cx: vf * 100 + 50,
    cy: vr * 100 + 50,
  };
}

function squareFromPoint(
  rect: DOMRect,
  clientX: number,
  clientY: number,
  flipped: boolean,
): string | null {
  if (rect.width <= 0 || rect.height <= 0) return null;
  const rx = (clientX - rect.left) / rect.width;
  const ry = (clientY - rect.top) / rect.height;
  if (rx < 0 || rx >= 1 || ry < 0 || ry >= 1) return null;
  const vf = Math.min(7, Math.max(0, Math.floor(rx * 8)));
  const vr = Math.min(7, Math.max(0, Math.floor(ry * 8)));
  const f = flipped ? 7 - vf : vf;
  const r = flipped ? 7 - vr : vr;
  return `${FILES[f]}${8 - r}`;
}

export function InteractiveBoard({
  fen,
  positionKey = NO_POSITION,
  legalBaseFen,
  mode,
  interactionMode,
  interactive,
  flipped = false,
  selectedOrigin,
  trace,
  highlightSquares = [],
  lastMoveSquares = null,
  guidedGhosts = [],
  guidedArrows = [],
  guidedDests = [],
  checkpointMode = false,
  checkpointSquares = [],
  onToggleCheckpointSquare,
  squarePickMode = false,
  onSquarePick,
  disambiguationOptions = null,
  onChooseDisambiguation,
  onCancelDisambiguation,
  promotionPending = null,
  onChoosePromotion,
  onCancelPromotion,
  onOriginSelect,
  onMoveAttempt,
  onDestinationTap,
  illegalPulseKey = 0,
  illegalPulseSq = null,
  veiled = false,
  veilNote = "",
  offRoot = false,
  label,
}: {
  fen: string;
  /** Changes when a different position is put on the board, not when a piece moves. */
  positionKey?: string | undefined;
  legalBaseFen: string | null;
  mode: AssistanceMode;
  interactionMode?: AssistanceMode | undefined;
  interactive: boolean;
  flipped?: boolean | undefined;
  selectedOrigin: string | null;
  trace: BoardTraceCue | null;
  highlightSquares?: string[] | undefined;
  lastMoveSquares?: [string, string] | null | undefined;
  guidedGhosts?: GhostOverlay[] | undefined;
  guidedArrows?: GuidedArrow[] | undefined;
  guidedDests?: string[] | undefined;
  checkpointMode?: boolean | undefined;
  checkpointSquares?: string[] | undefined;
  onToggleCheckpointSquare?: ((sq: string) => void) | undefined;
  squarePickMode?: boolean | undefined;
  onSquarePick?: ((sq: string) => void) | undefined;
  disambiguationOptions?: LegalMoverOption[] | null | undefined;
  onChooseDisambiguation?: ((opt: LegalMoverOption) => void) | undefined;
  onCancelDisambiguation?: (() => void) | undefined;
  promotionPending?:
    | {
        from: string;
        to: string;
        input: "DRAG" | "ORIGIN_TARGET_TAP" | "DESTINATION_TAP";
        side: "w" | "b";
      }
    | null
    | undefined;
  onChoosePromotion?: ((promo: "q" | "r" | "b" | "n") => void) | undefined;
  onCancelPromotion?: (() => void) | undefined;
  onOriginSelect: (sq: string | null) => void;
  onMoveAttempt: (attempt: {
    from: string;
    to: string;
    input: "DRAG" | "ORIGIN_TARGET_TAP";
  }) => void;
  onDestinationTap?: ((sq: string) => void) | undefined;
  illegalPulseKey?: number | undefined;
  illegalPulseSq?: string | null | undefined;
  veiled?: boolean | undefined;
  veilNote?: string | undefined;
  offRoot?: boolean | undefined;
  label: string;
}) {
  const prefs = useWorkbenchPrefs();
  const pieceSet = prefs.pieceSet;
  const effectiveMode = interactionMode ?? mode;
  const spec = assistanceSpec(effectiveMode);
  const visual: VisualAssistancePolicy = spec.visual;
  const innerRef = useRef<HTMLDivElement>(null);
  const [focusSq, setFocusSq] = useState<string>("e4");
  const [boardFocused, setBoardFocused] = useState<boolean>(false);
  const [traceVisible, setTraceVisible] = useState<boolean>(false);
  const callbacksRef = useRef({
    flipped,
    checkpointMode,
    squarePickMode,
    allowClick: prefs.moveInput !== "drag",
    allowDrag: prefs.moveInput !== "click",
    requireExplicitCoordinates: spec.requireExplicitCoordinates,
    onToggleCheckpointSquare,
    onSquarePick,
    onOriginSelect,
    onMoveAttempt,
    onDestinationTap,
    handleSquareActivate: (_sq: string) => {},
  });

  const dragRef = useRef<{
    pointerId: number;
    from: string;
    startX: number;
    startY: number;
    curX: number;
    curY: number;
    moved: boolean;
    canDrag: boolean;
    piece: string | null;
  } | null>(null);
  const [dragPreview, setDragPreview] = useState<{
    from: string;
    curX: number;
    curY: number;
    piece: string;
  } | null>(null);

  useEffect(() => {
    if (!trace || visual.strictSquareCuesOnly || visual.transientTraceMs <= 0) {
      setTraceVisible(false);
      return;
    }
    setTraceVisible(true);
    const timer = window.setTimeout(
      () => setTraceVisible(false),
      visual.transientTraceMs,
    );
    return () => window.clearTimeout(timer);
  }, [trace, visual.transientTraceMs, visual.strictSquareCuesOnly]);

  const piecesMap = useMemo(
    () => (veiled ? new Map<string, string>() : fenPieces(fen)),
    [fen, veiled],
  );
  const { tracked, revealing } = useTrackedPieces(piecesMap, positionKey);
  /** A piece let go by hand is already on its square, so it must not glide there. Holds only until the next press. */
  const droppedRef = useRef(false);
  const basePiecesMap = useMemo(
    () => (legalBaseFen ? fenPieces(legalBaseFen) : piecesMap),
    [legalBaseFen, piecesMap],
  );
  useEffect(() => {
    droppedRef.current = false;
  }, [fen]);
  const legalTurn = legalBaseFen ? fenTurn(legalBaseFen) : fenTurn(fen);

  const highlightSet = useMemo(
    () => new Set(highlightSquares),
    [highlightSquares],
  );
  const destSet = useMemo(
    () => (visual.legalDestDots ? new Set(guidedDests) : new Set<string>()),
    [guidedDests, visual.legalDestDots],
  );
  const checkpointSet = useMemo(
    () => new Set(checkpointSquares),
    [checkpointSquares],
  );
  const lastMoveSet = useMemo(
    () => (lastMoveSquares ? new Set(lastMoveSquares) : new Set<string>()),
    [lastMoveSquares],
  );

  const handleSquareActivate = (sq: string) => {
    if (!interactive || veiled) return;
    if (checkpointMode && onToggleCheckpointSquare) {
      onToggleCheckpointSquare(sq);
      return;
    }
    if (squarePickMode && onSquarePick) {
      onSquarePick(sq);
      return;
    }

    if (spec.requireExplicitCoordinates) {
      if (!selectedOrigin) {
        onOriginSelect(sq);
        return;
      }
      if (selectedOrigin === sq) {
        onOriginSelect(null);
        return;
      }
      const from = selectedOrigin;
      onOriginSelect(null);
      onMoveAttempt({ from, to: sq, input: "ORIGIN_TARGET_TAP" });
      return;
    }

    const clickedBasePiece = basePiecesMap.get(sq);
    const isOwnPiece = Boolean(
      clickedBasePiece && clickedBasePiece[0] === legalTurn,
    );

    if (!selectedOrigin) {
      if (isOwnPiece) {
        onOriginSelect(sq);
        return;
      }
      if (spec.allowDestinationAuto && prefs.destFirst && onDestinationTap) {
        onDestinationTap(sq);
      }
      return;
    }

    if (selectedOrigin === sq) {
      onOriginSelect(null);
      return;
    }

    if (isOwnPiece) {
      onOriginSelect(sq);
      return;
    }

    const from = selectedOrigin;
    onOriginSelect(null);
    onMoveAttempt({ from, to: sq, input: "ORIGIN_TARGET_TAP" });
  };

  callbacksRef.current = {
    flipped,
    checkpointMode,
    squarePickMode,
    allowClick: prefs.moveInput !== "drag",
    allowDrag: prefs.moveInput !== "click",
    requireExplicitCoordinates: spec.requireExplicitCoordinates,
    onToggleCheckpointSquare,
    onSquarePick,
    onOriginSelect,
    onMoveAttempt,
    onDestinationTap,
    handleSquareActivate,
  };

  useEffect(() => {
    const onWinMove = (e: PointerEvent) => {
      const active = dragRef.current;
      if (!active || active.pointerId !== e.pointerId) return;
      if (!callbacksRef.current.allowDrag) return;
      const dist = Math.hypot(
        e.clientX - active.startX,
        e.clientY - active.startY,
      );
      active.curX = e.clientX;
      active.curY = e.clientY;
      active.moved = active.moved || dist >= 10;
      if (active.moved && active.canDrag && active.piece) {
        setDragPreview({
          from: active.from,
          curX: active.curX,
          curY: active.curY,
          piece: active.piece,
        });
      }
    };

    const onWinUp = (e: PointerEvent) => {
      const current = dragRef.current;
      if (!current || current.pointerId !== e.pointerId) return;
      dragRef.current = null;
      setDragPreview(null);
      const rect = innerRef.current?.getBoundingClientRect();
      if (!rect) return;
      const cb = callbacksRef.current;
      const toSq = squareFromPoint(rect, e.clientX, e.clientY, cb.flipped);
      if (!toSq) return;

      const totalDist = Math.hypot(
        e.clientX - current.startX,
        e.clientY - current.startY,
      );
      if (
        cb.allowDrag &&
        current.canDrag &&
        (current.moved || totalDist >= 10) &&
        toSq !== current.from &&
        !cb.checkpointMode &&
        !cb.squarePickMode
      ) {
        droppedRef.current = true;
        cb.onOriginSelect(null);
        cb.onMoveAttempt({ from: current.from, to: toSq, input: "DRAG" });
        return;
      }
      if (cb.allowClick || cb.checkpointMode || cb.squarePickMode) {
        cb.handleSquareActivate(toSq);
      }
    };

    const onWinCancel = (e: PointerEvent) => {
      const current = dragRef.current;
      if (current && current.pointerId === e.pointerId) {
        dragRef.current = null;
        setDragPreview(null);
      }
    };

    const onNextAct = () => {
      droppedRef.current = false;
    };

    window.addEventListener("pointerdown", onNextAct, { capture: true });
    window.addEventListener("keydown", onNextAct, { capture: true });
    window.addEventListener("pointermove", onWinMove);
    window.addEventListener("pointerup", onWinUp);
    window.addEventListener("pointercancel", onWinCancel);
    return () => {
      window.removeEventListener("pointerdown", onNextAct, { capture: true });
      window.removeEventListener("keydown", onNextAct, { capture: true });
      window.removeEventListener("pointermove", onWinMove);
      window.removeEventListener("pointerup", onWinUp);
      window.removeEventListener("pointercancel", onWinCancel);
    };
  }, []);

  const handlePointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!interactive || veiled || promotionPending || disambiguationOptions) {
      return;
    }
    if (e.pointerType === "mouse" && e.button !== 0) return;
    const rect = innerRef.current?.getBoundingClientRect();
    if (!rect) return;
    const sq = squareFromPoint(rect, e.clientX, e.clientY, flipped);
    if (!sq) return;
    setFocusSq(sq);

    const piece = spec.requireExplicitCoordinates
      ? null
      : (basePiecesMap.get(sq) ?? piecesMap.get(sq) ?? null);
    const canDragPiece =
      !checkpointMode &&
      !squarePickMode &&
      (spec.requireExplicitCoordinates ||
        Boolean(piece && piece[0] === legalTurn));

    dragRef.current = {
      pointerId: e.pointerId,
      from: sq,
      startX: e.clientX,
      startY: e.clientY,
      curX: e.clientX,
      curY: e.clientY,
      moved: false,
      canDrag: canDragPiece,
      piece: canDragPiece && !visual.strictSquareCuesOnly ? piece : null,
    };
  };

  const handleKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (!interactive || veiled) return;
    const f = FILES.indexOf(focusSq[0]!);
    const rankNum = Number(focusSq[1]);
    if (f < 0 || !Number.isInteger(rankNum)) return;
    const stepF = flipped ? -1 : 1;
    const stepR = flipped ? -1 : 1;

    let nf = f;
    let nr = rankNum;
    if (e.key === "ArrowRight") nf += stepF;
    else if (e.key === "ArrowLeft") nf -= stepF;
    else if (e.key === "ArrowUp") nr += stepR;
    else if (e.key === "ArrowDown") nr -= stepR;
    else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      handleSquareActivate(focusSq);
      return;
    } else if (e.key === "Escape") {
      e.preventDefault();
      onOriginSelect(null);
      onCancelDisambiguation?.();
      onCancelPromotion?.();
      return;
    } else {
      return;
    }
    if (nf >= 0 && nf < 8 && nr >= 1 && nr <= 8) {
      e.preventDefault();
      setFocusSq(`${FILES[nf]}${nr}`);
    }
  };

  const coordsFiles = flipped ? [...FILES].reverse() : [...FILES];
  const coordsRanks = flipped
    ? ["1", "2", "3", "4", "5", "6", "7", "8"]
    : ["8", "7", "6", "5", "4", "3", "2", "1"];

  const orderedSquares = useMemo(() => {
    if (!flipped) return BOARD_SQUARES;
    return [...BOARD_SQUARES].reverse();
  }, [flipped]);

  const ghostMap = useMemo(() => {
    const map = new Map<string, GhostOverlay>();
    if (visual.ghostPieces) {
      for (const g of guidedGhosts) {
        map.set(g.square, g);
      }
    }
    return map;
  }, [guidedGhosts, visual.ghostPieces]);

  const floatingPiecePos = useMemo(() => {
    if (!dragPreview || !innerRef.current) {
      return null;
    }
    const rect = innerRef.current.getBoundingClientRect();
    return {
      piece: dragPreview.piece,
      leftPx: dragPreview.curX - rect.left,
      topPx: dragPreview.curY - rect.top,
      sizePx: rect.width / 8,
    };
  }, [dragPreview]);

  const promoSide = promotionPending?.side ?? "w";

  return (
    <div
      className={[
        "bd",
        "bd-wb",
        veiled ? "veiled" : "",
        offRoot ? "is-off-root" : "",
      ]
        .filter(Boolean)
        .join(" ")}
      data-mode={mode}
      data-reveal={revealing ? "true" : undefined}
      data-snap={droppedRef.current ? "true" : undefined}
      data-off-root={offRoot ? "true" : undefined}
      role="application"
      aria-label={label}
    >
      <div
        ref={innerRef}
        className="bd-in"
        tabIndex={interactive && !veiled ? 0 : -1}
        onPointerDown={handlePointerDown}
        onKeyDown={handleKeyDown}
        onFocus={() => setBoardFocused(true)}
        onBlur={() => setBoardFocused(false)}
        aria-label="Chessboard grid"
      >
        {orderedSquares.map((sq) => {
          const isSelected = selectedOrigin === sq.sq;
          const isStrictSelected = visual.strictSquareCuesOnly && isSelected;
          const isTraceSquare =
            traceVisible &&
            trace !== null &&
            (trace.from === sq.sq || trace.to === sq.sq);
          const isHighlight = highlightSet.has(sq.sq);
          const isLastMove = lastMoveSet.has(sq.sq);
          const isCheckpoint = checkpointSet.has(sq.sq);
          const isFocused = boardFocused && focusSq === sq.sq && interactive;
          const isIllegal =
            !visual.strictSquareCuesOnly &&
            illegalPulseKey > 0 &&
            illegalPulseSq === sq.sq;

          const classes = [
            "sq",
            sq.dark ? "d" : "l",
            isSelected && !isStrictSelected ? "sq-sel" : "",
            isStrictSelected ? "sq-strict-cue" : "",
            isTraceSquare
              ? visual.strictSquareCuesOnly
                ? "sq-strict-cue"
                : "sq-trace"
              : "",
            isHighlight ? "sq-hint" : "",
            isLastMove ? "sq-last" : "",
            isCheckpoint ? "sq-chk" : "",
            isFocused ? "sq-kbd" : "",
            isIllegal ? "sq-err" : "",
          ]
            .filter(Boolean)
            .join(" ");

          return (
            <i
              key={sq.sq}
              className={classes}
              data-sq={sq.sq}
              data-strict-cue={
                isStrictSelected ||
                (visual.strictSquareCuesOnly && isTraceSquare)
                  ? "true"
                  : undefined
              }
            >
              {destSet.has(sq.sq) ? <span className="sq-dot" /> : null}
            </i>
          );
        })}

        {!veiled
          ? tracked.map(({ id, square: sq, code: pc }) => {
              const pos = toBoardPercent(sq, flipped);
              if (!pos) return null;
              const ghost = ghostMap.get(sq);
              const isBeingDragged =
                dragPreview !== null &&
                dragPreview.from === sq &&
                !visual.strictSquareCuesOnly;
              const isGhostMuted = ghost?.kind === "moved";
              return (
                <span
                  key={id}
                  className={[
                    "pc",
                    isGhostMuted ? "pc-vacated" : "",
                    isBeingDragged ? "pc-dragging" : "",
                  ]
                    .filter(Boolean)
                    .join(" ")}
                  style={at(pos.vf, pos.vr)}
                >
                  <img src={pieceSrc(pc, pieceSet)} alt="" draggable={false} />
                </span>
              );
            })
          : null}

        {visual.ghostPieces
          ? guidedGhosts
              .filter((g) => g.kind === "captured" || !piecesMap.has(g.square))
              .map((g) => {
                const pos = toBoardPercent(g.square, flipped);
                if (!pos) return null;
                return (
                  <span
                    key={`ghost-${g.square}-${g.piece}`}
                    className="pc pc-ghost"
                    style={at(pos.vf, pos.vr)}
                  >
                    <img
                      src={pieceSrc(g.piece, pieceSet)}
                      alt=""
                      draggable={false}
                    />
                  </span>
                );
              })
          : null}

        {floatingPiecePos ? (
          <span
            className="pc pc-drag"
            style={{
              left: `${floatingPiecePos.leftPx}px`,
              top: `${floatingPiecePos.topPx}px`,
              width: `${floatingPiecePos.sizePx}px`,
              height: `${floatingPiecePos.sizePx}px`,
            }}
          >
            <img
              src={pieceSrc(floatingPiecePos.piece, pieceSet)}
              alt=""
              draggable={false}
            />
          </span>
        ) : null}

        {!visual.strictSquareCuesOnly && guidedArrows.length > 0 ? (
          <svg className="arrows" viewBox="0 0 800 800" aria-hidden="true">
            {guidedArrows.map((arrow, idx) => {
              const a = toBoardPercent(arrow.from, flipped);
              const b = toBoardPercent(arrow.to, flipped);
              if (!a || !b) return null;
              const dx = b.cx - a.cx;
              const dy = b.cy - a.cy;
              const len = Math.hypot(dx, dy);
              if (len === 0) return null;
              const ux = dx / len;
              const uy = dy / len;
              const sx = a.cx + ux * 24;
              const sy = a.cy + uy * 24;
              const ex = b.cx - ux * 36;
              const ey = b.cy - uy * 36;
              const hx = b.cx - ux * 8;
              const hy = b.cy - uy * 8;
              const px = -uy;
              const py = ux;
              const head = `${hx},${hy} ${ex - px * 22 + ux * 4},${ey - py * 22 + uy * 4} ${ex + px * 22 + ux * 4},${ey + py * 22 + uy * 4}`;
              const colorClass = arrow.kind === "coach" ? "coach" : "you";
              return (
                <g
                  key={`${arrow.from}-${arrow.to}-${idx}`}
                  data-arrow-kind={arrow.kind}
                >
                  <line className="ar case" x1={sx} y1={sy} x2={ex} y2={ey} />
                  <polygon className="ah case" points={head} />
                  <line
                    className={`ar ${colorClass}`}
                    x1={sx}
                    y1={sy}
                    x2={ex}
                    y2={ey}
                  />
                  <polygon className={`ah ${colorClass}`} points={head} />
                  {arrow.badge && visual.numberedCandidateArrows ? (
                    <g
                      transform={`translate(${(sx + ex) / 2}, ${(sy + ey) / 2})`}
                    >
                      <circle className="ar-badge-bg" r="18" />
                      <text
                        className="ar-badge-txt"
                        textAnchor="middle"
                        dominantBaseline="central"
                      >
                        {arrow.badge}
                      </text>
                    </g>
                  ) : null}
                </g>
              );
            })}
          </svg>
        ) : null}

        {promotionPending && onChoosePromotion ? (
          <div
            className="bd-sheet"
            role="dialog"
            aria-label="Choose promotion piece"
          >
            <p className="bd-sheet-title">Promote to</p>
            <div className="bd-promo-row">
              {(["q", "r", "b", "n"] as const).map((p) => (
                <button
                  key={p}
                  type="button"
                  className="bd-promo-btn"
                  aria-label={`Promote to ${p.toUpperCase()}`}
                  onClick={() => onChoosePromotion(p)}
                >
                  <img
                    src={`/pieces/${pieceSet}/${promoSide}${p.toUpperCase()}.svg`}
                    alt=""
                  />
                </button>
              ))}
            </div>
            {onCancelPromotion ? (
              <button
                type="button"
                className="bd-sheet-cancel"
                onClick={onCancelPromotion}
              >
                Cancel
              </button>
            ) : null}
          </div>
        ) : null}

        {disambiguationOptions &&
        disambiguationOptions.length > 1 &&
        onChooseDisambiguation ? (
          <div
            className="bd-sheet"
            role="dialog"
            aria-label="Which piece moves there"
          >
            <p className="bd-sheet-title">Which piece?</p>
            <div className="bd-promo-row">
              {disambiguationOptions.map((opt) => (
                <button
                  key={opt.from}
                  type="button"
                  className="bd-disambig-btn"
                  onClick={() => onChooseDisambiguation(opt)}
                >
                  <img
                    src={`/pieces/${pieceSet}/${opt.piece.toUpperCase().replace(/^W/, "w").replace(/^B/, "b")}.svg`}
                    alt=""
                  />
                  <span>{opt.from}</span>
                </button>
              ))}
            </div>
            {onCancelDisambiguation ? (
              <button
                type="button"
                className="bd-sheet-cancel"
                onClick={onCancelDisambiguation}
              >
                Cancel
              </button>
            ) : null}
          </div>
        ) : null}

        {veiled ? (
          <div className="bd-veil">
            {veilNote ? <p className="bd-veil-note">{veilNote}</p> : null}
          </div>
        ) : null}
      </div>

      {coordsFiles.map((fileLabel, i) => (
        <span key={`f-${fileLabel}`} className="co f" data-co-idx={i}>
          {fileLabel}
        </span>
      ))}
      {coordsRanks.map((rankLabel, i) => (
        <span key={`r-${rankLabel}`} className="co r" data-co-idx={i}>
          {rankLabel}
        </span>
      ))}
    </div>
  );
}
