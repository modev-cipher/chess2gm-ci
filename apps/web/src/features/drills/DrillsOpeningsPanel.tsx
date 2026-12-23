import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type MouseEvent,
} from "react";
import {
  ApiClientError,
  deleteRepertoireMove,
  fetchRepertoireMoves,
  fetchRepertoireProposals,
  importRepertoirePgn,
  makeCommandKey,
  putRepertoireMove,
  startRepertoireRecall,
} from "../../api/client";
import type {
  EntitlementView,
  RepertoireMove,
  RepertoireProposal,
  SessionState,
} from "../../api/schemas";
import { Button, LinkButton } from "../../components/Button";
import { ErrorState } from "../../components/ErrorState";
import { PlayIcon } from "../../components/Icons";
import {
  InteractiveBoard,
  type BoardTraceCue,
} from "../../components/InteractiveBoard";
import { ProChip } from "../../components/PageParts";
import { Row, Rows } from "../../components/Row";
import { saveRunStart, saveSessionQueue } from "../capture/localStore";
import { legalDestsFrom, tryMove } from "../../lib/domainClient";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../../lib/router";

const START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const START_BOARD = START_FEN.split(" ")[0];

function fromLine(rootFen: string): string {
  const board = rootFen.split(" ")[0] ?? "";
  return board === START_BOARD ? "From the start position" : board;
}

export function DrillsOpeningsPanel({
  session,
  search,
  fixturePreset,
  entitlement,
  mode,
  editorBoardMode,
  onNotice,
  onCountChange,
}: {
  session: SessionState;
  search: string;
  fixturePreset: FixturePreset | null;
  entitlement: EntitlementView | null;
  mode: AssistanceMode;
  editorBoardMode: AssistanceMode;
  onNotice: (message: string | null) => void;
  onCountChange?: ((count: number) => void) | undefined;
}) {
  const [repSide, setRepSide] = useState<"w" | "b">("w");
  const [repMoves, setRepMoves] = useState<RepertoireMove[]>([]);
  const [repProposals, setRepProposals] = useState<RepertoireProposal[]>([]);
  const [repFen, setRepFen] = useState(START_FEN);
  const [repSelectedOrigin, setRepSelectedOrigin] = useState<string | null>(
    null,
  );
  const [repGuidedDests, setRepGuidedDests] = useState<string[]>([]);
  const [repCandidateUci, setRepCandidateUci] = useState("");
  const [repTrace, setRepTrace] = useState<BoardTraceCue | null>(null);
  const [repPgn, setRepPgn] = useState("");
  const [pgnOpen, setPgnOpen] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [reloadTick, setReloadTick] = useState(0);

  const repImportCmdRef = useRef<{ sig: string; key: string } | null>(null);
  const repSelectGenRef = useRef(0);

  useEffect(() => {
    setRepFen(START_FEN);
    setRepSelectedOrigin(null);
    setRepGuidedDests([]);
    setRepCandidateUci("");
    setRepTrace(null);
    setRepPgn("");
    repImportCmdRef.current = null;
  }, [repSide]);

  const load = useCallback(
    async (signal: AbortSignal) => {
      setLoading(true);
      setError(null);
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../../dev/fixtures");
        if (signal.aborted) return;
        const data = fx.getFixtureTrainData(fixturePreset, repSide);
        setRepMoves(data.repertoireMoves);
        setRepProposals(data.repertoireProposals);
        onCountChange?.(data.repertoireMoves.length);
        setLoading(false);
        return;
      }
      if (session.kind === "SIGNED_OUT") {
        setRepMoves([]);
        setRepProposals([]);
        setLoading(false);
        return;
      }
      try {
        const [moves, props] = await Promise.all([
          fetchRepertoireMoves(repSide, signal),
          fetchRepertoireProposals(repSide, signal).catch(() => ({
            proposals: [],
          })),
        ]);
        if (signal.aborted) return;
        setRepMoves(moves);
        setRepProposals(props.proposals);
        onCountChange?.(moves.length);
      } catch (err) {
        if (signal.aborted) return;
        setError(
          err instanceof ApiClientError
            ? err.message
            : "Could not load your openings repertoire.",
        );
      } finally {
        if (!signal.aborted) setLoading(false);
      }
    },
    [session.kind, fixturePreset, repSide, onCountChange],
  );

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load, reloadTick]);

  const recallLocked = Boolean(entitlement && !entitlement.features.recall);
  const sideName = repSide === "w" ? "White" : "Black";
  const repertoireHref = buildAppHref("/drills/repertoire", search);

  const handleRepSelectOrigin = async (sq: string | null) => {
    const gen = ++repSelectGenRef.current;
    setRepSelectedOrigin(sq);
    if (!sq) {
      setRepGuidedDests([]);
      return;
    }
    try {
      const dests = await legalDestsFrom(repFen, sq);
      if (repSelectGenRef.current === gen) {
        setRepGuidedDests(dests.map((d) => d.uci.slice(2, 4)));
      }
    } catch {
      if (repSelectGenRef.current === gen) {
        setRepGuidedDests([]);
      }
    }
  };

  const handleRepMoveAttempt = async ({
    from,
    to,
  }: {
    from: string;
    to: string;
    input: "DRAG" | "ORIGIN_TARGET_TAP";
  }) => {
    const result = await tryMove(repFen, from, to);
    if (result.kind !== "legal") {
      onNotice("That move is not legal from the shown position.");
      return;
    }
    setRepCandidateUci(result.uci);
    setRepSelectedOrigin(null);
    setRepGuidedDests([]);
    setRepTrace({ from, to, key: Date.now() });
  };

  const handleSaveRepMove = async (event: FormEvent) => {
    event.preventDefault();
    onNotice(null);
    if (recallLocked) {
      navigate(buildAppHref("/plan", search));
      return;
    }
    if (!repCandidateUci.trim() || !repFen.trim()) {
      onNotice("Select a legal move on the board or enter a UCI move first.");
      return;
    }
    setBusyKey("rep-put");
    try {
      const saved = await putRepertoireMove({
        side: repSide,
        rootFen: repFen.trim(),
        moveUci: repCandidateUci.trim(),
      });
      setRepMoves((prev) => {
        const next = prev.some((m) => m.moveId === saved.moveId)
          ? prev
          : [...prev, saved];
        onCountChange?.(next.length);
        return next;
      });
      setRepCandidateUci("");
      onNotice(`Saved ${saved.moveUci} to your ${sideName} repertoire.`);
    } catch (err) {
      onNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not save repertoire move.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleDeleteRepMove = async (moveId: string) => {
    setBusyKey(`rep-del-${moveId}`);
    try {
      await deleteRepertoireMove(moveId);
      setRepMoves((prev) => {
        const next = prev.filter((m) => m.moveId !== moveId);
        onCountChange?.(next.length);
        return next;
      });
    } catch (err) {
      onNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not delete repertoire move.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleImportRepPgn = async (event: FormEvent) => {
    event.preventDefault();
    onNotice(null);
    if (recallLocked) {
      navigate(buildAppHref("/plan", search));
      return;
    }
    const cleanPgn = repPgn.trim();
    if (!cleanPgn) return;
    if (cleanPgn.length > 65536) {
      onNotice(
        "PGN exceeds the 64 KB single-import limit. Split into smaller studies.",
      );
      return;
    }
    const sig = `${repSide}:${cleanPgn}`;
    if (repImportCmdRef.current?.sig !== sig) {
      repImportCmdRef.current = { sig, key: makeCommandKey("rep-pgn") };
    }
    setBusyKey("rep-import");
    try {
      const res = await importRepertoirePgn({
        commandKey: repImportCmdRef.current.key,
        side: repSide,
        pgn: cleanPgn,
      });
      repImportCmdRef.current = null;
      setRepPgn("");
      onNotice(
        `Imported ${res.imported} new moves (${res.alreadyActive} already active).`,
      );
      setReloadTick((n) => n + 1);
    } catch (err) {
      if (
        err instanceof ApiClientError &&
        !err.retryable &&
        err.status >= 400 &&
        err.status < 500
      ) {
        repImportCmdRef.current = null;
      }
      onNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not import PGN moves.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleAcceptProposal = async (
    proposal: RepertoireProposal,
    moveUci: string,
  ) => {
    setBusyKey(`prop-${proposal.positionKey}-${moveUci}`);
    onNotice(null);
    try {
      const saved = await putRepertoireMove({
        side: proposal.side,
        rootFen: proposal.rootFen,
        moveUci,
      });
      setRepMoves((prev) => {
        const next = prev.some((m) => m.moveId === saved.moveId)
          ? prev
          : [...prev, saved];
        onCountChange?.(next.length);
        return next;
      });
      setRepProposals((prev) =>
        prev
          .map((p) =>
            p.positionKey === proposal.positionKey
              ? { ...p, moves: p.moves.filter((m) => m !== moveUci) }
              : p,
          )
          .filter((p) => p.moves.length > 0),
      );
      onNotice(`Added ${moveUci} from your games.`);
    } catch (err) {
      onNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not add that move.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleStartRecall = async () => {
    onNotice(null);
    if (recallLocked) {
      navigate(buildAppHref("/plan", search));
      return;
    }
    setBusyKey("rep-recall");
    try {
      const run = await startRepertoireRecall({
        commandKey: makeCommandKey("rep-recall"),
        mode,
        side: repSide,
      });
      saveRunStart(run);
      saveSessionQueue({
        sessionId: makeCommandKey("queue"),
        mode: run.mode,
        planId: null,
        minutes: null,
        currentIndex: 0,
        entries: [
          {
            runId: run.runId,
            positionId: run.position.positionId,
            exerciseVersionId: null,
            drill: run.drill,
            purpose: "PRACTICE",
            label: `Opening recall (${sideName})`,
            source: "personal",
            minutes: null,
          },
        ],
        startedAtMs: Date.now(),
      });
      navigate(
        buildAppHref(
          `/session/${encodeURIComponent(run.runId)}?from=drills`,
          search,
        ),
      );
    } catch (err) {
      onNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start opening recall.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const openFullEditor = (e: MouseEvent<HTMLAnchorElement>) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) {
      return;
    }
    e.preventDefault();
    navigate(repertoireHref);
  };

  if (loading) {
    return (
      <section className="co-card" role="status" aria-busy="true">
        <span className="sr-only">Loading your openings…</span>
        <div className="co-skel" aria-hidden="true">
          <i />
          <i />
          <i />
        </div>
      </section>
    );
  }

  if (error) {
    return (
      <ErrorState
        title="Could not load Openings"
        message={error}
        onRetry={() => setReloadTick((n) => n + 1)}
      />
    );
  }

  return (
    <div className="dr-openings">
      <section className="co-card dr-openings-bar">
        <div className="co-card-h dr-openings-head">
          <div className="dr-openings-meta">
            <div className="ui-seg" role="group" aria-label="Repertoire side">
              <button
                type="button"
                aria-pressed={repSide === "w"}
                onClick={() => setRepSide("w")}
              >
                White
              </button>
              <button
                type="button"
                aria-pressed={repSide === "b"}
                onClick={() => setRepSide("b")}
              >
                Black
              </button>
            </div>
            <p className="co-line">
              Save opening moves from any position, then drill recall without
              hints.
            </p>
          </div>
          <div className="co-panel-actions">
            <a
              className="b sm quiet"
              href={repertoireHref}
              onClick={openFullEditor}
            >
              Full editor
            </a>
            {recallLocked ? (
              <LinkButton size="sm" href={buildAppHref("/plan", search)}>
                Recall <ProChip />
              </LinkButton>
            ) : (
              <Button
                variant="primary"
                disabled={busyKey === "rep-recall" || repMoves.length === 0}
                onClick={() => void handleStartRecall()}
              >
                <span className="sb-i" aria-hidden="true">
                  <PlayIcon />
                </span>
                {busyKey === "rep-recall" ? "Starting…" : "Start recall"}
              </Button>
            )}
          </div>
        </div>
      </section>

      <div className="co-grid co-grid-2">
        <section className="co-card" aria-labelledby="dr-rep-add-h">
          <h2 className="co-card-t" id="dr-rep-add-h">
            Repertoire board ({sideName})
          </h2>
          <div className="dr-rep-board">
            <InteractiveBoard
              fen={repFen}
              legalBaseFen={repFen}
              mode={editorBoardMode}
              interactive
              flipped={repSide === "b"}
              selectedOrigin={repSelectedOrigin}
              trace={repTrace}
              guidedDests={repGuidedDests}
              onOriginSelect={(sq) => void handleRepSelectOrigin(sq)}
              onMoveAttempt={(attempt) => void handleRepMoveAttempt(attempt)}
              label="Repertoire move selector"
            />
          </div>
          <form className="co-imp" onSubmit={(e) => void handleSaveRepMove(e)}>
            <div className="co-fld mt-12">
              <label htmlFor="dr-rep-fen">Position (FEN)</label>
              <input
                id="dr-rep-fen"
                type="text"
                spellCheck={false}
                value={repFen}
                onChange={(e) => {
                  setRepFen(e.target.value);
                  setRepSelectedOrigin(null);
                  setRepGuidedDests([]);
                  setRepCandidateUci("");
                }}
              />
            </div>
            <div className="co-fld mt-12">
              <label htmlFor="dr-rep-uci">Move (tap the board or type)</label>
              <div className="co-connect">
                <input
                  id="dr-rep-uci"
                  type="text"
                  spellCheck={false}
                  placeholder="e.g. e2e4"
                  value={repCandidateUci}
                  onChange={(e) => setRepCandidateUci(e.target.value)}
                />
                <Button
                  type="submit"
                  size="sm"
                  disabled={busyKey === "rep-put" || !repCandidateUci.trim()}
                >
                  {busyKey === "rep-put" ? "Saving…" : "Save move"}
                </Button>
              </div>
            </div>
          </form>
        </section>

        <section className="co-card co-stack" aria-labelledby="dr-rep-moves-h">
          <div className="co-card-h">
            <h2 className="co-card-t" id="dr-rep-moves-h">
              Saved {sideName} lines ({repMoves.length})
            </h2>
            <Button
              size="sm"
              variant="quiet"
              aria-expanded={pgnOpen}
              onClick={() => setPgnOpen((v) => !v)}
            >
              {pgnOpen ? "Hide PGN import" : "Import PGN"}
            </Button>
          </div>

          {pgnOpen ? (
            <form
              className="co-fld dr-rep-pgn"
              onSubmit={(e) => void handleImportRepPgn(e)}
            >
              <label htmlFor="dr-rep-pgn">Paste PGN lines for {sideName}</label>
              <textarea
                id="dr-rep-pgn"
                rows={3}
                maxLength={65536}
                placeholder="1. e4 c5 2. Nf3 d6"
                value={repPgn}
                onChange={(e) => setRepPgn(e.target.value)}
              />
              <div>
                <Button
                  size="sm"
                  type="submit"
                  disabled={busyKey === "rep-import" || !repPgn.trim()}
                >
                  {busyKey === "rep-import" ? "Importing…" : "Import lines"}
                </Button>
              </div>
            </form>
          ) : null}

          {repMoves.length === 0 ? (
            <p className="co-line mt-12">
              No moves saved for {sideName} yet. Play a move on the board or
              import a PGN study.
            </p>
          ) : (
            <div className="mt-12">
              <Rows ruled>
                {repMoves.map((mv) => (
                  <Row
                    key={mv.moveId}
                    title={mv.moveUci}
                    sub={fromLine(mv.rootFen)}
                    trailing={
                      <Button
                        size="sm"
                        variant="quiet"
                        disabled={busyKey === `rep-del-${mv.moveId}`}
                        onClick={() => void handleDeleteRepMove(mv.moveId)}
                      >
                        Remove
                      </Button>
                    }
                  />
                ))}
              </Rows>
            </div>
          )}

          {repProposals.length > 0 ? (
            <div className="mt-16">
              <p className="co-line">From your games</p>
              <Rows ruled>
                {repProposals.map((p) => {
                  const first = p.moves[0];
                  return (
                    <Row
                      key={p.positionKey}
                      title={p.moves.join(", ")}
                      sub={fromLine(p.rootFen)}
                      trailing={
                        first ? (
                          <Button
                            size="sm"
                            disabled={
                              busyKey === `prop-${p.positionKey}-${first}`
                            }
                            onClick={() => void handleAcceptProposal(p, first)}
                          >
                            Add {first}
                          </Button>
                        ) : null
                      }
                    />
                  );
                })}
              </Rows>
            </div>
          ) : null}
        </section>
      </div>
    </div>
  );
}
