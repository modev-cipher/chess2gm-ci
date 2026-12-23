import { useEffect, useMemo, useState } from "react";
import type { EvidenceMode, TrainingNode } from "@chess2gm/contracts";
import { Board } from "../board/Board";
import type {
  BoardOrientation,
  BoardOverlay,
  BoardTheme,
  PieceMap,
  PieceSet,
} from "../board/board.types";
import type { BoardInputEvent } from "../board/input.state";
import {
  TRACE_FADE_MS,
  buildMentalOverlays,
  overlayPolicy,
  type LastEnteredMove,
} from "./visual.policy";

export interface MentalBoardProps {
  readonly rootPieces: PieceMap;
  readonly mode: EvidenceMode | string;
  readonly lineNodes: readonly TrainingNode[];
  readonly lastEnteredMove: LastEnteredMove | null;
  readonly traceKey: number | null;
  readonly pendingOrigin?: string | null;
  readonly legalTargets?: readonly string[];
  readonly cursorSummary?: string | null;
  readonly dimmed?: boolean;
  readonly orientation?: BoardOrientation;
  readonly pieceSet?: PieceSet;
  readonly theme?: BoardTheme;
  readonly interactive?: boolean;
  readonly onInput?: (event: BoardInputEvent) => void;
  readonly label?: string;
}

export function MentalBoard({
  rootPieces,
  mode,
  lineNodes,
  lastEnteredMove,
  traceKey,
  pendingOrigin = null,
  legalTargets,
  cursorSummary = null,
  dimmed = false,
  orientation = "white",
  pieceSet = "hall",
  theme = "wood",
  interactive,
  onInput,
  label = "Mental calculation board",
}: MentalBoardProps) {
  const policy = overlayPolicy(mode);
  const [expiredTraceKey, setExpiredTraceKey] = useState<number | null>(null);

  const traceVisible =
    traceKey !== null &&
    lastEnteredMove !== null &&
    expiredTraceKey !== traceKey;

  useEffect(() => {
    if (
      traceKey === null ||
      lastEnteredMove === null ||
      (policy !== "TRANSIENT_TRACE" && policy !== "REGISTRATION_ONLY")
    ) {
      return;
    }

    const timer = window.setTimeout(() => {
      setExpiredTraceKey(traceKey);
    }, TRACE_FADE_MS);

    return () => {
      window.clearTimeout(timer);
    };
  }, [traceKey, lastEnteredMove, policy]);

  const overlays = useMemo<readonly BoardOverlay[]>(() => {
    const base = buildMentalOverlays(policy, {
      rootPieces,
      lineNodes,
      lastEnteredMove,
      traceVisible,
      ...(policy === "LEARNING_AIDS" && legalTargets !== undefined
        ? { legalTargets }
        : {}),
    });
    if (!pendingOrigin) {
      return base;
    }
    return [
      ...base,
      { kind: "highlight", square: pendingOrigin, tone: "neutral" },
    ];
  }, [
    policy,
    rootPieces,
    lineNodes,
    lastEnteredMove,
    traceVisible,
    legalTargets,
    pendingOrigin,
  ]);

  const showCursorPill =
    policy !== "REGISTRATION_ONLY" &&
    typeof cursorSummary === "string" &&
    cursorSummary.trim().length > 0;

  return (
    <>
      <Board
        pieces={rootPieces}
        orientation={orientation}
        pieceSet={pieceSet}
        theme={theme}
        overlays={overlays}
        label={label}
        dimmed={dimmed}
        {...(interactive !== undefined ? { interactive } : {})}
        {...(onInput !== undefined ? { onInput } : {})}
      />
      {showCursorPill ? (
        <div
          className="mental-cursor-pill"
          data-testid="mental-cursor-pill"
          aria-live="polite"
        >
          {cursorSummary}
        </div>
      ) : null}
    </>
  );
}
