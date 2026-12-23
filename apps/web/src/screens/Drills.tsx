import { useCallback, useEffect, useRef, useState } from "react";
import {
  ApiClientError,
  closeBenchmark,
  createPlan,
  fetchBenchmarkResults,
  fetchBenchmarkStatus,
  fetchEntitlement,
  fetchKept,
  fetchLessonByTheme,
  fetchLessons,
  fetchPersonalPositions,
  fetchRepertoireMoves,
  makeCommandKey,
  nextBenchmarkItem,
  removeKeptPosition,
  startBenchmark,
  startLessonItemRun,
  startNextPractice,
  startPlanSlotRun,
  startRun,
} from "../api/client";
import type {
  BenchmarkResultView,
  BenchmarkStatus,
  EntitlementView,
  KeptListResponse,
  LessonCatalogItem,
  LessonView,
  PersonalListResponse,
  PlanResponse,
  SessionState,
} from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Board } from "../components/Board";
import { Button, LinkButton } from "../components/Button";
import { ModeChoice, StartButton, Tabs } from "../components/Controls";
import { ErrorState } from "../components/ErrorState";
import {
  EyeIcon,
  GamesNavIcon,
  NoteIcon,
  ReceiptIcon,
} from "../components/Icons";
import { Panel, TableLayout } from "../components/Layout";
import { List, ListRow } from "../components/ListRow";
import { PageHead, ProChip } from "../components/PageParts";
import { Scene, type Position } from "../components/Scene";
import { TableBoard } from "../components/TableBoard";
import {
  loadActiveBenchmark,
  loadWorkbenchPrefs,
  saveActiveBenchmark,
  saveRunStart,
  saveSessionQueue,
  type ActiveBenchmarkSession,
  type SessionQueueEntry,
} from "../features/capture/localStore";
import { assistanceSpec } from "../features/capture/visualPolicy";
import { DrillsOpeningsPanel } from "../features/drills/DrillsOpeningsPanel";
import {
  DRILLS_TAB_IDS,
  buildDrillsTabHref,
  parseDrillsTab,
  type DrillsTabId,
} from "../features/study/studyPrefs";
import {
  formatDayMonth,
  modeLabel,
  pluralize,
  skillLabel,
} from "../lib/format";
import { DRILL_EXAMPLES, type DrillExampleId } from "../lib/drillExamples";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";
import { useConsistency } from "../lib/useConsistency";

interface DrillSpec {
  id: DrillExampleId;
  title: string;
  line: string;
  proFeature?: "playOut";
  excludesStrict?: boolean;
}

// Only expose drills whose runtime UI and selection are implemented end-to-end.
// Play-Out requires a dedicated PLAY_OUT exercise and is launched from the Receipt.
const DRILLS: readonly DrillSpec[] = [
  {
    id: "MIXED",
    title: "Mixed",
    line: "Anything can come up, like a real game.",
  },
  {
    id: "NEXT_MOVE",
    title: "Next move",
    line: "One position, one decision.",
  },
  {
    id: "FIND_THE_WIN",
    title: "Find the win",
    line: "You’re winning. Prove it.",
  },
  {
    id: "RESOURCE_HUNT",
    title: "Resource hunt",
    line: "It looks lost. Stay in the game.",
  },
  {
    id: "CLEAN_CONVERSION",
    title: "Clean conversion",
    line: "You’re better. Allow no counterplay.",
  },
];

const ASK_MODES: readonly AssistanceMode[] = ["GUIDED", "STANDARD"];

/** The first move of a lesson's line, drawn in the product's blue. */
function firstMoveArrow(uci: string | undefined): Position["arrows"] {
  return uci
    ? [
        {
          from: uci.slice(0, 2),
          to: uci.slice(2, 4),
          kind: "coach",
          delay: 440,
        },
      ]
    : undefined;
}

function drillTitle(id: string | null): string {
  return DRILLS.find((d) => d.id === id)?.title ?? "Mixed";
}

export function Drills({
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
  const [askFor, setAskFor] = useState<DrillSpec["id"] | null>(null);

  const [entitlement, setEntitlement] = useState<EntitlementView | null>(null);
  const [plan, setPlan] = useState<PlanResponse | null>(null);
  const [personal, setPersonal] = useState<PersonalListResponse>({ items: [] });
  const [kept, setKept] = useState<KeptListResponse>({ keptPositions: [] });
  const [benchStatus, setBenchStatus] = useState<BenchmarkStatus | null>(null);
  const [benchResults, setBenchResults] = useState<BenchmarkResultView[]>([]);
  const [activeBench, setActiveBench] = useState<ActiveBenchmarkSession | null>(
    () => loadActiveBenchmark(),
  );

  const [lessonsCatalog, setLessonsCatalog] = useState<LessonCatalogItem[]>([]);
  const [lesson, setLesson] = useState<LessonView | null>(null);
  const [openLessonTheme, setOpenLessonTheme] = useState<string | null>(null);
  const [lessonBoardIdx, setLessonBoardIdx] = useState(0);
  const [lessonError, setLessonError] = useState<string | null>(null);
  const [openingsCount, setOpeningsCount] = useState<number>(0);

  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [confirmAbandonBench, setConfirmAbandonBench] = useState(false);
  const [reloadTick, setReloadTick] = useState(0);
  const [peeked, setPeeked] = useState<DrillExampleId | null>("MIXED");

  const planCmdRef = useRef<string | null>(null);
  const lessonGenRef = useRef(0);
  const askRef = useRef<HTMLDivElement>(null);

  const activeTab: DrillsTabId = parseDrillsTab(
    search,
    typeof window !== "undefined" ? window.location.hash : "",
  );

  const selectTab = (tab: DrillsTabId) => {
    navigate(buildDrillsTabHref(tab, search), { replace: true });
  };

  const isBlocked = (drill: DrillSpec, m: AssistanceMode): boolean =>
    Boolean(drill.excludesStrict && !assistanceSpec(m).allowsEvalBarDrill);

  const changeMode = (next: AssistanceMode) => {
    setMode(next);
    if (assistanceSpec(next).allowsEvalBarDrill) setAskFor(null);
  };

  useEffect(() => {
    if (!askFor) return;
    requestAnimationFrame(() => {
      askRef.current?.querySelector<HTMLButtonElement>("button")?.focus();
    });
  }, [askFor]);

  const loadAll = useCallback(
    async (signal?: AbortSignal) => {
      setLoading(true);
      setError(null);
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../dev/fixtures");
        if (signal?.aborted) return;
        const data = fx.getFixtureTrainData(fixturePreset, "w");
        setEntitlement(data.entitlement);
        setPlan(data.plan);
        setPersonal(data.personal);
        setKept(data.kept);
        setLessonsCatalog(data.lessons);
        setLesson(data.lesson);
        setBenchStatus(data.benchmarkStatus);
        setBenchResults(data.benchmarkResults);
        setOpeningsCount(data.repertoireMoves.length);
        setLoading(false);
        return;
      }

      if (session.kind === "SIGNED_OUT") {
        setLoading(false);
        return;
      }

      try {
        const [
          entRes,
          personalRes,
          keptRes,
          bStatusRes,
          bResultsRes,
          lessonsRes,
          repMovesRes,
        ] = await Promise.all([
          fetchEntitlement(signal).catch(() => null),
          fetchPersonalPositions(signal),
          fetchKept(signal),
          fetchBenchmarkStatus(signal),
          fetchBenchmarkResults(signal),
          fetchLessons(signal).catch(() => ({ lessons: [] })),
          fetchRepertoireMoves("w", signal).catch(() => []),
        ]);
        if (signal?.aborted) return;
        setEntitlement(entRes);
        setPersonal(personalRes);
        setKept(keptRes);
        setBenchStatus(bStatusRes);
        setBenchResults(bResultsRes);
        setLessonsCatalog(lessonsRes.lessons);
        setOpeningsCount(repMovesRes.length);
      } catch (err) {
        if (signal?.aborted) return;
        setError(
          err instanceof ApiClientError
            ? err.message
            : "Could not load training options.",
        );
      } finally {
        if (!signal?.aborted) setLoading(false);
      }
    },
    [session.kind, fixturePreset],
  );

  useEffect(() => {
    const controller = new AbortController();
    void loadAll(controller.signal);
    return () => controller.abort();
  }, [loadAll, reloadTick]);

  const isPro = entitlement?.tier === "PRO";
  const unattemptedPersonal = personal.items.filter((i) => !i.attempted);
  const pickablePosition = unattemptedPersonal[0] ?? personal.items[0] ?? null;
  const fallbackLessonItem = lesson?.practiceItems[0] ?? null;
  const mixedDrill = DRILLS.find((d) => d.id === "MIXED")!;

  const launchIntoSession = (
    run: Awaited<ReturnType<typeof startRun>>,
    label: string,
    source: "plan" | "personal" | "lesson" | "curated",
  ) => {
    saveRunStart(run);
    saveSessionQueue({
      sessionId: makeCommandKey("queue"),
      mode: run.mode,
      planId: plan?.planId ?? null,
      minutes: null,
      currentIndex: 0,
      entries: [
        {
          runId: run.runId,
          positionId: run.position.positionId,
          exerciseVersionId: null,
          drill: run.drill,
          purpose: run.runContext.purpose === "REVIEW" ? "REVIEW" : "PRACTICE",
          label,
          source,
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
  };

  const handleBuildAdaptivePlan = async () => {
    setNotice(null);
    if (!isPro) {
      navigate(buildAppHref("/plan", search));
      return;
    }
    if (!planCmdRef.current) {
      planCmdRef.current = makeCommandKey("plan");
    }
    setBusyKey("plan");
    try {
      const minutes = loadWorkbenchPrefs().sessionMinutes;
      const created = await createPlan(minutes, planCmdRef.current);
      planCmdRef.current = null;
      setPlan(created);
    } catch (err) {
      if (
        err instanceof ApiClientError &&
        !err.retryable &&
        err.status >= 400 &&
        err.status < 500
      ) {
        planCmdRef.current = null;
      }
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not build adaptive plan.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleStartAdaptivePlan = async () => {
    if (!plan || plan.slots.length === 0) return;
    setNotice(null);
    setBusyKey("plan-start");
    try {
      const planEntries: SessionQueueEntry[] = plan.slots.map((slot, idx) => ({
        runId: null,
        positionId: null,
        exerciseVersionId: slot.exerciseVersionId,
        drill: "MIXED",
        purpose: slot.purpose === "REVIEW" ? "REVIEW" : "PRACTICE",
        label: `Plan slot ${idx + 1}`,
        source: "plan",
        minutes: Math.max(
          2,
          Math.round(plan.minutes / Math.max(1, plan.slots.length)),
        ),
        planId: plan.planId,
        ordinal: slot.ordinal,
      }));
      const first = planEntries[0]!;
      const started = await startPlanSlotRun(plan.planId, first.ordinal!, {
        commandKey: makeCommandKey("plan-slot-run"),
        mode,
      });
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
      navigate(
        buildAppHref(
          `/session/${encodeURIComponent(started.runId)}?from=drills`,
          search,
        ),
      );
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start the adaptive plan.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleStartPick = async (
    item: PersonalListResponse["items"][number],
  ) => {
    setNotice(null);
    setBusyKey(`pick-${item.positionId}`);
    try {
      const run = await startRun({
        commandKey: makeCommandKey("pick"),
        positionId: item.positionId,
        exerciseVersionId: item.exerciseVersionId,
        mode,
        drill: "MIXED",
        linkedRunId: null,
        purpose: "PRACTICE",
      });
      launchIntoSession(run, "Moment from your games", "personal");
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start position.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleStartDrill = async (
    drill: DrillSpec,
    drillMode: AssistanceMode,
  ) => {
    setNotice(null);
    if (
      drill.proFeature &&
      entitlement &&
      !entitlement.features[drill.proFeature]
    ) {
      navigate(buildAppHref("/plan", search));
      return;
    }
    if (isBlocked(drill, drillMode)) {
      setAskFor((cur) => (cur === drill.id ? null : drill.id));
      return;
    }

    setAskFor(null);
    setBusyKey(`drill-${drill.id}`);
    try {
      if (pickablePosition) {
        const run = await startRun({
          commandKey: makeCommandKey("drill"),
          positionId: pickablePosition.positionId,
          exerciseVersionId: pickablePosition.exerciseVersionId,
          mode: drillMode,
          drill: drill.id,
          linkedRunId: null,
          purpose: pickablePosition.attempted ? "REVIEW" : "PRACTICE",
        });
        launchIntoSession(run, drill.title, "personal");
        return;
      }
      if (drill.id === "MIXED") {
        const started = await startNextPractice({
          commandKey: makeCommandKey("practice"),
          mode: drillMode,
        });
        launchIntoSession(started, drill.title, "curated");
        return;
      }
      if (lesson && fallbackLessonItem) {
        const run = await startLessonItemRun(
          lesson.lessonVersionId,
          fallbackLessonItem.ordinal,
          drillMode,
          makeCommandKey("lesson-run"),
        );
        launchIntoSession(run, `${lesson.title}, ${drill.title}`, "lesson");
        return;
      }
      setNotice(
        "No position is queued yet. Import games or open a lesson with practice items first.",
      );
    } catch (err) {
      if (
        err instanceof ApiClientError &&
        err.status === 422 &&
        err.code === "NO_CURATED_CONTENT"
      ) {
        setNotice(
          "No new positions right now. Import games to train on your own moments.",
        );
      } else {
        setNotice(
          err instanceof ApiClientError
            ? err.message
            : "Could not start drill.",
        );
      }
    } finally {
      setBusyKey(null);
    }
  };

  const handleOpenLesson = async (theme: string) => {
    const gen = ++lessonGenRef.current;
    setLessonError(null);
    setBusyKey(`lesson-${theme}`);
    try {
      const res = await fetchLessonByTheme(theme);
      if (lessonGenRef.current !== gen) return;
      setLesson(res);
      setLessonBoardIdx(0);
      setOpenLessonTheme(theme);
    } catch (err) {
      if (lessonGenRef.current !== gen) return;
      setLesson(null);
      setOpenLessonTheme(null);
      setLessonError(
        err instanceof ApiClientError
          ? err.status === 404
            ? "This lesson isn’t published yet."
            : err.message
          : "Could not load lesson.",
      );
    } finally {
      if (lessonGenRef.current === gen) {
        setBusyKey(null);
      }
    }
  };

  const toggleLesson = (theme: string) => {
    if (openLessonTheme === theme) {
      setOpenLessonTheme(null);
      return;
    }
    if (lesson?.theme === theme) {
      setLessonBoardIdx(0);
      setOpenLessonTheme(theme);
      return;
    }
    void handleOpenLesson(theme);
  };

  const openRecommendedLesson = (theme: string) => {
    selectTab("lessons");
    if (openLessonTheme !== theme) {
      if (lesson?.theme === theme) {
        setLessonBoardIdx(0);
        setOpenLessonTheme(theme);
      } else {
        void handleOpenLesson(theme);
      }
    }
    requestAnimationFrame(() =>
      document.getElementById(`lesson-${theme}`)?.scrollIntoView(),
    );
  };

  const handleStartLessonItem = async (
    targetLesson: LessonView,
    ordinal: number,
    label: string | null,
  ) => {
    setNotice(null);
    setBusyKey(`lesson-item-${ordinal}`);
    try {
      const run = await startLessonItemRun(
        targetLesson.lessonVersionId,
        ordinal,
        mode,
        makeCommandKey("lesson-item"),
      );
      launchIntoSession(run, label ?? targetLesson.title, "lesson");
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start this lesson item.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleStartKept = async (
    item: KeptListResponse["keptPositions"][number],
  ) => {
    if (!item.available || !item.positionId) return;
    setNotice(null);
    setBusyKey(`kept-start-${item.itemId}`);
    try {
      const run = await startRun({
        commandKey: makeCommandKey("kept-start"),
        positionId: item.positionId,
        exerciseVersionId: item.exerciseVersionId,
        mode,
        drill: item.drill ?? "MIXED",
        linkedRunId: null,
      });
      launchIntoSession(run, "Kept position", "personal");
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start kept position.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleRemoveKept = async (itemId: string) => {
    setBusyKey(`kept-${itemId}`);
    try {
      await removeKeptPosition(itemId);
      setKept((prev) => ({
        keptPositions: prev.keptPositions.filter((k) => k.itemId !== itemId),
      }));
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not remove kept position.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleStartBenchmark = async () => {
    setNotice(null);
    if (entitlement && !entitlement.features.benchmarks) {
      navigate(buildAppHref("/plan", search));
      return;
    }
    setBusyKey("bench-start");
    try {
      const res = await startBenchmark({
        commandKey: makeCommandKey("bench-start"),
        mode,
        deviceClass: "WEB",
      });
      const state: ActiveBenchmarkSession = {
        blockId: res.session.blockId,
        currentOrdinal: res.session.currentOrdinal,
        totalItems: res.session.totalItems,
        currentRunId: res.run.runId,
      };
      saveActiveBenchmark(state);
      setActiveBench(state);
      launchIntoSession(
        res.run,
        `Unseen test (${state.currentOrdinal + 1} of ${state.totalItems})`,
        "plan",
      );
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not start unseen benchmark test.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleNextBenchmark = async () => {
    const blockId = activeBench?.blockId ?? benchStatus?.openSessionBlockId;
    if (!blockId) return;
    setBusyKey("bench-next");
    setNotice(null);
    try {
      const res = await nextBenchmarkItem(
        blockId,
        makeCommandKey("bench-next"),
      );
      if (res.done || !res.run) {
        const closed = await closeBenchmark(blockId, {
          commandKey: makeCommandKey("bench-close"),
          abandoned: false,
        });
        saveActiveBenchmark(null);
        setActiveBench(null);
        setNotice(`Benchmark ${closed.state.toLowerCase()}.`);
        setReloadTick((n) => n + 1);
        return;
      }
      const nextState: ActiveBenchmarkSession = {
        blockId,
        currentOrdinal: res.currentOrdinal,
        totalItems: res.totalItems,
        currentRunId: res.run.runId,
      };
      saveActiveBenchmark(nextState);
      setActiveBench(nextState);
      launchIntoSession(
        res.run,
        `Unseen test (${res.currentOrdinal + 1} of ${res.totalItems})`,
        "plan",
      );
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Finish or resolve the active item before advancing the test.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const handleCloseBenchmark = async (abandoned: boolean) => {
    const blockId = activeBench?.blockId ?? benchStatus?.openSessionBlockId;
    if (!blockId) return;
    setBusyKey("bench-close");
    setNotice(null);
    try {
      const closed = await closeBenchmark(blockId, {
        commandKey: makeCommandKey("bench-close"),
        abandoned,
      });
      saveActiveBenchmark(null);
      setActiveBench(null);
      setConfirmAbandonBench(false);
      setNotice(`Benchmark ${closed.state.toLowerCase()}.`);
      setReloadTick((n) => n + 1);
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not close benchmark right now.",
      );
    } finally {
      setBusyKey(null);
    }
  };

  const planHref = buildAppHref("/plan", search);
  const openBlockId = activeBench?.blockId ?? benchStatus?.openSessionBlockId;
  const benchLocked = Boolean(entitlement && !entitlement.features.benchmarks);
  const benchStartable = Boolean(
    benchStatus?.unseenFormAvailable &&
    !(benchStatus.baselineExists && !benchStatus.retestAllowedNow),
  );
  const openLesson = lesson && openLessonTheme === lesson.theme ? lesson : null;
  const activeBoard = openLesson?.boards?.[lessonBoardIdx] ?? null;
  const keptReady = kept.keptPositions.filter(
    (k) => k.available && k.positionId,
  ).length;

  const lessonBoard: Position | null = activeBoard
    ? {
        fen: activeBoard.rootFen,
        arrows: firstMoveArrow(activeBoard.lines?.[0]?.[0]),
      }
    : null;

  const pick = unattemptedPersonal[0] ?? null;
  const pickBusy = pick
    ? busyKey === `pick-${pick.positionId}`
    : busyKey === "drill-MIXED";

  const tabsMeta: ReadonlyArray<{
    id: DrillsTabId;
    label: string;
    count: number | null;
  }> = [
    { id: "drills", label: "Focus Drills", count: DRILLS.length },
    {
      id: "lessons",
      label: "Lessons",
      count: lessonsCatalog.length > 0 ? lessonsCatalog.length : null,
    },
    {
      id: "openings",
      label: "Openings",
      count: openingsCount > 0 ? openingsCount : null,
    },
    {
      id: "benchmarks",
      label: "Benchmarks",
      count:
        benchResults.length > 0 ? benchResults.length : openBlockId ? 1 : null,
    },
    {
      id: "kept",
      label: "Kept",
      count: kept.keptPositions.length > 0 ? kept.keptPositions.length : null,
    },
  ];

  const modeFoot = (
    <ModeChoice value={mode} onChange={changeMode} label="Mode for drills" />
  );

  const drillRow = (d: DrillSpec) => {
    const locked = Boolean(
      d.proFeature && entitlement && !entitlement.features[d.proFeature],
    );
    const busy = busyKey === `drill-${d.id}`;
    const asking = askFor === d.id;
    const example = DRILL_EXAMPLES[d.id];
    return (
      <ListRow
        key={d.id}
        id={`d-${d.id}`}
        lead={
          <Scene
            position={example.position}
            from={example.from}
            size={example.size}
          />
        }
        title={
          <>
            {d.title}
            {locked ? <ProChip /> : null}
          </>
        }
        sub={busy ? "Starting…" : d.line}
        hint={locked ? "open" : "play"}
        picked={!pick && d.id === "MIXED"}
        href={locked ? planHref : undefined}
        onPress={() => void handleStartDrill(d, mode)}
        disabled={busy}
        expanded={d.excludesStrict ? asking : undefined}
        onPeek={() => setPeeked(d.id)}
      >
        {asking ? (
          <div className="rw-more co-ask" ref={askRef}>
            <p>
              {d.title} isn’t available in {modeLabel("STRICT_OTB")}. Pick a
              mode for this one.
            </p>
            <div className="co-panel-actions">
              {ASK_MODES.map((m) => (
                <Button
                  key={m}
                  size="sm"
                  onClick={() => void handleStartDrill(d, m)}
                >
                  Start in {modeLabel(m)}
                </Button>
              ))}
              <Button size="sm" variant="quiet" onClick={() => setAskFor(null)}>
                Cancel
              </Button>
            </div>
          </div>
        ) : null}
      </ListRow>
    );
  };

  const drillsPanel = (
    <>
      {plan ? (
        <Panel
          id="dr-plan"
          title="Your plan"
          aside={`${plan.minutes} min, ${pluralize(plan.slots.length, "position", "positions")}`}
        >
          {Array.isArray(plan.reasons) && plan.reasons.length > 0 ? (
            <p className="pn-note">{plan.reasons.join(". ")}</p>
          ) : null}
          <div className="co-panel-actions">
            {plan.slots.length > 0 ? (
              <Button
                size="sm"
                variant="primary"
                disabled={busyKey === "plan-start"}
                onClick={() => void handleStartAdaptivePlan()}
              >
                {busyKey === "plan-start" ? "Starting…" : "Start plan"}
              </Button>
            ) : null}
            {plan.recommendedLessons.map((rec) => (
              <Button
                key={rec.lessonVersionId}
                size="sm"
                variant="quiet"
                onClick={() => openRecommendedLesson(rec.theme)}
              >
                Lesson: {rec.title}
              </Button>
            ))}
          </div>
        </Panel>
      ) : null}
      <Panel id="g-drills" title="What do you want to train?" foot={modeFoot}>
        <List>
          {pick ? (
            <ListRow
              picked
              lead={
                <span className="tile">
                  <GamesNavIcon />
                </span>
              }
              title="From your own games"
              sub={
                pickBusy
                  ? "Starting…"
                  : `${pluralize(unattemptedPersonal.length, "position", "positions")} waiting`
              }
              hint="play"
              disabled={pickBusy}
              onPress={() => void handleStartPick(pick)}
              onPeek={() => setPeeked(null)}
            />
          ) : null}
          {DRILLS.map(drillRow)}
        </List>
      </Panel>
    </>
  );

  const lessonBody = openLesson ? (
    <section
      className="rw-more dr-lesson"
      aria-label={`${openLesson.title} lesson`}
    >
      {lessonBoard ? (
        <div className="tb-inline">
          <Board
            {...lessonBoard}
            label={`${openLesson.title} board ${lessonBoardIdx + 1}`}
          />
        </div>
      ) : null}
      {openLesson.summary ? <p>{openLesson.summary}</p> : null}
      {openLesson.sections?.map((s, idx) => (
        <div key={idx}>
          <h3>{s.heading}</h3>
          <p>{s.body}</p>
        </div>
      ))}
      {activeBoard?.caption ? <p>{activeBoard.caption}</p> : null}
      {openLesson.boards && openLesson.boards.length > 1 ? (
        <div className="co-panel-actions">
          <Button
            size="sm"
            disabled={lessonBoardIdx === 0}
            onClick={() => setLessonBoardIdx((i) => Math.max(0, i - 1))}
          >
            Previous board
          </Button>
          <Button
            size="sm"
            disabled={lessonBoardIdx >= openLesson.boards.length - 1}
            onClick={() =>
              setLessonBoardIdx((i) =>
                Math.min((openLesson.boards?.length ?? 1) - 1, i + 1),
              )
            }
          >
            Next board
          </Button>
        </div>
      ) : null}
      {openLesson.practiceItems.length > 0 ? (
        <div className="co-panel-actions">
          {openLesson.practiceItems.map((pi) => {
            const starting = busyKey === `lesson-item-${pi.ordinal}`;
            return (
              <Button
                key={pi.ordinal}
                size="sm"
                variant="primary"
                disabled={starting}
                onClick={() =>
                  void handleStartLessonItem(openLesson, pi.ordinal, pi.label)
                }
              >
                {starting
                  ? "Starting…"
                  : (pi.label ?? `Practice position ${pi.ordinal + 1}`)}
              </Button>
            );
          })}
        </div>
      ) : (
        <p>Reading only, for now.</p>
      )}
    </section>
  ) : null;

  const lessonsPanel = (
    <Panel
      id="g-lessons"
      title="Lessons"
      foot={lessonsCatalog.length > 0 ? modeFoot : null}
    >
      {lessonError ? <p className="pn-note err-text">{lessonError}</p> : null}
      {lessonsCatalog.length === 0 ? (
        <p className="pn-note">No lessons yet. They will appear here.</p>
      ) : (
        <List>
          {lessonsCatalog.map((item) => {
            const open = openLessonTheme === item.theme;
            const busy = busyKey === `lesson-${item.theme}`;
            return (
              <ListRow
                key={item.lessonVersionId}
                id={`lesson-${item.theme}`}
                lead={
                  <span className="tile">
                    <NoteIcon />
                  </span>
                }
                title={item.title}
                sub={
                  busy
                    ? "Loading…"
                    : `${skillLabel(item.skill)}, ${pluralize(item.boards, "board", "boards")}`
                }
                hint="open"
                expanded={open}
                disabled={busy}
                onPress={() => toggleLesson(item.theme)}
              >
                {open ? lessonBody : null}
              </ListRow>
            );
          })}
        </List>
      )}
    </Panel>
  );

  const benchTitle = benchLocked
    ? "Unseen test"
    : openBlockId
      ? "Unseen test in progress"
      : benchStatus?.baselineExists
        ? "Unseen retest"
        : "Unseen baseline test";
  const benchLine = benchLocked
    ? "Fixed conditions, positions you haven’t seen."
    : openBlockId
      ? activeBench
        ? `Position ${activeBench.currentOrdinal + 1} of ${activeBench.totalItems}. Resolve each item to advance.`
        : "An unseen test is currently open."
      : benchStartable
        ? `Ready to take, under fixed conditions. ${pluralize(benchStatus?.unseenFormCount ?? 0, "unseen test", "unseen tests")} left.`
        : benchStatus?.baselineExists && benchStatus.nextEligibleAt
          ? `Next retest eligible from ${formatDayMonth(benchStatus.nextEligibleAt)}.`
          : "No unseen form available right now.";

  const benchFoot = benchLocked ? (
    <LinkButton href={planHref}>
      Unlock tests <ProChip />
    </LinkButton>
  ) : openBlockId ? (
    <>
      <StartButton
        disabled={busyKey === "bench-next"}
        onClick={() => void handleNextBenchmark()}
      >
        {busyKey === "bench-next" ? "Loading…" : "Next item"}
      </StartButton>
      <div className="co-panel-actions">
        {activeBench?.currentRunId ? (
          <LinkButton
            size="sm"
            href={buildAppHref(
              `/session/${encodeURIComponent(activeBench.currentRunId)}?from=drills`,
              search,
            )}
          >
            Open current item
          </LinkButton>
        ) : null}
        <Button
          size="sm"
          variant="quiet"
          disabled={busyKey === "bench-close"}
          onClick={() => void handleCloseBenchmark(false)}
        >
          Close test
        </Button>
        {!confirmAbandonBench ? (
          <Button
            size="sm"
            variant="quiet"
            onClick={() => setConfirmAbandonBench(true)}
          >
            Abandon…
          </Button>
        ) : (
          <Button
            size="sm"
            disabled={busyKey === "bench-close"}
            onClick={() => void handleCloseBenchmark(true)}
          >
            Confirm abandon
          </Button>
        )}
      </div>
    </>
  ) : benchStartable ? (
    <>
      {modeFoot}
      <StartButton
        disabled={busyKey === "bench-start"}
        onClick={() => void handleStartBenchmark()}
      >
        {busyKey === "bench-start"
          ? "Starting…"
          : benchStatus?.baselineExists
            ? "Start retest"
            : "Start baseline"}
      </StartButton>
    </>
  ) : null;

  const benchmarksPanel = (
    <Panel id="unseen-tests" title={benchTitle} foot={benchFoot}>
      <p className="pn-note">{benchLine}</p>
      {benchResults.length > 0 ? (
        <>
          <h3 className="pn-sub">Results</h3>
          <List>
            {benchResults.map((res) => (
              <ListRow
                key={res.resultId}
                lead={
                  <span className="tile">
                    <ReceiptIcon />
                  </span>
                }
                title={
                  res.kind === "BASELINE"
                    ? "Baseline"
                    : res.kind === "RETEST"
                      ? "Retest"
                      : "Incomplete"
                }
                sub={`${formatDayMonth(res.createdAt)}, ${pluralize(res.servedMembers, "position", "positions")}${res.labelNote ? `, ${res.labelNote}` : ""}`}
                value={
                  res.figures ? (
                    <span className="gm-rating">
                      {res.figures.score}/{res.figures.maxScore}
                    </span>
                  ) : null
                }
              />
            ))}
          </List>
        </>
      ) : null}
    </Panel>
  );

  const keptPanel = (
    <Panel
      id="g-kept"
      title="Kept positions"
      aside={
        kept.keptPositions.length > 0
          ? `${keptReady} of ${kept.keptPositions.length} ready`
          : null
      }
      foot={keptReady > 0 ? modeFoot : null}
    >
      {kept.keptPositions.length === 0 ? (
        <p className="pn-note">
          Press Keep on a receipt and the position comes back here for review.
        </p>
      ) : (
        <List>
          {kept.keptPositions.map((k) => {
            const ready = Boolean(k.available && k.positionId);
            const starting = busyKey === `kept-start-${k.itemId}`;
            return (
              <ListRow
                key={k.itemId}
                lead={
                  <span className="tile">
                    <EyeIcon />
                  </span>
                }
                title={drillTitle(k.drill)}
                sub={
                  starting
                    ? "Starting…"
                    : `Kept ${formatDayMonth(k.keptAt)}, ${ready ? "ready" : "not ready yet"}`
                }
                hint={ready ? "play" : undefined}
                label={
                  ready
                    ? `Practice ${drillTitle(k.drill)}, kept ${formatDayMonth(k.keptAt)}`
                    : undefined
                }
                disabled={starting}
                onPress={ready ? () => void handleStartKept(k) : undefined}
                actions={
                  <Button
                    size="sm"
                    variant="quiet"
                    disabled={busyKey === `kept-${k.itemId}`}
                    onClick={() => void handleRemoveKept(k.itemId)}
                  >
                    Remove
                  </Button>
                }
              />
            );
          })}
        </List>
      )}
    </Panel>
  );

  const example =
    activeTab === "drills" && peeked ? DRILL_EXAMPLES[peeked].position : null;
  const tablePosition = activeTab === "lessons" ? lessonBoard : example;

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
          title="Drills"
          views={
            loading ||
            error ||
            (session.kind === "SIGNED_OUT" && !fixturePreset) ? null : (
              <Tabs
                label="Study sections"
                tabs={tabsMeta}
                active={activeTab}
                onSelect={selectTab}
                idPrefix="drills"
                testIdPrefix="drills"
              />
            )
          }
          tool={
            activeTab !== "drills" || loading || !entitlement ? null : isPro ? (
              <Button
                size="sm"
                disabled={busyKey === "plan"}
                onClick={() => void handleBuildAdaptivePlan()}
              >
                {busyKey === "plan"
                  ? "Planning…"
                  : plan
                    ? "New plan"
                    : "Plan a session"}
              </Button>
            ) : (
              <LinkButton size="sm" href={planHref}>
                Plan a session <ProChip />
              </LinkButton>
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

        {loading ? (
          <section role="status" aria-busy="true">
            <span className="sr-only">Loading drills…</span>
          </section>
        ) : error ? (
          <ErrorState
            title="Could not load Drills"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : session.kind === "SIGNED_OUT" && !fixturePreset ? (
          <TableLayout
            board={
              <TableBoard position={null} label="The pieces, ready to start" />
            }
          >
            <Panel
              id="g-out"
              title="Pick a drill once you have a session"
              foot={
                <>
                  <StartButton
                    onClick={() => navigate(buildAppHref("/start", search))}
                  >
                    Try a position
                  </StartButton>
                  <Button onClick={onSignIn}>Sign in</Button>
                </>
              }
            >
              <p className="pn-note">
                Sign in to keep drills, lessons and tests in one place.
              </p>
            </Panel>
          </TableLayout>
        ) : (
          <div
            role="tabpanel"
            id={`drills-panel-${activeTab}`}
            aria-labelledby={`drills-tab-${activeTab}`}
            data-testid={`drills-panel-${activeTab}`}
          >
            {activeTab === "openings" ? (
              <DrillsOpeningsPanel
                session={session}
                search={search}
                fixturePreset={fixturePreset}
                entitlement={entitlement}
                mode={mode}
                onMode={changeMode}
                editorBoardMode="GUIDED"
                onNotice={setNotice}
                onCountChange={setOpeningsCount}
              />
            ) : (
              <TableLayout
                board={
                  <TableBoard
                    position={tablePosition}
                    onPhone="hidden"
                    label={
                      example && peeked
                        ? `Example for ${drillTitle(peeked)}`
                        : lessonBoard && openLesson
                          ? `${openLesson.title} board ${lessonBoardIdx + 1}`
                          : "The pieces, ready to start"
                    }
                    caption={
                      example && peeked
                        ? `Example: ${drillTitle(peeked)}`
                        : null
                    }
                  />
                }
              >
                {activeTab === "drills"
                  ? drillsPanel
                  : activeTab === "lessons"
                    ? lessonsPanel
                    : activeTab === "benchmarks"
                      ? benchmarksPanel
                      : keptPanel}
              </TableLayout>
            )}
          </div>
        )}
      </main>
    </div>
  );
}
