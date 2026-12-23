import { useCallback, useEffect, useRef, useState } from "react";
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
import { Button, LinkButton } from "../components/Button";
import {
  ImportField,
  ModeChoice,
  PLATFORM_OPTIONS,
  StartButton,
  Switch,
} from "../components/Controls";
import { HANDLE_RE } from "../lib/playerHandle";
import { ErrorState } from "../components/ErrorState";
import { GameRow } from "../components/GameRow";
import { PlayIcon } from "../components/Icons";
import { Panel, SheetLayout, TableLayout } from "../components/Layout";
import { List, ListRow } from "../components/ListRow";
import { PageHead, PositionList, type SlotView } from "../components/PageParts";
import { TableBoard } from "../components/TableBoard";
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
} from "../lib/format";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";
import { useConsistency } from "../lib/useConsistency";

const PAGE_LIMIT = 20;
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

  const handleImportSubmit = async () => {
    setNotice(null);
    if (!HANDLE_RE.test(trimmedUsername)) {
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
        `Sync is up to date for ${formatPlatformLabel(targetPlatform)} ${handle}.`,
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
            ? `, ${importProgress.counts.duplicates} already here`
            : ""}
          {importProgress.counts.unsupported > 0
            ? `, ${importProgress.counts.unsupported} not supported`
            : ""}
          {importProgress.counts.refused > 0
            ? `, ${importProgress.counts.refused} refused`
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
    <ImportField
      platform={platform}
      onPlatform={setPlatform}
      handle={username}
      onHandle={setUsername}
      inputId="games-username"
      busy={busyImport}
      locked={activeImportRunning}
      onSubmit={() => void handleImportSubmit()}
    >
      <p className="gm-limit">
        <label htmlFor="games-max">Your last</label>{" "}
        <span className="c-select">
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
        </span>{" "}
        public games. No password.
      </p>
      {importStatus}
    </ImportField>
  );

  const primaryBaseline =
    baselines.find(
      (b) => b.platform === "LICHESS" || b.platform === "CHESS_COM",
    ) ?? null;
  const primaryAccount = primaryBaseline
    ? {
        platform: primaryBaseline.platform as "LICHESS" | "CHESS_COM",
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
    dailyImportsUsed: entitlement?.features.dailyImportsUsed ?? null,
    dailyImportsLimit: entitlement?.features.dailyImportsLimit ?? null,
    primaryAccount,
  });

  const positionsPanel = (
    <Panel
      id="pos-h"
      title={
        personal.items.length > 0
          ? `${pluralize(personal.items.length, "position", "positions")} to calculate`
          : analyzingCount > 0
            ? "Looking for your moments"
            : "No positions yet"
      }
      foot={
        nextItem ? (
          <>
            <ModeChoice
              value={mode}
              onChange={setMode}
              label="Mode for positions from your games"
            />
            <StartButton
              disabled={startingPositionId !== null}
              onClick={() => void handleStartMoment(nextItem)}
            >
              {startingPositionId === nextItem.positionId
                ? "Opening…"
                : nextItem.attempted
                  ? "Review next"
                  : "Calculate next"}
            </StartButton>
          </>
        ) : null
      }
    >
      {nextItem ? (
        <PositionList
          slots={slots}
          nextIndex={nextPos}
          label={`${pluralize(personal.items.length, "position", "positions")} from your games, hidden until you finish each`}
        />
      ) : (
        <p className="pn-note">They appear here once a game is analyzed.</p>
      )}
    </Panel>
  );

  const accountsPanel = (
    <Panel
      id="src-h"
      title="Your accounts"
      aside={
        showImportForm ? null : (
          <Button
            size="sm"
            variant="quiet"
            aria-expanded={importOpen}
            onClick={() => setImportOpen(true)}
          >
            Add
          </Button>
        )
      }
    >
      {baselines.length > 0 ? (
        <List>
          {baselines.map((b) => (
            <ListRow
              key={`${b.platform}-${b.timeControlClass}-${b.handle}`}
              lead={
                <span className="tile">
                  {PLATFORM_OPTIONS.find((o) => o.value === b.platform)?.icon}
                </span>
              }
              title={`${formatPlatformLabel(b.platform)}, ${formatTimeControlLabel(b.timeControlClass)}`}
              sub={`${b.handle}${b.recomputingConfigVersion ? ", updating" : ""}`}
              value={
                <span className="gm-rating">
                  {prefs.hideRatings ? "Hidden" : baselineValue(b)}
                </span>
              }
            />
          ))}
        </List>
      ) : null}
      {showImportForm ? <div className="gm-add">{importForm}</div> : null}
      <p
        className="gm-sync"
        aria-label="Sync health"
        role="group"
        data-testid="games-sync-health"
      >
        <span
          className="co-sync-dot"
          data-tone={syncHealth.tone}
          aria-hidden="true"
        />
        <span>
          <b>{syncHealth.statusLabel}</b>
          <small>
            {syncHealth.canResync || !syncHealth.budgetLabel
              ? syncHealth.lastSyncedLabel
              : syncHealth.budgetLabel}
          </small>
        </span>
      </p>
    </Panel>
  );

  const paged = offset > 0 || games.length >= PAGE_LIMIT;
  const gamesPanel = (
    <Panel
      id="games-h"
      title="Your games"
      aside={
        <label className="gm-filter">
          <span>
            Hide bullet and short
            {excludeBulletAndShort && hiddenGamesCount > 0
              ? ` (${hiddenGamesCount})`
              : ""}
          </span>
          <Switch
            checked={excludeBulletAndShort}
            onChange={setExcludeBulletAndShort}
            label="Hide bullet and very short games"
          />
        </label>
      }
      foot={
        paged || unqueuedGameIds.length > 1 ? (
          <div className="gm-foot">
            {unqueuedGameIds.length > 1 ? (
              <>
                <span>{unqueuedGameIds.length} games not analyzed yet</span>
                <Button
                  size="sm"
                  disabled={analyzingId !== null}
                  onClick={() => void handleAnalyze(unqueuedGameIds)}
                >
                  Analyze {unqueuedGameIds.length} games
                </Button>
              </>
            ) : null}
            {paged ? (
              <>
                <span>
                  {games.length > 0
                    ? `Games ${offset + 1}–${offset + games.length}`
                    : "No more games"}
                </span>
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
              </>
            ) : null}
          </div>
        ) : null
      }
    >
      {visibleGames.length === 0 && hiddenGamesCount > 0 ? (
        <div className="co-state">
          <p className="pn-note">
            All {pluralize(hiddenGamesCount, "game", "games")} on this page are
            bullet or under 10 moves.
          </p>
          <Button size="sm" onClick={() => setExcludeBulletAndShort(false)}>
            Show all games
          </Button>
        </div>
      ) : null}
      <List testId="games-list">
        {visibleGames.map((g) => {
          const measuresOpen =
            selectedMeasures?.sourceGameId === g.sourceGameId;
          const phases = selectedMeasures?.measures
            ? ([
                [
                  "Opening",
                  selectedMeasures.measures.moveQualityByPhase.opening,
                ],
                [
                  "Middlegame",
                  selectedMeasures.measures.moveQualityByPhase.middlegame,
                ],
                [
                  "Endgame",
                  selectedMeasures.measures.moveQualityByPhase.endgame,
                ],
              ] as const)
            : [];
          const readable = g.analysisState === "COMPLETE" && g.measuresReady;
          return (
            <GameRow
              key={g.sourceGameId}
              game={g}
              note={
                readable || g.analysisState === "NOT_QUEUED"
                  ? undefined
                  : g.analysisState === "RUNNING"
                    ? `analyzing move ${Math.max(1, Math.ceil(g.pliesDone / 2))}${
                        typeof g.totalPlies === "number" && g.totalPlies > 0
                          ? ` of ${Math.max(1, Math.ceil(g.totalPlies / 2))}`
                          : ""
                      }`
                    : formatAnalysisStateLabel(g.analysisState).toLowerCase()
              }
              expanded={readable ? measuresOpen : undefined}
              disabled={measuresLoadingId === g.sourceGameId}
              onPress={
                readable
                  ? () => void handleInspectMeasures(g.sourceGameId)
                  : undefined
              }
              actions={
                g.analysisState === "NOT_QUEUED" ? (
                  <Button
                    size="sm"
                    disabled={analyzingId !== null}
                    onClick={() => void handleAnalyze([g.sourceGameId])}
                  >
                    {analyzingId === g.sourceGameId ? "Queuing…" : "Analyze"}
                  </Button>
                ) : null
              }
            >
              {measuresOpen && selectedMeasures ? (
                <div className="rw-more co-meas" aria-live="polite">
                  {selectedMeasures.withheldDueToUnresolvedExercise ? (
                    <p className="co-line">
                      Held back until you finish the position from this game, so
                      engine numbers can&apos;t spoil your calculation.
                    </p>
                  ) : selectedMeasures.measures ? (
                    <>
                      <p className="co-line">
                        Moves that matched book or engine
                      </p>
                      <div className="co-meas-grid">
                        {phases.map(([label, phase]) => (
                          <div key={label}>
                            <span>{label}</span>
                            <b>
                              {pct(phase.exact, phase.moves)}{" "}
                              <small>
                                {pluralize(phase.moves, "move", "moves")}
                              </small>
                            </b>
                          </div>
                        ))}
                        {selectedMeasures.measures.conversion ? (
                          <div>
                            <span>Conversion</span>
                            <b>
                              {selectedMeasures.measures.conversion.heldWin
                                ? "Held the win"
                                : "Let it slip"}
                            </b>
                          </div>
                        ) : null}
                        {selectedMeasures.measures.timeUse ? (
                          <div>
                            <span>Low-clock errors</span>
                            <b>
                              {selectedMeasures.measures.timeUse.lowClockErrors}
                            </b>
                          </div>
                        ) : null}
                      </div>
                    </>
                  ) : (
                    <p className="co-line">Measures aren&apos;t ready yet.</p>
                  )}
                </div>
              ) : null}
            </GameRow>
          );
        })}
      </List>
    </Panel>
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
          tool={
            preImport || !primaryAccount ? null : (
              <Button
                size="sm"
                data-testid="games-force-resync"
                title={syncHealth.budgetLabel ?? undefined}
                disabled={
                  busyImport || activeImportRunning || !syncHealth.canResync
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
                  : "Check for new games"}
              </Button>
            )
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

        {loading && !gamesPage ? (
          <p role="status" aria-busy="true">
            <span className="sr-only">Loading games…</span>
          </p>
        ) : error ? (
          <ErrorState
            title="Could not load Games"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : preImport ? (
          <TableLayout
            board={
              <TableBoard
                onPhone="last"
                position={{ fen: EXAMPLE_FEN }}
                label="Example position, White to move"
                caption="An example: the position before you played 14.Nd5. You get it back without a label, and calculate it again."
              />
            }
          >
            <Panel id="src-h" title="Train on your own games">
              {importForm}
              {isSignedOut ? (
                <p className="pn-note">
                  <button
                    type="button"
                    className="deck-link"
                    onClick={onSignIn}
                  >
                    Sign in
                  </button>{" "}
                  to keep them on every device.
                </p>
              ) : null}
            </Panel>
          </TableLayout>
        ) : (
          <SheetLayout
            side={
              <>
                {positionsPanel}
                {accountsPanel}
              </>
            }
          >
            {games.length > 0 || offset > 0 ? gamesPanel : null}
          </SheetLayout>
        )}
      </main>
    </div>
  );
}
