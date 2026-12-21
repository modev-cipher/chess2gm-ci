import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
} from "react";
import {
  ApiClientError,
  analyzeGames,
  cancelImport,
  createGuest,
  fetchEntitlement,
  fetchGameBaselines,
  fetchGameMeasures,
  fetchGamesPage,
  fetchImportProgress,
  fetchPersonalPositions,
  makeCommandKey,
  startGameImport,
  startRun,
} from "../api/client";
import type {
  EntitlementView,
  GameBaselineView,
  GameMeasuresResponse,
  GamesListResponse,
  ImportProgressResponse,
  PersonalListResponse,
  SessionState,
} from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Board } from "../components/Board";
import { Button, LinkButton } from "../components/Button";
import { ErrorState } from "../components/ErrorState";
import { GameRow } from "../components/GameRow";
import { PlayIcon } from "../components/Icons";
import {
  FaceDownSlots,
  ModeSeg,
  PageHead,
  SectionTitle,
  type SlotView,
} from "../components/PageParts";
import { summarizeSyncHealth } from "../features/archive/archiveHelpers";
import {
  loadWorkbenchPrefs,
  saveRunStart,
  saveSessionQueue,
  useWorkbenchPrefs,
} from "../features/capture/localStore";
import { filterGamesList } from "../features/games/games.state";
import {
  formatPlatformLabel,
  formatTimeControlLabel,
  pluralize,
  skillLabel,
  timeControlTitle,
} from "../lib/format";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";
import { useConsistency } from "../lib/useConsistency";

const PAGE_LIMIT = 20;
const USERNAME_RE = /^[a-zA-Z0-9_-]{2,30}$/;
const EXAMPLE_FEN =
  "r2q1rk1/1b1nbppp/p2ppn2/1p6/3NP3/2N1BP2/PPPQ2PP/2KR1B1R w - - 0 14";

function isImportActiveState(state: string): boolean {
  return state === "QUEUED" || state === "RUNNING";
}

function isAnalysisActiveState(state: string): boolean {
  return (
    state === "QUEUED" || state === "RUNNING" || state === "WAITING_FOR_BUDGET"
  );
}

function pct(num: number, den: number): string {
  if (den <= 0) return "—";
  return `${Math.round((num / den) * 100)}%`;
}

function formatAnalysisStateLabel(state: string): string {
  switch (state.toUpperCase()) {
    case "NOT_QUEUED":
      return "Not analyzed";
    case "QUEUED":
      return "Waiting for the engine";
    case "WAITING_FOR_BUDGET":
      return "Waiting for analysis budget";
    case "RUNNING":
      return "Analyzing";
    case "COMPLETE":
      return "Analysis complete";
    case "FAILED":
      return "Analysis failed";
    case "CANCELLED":
      return "Analysis cancelled";
    default:
      return skillLabel(state);
  }
}

function baselineValue(b: GameBaselineView): string {
  if (b.figures?.latestRating != null) return String(b.figures.latestRating);
  switch (b.status) {
    case "READY":
      return "Ready";
    case "NOT_ENOUGH_DATA":
      return "Not enough games";
    case "PERIOD_INCOMPLETE":
      return "Period incomplete";
    case "ANALYSIS_PENDING":
      return "Analysis pending";
  }
}

function WhatAnImportGivesYou({ search }: { search: string }) {
  return (
    <section className="co-card ui-card co-stack" aria-labelledby="how-h">
      <p className="co-empty-k">Personal moments</p>
      <h2 className="co-empty-t" id="how-h">
        What an import gives you
      </h2>
      <figure className="co-example">
        <Board fen={EXAMPLE_FEN} label="Example position, White to move" />
        <figcaption>
          <b>The position before you played 14.Nd5.</b>
          <span>
            Calculate it again on a still board before any engine verdict or
            source-game reveal.
          </span>
        </figcaption>
      </figure>
      <div className="co-card-foot">
        <span className="co-line">
          No games linked yet. Curated positions and drills work immediately.
        </span>
        <div className="co-panel-actions">
          <LinkButton size="sm" href={buildAppHref("/today", search)}>
            Start a blind calculation
          </LinkButton>
          <LinkButton
            size="sm"
            variant="quiet"
            href={buildAppHref("/drills", search)}
          >
            Focus Drills
          </LinkButton>
        </div>
      </div>
    </section>
  );
}

export function Games({
  session,
  search,
  fixturePreset,
  onSessionRefresh,
  onSignIn,
  onSignOut,
}: {
  session: SessionState;
  search: string;
  fixturePreset: FixturePreset | null;
  onSessionRefresh: () => Promise<void>;
  onSignIn: () => void;
  onSignOut: () => Promise<void>;
}) {
  const prefs = useWorkbenchPrefs();
  const [platform, setPlatform] = useState<"LICHESS" | "CHESS_COM">("LICHESS");
  const [username, setUsername] = useState("");
  const [maxGames, setMaxGames] = useState<number>(20);
  const [defaultMode] = useState<AssistanceMode>(
    () => loadWorkbenchPrefs().defaultMode,
  );
  const [mode, setMode] = useState<AssistanceMode>(defaultMode);
  const consistency = useConsistency(session, fixturePreset);
  const [entitlement, setEntitlement] = useState<EntitlementView | null>(null);
  const [gamesPage, setGamesPage] = useState<GamesListResponse | null>(null);
  const [offset, setOffset] = useState(0);
  const [baselines, setBaselines] = useState<GameBaselineView[]>([]);
  const [personal, setPersonal] = useState<PersonalListResponse>({ items: [] });

  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [reloadTick, setReloadTick] = useState(0);

  const [activeImportId, setActiveImportId] = useState<string | null>(null);
  const [importProgress, setImportProgress] =
    useState<ImportProgressResponse | null>(null);
  const [busyImport, setBusyImport] = useState(false);
  const [cancellingImport, setCancellingImport] = useState(false);

  const [selectedMeasures, setSelectedMeasures] =
    useState<GameMeasuresResponse | null>(null);
  const [measuresLoadingId, setMeasuresLoadingId] = useState<string | null>(
    null,
  );
  const [analyzingId, setAnalyzingId] = useState<string | null>(null);
  const [startingPositionId, setStartingPositionId] = useState<string | null>(
    null,
  );

  const importCmdRef = useRef<{ sig: string; key: string } | null>(null);
  const measuresGenRef = useRef(0);
  const [excludeBulletAndShort, setExcludeBulletAndShort] = useState(true);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const loadData = useCallback(
    async (signal?: AbortSignal) => {
      setLoading(true);
      setError(null);
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../dev/fixtures");
        if (!mountedRef.current || signal?.aborted) return;
        const data = fx.getFixtureGamesData(fixturePreset);
        setGamesPage(data.gamesPage);
        setBaselines(data.baselines);
        setPersonal(data.personal);
        setEntitlement(data.entitlement);
        setLoading(false);
        return;
      }

      if (session.kind === "SIGNED_OUT") {
        setGamesPage(null);
        setBaselines([]);
        setPersonal({ items: [] });
        setEntitlement(null);
        setLoading(false);
        return;
      }

      try {
        const [gamesRes, baselinesRes, personalRes, entRes] = await Promise.all(
          [
            fetchGamesPage(PAGE_LIMIT, offset, signal),
            fetchGameBaselines(signal),
            fetchPersonalPositions(signal),
            fetchEntitlement(signal).catch(() => null),
          ],
        );
        if (!mountedRef.current || signal?.aborted) return;
        setGamesPage(gamesRes);
        setBaselines(baselinesRes.baselines);
        setPersonal(personalRes);
        setEntitlement(entRes);
      } catch (err) {
        if (!mountedRef.current || signal?.aborted) return;
        setError(
          err instanceof ApiClientError
            ? err.message
            : "Could not load your games right now.",
        );
      } finally {
        if (mountedRef.current) setLoading(false);
      }
    },
    [session.kind, fixturePreset, offset],
  );

  useEffect(() => {
    const controller = new AbortController();
    void loadData(controller.signal);
    return () => controller.abort();
  }, [loadData, reloadTick]);

  // Exponential backoff polling for active import jobs; stops on terminal state or unmount.
  useEffect(() => {
    if (!activeImportId || (import.meta.env.DEV && fixturePreset)) return;
    let cancelled = false;
    let delay = 800;
    let timerId: number | undefined;
    const controller = new AbortController();

    async function poll() {
      if (cancelled || !activeImportId) return;
      try {
        const status = await fetchImportProgress(
          activeImportId,
          controller.signal,
        );
        if (cancelled) return;
        setImportProgress(status);
        if (isImportActiveState(status.state)) {
          delay = Math.min(15000, Math.round(delay * 1.5));
          timerId = window.setTimeout(() => void poll(), delay);
        } else {
          setReloadTick((n) => n + 1);
        }
      } catch (err) {
        if (cancelled || controller.signal.aborted) return;
        if (err instanceof ApiClientError && err.retryable) {
          delay = Math.min(15000, Math.round(delay * 1.5));
          timerId = window.setTimeout(() => void poll(), delay);
        } else {
          setNotice(
            err instanceof ApiClientError
              ? err.message
              : "Stopped checking import status.",
          );
        }
      }
    }

    timerId = window.setTimeout(() => void poll(), delay);
    return () => {
      cancelled = true;
      controller.abort();
      if (timerId !== undefined) window.clearTimeout(timerId);
    };
  }, [activeImportId, fixturePreset]);

  // Backed-off refresh when any listed game has QUEUED/RUNNING engine analysis.
  const hasActiveAnalysis =
    gamesPage?.games.some((g) => isAnalysisActiveState(g.analysisState)) ??
    false;
  useEffect(() => {
    if (!hasActiveAnalysis || (import.meta.env.DEV && fixturePreset)) return;
    let cancelled = false;
    let delay = 1500;
    let timerId: number | undefined;
    const controller = new AbortController();

    async function pollGames() {
      if (cancelled) return;
      try {
        const page = await fetchGamesPage(
          PAGE_LIMIT,
          offset,
          controller.signal,
        );
        if (cancelled) return;
        setGamesPage(page);
        if (page.games.some((g) => isAnalysisActiveState(g.analysisState))) {
          delay = Math.min(15000, Math.round(delay * 1.5));
          timerId = window.setTimeout(() => void pollGames(), delay);
        } else {
          const [baselinesRes, personalRes] = await Promise.all([
            fetchGameBaselines(controller.signal),
            fetchPersonalPositions(controller.signal),
          ]);
          if (cancelled) return;
          setBaselines(baselinesRes.baselines);
          setPersonal(personalRes);
        }
      } catch {
        if (cancelled || controller.signal.aborted) return;
        delay = Math.min(15000, Math.round(delay * 1.5));
        timerId = window.setTimeout(() => void pollGames(), delay);
      }
    }

    timerId = window.setTimeout(() => void pollGames(), delay);
    return () => {
      cancelled = true;
      controller.abort();
      if (timerId !== undefined) window.clearTimeout(timerId);
    };
  }, [hasActiveAnalysis, offset, fixturePreset]);

  const maxAllowedImport = entitlement?.features.maxImportGames ?? null;
  const maxGameChoices = [10, 20, 50].filter(
    (n) => maxAllowedImport === null || n <= maxAllowedImport,
  );
  const effectiveMaxGames =
    maxAllowedImport !== null && maxGames > maxAllowedImport
      ? maxAllowedImport
      : maxGames;

  const trimmedUsername = username.trim();
  const usernameInvalid =
    trimmedUsername.length > 0 && !USERNAME_RE.test(trimmedUsername);

  const handleImportSubmit = async (event: FormEvent) => {
    event.preventDefault();
    setNotice(null);
    if (!USERNAME_RE.test(trimmedUsername)) {
      setNotice(
        "Usernames must be 2–30 characters using letters, numbers, hyphens or underscores.",
      );
      return;
    }

    if (import.meta.env.DEV && fixturePreset) {
      setActiveImportId("fx-import-1");
      setImportProgress({
        state: "COMPLETE",
        counts: {
          fetched: 6,
          stored: 6,
          duplicates: 0,
          unsupported: 0,
          refused: 0,
        },
        errorCode: null,
      });
      return;
    }

    setBusyImport(true);
    try {
      if (session.kind === "SIGNED_OUT") {
        await createGuest();
        await onSessionRefresh();
      }
      const sig = `${platform}:${trimmedUsername}:${effectiveMaxGames}`;
      if (importCmdRef.current?.sig !== sig) {
        importCmdRef.current = {
          sig,
          key: makeCommandKey("import"),
        };
      }
      const started = await startGameImport(
        platform,
        trimmedUsername,
        importCmdRef.current.key,
        effectiveMaxGames,
      );
      importCmdRef.current = null;
      setActiveImportId(started.importId);
      setImportProgress({
        state: started.state,
        counts: {
          fetched: 0,
          stored: 0,
          duplicates: 0,
          unsupported: 0,
          refused: 0,
        },
        errorCode: null,
      });
      setOffset(0);
    } catch (err) {
      if (
        err instanceof ApiClientError &&
        !err.retryable &&
        err.status >= 400 &&
        err.status < 500
      ) {
        importCmdRef.current = null;
      }
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start the game import right now.",
      );
    } finally {
      setBusyImport(false);
    }
  };

  const handleCancelImport = async () => {
    if (!activeImportId) return;
    setCancellingImport(true);
    setNotice(null);
    try {
      const res = await cancelImport(activeImportId);
      setImportProgress((prev) =>
        prev
          ? { ...prev, state: res.state }
          : {
              state: res.state,
              counts: {
                fetched: 0,
                stored: 0,
                duplicates: 0,
                unsupported: 0,
                refused: 0,
              },
              errorCode: null,
            },
      );
      setReloadTick((n) => n + 1);
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not cancel the import right now.",
      );
    } finally {
      setCancellingImport(false);
    }
  };

  const handleAnalyze = async (sourceGameIds: string[]) => {
    if (sourceGameIds.length === 0) return;
    setNotice(null);
    setAnalyzingId(sourceGameIds[0] ?? null);
    try {
      const res = await analyzeGames(sourceGameIds);
      setNotice(
        `Queued ${pluralize(res.jobs.length, "game", "games")} for engine analysis.`,
      );
      setReloadTick((n) => n + 1);
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not queue game analysis right now.",
      );
    } finally {
      setAnalyzingId(null);
    }
  };

  const handleInspectMeasures = async (gameId: string) => {
    if (selectedMeasures?.sourceGameId === gameId) {
      measuresGenRef.current += 1;
      setSelectedMeasures(null);
      setMeasuresLoadingId(null);
      return;
    }
    const gen = ++measuresGenRef.current;
    setNotice(null);
    setMeasuresLoadingId(gameId);
    if (import.meta.env.DEV && fixturePreset) {
      const fx = await import("../dev/fixtures");
      if (measuresGenRef.current === gen) {
        setSelectedMeasures(fx.getFixtureGameMeasures(gameId));
        setMeasuresLoadingId(null);
      }
      return;
    }
    try {
      const res = await fetchGameMeasures(gameId);
      if (measuresGenRef.current === gen) {
        setSelectedMeasures(res);
      }
    } catch (err) {
      if (measuresGenRef.current === gen) {
        setNotice(
          err instanceof ApiClientError
            ? err.message
            : "Could not load measures for that game.",
        );
      }
    } finally {
      if (measuresGenRef.current === gen) {
        setMeasuresLoadingId(null);
      }
    }
  };

  const handleStartMoment = async (
    item: PersonalListResponse["items"][number],
  ) => {
    setNotice(null);
    setStartingPositionId(item.positionId);
    try {
      const run = await startRun({
        commandKey: makeCommandKey("personal"),
        positionId: item.positionId,
        exerciseVersionId: item.exerciseVersionId,
        mode,
        drill: "MIXED",
        linkedRunId: null,
        purpose: item.attempted ? "REVIEW" : "PRACTICE",
      });
      saveRunStart(run);
      saveSessionQueue({
        sessionId: makeCommandKey("queue"),
        mode,
        planId: null,
        minutes: null,
        currentIndex: 0,
        entries: [
          {
            runId: run.runId,
            positionId: item.positionId,
            exerciseVersionId: item.exerciseVersionId,
            drill: run.drill,
            purpose: item.attempted ? "REVIEW" : "PRACTICE",
            label: "Position from your games",
            source: "personal",
            minutes: null,
          },
        ],
        startedAtMs: Date.now(),
      });
      navigate(
        buildAppHref(`/session/${encodeURIComponent(run.runId)}`, search),
      );
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not open this position right now.",
      );
    } finally {
      setStartingPositionId(null);
    }
  };

  const activeImportRunning =
    importProgress !== null && isImportActiveState(importProgress.state);
  const games = gamesPage?.games ?? [];
  const visibleGames = filterGamesList(games, {
    excludeBulletAndAborts: excludeBulletAndShort,
  });
  const hiddenGamesCount = games.length - visibleGames.length;
  const unqueuedGameIds = visibleGames
    .filter((g) => g.analysisState === "NOT_QUEUED")
    .map((g) => g.sourceGameId);
  const isSignedOut = session.kind === "SIGNED_OUT" && !fixturePreset;

  const handleForceResync = async (
    targetPlatform: "LICHESS" | "CHESS_COM",
    handle: string,
  ) => {
    if (busyImport || activeImportRunning) return;
    if (fixturePreset) {
      setNotice(
        `Sync is up to date for ${formatPlatformLabel(targetPlatform)} · ${handle}.`,
      );
      return;
    }
    setNotice(null);
    setBusyImport(true);
    try {
      if (session.kind === "SIGNED_OUT") {
        await createGuest();
        await onSessionRefresh();
      }
      const started = await startGameImport(
        targetPlatform,
        handle,
        makeCommandKey("resync"),
        effectiveMaxGames,
      );
      setActiveImportId(started.importId);
      setImportProgress({
        state: started.state,
        counts: {
          fetched: 0,
          stored: 0,
          duplicates: 0,
          unsupported: 0,
          refused: 0,
        },
        errorCode: null,
      });
      setOffset(0);
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not resync games right now.",
      );
    } finally {
      setBusyImport(false);
    }
  };

  const importPct =
    importProgress && effectiveMaxGames > 0
      ? Math.min(
          100,
          Math.round((importProgress.counts.fetched / effectiveMaxGames) * 100),
        )
      : 0;

  const importFailed = importProgress?.state === "FAILED";
  const showEmptyScoresheet =
    !importFailed && !loading && !error && games.length === 0 && offset === 0;

  const platformLabel = formatPlatformLabel(platform);
  const isSourceUnavailable =
    importProgress?.errorCode === "IMPORT_SOURCE_UNAVAILABLE" ||
    importProgress?.errorCode === "IMPORT_SOURCE_TIMEOUT";

  const preImport =
    isSignedOut ||
    (games.length === 0 && offset === 0 && !importProgress && !loading);
  const [importOpen, setImportOpen] = useState(false);
  const showImportForm = preImport || importOpen || importProgress !== null;
  const nextItem =
    personal.items.find((i) => !i.attempted) ?? personal.items[0] ?? null;
  const nextPos = nextItem ? personal.items.indexOf(nextItem) : 0;
  const newCount = personal.items.filter((i) => !i.attempted).length;
  const reviewCount = personal.items.length - newCount;
  const slots: SlotView[] = personal.items.map((item, i) => ({
    kind: item.attempted ? "Review" : "New",
    finished: false,
    busy: startingPositionId === item.positionId,
    onOpen:
      item.attempted || i === nextPos
        ? () => void handleStartMoment(item)
        : undefined,
  }));

  const importStatus = importProgress ? (
    <div className="co-panel" role="status" aria-live="polite">
      {isImportActiveState(importProgress.state) ? (
        <>
          <div className="co-card-h">
            <b>
              Reading games… {importProgress.counts.fetched} of up to{" "}
              {effectiveMaxGames}
            </b>
            <Button
              size="sm"
              disabled={cancellingImport}
              onClick={() => void handleCancelImport()}
            >
              {cancellingImport ? "Cancelling…" : "Cancel import"}
            </Button>
          </div>
          <progress
            className="co-progress-bar"
            value={importPct}
            max={100}
            aria-label="Import progress"
          />
        </>
      ) : importProgress.state === "COMPLETE" ? (
        <p className="co-line">
          <b>
            {pluralize(importProgress.counts.stored, "game", "games")} imported
          </b>
          {importProgress.counts.duplicates > 0
            ? ` · ${importProgress.counts.duplicates} already here`
            : ""}
          {importProgress.counts.unsupported > 0
            ? ` · ${importProgress.counts.unsupported} not supported`
            : ""}
          {importProgress.counts.refused > 0
            ? ` · ${importProgress.counts.refused} refused`
            : ""}
        </p>
      ) : importProgress.state === "CANCELLED" ? (
        <p className="co-line">
          Import stopped.{" "}
          {pluralize(importProgress.counts.stored, "game", "games")} kept.
        </p>
      ) : (
        <p className="co-line" role="alert">
          {isSourceUnavailable
            ? `${platformLabel} isn't responding. ${pluralize(importProgress.counts.stored, "game", "games")} ${importProgress.counts.stored === 1 ? "is" : "are"} saved. Try again later.`
            : `The import stopped. ${pluralize(importProgress.counts.stored, "game", "games")} ${importProgress.counts.stored === 1 ? "is" : "are"} saved.`}
        </p>
      )}
    </div>
  ) : null;

  const importForm = (
    <>
      <form onSubmit={(e) => void handleImportSubmit(e)}>
        <div className="seg co-seg fill" role="group" aria-label="Platform">
          <button
            type="button"
            aria-pressed={platform === "LICHESS"}
            disabled={busyImport || activeImportRunning}
            onClick={() => setPlatform("LICHESS")}
          >
            Lichess
          </button>
          <button
            type="button"
            aria-pressed={platform === "CHESS_COM"}
            disabled={busyImport || activeImportRunning}
            onClick={() => setPlatform("CHESS_COM")}
          >
            Chess.com
          </button>
        </div>
        <div className="co-fld">
          <label htmlFor="games-username">Username on {platformLabel}</label>
          <input
            id="games-username"
            type="text"
            autoComplete="off"
            spellCheck={false}
            placeholder="e.g. player_handle"
            value={username}
            aria-invalid={usernameInvalid}
            aria-describedby={
              usernameInvalid ? "games-username-err" : undefined
            }
            onChange={(e) => setUsername(e.target.value)}
            disabled={busyImport || activeImportRunning}
          />
          {usernameInvalid ? (
            <span id="games-username-err" className="err">
              2–30 letters, numbers, - or _.
            </span>
          ) : null}
        </div>
        <div className="co-fld">
          <label htmlFor="games-max">Recent games</label>
          <select
            id="games-max"
            value={effectiveMaxGames}
            onChange={(e) => setMaxGames(Number(e.target.value))}
            disabled={busyImport || activeImportRunning}
          >
            {(maxGameChoices.length > 0
              ? maxGameChoices
              : [maxAllowedImport ?? 20]
            ).map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </div>
        <Button
          variant="primary"
          type="submit"
          className="co-block"
          disabled={
            busyImport ||
            activeImportRunning ||
            !USERNAME_RE.test(trimmedUsername)
          }
        >
          {busyImport
            ? "Starting import…"
            : activeImportRunning
              ? "Import in progress…"
              : "Import games"}
        </Button>
      </form>
      {importStatus}
      {entitlement ? (
        <p className="co-note">
          {entitlement.features.dailyImportsUsed} of{" "}
          {entitlement.features.dailyImportsLimit} imports used today
        </p>
      ) : null}
      <p className="co-note">
        Public games only. We never ask for your password.
      </p>
    </>
  );

  return (
    <div className="scr sb-page co-page sb-games">
      <AppBar
        variant="app"
        current="games"
        session={session}
        search={search}
        consistency={consistency}
        onSignIn={onSignIn}
        onSignOut={() => void onSignOut()}
      />

      <main className="sb-main">
        <PageHead
          title="Games"
          sub="Decisions from your own games, calculated again."
        />

        {notice ? (
          <div className="co-notice" role="status">
            <p>{notice}</p>
            <Button size="sm" variant="quiet" onClick={() => setNotice(null)}>
              Dismiss
            </Button>
          </div>
        ) : null}

        {loading && !gamesPage ? (
          <section className="co-card" role="status" aria-busy="true">
            <span className="sr-only">Loading games…</span>
            <div className="co-skel" aria-hidden="true">
              <i />
              <i />
              <i />
            </div>
          </section>
        ) : error ? (
          <ErrorState
            title="Could not load Games"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : preImport ? (
          <>
            <div className="co-grid co-grid-21 m-0">
              <WhatAnImportGivesYou search={search} />
              <section
                className="co-card ui-card co-imp co-imp-first"
                aria-labelledby="imp-h"
              >
                <h2 className="co-card-t" id="imp-h">
                  Import recent games
                </h2>
                {importForm}
              </section>
            </div>
            {isSignedOut ? (
              <p className="co-card-foot">
                <span>Sign in to keep your games on every device.</span>
                <Button size="sm" onClick={onSignIn}>
                  Sign in
                </Button>
              </p>
            ) : null}
          </>
        ) : (
          <>
            {(() => {
              const primaryBaseline =
                baselines.find(
                  (b) => b.platform === "LICHESS" || b.platform === "CHESS_COM",
                ) ?? null;
              const primaryAccount = primaryBaseline
                ? {
                    platform: primaryBaseline.platform as
                      "LICHESS" | "CHESS_COM",
                    handle: primaryBaseline.handle,
                  }
                : null;
              const analyzingCount = games.filter((g) =>
                isAnalysisActiveState(g.analysisState),
              ).length;
              const syncHealth = summarizeSyncHealth({
                importState: importProgress?.state ?? null,
                importFetched: importProgress?.counts.fetched ?? 0,
                importMax: effectiveMaxGames,
                analyzingCount,
                latestGamePlayedAt: games[0]?.playedAt ?? null,
                dailyImportsUsed:
                  entitlement?.features.dailyImportsUsed ?? null,
                dailyImportsLimit:
                  entitlement?.features.dailyImportsLimit ?? null,
                primaryAccount,
              });
              return (
                <section
                  className="co-card ui-card co-sync-bar"
                  aria-label="Sync health"
                  data-testid="games-sync-health"
                >
                  <div className="co-sync-main">
                    <div className="co-sync-status">
                      <span
                        className="co-sync-dot"
                        data-tone={syncHealth.tone}
                        aria-hidden="true"
                      />
                      <strong>{syncHealth.statusLabel}</strong>
                      {primaryAccount ? (
                        <span className="co-sync-handle">
                          {formatPlatformLabel(primaryAccount.platform)} ·{" "}
                          {primaryAccount.handle}
                        </span>
                      ) : null}
                    </div>
                    <p className="co-sync-meta">{syncHealth.lastSyncedLabel}</p>
                  </div>
                  <div className="co-sync-actions">
                    {syncHealth.budgetLabel ? (
                      <span className="co-sync-budget">
                        {syncHealth.budgetLabel}
                      </span>
                    ) : null}
                    {primaryAccount ? (
                      <Button
                        size="sm"
                        data-testid="games-force-resync"
                        disabled={
                          busyImport ||
                          activeImportRunning ||
                          !syncHealth.canResync
                        }
                        onClick={() =>
                          void handleForceResync(
                            primaryAccount.platform,
                            primaryAccount.handle,
                          )
                        }
                      >
                        {busyImport || activeImportRunning
                          ? "Syncing…"
                          : "Force resync"}
                      </Button>
                    ) : (
                      <Button
                        size="sm"
                        aria-expanded={importOpen}
                        onClick={() => setImportOpen(true)}
                      >
                        Import games
                      </Button>
                    )}
                  </div>
                </section>
              );
            })()}

            <div className="co-grid co-grid-21">
              <section aria-labelledby="pos-h">
                <SectionTitle
                  id="pos-h"
                  title="Positions from your games"
                  aside={
                    personal.items.length > 0 ? (
                      <ModeSeg
                        value={mode}
                        onChange={setMode}
                        label="Mode for positions from your games"
                      />
                    ) : null
                  }
                />
                <div className="co-card co-gpos">
                  {personal.items.length > 0 ? (
                    <>
                      <p className="co-line">
                        {pluralize(
                          personal.items.length,
                          "position",
                          "positions",
                        )}
                        {newCount > 0 && reviewCount > 0
                          ? ` · ${newCount} new, ${pluralize(reviewCount, "review", "reviews")}`
                          : reviewCount > 0
                            ? ` · ${pluralize(reviewCount, "review", "reviews")}`
                            : ""}
                      </p>
                      <FaceDownSlots
                        slots={slots}
                        nextIndex={nextPos}
                        label={`${pluralize(personal.items.length, "position", "positions")} from your games, hidden until you finish each`}
                      />
                      <div className="co-card-foot">
                        <span className="co-line">
                          Which game each comes from stays hidden until you
                          finish it.
                        </span>
                        {nextItem ? (
                          <Button
                            variant="primary"
                            disabled={startingPositionId !== null}
                            onClick={() => void handleStartMoment(nextItem)}
                          >
                            <span className="sb-i" aria-hidden="true">
                              <PlayIcon />
                            </span>
                            {startingPositionId === nextItem.positionId
                              ? "Opening…"
                              : nextItem.attempted
                                ? "Review next"
                                : "Calculate next"}
                          </Button>
                        ) : null}
                      </div>
                    </>
                  ) : (
                    <p className="co-line">
                      Positions appear here once a game is analyzed.
                    </p>
                  )}
                </div>
              </section>

              <section aria-labelledby="src-h">
                <SectionTitle id="src-h" title="Your accounts" />
                <div className="co-card co-imp">
                  {baselines.length > 0 ? (
                    <ul className="co-list m-0">
                      {baselines.map((b) => (
                        <li
                          key={`${b.platform}-${b.timeControlClass}-${b.handle}`}
                        >
                          <span>
                            {timeControlTitle(b.timeControlClass)} rating ·{" "}
                            {formatPlatformLabel(b.platform)} {b.handle}
                            {b.recomputingConfigVersion ? " · recomputing" : ""}
                          </span>
                          <span className="co-panel-actions">
                            <b>
                              {prefs.hideRatings ? "Hidden" : baselineValue(b)}
                            </b>
                            {(b.platform === "LICHESS" ||
                              b.platform === "CHESS_COM") &&
                            !fixturePreset ? (
                              <Button
                                size="sm"
                                variant="quiet"
                                disabled={busyImport || activeImportRunning}
                                onClick={() =>
                                  void handleForceResync(
                                    b.platform as "LICHESS" | "CHESS_COM",
                                    b.handle,
                                  )
                                }
                              >
                                Resync
                              </Button>
                            ) : null}
                          </span>
                        </li>
                      ))}
                    </ul>
                  ) : (
                    <p className="co-line">
                      Ratings appear once enough games are imported.
                    </p>
                  )}
                  {showImportForm ? (
                    <div className="mt-16">{importForm}</div>
                  ) : (
                    <div className="co-card-foot">
                      {entitlement ? (
                        <span>
                          {entitlement.features.dailyImportsUsed} of{" "}
                          {entitlement.features.dailyImportsLimit} imports today
                        </span>
                      ) : (
                        <span />
                      )}
                      <Button
                        size="sm"
                        aria-expanded={importOpen}
                        onClick={() => setImportOpen(true)}
                      >
                        Import games
                      </Button>
                    </div>
                  )}
                </div>
              </section>
            </div>

            {games.length > 0 || offset > 0 ? (
              <section className="co-sec" aria-labelledby="games-h">
                <SectionTitle
                  id="games-h"
                  title="Your games"
                  aside={
                    <div className="co-panel-actions">
                      <Button
                        size="sm"
                        className="co-filter-btn"
                        aria-pressed={excludeBulletAndShort}
                        onClick={() => setExcludeBulletAndShort((v) => !v)}
                      >
                        {excludeBulletAndShort
                          ? hiddenGamesCount > 0
                            ? `Bullet & <10 moves hidden (${hiddenGamesCount})`
                            : "Hiding bullet & <10 moves"
                          : "Showing all games"}
                      </Button>
                      {unqueuedGameIds.length > 1 ? (
                        <Button
                          size="sm"
                          disabled={analyzingId !== null}
                          onClick={() => void handleAnalyze(unqueuedGameIds)}
                        >
                          Analyze {unqueuedGameIds.length} games
                        </Button>
                      ) : null}
                    </div>
                  }
                />
                <div className="co-card co-rows">
                  {visibleGames.length === 0 && hiddenGamesCount > 0 ? (
                    <div className="co-panel">
                      <p className="co-line">
                        All {pluralize(hiddenGamesCount, "game", "games")} on
                        this page are bullet or short aborts (&lt;10 moves).
                      </p>
                      <Button
                        size="sm"
                        variant="quiet"
                        onClick={() => setExcludeBulletAndShort(false)}
                      >
                        Show all games
                      </Button>
                    </div>
                  ) : null}
                  <ul className="co-glist">
                    {visibleGames.map((g) => {
                      const measuresOpen =
                        selectedMeasures?.sourceGameId === g.sourceGameId;
                      const phases = selectedMeasures?.measures
                        ? ([
                            [
                              "Opening",
                              selectedMeasures.measures.moveQualityByPhase
                                .opening,
                            ],
                            [
                              "Middlegame",
                              selectedMeasures.measures.moveQualityByPhase
                                .middlegame,
                            ],
                            [
                              "Endgame",
                              selectedMeasures.measures.moveQualityByPhase
                                .endgame,
                            ],
                          ] as const)
                        : [];
                      const action =
                        g.analysisState === "NOT_QUEUED" ? (
                          <Button
                            size="sm"
                            disabled={analyzingId !== null}
                            onClick={() => void handleAnalyze([g.sourceGameId])}
                          >
                            {analyzingId === g.sourceGameId
                              ? "Queuing…"
                              : "Analyze"}
                          </Button>
                        ) : g.analysisState === "RUNNING" ? (
                          <span>
                            Analyzing · move{" "}
                            {Math.max(1, Math.ceil(g.pliesDone / 2))}
                            {typeof g.totalPlies === "number" &&
                            g.totalPlies > 0
                              ? ` of ${Math.max(1, Math.ceil(g.totalPlies / 2))}`
                              : ""}
                          </span>
                        ) : g.analysisState === "COMPLETE" &&
                          g.measuresReady ? (
                          <Button
                            size="sm"
                            aria-expanded={measuresOpen}
                            disabled={measuresLoadingId === g.sourceGameId}
                            onClick={() =>
                              void handleInspectMeasures(g.sourceGameId)
                            }
                          >
                            {measuresOpen ? "Hide measures" : "Measures"}
                          </Button>
                        ) : (
                          <span>
                            {formatAnalysisStateLabel(g.analysisState)}
                          </span>
                        );
                      return (
                        <GameRow key={g.sourceGameId} game={g} action={action}>
                          {measuresOpen && selectedMeasures ? (
                            <div className="co-meas" aria-live="polite">
                              {selectedMeasures.withheldDueToUnresolvedExercise ? (
                                <p className="co-line">
                                  Held back until you finish the position from
                                  this game, so engine numbers can&apos;t spoil
                                  your calculation.
                                </p>
                              ) : selectedMeasures.measures ? (
                                <>
                                  <p className="co-line">
                                    Moves that matched book or engine ·{" "}
                                    {formatPlatformLabel(
                                      selectedMeasures.platform,
                                    )}{" "}
                                    {formatTimeControlLabel(
                                      selectedMeasures.timeControlClass,
                                    )}
                                  </p>
                                  <div className="co-meas-grid">
                                    {phases.map(([label, phase]) => (
                                      <div key={label}>
                                        <span>{label}</span>
                                        <b>
                                          {pct(phase.exact, phase.moves)}{" "}
                                          <small>
                                            {pluralize(
                                              phase.moves,
                                              "move",
                                              "moves",
                                            )}
                                          </small>
                                        </b>
                                      </div>
                                    ))}
                                    {selectedMeasures.measures.conversion ? (
                                      <div>
                                        <span>Conversion</span>
                                        <b>
                                          {selectedMeasures.measures.conversion
                                            .heldWin
                                            ? "Held the win"
                                            : "Let it slip"}
                                        </b>
                                      </div>
                                    ) : null}
                                    {selectedMeasures.measures.timeUse ? (
                                      <div>
                                        <span>Low-clock errors</span>
                                        <b>
                                          {
                                            selectedMeasures.measures.timeUse
                                              .lowClockErrors
                                          }
                                        </b>
                                      </div>
                                    ) : null}
                                  </div>
                                </>
                              ) : (
                                <p className="co-line">
                                  Measures aren&apos;t ready yet.
                                </p>
                              )}
                            </div>
                          ) : null}
                        </GameRow>
                      );
                    })}
                  </ul>
                </div>

                {offset > 0 || games.length >= PAGE_LIMIT ? (
                  <div className="co-pager">
                    <span>
                      {games.length > 0
                        ? `Games ${offset + 1}–${offset + games.length}`
                        : "No more games"}
                    </span>
                    <div className="co-panel-actions">
                      <Button
                        size="sm"
                        variant="quiet"
                        disabled={offset === 0}
                        onClick={() => {
                          setSelectedMeasures(null);
                          setOffset((o) => Math.max(0, o - PAGE_LIMIT));
                        }}
                      >
                        Previous
                      </Button>
                      <Button
                        size="sm"
                        variant="quiet"
                        disabled={games.length < PAGE_LIMIT}
                        onClick={() => {
                          setSelectedMeasures(null);
                          setOffset((o) => o + PAGE_LIMIT);
                        }}
                      >
                        Next
                      </Button>
                    </div>
                  </div>
                ) : null}
              </section>
            ) : null}
          </>
        )}
      </main>
    </div>
  );
}
