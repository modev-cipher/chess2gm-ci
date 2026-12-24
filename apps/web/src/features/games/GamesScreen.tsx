import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  GameListItem,
  ImportPlatform,
  PersonalListItem,
} from "@chess2gm/contracts";
import { useRouter } from "../../app/RouterContext";
import {
  createApiPort,
  isFixtureQuery,
  type ApiPort,
} from "../../platform/api";
import {
  LocalStoragePreferences,
  type PreferencesPort,
} from "../../platform/preferences";
import { registerPendingRunStart } from "../session/SessionScreen";
import { createClientId } from "../session/session.state";
import { SyncHealthPanel, type ActiveSyncJob } from "./SyncHealthPanel";
import {
  GAME_PLATFORM_LABELS,
  LINKED_HANDLES_PREF_KEYS,
  TIME_CONTROL_LABELS,
  filterGamesList,
  formatAnalysisStateLabel,
  formatShortTimestamp,
  getLatestSyncedTimestamp,
} from "./games.state";

export interface GamesScreenProps {
  readonly api?: ApiPort;
  readonly preferences?: PreferencesPort;
}

const IMPORT_POLL_INTERVAL_MS = 450;
const MAX_IMPORT_POLL_BACKOFF_MS = 10_000;

export function GamesScreen({ api, preferences }: GamesScreenProps) {
  const { navigate } = useRouter();
  const apiPort = useMemo(() => api ?? createApiPort(), [api]);
  const prefsPort = useMemo(
    () => preferences ?? new LocalStoragePreferences(),
    [preferences],
  );

  const [chessComInput, setChessComInput] = useState<string>(
    () => prefsPort.get<string>(LINKED_HANDLES_PREF_KEYS.chessCom) ?? "",
  );
  const [lichessInput, setLichessInput] = useState<string>(
    () => prefsPort.get<string>(LINKED_HANDLES_PREF_KEYS.lichess) ?? "",
  );
  const [linkedHandles, setLinkedHandles] = useState<{
    chessCom: string;
    lichess: string;
  }>(() => ({
    chessCom: prefsPort.get<string>(LINKED_HANDLES_PREF_KEYS.chessCom) ?? "",
    lichess: prefsPort.get<string>(LINKED_HANDLES_PREF_KEYS.lichess) ?? "",
  }));

  const [games, setGames] = useState<readonly GameListItem[]>([]);
  const [personalItems, setPersonalItems] = useState<
    readonly PersonalListItem[]
  >([]);
  const [excludeBulletAndAborts, setExcludeBulletAndAborts] = useState(true);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [syncBusy, setSyncBusy] = useState(false);
  const [syncError, setSyncError] = useState<string | null>(null);
  const [activeJob, setActiveJob] = useState<ActiveSyncJob | null>(null);
  const [lastCompletedAt, setLastCompletedAt] = useState<string | null>(null);
  const [analyzingGameId, setAnalyzingGameId] = useState<string | null>(null);
  const [trainingItemId, setTrainingItemId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const mountedRef = useRef(true);
  const librarySeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const refreshLibrary = useCallback(async () => {
    const seq = ++librarySeqRef.current;
    const [gamesRes, personalRes] = await Promise.all([
      apiPort.listGames({ limit: 50 }),
      apiPort.listPersonal(),
    ]);
    if (!mountedRef.current || seq !== librarySeqRef.current) return;
    if (gamesRes.ok) {
      setGames(gamesRes.data.games);
    }
    if (personalRes.ok) {
      setPersonalItems(personalRes.data.items);
    }
  }, [apiPort]);

  const loadInitial = useCallback(async () => {
    const seq = ++librarySeqRef.current;
    setLoading(true);
    setLoadError(null);
    try {
      const sessionRes = await apiPort.ensureSession();
      if (!mountedRef.current || seq !== librarySeqRef.current) return;
      if (!sessionRes.ok) {
        setLoadError(
          `Could not initialize workspace session (${sessionRes.error.code}).`,
        );
        return;
      }

      const [gamesRes, personalRes, baselinesRes, activeImportRes] =
        await Promise.all([
          apiPort.listGames({ limit: 50 }),
          apiPort.listPersonal(),
          apiPort.getGameBaselines(),
          apiPort.getActiveImport(),
        ]);

      if (!mountedRef.current || seq !== librarySeqRef.current) return;

      if (activeImportRes.ok && activeImportRes.data.activeImport) {
        const running = activeImportRes.data.activeImport;
        setActiveJob({
          importId: running.importId,
          platform: running.platform,
          username: running.username,
          state: running.state,
          counts: running.counts,
          errorCode: running.errorCode,
        });
      }

      if (!gamesRes.ok) {
        setLoadError(`Could not load games (${gamesRes.error.code}).`);
        return;
      }
      setGames(gamesRes.data.games);

      if (personalRes.ok) {
        setPersonalItems(personalRes.data.items);
      }

      if (baselinesRes.ok) {
        const ccBaseline = baselinesRes.data.baselines.find(
          (b) => b.platform === "CHESS_COM",
        );
        const liBaseline = baselinesRes.data.baselines.find(
          (b) => b.platform === "LICHESS",
        );
        const savedCc =
          prefsPort.get<string>(LINKED_HANDLES_PREF_KEYS.chessCom) ?? "";
        const savedLi =
          prefsPort.get<string>(LINKED_HANDLES_PREF_KEYS.lichess) ?? "";
        const nextCc = savedCc || ccBaseline?.handle || "";
        const nextLi = savedLi || liBaseline?.handle || "";
        setLinkedHandles({ chessCom: nextCc, lichess: nextLi });
        setChessComInput((cur) => cur || nextCc);
        setLichessInput((cur) => cur || nextLi);
      }
    } finally {
      if (mountedRef.current && seq === librarySeqRef.current) {
        setLoading(false);
      }
    }
  }, [apiPort, prefsPort]);

  useEffect(() => {
    void loadInitial();
    return () => {
      librarySeqRef.current += 1;
    };
  }, [loadInitial]);

  const activeImportId = activeJob?.importId ?? null;
  const activeImportRunning =
    activeJob !== null &&
    (activeJob.state === "QUEUED" || activeJob.state === "RUNNING");

  useEffect(() => {
    if (!activeImportId || !activeImportRunning) {
      return;
    }

    let cancelled = false;
    let timerId: number | undefined;
    let consecutiveErrors = 0;

    const poll = async () => {
      const res = await apiPort.getImportProgress(activeImportId);
      if (cancelled || !mountedRef.current) return;
      if (!res.ok) {
        if (
          !res.error.retryable &&
          res.error.status >= 400 &&
          res.error.status < 500
        ) {
          setSyncError(
            `Import polling stopped (${res.error.code}). Try Force Resync if needed.`,
          );
          setActiveJob((prev) =>
            prev && prev.importId === activeImportId
              ? { ...prev, state: "FAILED", errorCode: res.error.code }
              : prev,
          );
          return;
        }
        consecutiveErrors += 1;
        setSyncError(`Could not fetch import progress (${res.error.code}).`);
        const backoffMs = Math.min(
          MAX_IMPORT_POLL_BACKOFF_MS,
          IMPORT_POLL_INTERVAL_MS * 2 ** Math.min(consecutiveErrors, 5),
        );
        timerId = window.setTimeout(() => {
          void poll();
        }, backoffMs);
        return;
      }

      consecutiveErrors = 0;
      setSyncError(null);
      const progress = res.data;
      setActiveJob((prev) =>
        prev && prev.importId === activeImportId
          ? {
              ...prev,
              state: progress.state,
              counts: progress.counts,
              errorCode: progress.errorCode,
            }
          : prev,
      );
      if (progress.state === "QUEUED" || progress.state === "RUNNING") {
        timerId = window.setTimeout(() => {
          void poll();
        }, IMPORT_POLL_INTERVAL_MS);
      } else if (progress.state === "COMPLETE") {
        setLastCompletedAt(new Date().toISOString());
        await refreshLibrary();
      }
    };

    timerId = window.setTimeout(() => {
      void poll();
    }, IMPORT_POLL_INTERVAL_MS);

    return () => {
      cancelled = true;
      if (timerId !== undefined) {
        window.clearTimeout(timerId);
      }
    };
  }, [activeImportId, activeImportRunning, apiPort, refreshLibrary]);

  const handleStartImport = async (
    platform: ImportPlatform,
    rawUsername: string,
  ) => {
    const username = rawUsername.trim();
    if (username.length < 2) {
      setSyncError("Enter a username (at least 2 characters) to link.");
      return;
    }
    setSyncBusy(true);
    setSyncError(null);
    setActionError(null);
    try {
      const res = await apiPort.startImport({
        commandKey: createClientId("cmd-import"),
        platform,
        username,
      });
      if (!mountedRef.current) return;

      if (!res.ok) {
        if (res.error.code === "IMPORT_ALREADY_ACTIVE") {
          const activeRes = await apiPort.getActiveImport();
          if (
            mountedRef.current &&
            activeRes.ok &&
            activeRes.data.activeImport
          ) {
            const running = activeRes.data.activeImport;
            setActiveJob({
              importId: running.importId,
              platform: running.platform,
              username: running.username,
              state: running.state,
              counts: running.counts,
              errorCode: running.errorCode,
            });
          }
          setSyncError(
            "An import is already running. Wait for it to finish or cancel it before starting another.",
          );
        } else {
          setSyncError(`Could not start import (${res.error.code}).`);
        }
        return;
      }

      if (platform === "CHESS_COM") {
        prefsPort.set(LINKED_HANDLES_PREF_KEYS.chessCom, username);
        setLinkedHandles((prev) => ({ ...prev, chessCom: username }));
      } else {
        prefsPort.set(LINKED_HANDLES_PREF_KEYS.lichess, username);
        setLinkedHandles((prev) => ({ ...prev, lichess: username }));
      }

      setActiveJob({
        importId: res.data.importId,
        platform,
        username,
        state: res.data.state,
        counts: {
          fetched: 0,
          stored: 0,
          duplicates: 0,
          unsupported: 0,
          refused: 0,
        },
        errorCode: null,
      });
    } finally {
      if (mountedRef.current) {
        setSyncBusy(false);
      }
    }
  };

  const handleCancelImport = async (importId: string) => {
    setSyncBusy(true);
    setSyncError(null);
    try {
      const res = await apiPort.cancelImport(importId);
      if (!mountedRef.current) return;
      if (!res.ok) {
        setSyncError(`Could not cancel import (${res.error.code}).`);
        return;
      }
      setActiveJob((prev) =>
        prev && prev.importId === importId
          ? { ...prev, state: res.data.state, errorCode: null }
          : prev,
      );
    } finally {
      if (mountedRef.current) {
        setSyncBusy(false);
      }
    }
  };

  const handleAnalyzeGame = async (sourceGameId: string) => {
    setAnalyzingGameId(sourceGameId);
    setActionError(null);
    try {
      const res = await apiPort.analyzeGames([sourceGameId]);
      if (!mountedRef.current) return;
      if (!res.ok) {
        setActionError(`Could not start game analysis (${res.error.code}).`);
        return;
      }
      const job = res.data.jobs[0];
      setGames((prev) =>
        prev.map((game) =>
          game.sourceGameId === sourceGameId
            ? {
                ...game,
                analysisState: job?.state ?? "QUEUED",
                measuresReady:
                  job?.state === "COMPLETE" ? true : game.measuresReady,
              }
            : game,
        ),
      );
      await refreshLibrary();
    } finally {
      if (mountedRef.current) {
        setAnalyzingGameId(null);
      }
    }
  };

  const handleTrainPosition = async (item: PersonalListItem) => {
    setTrainingItemId(item.exerciseVersionId);
    setActionError(null);
    try {
      const started = await apiPort.startRun({
        commandKey: createClientId("cmd-personal-run"),
        positionId: item.positionId,
        exerciseVersionId: item.exerciseVersionId,
        mode: "STANDARD",
        drill: "MIXED",
        linkedRunId: null,
        purpose: "PRACTICE",
      });
      if (!mountedRef.current) return;
      if (!started.ok) {
        setActionError(
          `Could not open personal position (${started.error.code}).`,
        );
        return;
      }
      registerPendingRunStart(started.data);
      const fixtureSuffix = isFixtureQuery() ? "?fixture=1" : "";
      navigate(
        `/session/${encodeURIComponent(started.data.runId)}${fixtureSuffix}`,
      );
    } finally {
      if (mountedRef.current) {
        setTrainingItemId(null);
      }
    }
  };

  const filteredGames = useMemo(
    () => filterGamesList(games, { excludeBulletAndAborts }),
    [games, excludeBulletAndAborts],
  );

  const lastSyncedAt = useMemo(
    () => getLatestSyncedTimestamp(games, lastCompletedAt),
    [games, lastCompletedAt],
  );

  const resyncTarget = useMemo(() => {
    if (linkedHandles.chessCom.trim().length >= 2) {
      return {
        platform: "CHESS_COM" as const,
        username: linkedHandles.chessCom.trim(),
      };
    }
    if (linkedHandles.lichess.trim().length >= 2) {
      return {
        platform: "LICHESS" as const,
        username: linkedHandles.lichess.trim(),
      };
    }
    return null;
  }, [linkedHandles]);

  return (
    <section
      className="page-section games-page"
      aria-labelledby="games-heading"
      data-testid="games-screen"
    >
      <div className="page-header">
        <h1 id="games-heading">Games</h1>
        <p className="page-lead">
          Link public Chess.com or Lichess handles to import rated games,
          inspect sync health, and work through extracted personal positions
          without upfront spoilers.
        </p>
      </div>

      {actionError ? (
        <div
          className="session-inline-error"
          role="status"
          data-testid="games-action-error"
        >
          {actionError}
        </div>
      ) : null}

      <section
        className="games-card"
        aria-labelledby="games-link-heading"
        data-testid="games-linking-section"
      >
        <div className="games-card-header">
          <div>
            <h2 id="games-link-heading">Link game accounts</h2>
            <p
              className="games-ownership-notice"
              data-testid="games-ownership-notice"
            >
              Public username lookup is not proof of account ownership.
            </p>
          </div>
        </div>

        <div className="games-link-grid">
          <form
            className="games-link-box"
            data-testid="games-link-chesscom"
            onSubmit={(e) => {
              e.preventDefault();
              void handleStartImport("CHESS_COM", chessComInput);
            }}
          >
            <label
              htmlFor="chesscom-username-input"
              className="games-field-label"
            >
              Chess.com username
            </label>
            <div className="games-link-input-row">
              <input
                id="chesscom-username-input"
                type="text"
                className="settings-input games-input"
                placeholder="e.g. club_improver"
                maxLength={30}
                value={chessComInput}
                onChange={(e) => setChessComInput(e.target.value)}
                data-testid="games-chesscom-username"
              />
              <button
                type="submit"
                className="commit-submit-btn"
                disabled={syncBusy}
                data-testid="games-chesscom-sync-btn"
              >
                Link &amp; Sync
              </button>
            </div>
          </form>

          <form
            className="games-link-box"
            data-testid="games-link-lichess"
            onSubmit={(e) => {
              e.preventDefault();
              void handleStartImport("LICHESS", lichessInput);
            }}
          >
            <label
              htmlFor="lichess-username-input"
              className="games-field-label"
            >
              Lichess username
            </label>
            <div className="games-link-input-row">
              <input
                id="lichess-username-input"
                type="text"
                className="settings-input games-input"
                placeholder="e.g. lichess_handle"
                maxLength={30}
                value={lichessInput}
                onChange={(e) => setLichessInput(e.target.value)}
                data-testid="games-lichess-username"
              />
              <button
                type="submit"
                className="commit-submit-btn"
                disabled={syncBusy}
                data-testid="games-lichess-sync-btn"
              >
                Link &amp; Sync
              </button>
            </div>
          </form>
        </div>
      </section>

      <SyncHealthPanel
        lastSyncedAt={lastSyncedAt}
        isExplicitSyncTimestamp={lastCompletedAt !== null}
        activeJob={activeJob}
        resyncTarget={resyncTarget}
        busy={syncBusy}
        errorMessage={syncError}
        onCancel={(id) => void handleCancelImport(id)}
        onForceResync={(platform, username) =>
          void handleStartImport(platform, username)
        }
      />

      {loading ? (
        <div className="placeholder-card" data-testid="games-loading">
          <p>Loading imported games and personal mistake queue…</p>
        </div>
      ) : null}

      {!loading && loadError ? (
        <div className="home-error-card" data-testid="games-load-error">
          <p>{loadError}</p>
          <button
            type="button"
            className="control-btn"
            onClick={() => void loadInitial()}
          >
            Retry
          </button>
        </div>
      ) : null}

      {!loading && !loadError ? (
        <>
          <section
            className="games-card"
            aria-labelledby="personal-queue-heading"
            data-testid="personal-queue"
          >
            <div className="games-card-header">
              <div>
                <h2 id="personal-queue-heading">Personal mistake queue</h2>
                <p className="games-meta-line">
                  Positions extracted from your games appear with neutral
                  headers so you calculate unprompted before seeing findings.
                </p>
              </div>
              <span className="home-count-pill tabular-nums">
                {personalItems.length} positions
              </span>
            </div>

            {personalItems.length === 0 ? (
              <p className="home-empty-note" data-testid="personal-queue-empty">
                No personal positions extracted yet. Analyze an imported game
                below to populate your queue.
              </p>
            ) : (
              <ul className="personal-queue-list">
                {personalItems.map((item, idx) => (
                  <li
                    key={item.exerciseVersionId}
                    className="personal-queue-row"
                    data-testid={`personal-item-${item.exerciseVersionId}`}
                  >
                    <div className="personal-queue-copy">
                      <strong className="tabular-nums">
                        Position #{idx + 1}
                      </strong>
                      <span className="games-meta-line tabular-nums">
                        Added {formatShortTimestamp(item.createdAt)}
                      </span>
                    </div>
                    <div className="personal-queue-actions">
                      <span
                        className="personal-status-badge"
                        data-attempted={item.attempted ? "true" : "false"}
                        data-testid={`personal-status-${item.exerciseVersionId}`}
                      >
                        {item.attempted ? "Attempted" : "Unattempted"}
                      </span>
                      <button
                        type="button"
                        className="commit-submit-btn"
                        disabled={trainingItemId !== null}
                        data-testid={`personal-train-${item.exerciseVersionId}`}
                        onClick={() => void handleTrainPosition(item)}
                      >
                        {trainingItemId === item.exerciseVersionId
                          ? "Opening…"
                          : "Train position"}
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section
            className="games-card"
            aria-labelledby="imported-games-heading"
            data-testid="games-imported-section"
          >
            <div className="games-card-header">
              <div>
                <h2 id="imported-games-heading">Imported games</h2>
                <p className="games-meta-line">
                  All time controls remain eligible for analysis; filter noisy
                  games below.
                </p>
              </div>
              <span
                className="home-count-pill tabular-nums"
                data-testid="games-visible-count"
              >
                {filteredGames.length} / {games.length} shown
              </span>
            </div>

            <label className="games-filter-toggle">
              <input
                type="checkbox"
                checked={excludeBulletAndAborts}
                onChange={(e) => setExcludeBulletAndAborts(e.target.checked)}
                data-testid="games-filter-bullet-aborts"
              />
              <span>
                Exclude Bullet (&lt;3 min) &amp; short aborts (&lt;10 moves)
              </span>
            </label>

            {filteredGames.length === 0 ? (
              <p className="home-empty-note" data-testid="games-list-empty">
                No games match the current filter.
              </p>
            ) : (
              <ul
                className="games-imported-list"
                data-testid="games-imported-list"
              >
                {filteredGames.map((game) => (
                  <li
                    key={game.sourceGameId}
                    className="games-imported-row"
                    data-testid={`game-row-${game.sourceGameId}`}
                  >
                    <div className="games-row-main">
                      <strong>
                        {GAME_PLATFORM_LABELS[game.platform]} ·{" "}
                        {TIME_CONTROL_LABELS[game.timeControlClass]}
                        {game.timeControl ? ` (${game.timeControl})` : ""}
                      </strong>
                      <span className="games-meta-line tabular-nums">
                        Played {formatShortTimestamp(game.playedAt)}
                      </span>
                    </div>

                    <div className="games-row-actions">
                      <span
                        className="archive-mode-badge"
                        data-testid={`game-analysis-state-${game.sourceGameId}`}
                      >
                        {formatAnalysisStateLabel(game.analysisState)}
                      </span>
                      <button
                        type="button"
                        className="control-btn"
                        disabled={
                          analyzingGameId !== null ||
                          game.analysisState === "QUEUED" ||
                          game.analysisState === "RUNNING" ||
                          game.analysisState === "WAITING_FOR_BUDGET"
                        }
                        data-testid={`game-analyze-${game.sourceGameId}`}
                        onClick={() =>
                          void handleAnalyzeGame(game.sourceGameId)
                        }
                      >
                        {analyzingGameId === game.sourceGameId
                          ? "Queuing…"
                          : game.analysisState === "COMPLETE"
                            ? "Re-analyze"
                            : "Analyze"}
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </>
      ) : null}
    </section>
  );
}
