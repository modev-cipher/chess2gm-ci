import {
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from "react";
import type { EvidenceMode, TrainingNode } from "@chess2gm/contracts";
import type {
  BoardOrientation,
  BoardTheme,
  PieceSet,
} from "../board/board.types";
import type { BoardInputEvent } from "../board/input.state";
import {
  SilentFeedbackAdapter,
  type FeedbackPort,
} from "../../platform/feedback";
import { WorkerDomainAdapter, type DomainAdapter } from "./domainClient";
import { DisambiguationChooser } from "./Disambiguation";
import { resolveAssisted, type PromotionPiece } from "./entry.assisted";
import {
  createStrictEntryState,
  handleStrictCancel,
  handleStrictDrag,
  handleStrictTap,
  type StrictEntryState,
} from "./entry.strict";
import {
  createMentalState,
  getCurrentLineNodes,
  reduceMentalState,
  type MentalInputKind,
  type MentalState,
} from "./mental.state";
import { MentalBoard } from "./MentalBoard";
import { PromotionChooser } from "./Promotion";
import { capturePolicy, type LastEnteredMove } from "./visual.policy";

export interface EntryLayerProps {
  readonly rootFen: string;
  readonly mode: EvidenceMode;
  readonly orientation?: BoardOrientation;
  readonly pieceSet?: PieceSet;
  readonly theme?: BoardTheme;
  readonly feedback?: FeedbackPort;
  readonly domain?: DomainAdapter;
  readonly onStateChange?: (state: MentalState) => void;
}

interface PendingPromotion {
  readonly from: string;
  readonly to: string;
  readonly input: MentalInputKind;
  readonly choices: readonly PromotionPiece[];
}

interface PendingDisambiguation {
  readonly to: string;
  readonly origins: readonly string[];
}

function fenSideToMove(fen: string | null): "w" | "b" {
  const parts = fen?.trim().split(/\s+/);
  return parts?.[1] === "b" ? "b" : "w";
}

function ownPieceColorForTurn(
  mentalState: MentalState,
  square: string,
): "w" | "b" | null {
  const piece = mentalState.mentalPieces[square];
  if (!piece) return null;
  const color = piece[0];
  return color === "w" || color === "b" ? color : null;
}

export function EntryLayer({
  rootFen,
  mode,
  orientation = "white",
  pieceSet = "hall",
  theme = "wood",
  feedback,
  domain,
  onStateChange,
}: EntryLayerProps) {
  const policy = capturePolicy(mode);
  const ownedDomain = useMemo(
    () => (domain ? null : new WorkerDomainAdapter()),
    [domain],
  );
  const domainAdapter = domain ?? ownedDomain!;
  const feedbackPort = useMemo(
    () => feedback ?? new SilentFeedbackAdapter(),
    [feedback],
  );

  useEffect(() => {
    return () => {
      ownedDomain?.dispose();
    };
  }, [ownedDomain]);

  const [mentalState, dispatchMental] = useReducer(
    reduceMentalState,
    { rootFen, mode },
    (init) => createMentalState(init),
  );

  const [assistedOrigin, setAssistedOrigin] = useState<string | null>(null);
  const [strictState, setStrictState] = useState<StrictEntryState>(
    createStrictEntryState,
  );
  const [pendingPromotion, setPendingPromotion] =
    useState<PendingPromotion | null>(null);
  const [pendingDisambiguation, setPendingDisambiguation] =
    useState<PendingDisambiguation | null>(null);
  const [rejectionMessage, setRejectionMessage] = useState<string | null>(null);
  const [lastEnteredMove, setLastEnteredMove] =
    useState<LastEnteredMove | null>(null);
  const [traceKey, setTraceKey] = useState<number | null>(null);

  const mentalStateRef = useRef(mentalState);
  mentalStateRef.current = mentalState;
  const strictGenerationRef = useRef(0);
  const legalMovesCacheRef = useRef<Map<string, readonly string[]>>(new Map());
  const traceCounterRef = useRef(1);
  const initialMountRef = useRef(true);

  useEffect(() => {
    if (initialMountRef.current) {
      initialMountRef.current = false;
      return;
    }
    strictGenerationRef.current += 1;
    legalMovesCacheRef.current.clear();
    setAssistedOrigin(null);
    setStrictState(createStrictEntryState());
    setPendingPromotion(null);
    setPendingDisambiguation(null);
    setRejectionMessage(null);
    setLastEnteredMove(null);
    setTraceKey(null);
    dispatchMental({ type: "RESET_TO", rootFen, mode });
  }, [rootFen, mode]);

  useEffect(() => {
    onStateChange?.(mentalState);
  }, [mentalState, onStateChange]);

  const getLegalMovesFor = useCallback(
    async (fen: string): Promise<readonly string[]> => {
      const cached = legalMovesCacheRef.current.get(fen);
      if (cached) return cached;
      const moves = await domainAdapter.legalMoves(fen);
      legalMovesCacheRef.current.set(fen, moves);
      return moves;
    },
    [domainAdapter],
  );

  useEffect(() => {
    if (!policy.validateLegality || !mentalState.strictFen) return;
    if (legalMovesCacheRef.current.has(mentalState.strictFen)) return;
    let cancelled = false;
    const targetFen = mentalState.strictFen;
    void domainAdapter
      .legalMoves(targetFen)
      .then((moves) => {
        if (!cancelled) {
          legalMovesCacheRef.current.set(targetFen, moves);
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [policy.validateLegality, mentalState.strictFen, domainAdapter]);

  const recordVisualEntry = useCallback(
    (uci: string) => {
      setLastEnteredMove({ from: uci.slice(0, 2), to: uci.slice(2, 4) });
      setTraceKey(traceCounterRef.current++);
      feedbackPort.moveEntered();
    },
    [feedbackPort],
  );

  const commitAssistedMove = useCallback(
    async (uci: string, input: MentalInputKind, timestampMs: number) => {
      const currentFen = mentalStateRef.current.strictFen;
      if (!currentFen) return;
      const applied = await domainAdapter.applyMove(currentFen, uci);
      if (mentalStateRef.current.strictFen !== currentFen) return;
      dispatchMental({
        type: "APPEND_NODE",
        move: uci,
        input,
        enteredAtMs: timestampMs,
        legality: {
          strictlyLegal: true,
          strictFen: applied.fen,
          firstCorruptionPly: null,
          corruption: null,
        },
      });
      setAssistedOrigin(null);
      setPendingPromotion(null);
      setPendingDisambiguation(null);
      setRejectionMessage(null);
      recordVisualEntry(uci);
    },
    [domainAdapter, recordVisualEntry],
  );

  const commitStrictMove = useCallback(
    (uci: string, input: MentalInputKind, timestampMs: number) => {
      const current = mentalStateRef.current;
      const nextAction = {
        type: "APPEND_NODE" as const,
        move: uci,
        input,
        enteredAtMs: timestampMs,
        legality: {
          strictlyLegal: true,
          strictFen: null,
          firstCorruptionPly: null,
          corruption: null,
        },
      };
      const projected = reduceMentalState(current, nextAction);
      dispatchMental(nextAction);
      setStrictState(createStrictEntryState());
      setPendingPromotion(null);
      setPendingDisambiguation(null);
      setRejectionMessage(null);
      recordVisualEntry(uci);

      // Classify asynchronously after the registration cue and node are drawn so timing leaks nothing.
      const generation = strictGenerationRef.current;
      queueMicrotask(() => {
        void domainAdapter
          .deriveLegality(projected.rootFen, projected.history, projected.nodes)
          .then((facts) => {
            if (strictGenerationRef.current === generation) {
              dispatchMental({ type: "APPLY_DERIVED_LEGALITY", facts });
            }
          })
          .catch(() => {});
      });
    },
    [domainAdapter, recordVisualEntry],
  );

  const handleBoardInput = useCallback(
    (event: BoardInputEvent) => {
      if (pendingPromotion || pendingDisambiguation) {
        if (event.type === "CANCEL") {
          setPendingPromotion(null);
          setPendingDisambiguation(null);
          setAssistedOrigin(null);
          setStrictState(handleStrictCancel().state);
        }
        return;
      }

      if (!policy.validateLegality) {
        if (event.type === "CANCEL") {
          setStrictState(handleStrictCancel().state);
          return;
        }
        const result =
          event.type === "TAP"
            ? handleStrictTap(
                strictState,
                mentalStateRef.current.mentalPieces,
                event.square,
              )
            : handleStrictDrag(
                mentalStateRef.current.mentalPieces,
                event.from,
                event.to,
              );
        setStrictState(result.state);
        if (result.kind === "PROMOTE") {
          setPendingPromotion({
            from: result.from,
            to: result.to,
            input: result.input,
            choices: result.choices,
          });
        } else if (result.kind === "COMMIT") {
          commitStrictMove(result.uci, result.input, event.timestampMs);
        }
        return;
      }

      if (event.type === "CANCEL") {
        setAssistedOrigin(null);
        setRejectionMessage(null);
        return;
      }

      const currentFen = mentalStateRef.current.strictFen;
      if (!currentFen) return;

      if (event.type === "DRAG") {
        setAssistedOrigin(null);
        void getLegalMovesFor(currentFen).then((legalMoves) => {
          const resolution = resolveAssisted(
            currentFen,
            legalMoves,
            event.from,
            event.to,
          );
          if (resolution.kind === "MOVE") {
            void commitAssistedMove(resolution.uci, "DRAG", event.timestampMs);
          } else if (resolution.kind === "PROMOTE") {
            setRejectionMessage(null);
            setPendingPromotion({
              from: resolution.from,
              to: resolution.to,
              input: "DRAG",
              choices: resolution.choices,
            });
          } else if (resolution.kind === "REJECT") {
            setRejectionMessage(resolution.message);
          }
        });
        return;
      }

      if (assistedOrigin === null) {
        const turn = fenSideToMove(currentFen);
        if (
          ownPieceColorForTurn(mentalStateRef.current, event.square) === turn
        ) {
          setRejectionMessage(null);
          setAssistedOrigin(event.square);
          return;
        }
        void getLegalMovesFor(currentFen).then((legalMoves) => {
          const resolution = resolveAssisted(
            currentFen,
            legalMoves,
            null,
            event.square,
          );
          if (resolution.kind === "MOVE") {
            void commitAssistedMove(
              resolution.uci,
              "DESTINATION_TAP",
              event.timestampMs,
            );
          } else if (resolution.kind === "PROMOTE") {
            setRejectionMessage(null);
            setPendingPromotion({
              from: resolution.from,
              to: resolution.to,
              input: "DESTINATION_TAP",
              choices: resolution.choices,
            });
          } else if (resolution.kind === "DISAMBIGUATE") {
            setRejectionMessage(null);
            setPendingDisambiguation({
              to: resolution.to,
              origins: resolution.origins,
            });
          } else {
            setRejectionMessage(resolution.message);
          }
        });
        return;
      }

      if (event.square === assistedOrigin) {
        setAssistedOrigin(null);
        return;
      }

      const fromSquare = assistedOrigin;
      setAssistedOrigin(null);
      void getLegalMovesFor(currentFen).then((legalMoves) => {
        const resolution = resolveAssisted(
          currentFen,
          legalMoves,
          fromSquare,
          event.square,
        );
        if (resolution.kind === "MOVE") {
          void commitAssistedMove(
            resolution.uci,
            "ORIGIN_TARGET_TAP",
            event.timestampMs,
          );
        } else if (resolution.kind === "PROMOTE") {
          setRejectionMessage(null);
          setPendingPromotion({
            from: resolution.from,
            to: resolution.to,
            input: "ORIGIN_TARGET_TAP",
            choices: resolution.choices,
          });
        } else if (resolution.kind === "REJECT") {
          setRejectionMessage(resolution.message);
        }
      });
    },
    [
      assistedOrigin,
      commitAssistedMove,
      commitStrictMove,
      getLegalMovesFor,
      pendingDisambiguation,
      pendingPromotion,
      policy.validateLegality,
      strictState,
    ],
  );

  const handleSelectDisambiguation = useCallback(
    (origin: string) => {
      if (!pendingDisambiguation) return;
      const currentFen = mentalStateRef.current.strictFen;
      if (!currentFen) return;
      const targetSquare = pendingDisambiguation.to;
      setPendingDisambiguation(null);
      void getLegalMovesFor(currentFen).then((legalMoves) => {
        const resolution = resolveAssisted(
          currentFen,
          legalMoves,
          origin,
          targetSquare,
        );
        const now = Math.round(performance.now());
        if (resolution.kind === "MOVE") {
          void commitAssistedMove(resolution.uci, "DESTINATION_TAP", now);
        } else if (resolution.kind === "PROMOTE") {
          setPendingPromotion({
            from: resolution.from,
            to: resolution.to,
            input: "DESTINATION_TAP",
            choices: resolution.choices,
          });
        } else if (resolution.kind === "REJECT") {
          setRejectionMessage(resolution.message);
        }
      });
    },
    [commitAssistedMove, getLegalMovesFor, pendingDisambiguation],
  );

  const handleSelectPromotion = useCallback(
    (piece: PromotionPiece) => {
      if (!pendingPromotion) return;
      const uci = `${pendingPromotion.from}${pendingPromotion.to}${piece}`;
      const input = pendingPromotion.input;
      const now = Math.round(performance.now());
      setPendingPromotion(null);
      if (policy.validateLegality) {
        void commitAssistedMove(uci, input, now);
      } else {
        commitStrictMove(uci, input, now);
      }
    },
    [
      commitAssistedMove,
      commitStrictMove,
      pendingPromotion,
      policy.validateLegality,
    ],
  );

  const handleStepBack = useCallback(() => {
    strictGenerationRef.current += 1;
    setAssistedOrigin(null);
    setStrictState(createStrictEntryState());
    setPendingPromotion(null);
    setPendingDisambiguation(null);
    setRejectionMessage(null);
    setLastEnteredMove(null);
    dispatchMental({ type: "STEP_BACK" });
  }, []);

  const handleReset = useCallback(() => {
    strictGenerationRef.current += 1;
    setAssistedOrigin(null);
    setStrictState(createStrictEntryState());
    setPendingPromotion(null);
    setPendingDisambiguation(null);
    setRejectionMessage(null);
    setLastEnteredMove(null);
    setTraceKey(null);
    dispatchMental({ type: "RESET" });
  }, []);

  const lineNodes = useMemo(
    () => getCurrentLineNodes(mentalState),
    [mentalState],
  );
  const moveNodes = useMemo(
    () =>
      lineNodes.filter(
        (n): n is TrainingNode & { move: string } => n.move !== null,
      ),
    [lineNodes],
  );

  const pendingOrigin = policy.validateLegality
    ? assistedOrigin
    : strictState.phase === "originSelected"
      ? strictState.origin
      : null;

  const promotionColor: "w" | "b" = pendingPromotion
    ? mentalState.mentalPieces[pendingPromotion.from]?.[0] === "b"
      ? "b"
      : fenSideToMove(mentalState.strictFen)
    : "w";

  return (
    <div className="capture-entry-layout">
      <div className="capture-board-stage">
        <MentalBoard
          rootPieces={mentalState.rootPieces}
          mode={mentalState.mode}
          lineNodes={lineNodes}
          lastEnteredMove={lastEnteredMove}
          traceKey={traceKey}
          pendingOrigin={pendingOrigin}
          orientation={orientation}
          pieceSet={pieceSet}
          theme={theme}
          interactive
          onInput={handleBoardInput}
        />

        <PromotionChooser
          open={pendingPromotion !== null}
          color={promotionColor}
          square={pendingPromotion?.to ?? "a8"}
          orientation={orientation}
          choices={pendingPromotion?.choices ?? ["q", "r", "b", "n"]}
          onSelect={handleSelectPromotion}
          onCancel={() => {
            setPendingPromotion(null);
            setAssistedOrigin(null);
            setStrictState(createStrictEntryState());
          }}
        />

        <DisambiguationChooser
          open={pendingDisambiguation !== null}
          to={pendingDisambiguation?.to ?? "a1"}
          origins={pendingDisambiguation?.origins ?? []}
          pieces={mentalState.mentalPieces}
          onSelect={handleSelectDisambiguation}
          onCancel={() => {
            setPendingDisambiguation(null);
            setAssistedOrigin(null);
          }}
        />
      </div>

      <div className="capture-sidebar">
        {policy.validateLegality && rejectionMessage ? (
          <div
            className="capture-rejection"
            role="status"
            aria-live="polite"
            data-testid="capture-rejection"
          >
            {rejectionMessage}
          </div>
        ) : null}

        <div className="capture-line-card">
          <div className="capture-line-header">
            <h2>Entered line</h2>
            <div className="capture-line-actions">
              <button
                type="button"
                className="control-btn"
                disabled={mentalState.currentId === "root"}
                onClick={handleStepBack}
                data-testid="capture-step-back"
              >
                Step back
              </button>
              <button
                type="button"
                className="control-btn"
                disabled={
                  mentalState.currentId === "root" && moveNodes.length === 0
                }
                onClick={handleReset}
                data-testid="capture-reset"
              >
                Reset
              </button>
            </div>
          </div>

          {moveNodes.length === 0 ? (
            <p className="capture-empty" data-testid="capture-empty">
              No moves entered yet.
            </p>
          ) : (
            <ol className="capture-line-list" data-testid="capture-line-list">
              {moveNodes.map((node) => (
                <li
                  key={node.nodeId}
                  className="capture-line-item"
                  data-ply={node.ply}
                >
                  <span className="capture-line-ply">{node.ply}.</span>
                  <span className="capture-line-move">{node.move}</span>
                </li>
              ))}
            </ol>
          )}
        </div>
      </div>
    </div>
  );
}
