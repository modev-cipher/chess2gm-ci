import { useEffect, useState, type FormEvent, type MouseEvent } from "react";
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
import { Board } from "../components/Board";
import { Button, LinkButton } from "../components/Button";
import { ErrorState } from "../components/ErrorState";
import { GameRow } from "../components/GameRow";
import { PlayIcon, RepeatIcon } from "../components/Icons";
import {
  Chevron,
  FaceDownSlots,
  ModeSeg,
  PageHead,
  WeekStrip,
  type SlotView,
} from "../components/PageParts";
import type { TodayQueueItem, TodayViewModel } from "../dev/fixtures";
import {
  clearStoredCommandKey,
  getOrCreateCommandKey,
  loadSessionQueue,
  loadWorkbenchPrefs,
  saveRunStart,
  saveSessionQueue,
  useWorkbenchPrefs,
  type SessionQueueEntry,
} from "../features/capture/localStore";
import { computeReviewCapWindow } from "../features/study/studyPrefs";
import {
  formatLongDate,
  formatShortDateTime,
  modeLabel,
  pluralize,
} from "../lib/format";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";

const SESSION_LENGTHS = [15, 25, 45] as const;
const RECENT_GAMES = 3;

const MODE_ABOUT: Record<AssistanceMode, string> = {
  GUIDED: "Moves checked as you go; your last moves drawn.",
  STANDARD:
    "Moves checked; each move flashes once, the line stays in your head.",
  STRICT_OTB: "Like over the board: nothing checked or drawn until you submit.",
};

const FAN_FENS = [
  "r3k3/5pp1/8/3N4/8/8/8/R3K3 w - - 0 1",
  "3q2k1/8/2n5/4p3/4P3/5N2/8/6K1 w - - 0 1",
  "8/7k/4B1p1/5Q2/8/1r6/2K5/8 w - - 0 1",
] as const;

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
  const [importOpen, setImportOpen] = useState(false);
  const [importPlatform, setImportPlatform] = useState<"LICHESS" | "CHESS_COM">(
    "LICHESS",
  );
  const [importUser, setImportUser] = useState("");
  const [importStatus, setImportStatus] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [reloadTick, setReloadTick] = useState(0);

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

  const handleImportSubmit = async (event: FormEvent) => {
    event.preventDefault();
    const trimmed = importUser.trim();
    if (!trimmed) return;
    setBusy("import");
    setImportStatus(null);
    try {
      await startGameImport(importPlatform, trimmed);
      setImportStatus("Import queued. Your games will appear once fetched.");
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

  const handleStartClick = async (event: MouseEvent<HTMLAnchorElement>) => {
    if (fixturePreset) return;
    if (busy !== null) {
      event.preventDefault();
      return;
    }
    if (freeQuotaExhausted) {
      event.preventDefault();
      setNotice(
        `Daily free limit reached (${entitlement?.features.dailyAuditsUsed} of ${entitlement?.features.dailyAuditLimit} positions). Upgrade to Pro or come back tomorrow.`,
      );
      return;
    }

    const personalItems = liveSources?.personal.items ?? [];
    const personalQueue = personalItems.filter((i) => !i.attempted);

    event.preventDefault();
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
      onOpen: open,
    };
  });
  const reviewSlots = displayTiles.filter(
    (t) => t.kind === "Review" && !t.finished,
  ).length;
  const anyFinished = displayTiles.some((t) => t.finished);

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
  const showReviews = totalDueReviews > 0 || (model?.keptReady ?? 0) > 0;
  const habit =
    !prefs.hideStreaks &&
    consistency?.enabled &&
    consistency.currentTargetDays !== null
      ? {
          active: consistency.currentWeekActiveDays,
          target: consistency.currentTargetDays,
          streak: consistency.currentStreakWeeks,
        }
      : null;
  const bottomCardCount = 1 + (showReviews ? 1 : 0) + (habit ? 1 : 0);
  const gridCols =
    bottomCardCount === 3
      ? "co-grid co-grid-3"
      : bottomCardCount === 2
        ? "co-grid co-grid-2"
        : "co-grid";
  const progressHref = buildAppHref("/progress", search);
  const gamesHref = buildAppHref("/games", search);
  const trainSettingsHref = buildAppHref("/settings?tab=train", search);

  const quickSlots: SlotView[] = Array.from(
    { length: Math.min(capWindow.visibleCount, 5) },
    () => ({
      kind: "Review" as const,
      finished: false,
    }),
  );

  const quickCapSummary =
    capWindow.totalDue === 0
      ? "No reviews due right now. Finished positions return here at growing intervals."
      : capWindow.summaryText;

  const handleQuickReviewStart = async (
    event: MouseEvent<HTMLAnchorElement>,
  ) => {
    if (fixturePreset) return;
    if (busy !== null) {
      event.preventDefault();
      return;
    }
    if (freeQuotaExhausted) {
      event.preventDefault();
      setNotice(
        `Daily free limit reached (${entitlement?.features.dailyAuditsUsed} of ${entitlement?.features.dailyAuditLimit} positions). Upgrade to Pro or come back tomorrow.`,
      );
      return;
    }
    event.preventDefault();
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
          "No review positions available right now. Import games or start a Deep Workbench block.",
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

  const countParts: string[] = [];
  if (displayTiles.length > 0) {
    countParts.push(pluralize(displayTiles.length, "position", "positions"));
    if (reviewSlots > 0) {
      countParts.push(pluralize(reviewSlots, "review", "reviews"));
    }
    countParts.push("pause anytime");
  }

  const importForm = (
    <form className="co-connect" onSubmit={(e) => void handleImportSubmit(e)}>
      <div className="seg" role="group" aria-label="Platform">
        <button
          type="button"
          aria-pressed={importPlatform === "LICHESS"}
          onClick={() => setImportPlatform("LICHESS")}
        >
          Lichess
        </button>
        <button
          type="button"
          aria-pressed={importPlatform === "CHESS_COM"}
          onClick={() => setImportPlatform("CHESS_COM")}
        >
          Chess.com
        </button>
      </div>
      <input
        aria-label="Username"
        placeholder="Your username"
        autoComplete="off"
        spellCheck={false}
        value={importUser}
        onChange={(e) => setImportUser(e.target.value)}
      />
      <Button
        type="submit"
        size="sm"
        disabled={busy === "import" || !importUser.trim()}
      >
        Import
      </Button>
      {importStatus ? (
        <p className="co-line" role="status">
          {importStatus}
        </p>
      ) : null}
    </form>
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
          <>
            <PageHead title="Today" />
            <section className="co-card" role="status" aria-busy="true">
              <span className="sr-only">Loading today&apos;s session…</span>
              <div className="co-skel" aria-hidden="true">
                <i />
                <i />
                <i />
              </div>
            </section>
          </>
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
            <PageHead title="Today" sub="Still-board calculation workbench" />
            <section className="co-card ui-card co-empty-ramp">
              <p className="co-empty-k">First position</p>
              <h2 className="co-empty-t">
                Calculate a position before the engine speaks
              </h2>
              <p className="co-empty-body">
                Start immediately as a guest on this device, sign in to sync
                across devices, or link your Lichess or Chess.com games.
              </p>
              <div className="co-panel-actions">
                <Button
                  variant="primary"
                  disabled={busy !== null}
                  onClick={() => void handleStartGuest()}
                >
                  Start a blind calculation
                </Button>
                <Button
                  size="sm"
                  disabled={busy !== null}
                  onClick={() => void handleSignIn()}
                >
                  Sign in
                </Button>
                <LinkButton
                  size="sm"
                  variant="quiet"
                  href={buildAppHref("/games", search)}
                >
                  Link Lichess or Chess.com
                </LinkButton>
              </div>
            </section>
          </>
        ) : model ? (
          <>
            <PageHead
              title="Today"
              sub={model.dateLabel}
              tool={
                <LinkButton
                  size="sm"
                  variant="quiet"
                  href={buildAppHref("/archive", search)}
                >
                  Past receipts
                </LinkButton>
              }
            />

            <section
              className="co-card ui-card-hero co-hero"
              aria-labelledby="hero-h"
            >
              <div className="co-hero-top">
                <div
                  className="ui-seg co-study-switch"
                  role="group"
                  aria-label="Study session mode"
                  data-testid="today-session-mode"
                >
                  <button
                    type="button"
                    data-testid="today-mode-deep"
                    aria-pressed={studyMode === "deep"}
                    onClick={() => setStudyMode("deep")}
                  >
                    <span>Deep Workbench</span>
                    <span className="co-study-dur">20–30 min</span>
                  </button>
                  <button
                    type="button"
                    data-testid="today-mode-quick"
                    aria-pressed={studyMode === "quick"}
                    onClick={() => setStudyMode("quick")}
                  >
                    <span className="co-study-title">
                      <span>Quick Review</span>
                      {capWindow.visibleCount > 0 ? (
                        <span className="co-study-n">
                          {capWindow.visibleCount}
                        </span>
                      ) : null}
                    </span>
                    <span className="co-study-dur">8–12 min</span>
                  </button>
                </div>

                {studyMode === "quick" ? (
                  <a
                    className="co-cap-link"
                    href={trainSettingsHref}
                    onClick={(e) => {
                      if (
                        e.metaKey ||
                        e.ctrlKey ||
                        e.shiftKey ||
                        e.altKey ||
                        e.button !== 0
                      ) {
                        return;
                      }
                      e.preventDefault();
                      navigate(trainSettingsHref);
                    }}
                  >
                    Cap:{" "}
                    {prefs.dailyReviewCap === null
                      ? "Unlimited"
                      : `${prefs.dailyReviewCap}/day`}
                  </a>
                ) : null}
              </div>

              {studyMode === "deep" ? (
                <div>
                  <div className="co-hero-h">
                    <h2 id="hero-h">
                      {model.isGuest ? "Your first session" : "Today’s session"}
                    </h2>
                    {countParts.length > 0 ? (
                      <span>{countParts.join(" · ")}</span>
                    ) : null}
                  </div>
                  {displayTiles.length > 0 ? (
                    <>
                      <FaceDownSlots
                        slots={slots}
                        nextIndex={nextIndex}
                        label={`${pluralize(displayTiles.length, "position", "positions")}, each hidden until you finish it`}
                      />
                      <p className="co-line">
                        Each one stays hidden until you finish it.
                      </p>
                    </>
                  ) : isPro ? (
                    <div className="co-panel">
                      <p className="co-line">Session length</p>
                      <div
                        className="seg"
                        role="group"
                        aria-label="Session length"
                      >
                        {SESSION_LENGTHS.map((mins) => (
                          <button
                            key={mins}
                            type="button"
                            aria-pressed={sessionMinutes === mins}
                            onClick={() => setSessionMinutes(mins)}
                          >
                            {mins} min
                          </button>
                        ))}
                      </div>
                    </div>
                  ) : (
                    <div className="co-empty-inline">
                      <p className="co-line">
                        No positions queued in your daily deck yet. Link your
                        Lichess or Chess.com handle for personal moments, or
                        open Focus Drills.
                      </p>
                      <div className="co-panel-actions">
                        <LinkButton
                          size="sm"
                          href={buildAppHref("/games", search)}
                        >
                          Link games
                        </LinkButton>
                        <LinkButton
                          size="sm"
                          variant="quiet"
                          href={buildAppHref("/drills", search)}
                        >
                          Browse Focus Drills
                        </LinkButton>
                      </div>
                    </div>
                  )}
                </div>
              ) : (
                <div className="co-quick" data-testid="today-quick-panel">
                  <div className="co-hero-h">
                    <h2 id="hero-h">Quick review</h2>
                    <span>
                      {capWindow.visibleCount > 0
                        ? `${pluralize(capWindow.visibleCount, "position", "positions")} ready · capped to prevent burnout`
                        : "Spaced review & mistake queue"}
                    </span>
                  </div>

                  {quickSlots.length > 0 ? (
                    <FaceDownSlots
                      slots={quickSlots}
                      nextIndex={0}
                      label={`${pluralize(capWindow.visibleCount, "review position", "review positions")} queued for quick review`}
                    />
                  ) : (
                    <div className="co-quick-empty">
                      <RepeatIcon />
                      <p className="co-line">
                        All caught up. Your spaced reviews surface here as
                        intervals mature.
                      </p>
                    </div>
                  )}

                  <p
                    className="co-quick-cap"
                    data-testid="quick-review-cap-note"
                  >
                    {quickCapSummary}
                  </p>

                  {totalDueReviews > 0 ? (
                    <dl className="co-quick-stats">
                      {model.dueReviews.retention > 0 ? (
                        <div>
                          <dt>Same position</dt>
                          <dd>{model.dueReviews.retention}</dd>
                        </div>
                      ) : null}
                      {model.dueReviews.transfer > 0 ? (
                        <div>
                          <dt>Related position</dt>
                          <dd>{model.dueReviews.transfer}</dd>
                        </div>
                      ) : null}
                      {model.dueReviews.maintenance > 0 ? (
                        <div>
                          <dt>Kept position</dt>
                          <dd>{model.dueReviews.maintenance}</dd>
                        </div>
                      ) : null}
                    </dl>
                  ) : null}
                </div>
              )}

              <div className="co-hero-act">
                <ModeSeg
                  value={mode}
                  onChange={setMode}
                  label="Mode for this session"
                  fill
                />
                <p className="co-mode-line">{MODE_ABOUT[mode]}</p>

                {freeQuotaExhausted ? (
                  <p className="co-line" role="status">
                    Daily free limit reached (
                    {entitlement?.features.dailyAuditsUsed} of{" "}
                    {entitlement?.features.dailyAuditLimit} positions used
                    today).
                  </p>
                ) : null}

                {studyMode === "quick" ? (
                  capWindow.visibleCount > 0 || canStartSession ? (
                    <LinkButton
                      variant="primary"
                      className="co-block"
                      data-testid="start-quick-review-btn"
                      href={startHref}
                      onClick={(e) => void handleQuickReviewStart(e)}
                    >
                      <span className="sb-i" aria-hidden="true">
                        <PlayIcon />
                      </span>
                      {busy === "quick-review"
                        ? "Starting…"
                        : capWindow.visibleCount > 0
                          ? `Start quick review (${capWindow.visibleCount})`
                          : "Start short warm-up"}
                    </LinkButton>
                  ) : (
                    <Button
                      variant="primary"
                      className="co-block"
                      onClick={() => setStudyMode("deep")}
                    >
                      Switch to Deep Workbench
                    </Button>
                  )
                ) : canStartSession ? (
                  <LinkButton
                    variant="primary"
                    className="co-block"
                    href={startHref}
                    onClick={(e) => void handleStartClick(e)}
                  >
                    <span className="sb-i" aria-hidden="true">
                      <PlayIcon />
                    </span>
                    {busy === "start"
                      ? "Starting…"
                      : anyFinished
                        ? "Continue session"
                        : model.startLabel}
                  </LinkButton>
                ) : (
                  <>
                    <p className="co-line" role="status">
                      No new positions right now. Import games to train on your
                      own moments.
                    </p>
                    <Button
                      variant="primary"
                      className="co-block"
                      aria-expanded={importOpen}
                      onClick={() => setImportOpen(true)}
                    >
                      Import games to start
                    </Button>
                  </>
                )}
              </div>

              {model.openRun ? (
                <p className="co-hero-foot">
                  <span className="co-grow">
                    <b>Unfinished position.</b> {modeLabel(model.openRun.mode)}{" "}
                    · Started {formatShortDateTime(model.openRun.startedAt)}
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
                <p className="co-hero-foot">
                  <span className="co-grow">
                    <b>Saved on this device only.</b> An account keeps it on any
                    device.
                  </span>
                  <Button
                    size="sm"
                    disabled={busy === "signin"}
                    onClick={() => void handleSignIn()}
                  >
                    Create account
                  </Button>
                </p>
              ) : null}
              {!showReviews ? (
                <p className="co-hero-foot quiet">
                  <RepeatIcon />
                  <span>
                    <b>No reviews due.</b> They start a few days after you
                    finish a position.
                  </span>
                </p>
              ) : null}
            </section>

            <div className={gridCols}>
              {showReviews ? (
                <section className="co-card co-stack" aria-labelledby="rv-h">
                  <div className="co-card-h">
                    <h2 className="co-card-t" id="rv-h">
                      Reviews
                    </h2>
                    {totalDueReviews > 0 ? (
                      <span className="co-chip">{totalDueReviews} due</span>
                    ) : null}
                  </div>
                  <ul className="co-list">
                    {model.dueReviews.retention > 0 ? (
                      <li>
                        <span>Same position</span>
                        <b>{model.dueReviews.retention}</b>
                      </li>
                    ) : null}
                    {model.dueReviews.transfer > 0 ? (
                      <li>
                        <span>Related position</span>
                        <b>{model.dueReviews.transfer}</b>
                      </li>
                    ) : null}
                    {model.dueReviews.maintenance > 0 ? (
                      <li>
                        <span>Kept position</span>
                        <b>{model.dueReviews.maintenance}</b>
                      </li>
                    ) : null}
                  </ul>
                  {model.keptReady > 0 ? (
                    <div className="co-card-foot">
                      <span>
                        {pluralize(
                          model.keptReady,
                          "kept position",
                          "kept positions",
                        )}{" "}
                        ready
                      </span>
                      {firstKept ? (
                        <Button
                          size="sm"
                          disabled={busy === `kept-${firstKept.itemId}`}
                          onClick={() => void handleStartKept(firstKept)}
                        >
                          {busy === `kept-${firstKept.itemId}`
                            ? "Starting…"
                            : "Practise"}
                        </Button>
                      ) : null}
                    </div>
                  ) : (
                    <p className="co-card-foot">
                      Positions you finished, back at growing intervals.
                    </p>
                  )}
                </section>
              ) : null}

              {habit ? (
                <a
                  className="co-card co-stack"
                  href={progressHref}
                  aria-labelledby="wk-h"
                  onClick={(e) => {
                    if (
                      e.metaKey ||
                      e.ctrlKey ||
                      e.shiftKey ||
                      e.altKey ||
                      e.button !== 0
                    ) {
                      return;
                    }
                    e.preventDefault();
                    navigate(progressHref);
                  }}
                >
                  <div className="co-card-h">
                    <h2 className="co-card-t" id="wk-h">
                      This week
                    </h2>
                    <span className="co-go">
                      Progress
                      <Chevron />
                    </span>
                  </div>
                  <div className="co-habit">
                    <div className="co-habit-top">
                      <b>{habit.active}</b>
                      <span>
                        of {habit.target} {habit.target === 1 ? "day" : "days"}
                      </span>
                    </div>
                    <WeekStrip
                      activeDays={habit.active}
                      targetDays={habit.target}
                    />
                  </div>
                  <p className="co-card-foot">
                    {habit.streak > 0
                      ? `${habit.streak}-week streak`
                      : "Any finished position counts as a day."}
                  </p>
                </a>
              ) : null}

              {model.games.length > 0 ? (
                <section className="co-card co-stack" aria-labelledby="gm-h">
                  <div className="co-card-h">
                    <h2 className="co-card-t" id="gm-h">
                      Your games
                    </h2>
                    <LinkButton
                      size="sm"
                      variant="quiet"
                      className="co-go"
                      href={gamesHref}
                    >
                      Games
                      <Chevron />
                    </LinkButton>
                  </div>
                  <ul className="co-glist compact">
                    {model.games.map((g) => (
                      <GameRow key={g.id} game={g} />
                    ))}
                  </ul>
                  <p className="co-card-foot">
                    {model.momentsWaiting > 0
                      ? `${pluralize(model.momentsWaiting, "position", "positions")} from your games waiting`
                      : "New positions appear after analysis."}
                  </p>
                </section>
              ) : (
                <section
                  className="co-card co-games-card"
                  aria-labelledby="gm-h"
                >
                  <div>
                    <h2 className="co-card-t" id="gm-h">
                      Connect your games
                    </h2>
                    <p className="co-line mt-8">
                      Train on decisions from your own Lichess or Chess.com
                      games.
                    </p>
                    <Button
                      size="sm"
                      aria-expanded={importOpen}
                      className="mt-16"
                      onClick={() => setImportOpen((v) => !v)}
                    >
                      Connect
                    </Button>
                  </div>
                  <div className="co-fan" aria-hidden="true">
                    {FAN_FENS.map((fen) => (
                      <Board key={fen} fen={fen} label="" />
                    ))}
                  </div>
                  {importOpen ? importForm : null}
                </section>
              )}
            </div>
          </>
        ) : null}
      </main>
    </div>
  );
}
