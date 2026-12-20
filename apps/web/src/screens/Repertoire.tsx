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
  fetchEntitlement,
  fetchRepertoireMoves,
  fetchRepertoireProposals,
  importRepertoirePgn,
  makeCommandKey,
  putRepertoireMove,
  startRepertoireRecall,
} from "../api/client";
import type {
  EntitlementView,
  RepertoireMove,
  RepertoireProposal,
  SessionState,
} from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Button, LinkButton } from "../components/Button";
import { ErrorState } from "../components/ErrorState";
import { PlayIcon } from "../components/Icons";
import {
  InteractiveBoard,
  type BoardTraceCue,
} from "../components/InteractiveBoard";
import { ModeSeg, PageHead, ProChip } from "../components/PageParts";
import { Row, Rows } from "../components/Row";
import {
  loadWorkbenchPrefs,
  saveRunStart,
  saveSessionQueue,
} from "../features/capture/localStore";
import { legalDestsFrom, tryMove } from "../lib/domainClient";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";
import { useConsistency } from "../lib/useConsistency";

const START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const START_BOARD = START_FEN.split(" ")[0];

function fromLine(rootFen: string): string {
  const board = rootFen.split(" ")[0] ?? "";
  return board === START_BOARD ? "From the start position" : board;
}

export function Repertoire({
  session,
  search,
  fixturePreset,
  onSignIn,
  onSignOut,
}: {
  session: SessionState;
  search: string;
  fixturePreset: FixturePreset | null;
  onSignIn: () => void;
  onSignOut: () => Promise<void>;
}) {
  const consistency = useConsistency(session, fixturePreset);
  const [mode, setMode] = useState<AssistanceMode>(
    () => loadWorkbenchPrefs().defaultMode,
  );
  const [entitlement, setEntitlement] = useState<EntitlementView | null>(null);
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
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [reloadTick, setReloadTick] = useState(0);
  const repImportCmdRef = useRef<{ sig: string; key: string } | null>(null);
  const repSelectGenRef = useRef(0);

  // Reset editor state cleanly when switching White <-> Black so moves never save under the wrong side.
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
        const fx = await import("../dev/fixtures");
        if (signal.aborted) return;
        const data = fx.getFixtureTrainData(fixturePreset, repSide);
        setEntitlement(data.entitlement);
        setRepMoves(data.repertoireMoves);
        setRepProposals(data.repertoireProposals);
        setLoading(false);
        return;
      }
      if (session.kind === "SIGNED_OUT") {
        setLoading(false);
        return;
      }
      try {
        const [ent, moves, props] = await Promise.all([
          fetchEntitlement(signal).catch(() => null),
          fetchRepertoireMoves(repSide, signal),
          fetchRepertoireProposals(repSide, signal),
        ]);
        if (signal.aborted) return;
        setEntitlement(ent);
        setRepMoves(moves);
        setRepProposals(props.proposals);
      } catch (err) {
        if (signal.aborted) return;
        setError(
          err instanceof ApiClientError
            ? err.message
            : "Could not load your repertoire.",
        );
      } finally {
        if (!signal.aborted) setLoading(false);
      }
    },
    [session.kind, fixturePreset, repSide],
  );

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load, reloadTick]);

  const recallLocked = !entitlement || !entitlement.features.recall;
  const sideName = repSide === "w" ? "White" : "Black";
  const drillsHref = buildAppHref("/drills", search);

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
      setNotice("That move is not legal from the shown position.");
      return;
    }
    setRepCandidateUci(result.uci);
    setRepSelectedOrigin(null);
    setRepGuidedDests([]);
    setRepTrace({ from, to, key: Date.now() });
  };

  const handleSaveRepMove = async (event: FormEvent) => {
    event.preventDefault();
    setNotice(null);
    if (recallLocked) {
      navigate(buildAppHref("/plan", search));
      return;
    }
    if (!repCandidateUci.trim() || !repFen.trim()) {
      setNotice("Select a legal move on the board or enter a UCI move first.");
      return;
    }
    setBusyKey("rep-put");
    try {
      const saved = await putRepertoireMove({
        side: repSide,
        rootFen: repFen.trim(),
        moveUci: repCandidateUci.trim(),
      });
      setRepMoves((prev) =>
        prev.some((m) => m.moveId === saved.moveId) ? prev : [...prev, saved],
      );
      setRepCandidateUci("");
      setNotice(`Saved ${saved.moveUci} to your repertoire.`);
    } catch (err) {
      setNotice(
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
      setRepMoves((prev) => prev.filter((m) => m.moveId !== moveId));
    } catch (err) {
      setNotice(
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
    setNotice(null);
    if (recallLocked) {
      navigate(buildAppHref("/plan", search));
      return;
    }
    const cleanPgn = repPgn.trim();
    if (!cleanPgn) return;
    if (cleanPgn.length > 65536) {
      setNotice(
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
      setNotice(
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
      setNotice(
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
    setNotice(null);
    try {
      const saved = await putRepertoireMove({
        side: proposal.side,
        rootFen: proposal.rootFen,
        moveUci,
      });
      setRepMoves((prev) =>
        prev.some((m) => m.moveId === saved.moveId) ? prev : [...prev, saved],
      );
      setRepProposals((prev) =>
        prev
          .map((p) =>
            p.positionKey === proposal.positionKey
              ? { ...p, moves: p.moves.filter((m) => m !== moveUci) }
              : p,
          )
          .filter((p) => p.moves.length > 0),
      );
      setNotice(`Added ${moveUci} from your games.`);
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not add that move.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleStartRecall = async () => {
    setNotice(null);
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
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start opening recall.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const onBack = (e: MouseEvent<HTMLAnchorElement>) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) {
      return;
    }
    e.preventDefault();
    navigate(drillsHref);
  };

  return (
    <div className="scr sb-page co-page sb-drills">
      <AppBar
        variant="app"
        current="drills"
        session={session}
        search={search}
        consistency={consistency}
        onSignIn={onSignIn}
        onSignOut={() => void onSignOut()}
      />

      <main className="sb-main">
        <PageHead
          title="Repertoire & recall"
          sub={
            <>
              Save your opening moves, then recall them.{" "}
              <a href={drillsHref} onClick={onBack}>
                Back to Drills
              </a>
            </>
          }
          tool={
            <ModeSeg value={mode} onChange={setMode} label="Mode for recall" />
          }
        />

        {notice ? (
          <div className="co-notice" role="status">
            <p>{notice}</p>
            <Button size="sm" variant="quiet" onClick={() => setNotice(null)}>
              Dismiss
            </Button>
          </div>
        ) : null}

        {loading ? (
          <section className="co-card" role="status" aria-busy="true">
            <span className="sr-only">Loading your repertoire…</span>
            <div className="co-skel" aria-hidden="true">
              <i />
              <i />
              <i />
            </div>
          </section>
        ) : error ? (
          <ErrorState
            title="Could not load your repertoire"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : session.kind === "SIGNED_OUT" && !fixturePreset ? (
          <section className="co-card co-state">
            <p className="co-line">Sign in to keep a repertoire.</p>
            <Button size="sm" onClick={onSignIn}>
              Sign in
            </Button>
          </section>
        ) : (
          <>
            <section className="co-card">
              <div className="co-card-h">
                <div className="seg" role="group" aria-label="Repertoire side">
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
            </section>

            <div className="co-grid co-grid-2">
              <section className="co-card" aria-labelledby="rep-add-h">
                <h2 className="co-card-t" id="rep-add-h">
                  Add a move
                </h2>
                <div className="mt-12">
                  <InteractiveBoard
                    fen={repFen}
                    legalBaseFen={repFen}
                    mode="GUIDED"
                    interactive
                    flipped={repSide === "b"}
                    selectedOrigin={repSelectedOrigin}
                    trace={repTrace}
                    guidedDests={repGuidedDests}
                    onOriginSelect={(sq) => void handleRepSelectOrigin(sq)}
                    onMoveAttempt={(attempt) =>
                      void handleRepMoveAttempt(attempt)
                    }
                    label="Repertoire move selector"
                  />
                </div>
                <form
                  className="co-imp"
                  onSubmit={(e) => void handleSaveRepMove(e)}
                >
                  <div className="co-fld mt-12">
                    <label htmlFor="rep-fen">Position (FEN)</label>
                    <input
                      id="rep-fen"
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
                    <label htmlFor="rep-uci">
                      Move (tap the board or type)
                    </label>
                    <div className="co-connect">
                      <input
                        id="rep-uci"
                        type="text"
                        spellCheck={false}
                        placeholder="e.g. e2e4"
                        value={repCandidateUci}
                        onChange={(e) => setRepCandidateUci(e.target.value)}
                      />
                      <Button
                        type="submit"
                        size="sm"
                        disabled={
                          busyKey === "rep-put" || !repCandidateUci.trim()
                        }
                      >
                        {busyKey === "rep-put" ? "Saving…" : "Save move"}
                      </Button>
                    </div>
                  </div>
                </form>
              </section>

              <section className="co-card" aria-labelledby="rep-moves-h">
                <h2 className="co-card-t" id="rep-moves-h">
                  {sideName} moves ({repMoves.length})
                </h2>
                {repMoves.length === 0 ? (
                  <p className="co-line mt-12">
                    No moves saved for {sideName} yet.
                  </p>
                ) : (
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
                            Delete
                          </Button>
                        }
                      />
                    ))}
                  </Rows>
                )}

                <form
                  className="co-fld mt-16"
                  onSubmit={(e) => void handleImportRepPgn(e)}
                >
                  <label htmlFor="rep-pgn">Import lines for {sideName}</label>
                  <textarea
                    id="rep-pgn"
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
                      {busyKey === "rep-import" ? "Importing…" : "Import PGN"}
                    </Button>
                  </div>
                </form>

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
                                  onClick={() =>
                                    void handleAcceptProposal(p, first)
                                  }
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
          </>
        )}
      </main>
    </div>
  );
}
