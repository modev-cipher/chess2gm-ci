import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type FormEvent,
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
import { ModeChoice, SideChoice, StartButton } from "../../components/Controls";
import { ErrorState } from "../../components/ErrorState";
import {
  InteractiveBoard,
  type BoardTraceCue,
} from "../../components/InteractiveBoard";
import { Panel, TableLayout } from "../../components/Layout";
import { List, ListRow } from "../../components/ListRow";
import { ProChip } from "../../components/PageParts";
import { Scene, closeUp } from "../../components/Scene";
import { saveRunStart, saveSessionQueue } from "../capture/localStore";
import {
  formatMoveSan,
  legalDestsFrom,
  legalMoves,
  tryMove,
} from "../../lib/domainClient";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../../lib/router";
import { START_FEN, fromLine, useMoveNames } from "./openingNames";

/** A typed move as the server needs it. Players write `Nf3`; anything unknown goes on unchanged and is refused there. */
async function moveFrom(fen: string, typed: string): Promise<string> {
  const plain = (san: string) => san.replace(/[+#!?=]/g, "").replace(/0/g, "O");
  const moves = await legalMoves(fen);
  if (moves.includes(typed)) return typed;
  const names = await Promise.all(moves.map((uci) => formatMoveSan(fen, uci)));
  return moves[names.findIndex((san) => plain(san) === plain(typed))] ?? typed;
}

function MovePicture({ fen, uci }: { fen: string; uci: string | undefined }) {
  if (!uci) return <Scene position={{ fen }} />;
  return (
    <Scene
      position={{
        fen,
        arrows: [{ from: uci.slice(0, 2), to: uci.slice(2, 4), kind: "you" }],
      }}
      {...closeUp(uci)}
    />
  );
}

export function DrillsOpeningsPanel({
  session,
  search,
  fixturePreset,
  entitlement,
  mode,
  onMode,
  editorBoardMode,
  onNotice,
  onCountChange,
}: {
  session: SessionState;
  search: string;
  fixturePreset: FixturePreset | null;
  entitlement: EntitlementView | null;
  mode: AssistanceMode;
  onMode: (mode: AssistanceMode) => void;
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
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [reloadTick, setReloadTick] = useState(0);

  const listedMoves = useMemo(
    () => [
      ...repMoves.map((m) => ({ fen: m.rootFen, uci: m.moveUci })),
      ...repProposals.flatMap((p) =>
        p.moves.map((uci) => ({ fen: p.rootFen, uci })),
      ),
    ],
    [repMoves, repProposals],
  );
  const moveName = useMoveNames(listedMoves);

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
      onNotice("Play a move on the board or type one first.");
      return;
    }
    setBusyKey("rep-put");
    try {
      const saved = await putRepertoireMove({
        side: repSide,
        rootFen: repFen.trim(),
        moveUci: await moveFrom(repFen.trim(), repCandidateUci.trim()),
      });
      setRepMoves((prev) => {
        const next = prev.some((m) => m.moveId === saved.moveId)
          ? prev
          : [...prev, saved];
        onCountChange?.(next.length);
        return next;
      });
      setRepCandidateUci("");
      const name = await formatMoveSan(saved.rootFen, saved.moveUci).catch(
        () => "The move",
      );
      onNotice(`${name} is saved to your ${sideName} openings.`);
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
      onNotice(`Added ${moveName(proposal.rootFen, moveUci)} from your games.`);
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

  if (loading) {
    return (
      <p role="status" aria-busy="true">
        <span className="sr-only">Loading your openings…</span>
      </p>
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
    <TableLayout
      board={
        <div className="tb-stage" data-phone="first">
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
      }
    >
      <Panel
        id="dr-rep-moves-h"
        title="Your openings"
        aside={<SideChoice value={repSide} onChange={setRepSide} />}
        foot={
          recallLocked ? (
            <LinkButton href={buildAppHref("/plan", search)}>
              Recall <ProChip />
            </LinkButton>
          ) : (
            <>
              <ModeChoice
                value={mode}
                onChange={onMode}
                label="Mode for recall"
              />
              <StartButton
                disabled={busyKey === "rep-recall" || repMoves.length === 0}
                onClick={() => void handleStartRecall()}
              >
                {busyKey === "rep-recall" ? "Starting…" : "Start recall"}
              </StartButton>
            </>
          )
        }
      >
        <p className="pn-note">Play a move for {sideName} to save it.</p>
        <form
          className="co-connect"
          onSubmit={(e) => void handleSaveRepMove(e)}
        >
          <input
            type="text"
            spellCheck={false}
            aria-label={`Move for ${sideName}`}
            placeholder="e.g. Nf3"
            value={repCandidateUci}
            onChange={(e) => setRepCandidateUci(e.target.value)}
          />
          <Button
            type="submit"
            disabled={busyKey === "rep-put" || !repCandidateUci.trim()}
          >
            {busyKey === "rep-put" ? "Saving…" : "Save move"}
          </Button>
        </form>

        {repMoves.length === 0 ? (
          <p className="pn-note">No moves saved for {sideName} yet.</p>
        ) : (
          <List label={`Saved ${sideName} moves`}>
            {repMoves.map((mv) => (
              <ListRow
                key={mv.moveId}
                lead={<MovePicture fen={mv.rootFen} uci={mv.moveUci} />}
                title={moveName(mv.rootFen, mv.moveUci)}
                sub={fromLine(mv.rootFen)}
                actions={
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
          </List>
        )}

        {repProposals.length > 0 ? (
          <>
            <h3 className="pn-sub">From your games</h3>
            <List>
              {repProposals.map((p) => {
                const first = p.moves[0];
                return (
                  <ListRow
                    key={p.positionKey}
                    lead={<MovePicture fen={p.rootFen} uci={first} />}
                    title={p.moves
                      .map((uci) => moveName(p.rootFen, uci))
                      .join(", ")}
                    sub={fromLine(p.rootFen)}
                    actions={
                      first ? (
                        <Button
                          size="sm"
                          disabled={
                            busyKey === `prop-${p.positionKey}-${first}`
                          }
                          onClick={() => void handleAcceptProposal(p, first)}
                        >
                          Add {moveName(p.rootFen, first)}
                        </Button>
                      ) : null
                    }
                  />
                );
              })}
            </List>
          </>
        ) : null}

        <details className="dr-setup">
          <summary>Import a PGN, or start from another position</summary>
          <form className="co-fld" onSubmit={(e) => void handleImportRepPgn(e)}>
            <label htmlFor="dr-rep-pgn">PGN lines for {sideName}</label>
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
          <div className="co-fld">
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
        </details>
      </Panel>
    </TableLayout>
  );
}
