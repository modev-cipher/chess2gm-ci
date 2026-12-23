import { useEffect, useRef, useState, type MouseEvent } from "react";
import {
  ApiClientError,
  createGuest,
  createPlan,
  fetchEntitlement,
  fetchKept,
  fetchLessonByTheme,
  fetchOpenRuns,
  fetchPracticeQueue,
  fetchTodayBundle,
  makeCommandKey,
  startGameImport,
  startLessonItemRun,
  startNextPractice,
  startPlanSlotRun,
  startRun,
} from "../api/client";
import type {
  ConsistencySummary,
  EntitlementView,
  GamesListResponse,
  KeptListResponse,
  OpenRunsListResponse,
  PersonalListResponse,
  PlanResponse,
  PracticeQueueResponse,
  ProgressionResponse,
  SessionState,
} from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Button, LinkButton } from "../components/Button";
import {
  Choice,
  ImportField,
  ModeChoice,
  StartButton,
  ViewSwitch,
} from "../components/Controls";
import { ErrorState } from "../components/ErrorState";
import { GameRow } from "../components/GameRow";
import { Panel, TableLayout } from "../components/Layout";
import { List } from "../components/ListRow";
import { PageHead, PositionList, type SlotView } from "../components/PageParts";
import { TableBoard } from "../components/TableBoard";
import type { TodayQueueItem, TodayViewModel } from "../dev/fixtures";
import {
  clearStoredCommandKey,
  getOrCreateCommandKey,
  loadRunStart,
  loadSessionQueue,
  loadWorkbenchPrefs,
  saveRunStart,
  saveSessionQueue,
  useWorkbenchPrefs,
  type SessionQueueEntry,
} from "../features/capture/localStore";
import { enterDemo } from "../lib/demoMode";
import { computeReviewCapWindow } from "../features/study/studyPrefs";
import { outcomeWords } from "../features/archive/archiveHelpers";
import { formatLongDate, formatShortDateTime, pluralize } from "../lib/format";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";

const SESSION_LENGTHS = [15, 25, 45] as const;
const RECENT_GAMES = 3;

function followLink(event: MouseEvent<HTMLAnchorElement>, href: string): void {
  if (
    event.metaKey ||
    event.ctrlKey ||
    event.shiftKey ||
    event.altKey ||
    event.button !== 0
  ) {
    return;
  }
  event.preventDefault();
  navigate(href);
}

interface LiveSources {
  personal: PersonalListResponse;
  kept: KeptListResponse | null;
  practiceQueue: PracticeQueueResponse | null;
  openRuns: OpenRunsListResponse | null;
  availableDue: number;
  hasAnySource: boolean;
}

function buildLiveToday(
  session: SessionState,
  progression: ProgressionResponse,
  games: GamesListResponse,
  personal: PersonalListResponse,
  kept: KeptListResponse | null,
  practiceQueue: PracticeQueueResponse | null,
  openRuns: OpenRunsListResponse | null,
): { model: TodayViewModel; sources: LiveSources } {
  const available = (list: ProgressionResponse["dueReviews"]["retention"]) =>
    list.filter((r) => r.available).length;
  const dueReviews = {
    retention: available(progression.dueReviews.retention),
    transfer: available(progression.dueReviews.transfer),
    maintenance: available(progression.dueReviews.maintenance),
  };
  const availableDue =
    dueReviews.retention + dueReviews.transfer + dueReviews.maintenance;

  const unattemptedPersonal = personal.items.filter((i) => !i.attempted);
  const curatedAvailable = practiceQueue?.available ?? 0;
  const newestOpenRun = openRuns?.runs[0] ?? null;
  const keptReady =
    kept?.keptPositions.filter((k) => k.available && k.positionId).length ?? 0;

  let tiles: TodayQueueItem[] = [];
  if (unattemptedPersonal.length > 0) {
    tiles = unattemptedPersonal.map(() => ({ kind: "New" as const }));
  } else if (curatedAvailable > 0) {
    tiles = Array.from({ length: Math.min(curatedAvailable, 5) }, () => ({
      kind: null,
    }));
  }

  return {
    model: {
      dateLabel: formatLongDate(new Date()),
      isGuest: session.kind === "GUEST",
      tiles,
      minutes: null,
      dueReviews,
      startLabel: "Start session",
      openRun: newestOpenRun
        ? {
            runId: newestOpenRun.runId,
            startedAt: newestOpenRun.startedAt,
            mode: newestOpenRun.mode,
          }
        : null,
      keptReady,
      momentsWaiting: unattemptedPersonal.length,
      games: games.games.slice(0, RECENT_GAMES).map((g) => ({
        id: g.sourceGameId,
        platform: g.platform,
        timeControlClass: g.timeControlClass,
        playerColor: g.playerColor,
        gameResult: g.gameResult,
        playedAt: g.playedAt,
      })),
    },
    sources: {
      personal,
      kept,
      practiceQueue,
      openRuns,
      availableDue,
      hasAnySource: unattemptedPersonal.length > 0 || curatedAvailable > 0,
    },
  };
}

export function Today({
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
  const [studyMode, setStudyMode] = useState<"deep" | "quick">("deep");
  const [mode, setMode] = useState<AssistanceMode>(
    () => loadWorkbenchPrefs().defaultMode,
  );
  const [sessionMinutes, setSessionMinutes] = useState<number>(
    () => loadWorkbenchPrefs().sessionMinutes,
  );
  const [createdPlan, setCreatedPlan] = useState<PlanResponse | null>(null);
  const [model, setModel] = useState<TodayViewModel | null>(null);
  const [entitlement, setEntitlement] = useState<EntitlementView | null>(null);
  const [liveSources, setLiveSources] = useState<LiveSources | null>(null);
  const [consistency, setConsistency] = useState<ConsistencySummary | null>(
    null,
  );
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [importPlatform, setImportPlatform] = useState<"LICHESS" | "CHESS_COM">(
    "LICHESS",
  );
  const [importUser, setImportUser] = useState("");
  const [importStatus, setImportStatus] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [reloadTick, setReloadTick] = useState(0);
  const [peekFen, setPeekFen] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    const controller = new AbortController();

    async function load() {
      setLoading(true);
      setError(null);
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../dev/fixtures");
        if (!active) return;
        setModel(fx.getFixtureToday(fixturePreset));
        setConsistency(
          fixturePreset === "guest" ? null : fx.FIXTURE_CONSISTENCY,
        );
        setLoading(false);
        return;
      }

      if (session.kind === "SIGNED_OUT") {
        setModel(null);
        setConsistency(null);
        setLoading(false);
        return;
      }

      try {
        const [bundle, ent, kept, practiceQueue, openRuns] = await Promise.all([
          fetchTodayBundle(controller.signal),
          fetchEntitlement(controller.signal).catch(() => null),
          fetchKept(controller.signal).catch(() => null),
          fetchPracticeQueue(controller.signal).catch(() => null),
          fetchOpenRuns(controller.signal).catch(() => null),
        ]);
        if (!active) return;
        const built = buildLiveToday(
          session,
          bundle.progression,
          bundle.games,
          bundle.personal,
          kept,
          practiceQueue,
          openRuns,
        );
        setEntitlement(ent);
        setModel(built.model);
        setLiveSources(built.sources);
        setConsistency(bundle.progression.consistency);
      } catch (err) {
        if (!active || controller.signal.aborted) return;
        setError(
          err instanceof ApiClientError
            ? err.message
            : "Could not load Today right now.",
        );
      } finally {
        if (active) setLoading(false);
      }
    }

    void load();
    return () => {
      active = false;
      controller.abort();
    };
  }, [session, fixturePreset, reloadTick]);

  const handleSignIn = () => {
    onSignIn();
  };

  const handleStartGuest = async () => {
    setBusy("guest");
    setNotice(null);
    try {
      await createGuest();
      await onSessionRefresh();
    } catch (err) {
      setNotice(
        err instanceof Error
          ? err.message
          : "Could not start a guest session right now.",
      );
    } finally {
      setBusy(null);
    }
  };

  const handleImport = async () => {
    const trimmed = importUser.trim();
    if (!trimmed) return;
    setBusy("import");
    setImportStatus(null);
    try {
      await startGameImport(importPlatform, trimmed);
      setImportStatus("On its way. Your games will appear here.");
      setImportUser("");
      setReloadTick((n) => n + 1);
    } catch (err) {
      setImportStatus(
        err instanceof Error ? err.message : "Could not queue import.",
      );
    } finally {
      setBusy(null);
    }
  };

  const handleStartKept = async (
    item: KeptListResponse["keptPositions"][number],
  ) => {
    if (!item.available || !item.positionId) return;
    setNotice(null);
    setBusy(`kept-${item.itemId}`);
    try {
      const started = await startRun({
        commandKey: makeCommandKey("kept-start"),
        positionId: item.positionId,
        exerciseVersionId: item.exerciseVersionId,
        mode,
        drill: item.drill ?? "MIXED",
        linkedRunId: null,
      });
      saveRunStart(started);
      saveSessionQueue({
        sessionId: makeCommandKey("queue"),
        mode: started.mode,
        planId: null,
        minutes: null,
        currentIndex: 0,
        entries: [
          {
            runId: started.runId,
            positionId: started.position.positionId,
            exerciseVersionId: item.exerciseVersionId,
            drill: started.drill,
            purpose:
              started.runContext.purpose === "REVIEW" ? "REVIEW" : "PRACTICE",
            label: "Kept position",
            source: "personal",
            minutes: null,
          },
        ],
        startedAtMs: Date.now(),
      });
      navigate(buildAppHref(`/session/${started.runId}`, search));
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start kept position.",
      );
    } finally {
      setBusy(null);
    }
  };

  const isPro = entitlement?.tier === "PRO";
  const freeQuotaExhausted = Boolean(
    entitlement &&
    entitlement.tier === "FREE" &&
    entitlement.features.dailyAuditLimit > 0 &&
    entitlement.features.dailyAuditsUsed >=
      entitlement.features.dailyAuditLimit,
  );

  const canStartSession =
    Boolean(fixturePreset) || isPro || (liveSources?.hasAnySource ?? true);

  const startHref = buildAppHref(`/session?mode=${mode}`, search);

  const handleStartClick = async () => {
    if (fixturePreset) {
      navigate(startHref);
      return;
    }
    if (busy !== null || freeQuotaExhausted) return;
    if (resumable) {
      if (mode !== resumable.mode) saveSessionQueue({ ...resumable, mode });
      navigate(startHref);
      return;
    }

    const personalItems = liveSources?.personal.items ?? [];
    const personalQueue = personalItems.filter((i) => !i.attempted);

    setBusy("start");
    setNotice(null);

    try {
      if (isPro) {
        const planCmdScope = `today-plan:${sessionMinutes}`;
        let plan;
        try {
          plan = await createPlan(
            sessionMinutes,
            getOrCreateCommandKey(planCmdScope, "plan"),
          );
          clearStoredCommandKey(planCmdScope);
          setCreatedPlan(plan);
        } catch (err) {
          if (err instanceof ApiClientError && !err.retryable) {
            clearStoredCommandKey(planCmdScope);
          }
          throw err;
        }

        if (plan.slots.length > 0) {
          const planEntries: SessionQueueEntry[] = plan.slots.map(
            (slot, idx) => ({
              runId: null,
              positionId: null,
              exerciseVersionId: slot.exerciseVersionId,
              drill: "MIXED",
              purpose: slot.purpose === "REVIEW" ? "REVIEW" : "PRACTICE",
              label: `Position ${idx + 1}`,
              source: "plan",
              minutes: Math.max(
                2,
                Math.round(plan.minutes / Math.max(1, plan.slots.length)),
              ),
              planId: plan.planId,
              ordinal: slot.ordinal,
            }),
          );

          const first = planEntries[0]!;
          const slotCmdScope = `plan:${plan.planId}:${first.ordinal}:${mode}`;
          let started;
          try {
            started = await startPlanSlotRun(plan.planId, first.ordinal!, {
              commandKey: getOrCreateCommandKey(slotCmdScope, "plan-run"),
              mode,
            });
          } catch (err) {
            if (err instanceof ApiClientError && !err.retryable) {
              clearStoredCommandKey(slotCmdScope);
            }
            throw err;
          }
          saveRunStart(started);
          planEntries[0] = {
            ...first,
            runId: started.runId,
            drill: started.drill,
          };
          saveSessionQueue({
            sessionId: plan.planId,
            mode,
            planId: plan.planId,
            minutes: plan.minutes,
            currentIndex: 0,
            entries: planEntries,
            startedAtMs: Date.now(),
          });
          clearStoredCommandKey(slotCmdScope);
          navigate(buildAppHref(`/session/${started.runId}`, search));
          return;
        }

        const firstLesson = plan.recommendedLessons[0];
        if (firstLesson) {
          const lesson = await fetchLessonByTheme(
            firstLesson.theme,
            firstLesson.durationMs ?? undefined,
          );
          const firstItem = lesson.practiceItems[0];
          if (firstItem) {
            const lessonCmdScope = `lesson:${lesson.lessonVersionId}:${firstItem.ordinal}:${mode}`;
            const started = await startLessonItemRun(
              lesson.lessonVersionId,
              firstItem.ordinal,
              mode,
              getOrCreateCommandKey(lessonCmdScope, "lesson-run"),
            );
            saveRunStart(started);
            saveSessionQueue({
              sessionId: plan.planId,
              mode,
              planId: plan.planId,
              minutes: plan.minutes,
              currentIndex: 0,
              entries: lesson.practiceItems.map((it, idx) => ({
                runId: idx === 0 ? started.runId : null,
                positionId: it.positionId,
                exerciseVersionId: it.exerciseVersionId,
                drill: it.drill,
                purpose: "PRACTICE",
                label: it.label ?? `Position ${idx + 1}`,
                source: "lesson",
                minutes: null,
              })),
              startedAtMs: Date.now(),
            });
            clearStoredCommandKey(lessonCmdScope);
            navigate(buildAppHref(`/session/${started.runId}`, search));
            return;
          }
        }
      }

      if (personalQueue.length > 0) {
        const sessionScope = `today-personal:${mode}`;
        const sessionId = getOrCreateCommandKey(sessionScope, "ses");
        const cmdScope = `queue:${sessionId}:0:${mode}`;
        const entries: SessionQueueEntry[] = personalQueue.map((item, idx) => ({
          runId: null,
          positionId: item.positionId,
          exerciseVersionId: item.exerciseVersionId,
          drill: "MIXED",
          purpose: "PRACTICE",
          label: `Position ${idx + 1}`,
          source: "personal",
          minutes: null,
        }));
        const first = entries[0]!;
        let started;
        try {
          started = await startRun({
            commandKey: getOrCreateCommandKey(cmdScope, "start-personal"),
            positionId: first.positionId!,
            exerciseVersionId: first.exerciseVersionId,
            mode,
            drill: first.drill,
            linkedRunId: null,
            purpose: "PRACTICE",
          });
        } catch (err) {
          if (err instanceof ApiClientError && !err.retryable) {
            clearStoredCommandKey(cmdScope);
            clearStoredCommandKey(sessionScope);
          }
          throw err;
        }
        saveRunStart(started);
        entries[0] = { ...first, runId: started.runId, drill: started.drill };
        saveSessionQueue({
          sessionId,
          mode,
          planId: null,
          minutes: null,
          currentIndex: 0,
          entries,
          startedAtMs: Date.now(),
        });
        clearStoredCommandKey(cmdScope);
        clearStoredCommandKey(sessionScope);
        navigate(buildAppHref(`/session/${started.runId}`, search));
        return;
      }

      const curatedSessionScope = `today-curated:${mode}`;
      const sessionId = getOrCreateCommandKey(curatedSessionScope, "curated");
      const cmdScope = `queue:${sessionId}:0:${mode}`;
      let started;
      try {
        started = await startNextPractice({
          commandKey: getOrCreateCommandKey(cmdScope, "practice"),
          mode,
        });
      } catch (err) {
        if (err instanceof ApiClientError && !err.retryable) {
          clearStoredCommandKey(cmdScope);
          clearStoredCommandKey(curatedSessionScope);
        }
        if (
          err instanceof ApiClientError &&
          err.status === 422 &&
          err.code === "NO_CURATED_CONTENT"
        ) {
          setNotice(
            "No new positions right now. Import games to train on your own moments.",
          );
          return;
        }
        throw err;
      }
      const totalCount = Math.max(
        1,
        Math.min(liveSources?.practiceQueue?.available ?? 5, 5),
      );
      const curatedEntries: SessionQueueEntry[] = Array.from(
        { length: totalCount },
        (_, idx) =>
          idx === 0
            ? {
                runId: started.runId,
                positionId: null,
                exerciseVersionId: null,
                drill: started.drill,
                purpose:
                  started.runContext.purpose === "REVIEW"
                    ? "REVIEW"
                    : "PRACTICE",
                label: "Position 1",
                source: "curated",
                minutes: null,
              }
            : {
                runId: null,
                positionId: null,
                exerciseVersionId: null,
                drill: "MIXED",
                purpose: "PRACTICE",
                label: `Position ${idx + 1}`,
                source: "curated",
                minutes: null,
              },
      );
      saveRunStart(started);
      saveSessionQueue({
        sessionId,
        mode,
        planId: null,
        minutes: null,
        currentIndex: 0,
        entries: curatedEntries,
        startedAtMs: Date.now(),
      });
      clearStoredCommandKey(cmdScope);
      clearStoredCommandKey(curatedSessionScope);
      navigate(buildAppHref(`/session/${started.runId}`, search));
      return;
    } catch (err) {
      setNotice(
        err instanceof Error ? err.message : "Could not start the session.",
      );
    } finally {
      setBusy(null);
    }
  };

  const storedQueue = !fixturePreset ? loadSessionQueue() : null;
  const planQueueMatches =
    isPro &&
    storedQueue?.planId &&
    storedQueue.entries.length > 0 &&
    storedQueue.entries.some((e) => !e.outcome);

  let displayTiles: TodayQueueItem[] = model?.tiles ?? [];
  let nextTileIndex: number | null = null;

  if (!fixturePreset && isPro) {
    if (createdPlan && createdPlan.slots.length > 0) {
      displayTiles = createdPlan.slots.map((slot) => ({
        kind: slot.purpose === "REVIEW" ? "Review" : "New",
      }));
    } else if (planQueueMatches && storedQueue) {
      displayTiles = storedQueue.entries.map((entry) => ({
        kind: entry.purpose === "REVIEW" ? "Review" : "New",
        finished: Boolean(entry.outcome),
        runId: entry.runId,
        outcome: entry.outcome,
      }));
      nextTileIndex = storedQueue.currentIndex;
    } else {
      displayTiles = [];
    }
  } else if (
    !fixturePreset &&
    storedQueue &&
    !storedQueue.planId &&
    storedQueue.entries.length > 0 &&
    storedQueue.entries.length === displayTiles.length &&
    storedQueue.entries.some((e) => e.outcome)
  ) {
    displayTiles = storedQueue.entries.map((entry, idx) => ({
      kind: displayTiles[idx]?.kind ?? null,
      finished: Boolean(entry.outcome),
      runId: entry.runId,
      outcome: entry.outcome,
    }));
    nextTileIndex = storedQueue.currentIndex;
  }

  const firstOpen = displayTiles.findIndex((t) => !t.finished);
  const nextIndex = Math.min(
    nextTileIndex ?? (firstOpen < 0 ? displayTiles.length : firstOpen),
    Math.max(0, displayTiles.length - 1),
  );
  const slots: SlotView[] = displayTiles.map((tile, i) => {
    const runId = tile.runId ?? null;
    const open =
      runId !== null && (Boolean(tile.finished) || i === nextIndex)
        ? () =>
            navigate(
              buildAppHref(`/session/${encodeURIComponent(runId)}`, search),
            )
        : undefined;
    return {
      kind: tile.kind,
      finished: Boolean(tile.finished),
      fen:
        tile.finished && runId
          ? (tile.fen ?? loadRunStart(runId)?.position.rootFen ?? null)
          : null,
      caption: outcomeWords(tile.outcome),
      won: tile.outcome === "INITIAL_SUCCESS",
      onOpen: open,
    };
  });
  const anyFinished = displayTiles.some((t) => t.finished);
  const resumable = nextTileIndex !== null && anyFinished ? storedQueue : null;
  const nothingToStart =
    studyMode === "deep" && displayTiles.length === 0 && !canStartSession;

  const totalDueReviews = model
    ? model.dueReviews.retention +
      model.dueReviews.transfer +
      model.dueReviews.maintenance
    : 0;
  const quickReviewPool =
    totalDueReviews > 0 ? totalDueReviews : (model?.keptReady ?? 0);
  const capWindow = computeReviewCapWindow(
    quickReviewPool,
    prefs.dailyReviewCap,
  );
  const firstKept =
    liveSources?.kept?.keptPositions.find((k) => k.available && k.positionId) ??
    null;
  const gamesHref = buildAppHref("/games", search);
  const drillsHref = buildAppHref("/drills", search);
  const trainSettingsHref = buildAppHref("/settings?tab=train", search);

  const quickSlots: SlotView[] = Array.from(
    { length: Math.min(capWindow.visibleCount, 5) },
    () => ({
      kind: "Review" as const,
      finished: false,
    }),
  );

  const handleQuickReviewStart = async () => {
    if (fixturePreset) {
      navigate(startHref);
      return;
    }
    if (busy !== null || freeQuotaExhausted) return;
    if (totalDueReviews === 0 && firstKept) {
      await handleStartKept(firstKept);
      return;
    }
    setBusy("quick-review");
    setNotice(null);
    try {
      const targetLen = Math.max(
        1,
        Math.min(capWindow.visibleCount || 3, prefs.dailyReviewCap ?? 12),
      );
      const started = await startNextPractice({
        commandKey: makeCommandKey("quick-review"),
        mode,
      });
      const quickEntries: SessionQueueEntry[] = Array.from(
        { length: targetLen },
        (_, idx) =>
          idx === 0
            ? {
                runId: started.runId,
                positionId: null,
                exerciseVersionId: null,
                drill: started.drill,
                purpose: "REVIEW",
                label: "Review 1",
                source: "curated",
                minutes: 2,
              }
            : {
                runId: null,
                positionId: null,
                exerciseVersionId: null,
                drill: "MIXED",
                purpose: "REVIEW",
                label: `Review ${idx + 1}`,
                source: "curated",
                minutes: 2,
              },
      );
      saveRunStart(started);
      saveSessionQueue({
        sessionId: makeCommandKey("quick-queue"),
        mode,
        planId: null,
        minutes: 10,
        currentIndex: 0,
        entries: quickEntries,
        startedAtMs: Date.now(),
      });
      navigate(buildAppHref(`/session/${started.runId}`, search));
    } catch (err) {
      if (
        err instanceof ApiClientError &&
        err.status === 422 &&
        err.code === "NO_CURATED_CONTENT"
      ) {
        setNotice(
          "No review positions available right now. Import games or start a deep session.",
        );
      } else {
        setNotice(
          err instanceof Error
            ? err.message
            : "Could not start quick review right now.",
        );
      }
    } finally {
      setBusy(null);
    }
  };

  const quotaNote = freeQuotaExhausted
    ? `You’ve used today’s ${entitlement?.features.dailyAuditLimit} free positions. More tomorrow, or with Pro.`
    : null;
  const quickCount = capWindow.visibleCount;
  const finishedCount = displayTiles.filter((t) => t.finished).length;
  const newcomer = nothingToStart && quickCount === 0;
  const quick = studyMode === "quick";
  const starting =
    busy === "start" ||
    busy === "quick-review" ||
    busy?.startsWith("kept-") === true;

  const importField = (
    <ImportField
      platform={importPlatform}
      onPlatform={setImportPlatform}
      handle={importUser}
      onHandle={setImportUser}
      busy={busy === "import"}
      onSubmit={() => void handleImport()}
    >
      {importStatus ? (
        <p className="co-line" role="status">
          {importStatus}
        </p>
      ) : null}
    </ImportField>
  );

  const importPanel = (
    <Panel id="gm-h" title="Train on your own games">
      {importField}
      <p className="pn-note">
        No games online?{" "}
        <a
          className="deck-link"
          href={drillsHref}
          onClick={(e) => followLink(e, drillsHref)}
        >
          Browse drills
        </a>
        {import.meta.env.DEV ? (
          <>
            {" or "}
            <button type="button" className="deck-link" onClick={enterDemo}>
              look around with demo data
            </button>
          </>
        ) : null}
      </p>
    </Panel>
  );

  const startsImport = !quick && !canStartSession;
  const start = quick
    ? () => void handleQuickReviewStart()
    : startsImport
      ? () => navigate(gamesHref)
      : () => void handleStartClick();
  const startDisabled = !startsImport && (freeQuotaExhausted || busy !== null);
  const startWords = starting
    ? "Starting…"
    : quick
      ? "Start review"
      : startsImport
        ? "Import games"
        : anyFinished
          ? "Continue"
          : (model?.startLabel ?? "Start session");
  const canStart = quick ? quickCount > 0 : !nothingToStart;

  const reviewKinds = model
    ? [
        [model.dueReviews.retention, "same position"],
        [model.dueReviews.transfer, "related"],
        [model.dueReviews.maintenance, "kept"],
      ]
        .filter(([count]) => Number(count) > 0)
        .map(([count, name]) => `${count} ${name}`)
        .join(", ")
    : "";

  const quickNote = (
    <p className="pn-note" data-testid="quick-review-cap-note">
      {quotaNote ??
        (quickCount === 0
          ? "All caught up. Positions return a few days after you finish them."
          : capWindow.isCapped
            ? `${capWindow.summaryText}${reviewKinds ? ` In all: ${reviewKinds}.` : ""}`
            : `${pluralize(quickCount, "review", "reviews")} due${reviewKinds ? `: ${reviewKinds}` : ""}.`)}{" "}
      {quickCount > 0 && prefs.dailyReviewCap !== null ? (
        <a
          className="deck-link co-cap-link"
          href={trainSettingsHref}
          onClick={(e) => followLink(e, trainSettingsHref)}
        >
          Up to {prefs.dailyReviewCap} a day
        </a>
      ) : null}
    </p>
  );

  const sessionPanel = (
    <Panel
      id="hero-h"
      testId={quick ? "today-quick-panel" : undefined}
      title={
        quick
          ? "Quick review"
          : displayTiles.length > 0
            ? "Today’s session"
            : "How long have you got?"
      }
      aside={
        quick || displayTiles.length === 0
          ? null
          : finishedCount > 0
            ? `${finishedCount} of ${displayTiles.length} done`
            : pluralize(displayTiles.length, "position", "positions")
      }
      foot={
        canStart ? (
          <>
            <ModeChoice
              value={mode}
              onChange={setMode}
              label="Mode for this session"
            />
            <StartButton
              data-testid={quick ? "start-quick-review-btn" : undefined}
              disabled={startDisabled}
              onClick={start}
            >
              {startWords}
            </StartButton>
            {quick || !quotaNote ? null : (
              <p className="pn-note">{quotaNote}</p>
            )}
          </>
        ) : null
      }
    >
      {quick ? (
        <>
          {quickSlots.length > 0 ? (
            <PositionList
              slots={quickSlots}
              nextIndex={0}
              label={`${pluralize(quickCount, "review position", "review positions")} queued for quick review`}
            />
          ) : null}
          {quickNote}
        </>
      ) : displayTiles.length > 0 ? (
        <PositionList
          slots={slots}
          nextIndex={nextIndex}
          label={`${pluralize(displayTiles.length, "position", "positions")}, each hidden until you finish it`}
          onPeek={(slot) =>
            setPeekFen(slot.finished ? (slot.fen ?? null) : null)
          }
        />
      ) : (
        <Choice
          label="Session length"
          value={String(sessionMinutes)}
          onChange={(next) => setSessionMinutes(Number(next))}
          options={SESSION_LENGTHS.map((mins) => ({
            value: String(mins),
            label: `${mins} min`,
          }))}
          fill
        />
      )}
    </Panel>
  );

  return (
    <div className="scr sb-page co-page sb-today">
      <AppBar
        variant="app"
        current="today"
        session={session}
        search={search}
        consistency={consistency}
        onSignIn={() => void handleSignIn()}
        onSignOut={onSignOut}
        busyAction={busy}
      />

      <main className="sb-main">
        {notice ? (
          <div className="co-notice" role="status">
            <p>{notice}</p>
            <Button size="sm" variant="quiet" onClick={() => setNotice(null)}>
              Dismiss
            </Button>
          </div>
        ) : null}

        {loading ? (
          <section role="status" aria-busy="true">
            <PageHead title="Today" />
            <span className="sr-only">Loading today&apos;s session…</span>
          </section>
        ) : error ? (
          <>
            <PageHead title="Today" />
            <ErrorState
              title="Could not load Today"
              message={error}
              onRetry={() => setReloadTick((n) => n + 1)}
            />
          </>
        ) : session.kind === "SIGNED_OUT" && !fixturePreset ? (
          <>
            <PageHead title="Today" />
            <TableLayout
              board={
                <TableBoard
                  position={null}
                  label="The pieces, ready to start"
                  onPlay={() => void handleStartGuest()}
                />
              }
            >
              <Panel
                id="hero-h"
                title="Calculate before the engine speaks"
                foot={
                  <>
                    <StartButton
                      disabled={busy !== null}
                      onClick={() => void handleStartGuest()}
                    >
                      Try a position
                    </StartButton>
                    <p className="pn-note">
                      No account needed.{" "}
                      <button
                        type="button"
                        className="deck-link"
                        disabled={busy !== null}
                        onClick={() => void handleSignIn()}
                      >
                        Sign in
                      </button>
                    </p>
                  </>
                }
              />
            </TableLayout>
          </>
        ) : model ? (
          <>
            <PageHead
              title="Today"
              sub={model.dateLabel}
              views={
                newcomer ? null : (
                  <ViewSwitch
                    label="Session"
                    testId="today-session-mode"
                    value={studyMode}
                    onChange={(next) => {
                      setPeekFen(null);
                      setStudyMode(next);
                    }}
                    options={[
                      {
                        value: "deep",
                        label: "Deep session",
                        testId: "today-mode-deep",
                      },
                      {
                        value: "quick",
                        label: "Quick review",
                        count: quickCount,
                        testId: "today-mode-quick",
                      },
                    ]}
                  />
                )
              }
            />
            <TableLayout
              board={
                <TableBoard
                  position={peekFen ? { fen: peekFen } : null}
                  label={
                    peekFen
                      ? "A position you finished"
                      : "The pieces, ready to start"
                  }
                  onPlay={
                    canStart && !startsImport && !peekFen && !startDisabled
                      ? start
                      : undefined
                  }
                />
              }
            >
              {!quick && nothingToStart ? importPanel : sessionPanel}

              {model.openRun ? (
                <p className="tb-note">
                  <span>
                    Unfinished position from{" "}
                    {formatShortDateTime(model.openRun.startedAt)}
                  </span>
                  <LinkButton
                    size="sm"
                    href={buildAppHref(
                      `/session/${encodeURIComponent(model.openRun.runId)}`,
                      search,
                    )}
                  >
                    Continue
                  </LinkButton>
                </p>
              ) : null}
              {model.isGuest ? (
                <p className="tb-note">
                  <span>Saved on this device only</span>
                  <Button
                    size="sm"
                    disabled={busy === "signin"}
                    onClick={() => void handleSignIn()}
                  >
                    Create account
                  </Button>
                </p>
              ) : null}

              {model.games.length > 0 ? (
                <Panel
                  id="gm-h"
                  title="Your games"
                  aside={
                    <LinkButton size="sm" variant="quiet" href={gamesHref}>
                      {model.momentsWaiting > 0
                        ? `${pluralize(model.momentsWaiting, "position", "positions")} waiting`
                        : "All games"}
                    </LinkButton>
                  }
                >
                  <List>
                    {model.games.map((g) => (
                      <GameRow key={g.id} game={g} />
                    ))}
                  </List>
                </Panel>
              ) : nothingToStart ? null : (
                importPanel
              )}
            </TableLayout>
          </>
        ) : null}
      </main>
    </div>
  );
}
