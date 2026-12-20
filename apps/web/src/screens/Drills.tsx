import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from "react";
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
import { DrillArt, type DrillArtId } from "../components/DrillArt";
import { ErrorState } from "../components/ErrorState";
import { PlayIcon } from "../components/Icons";
import {
  Chevron,
  ModeSeg,
  PageHead,
  ProChip,
  SectionTitle,
} from "../components/PageParts";
import { Row, Rows } from "../components/Row";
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
  nextDrillsTabIndex,
  parseDrillsTab,
  type DrillsTabId,
} from "../features/study/studyPrefs";
import {
  formatDayMonth,
  modeLabel,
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

interface DrillSpec {
  id:
    | "MIXED"
    | "NEXT_MOVE"
    | "FIND_THE_WIN"
    | "QUESTION"
    | "RESOURCE_HUNT"
    | "CLEAN_CONVERSION"
    | "CHECKPOINT_369"
    | "TIMED_MIXED_BLOCK"
    | "ASSISTED_EVAL_BAR"
    | "PLAY_OUT";
  group: "Everyday" | "Situations" | "Time" | "Assisted";
  title: string;
  line: string;
  proFeature?: "playOut";
  excludesStrict?: boolean;
}

const GROUPS: readonly DrillSpec["group"][] = ["Everyday", "Situations"];

// Only expose drills whose runtime UI and selection are implemented end-to-end.
// Play-Out requires a dedicated PLAY_OUT exercise and is launched from the Receipt.
const DRILLS: readonly DrillSpec[] = [
  {
    id: "MIXED",
    group: "Everyday",
    title: "Mixed",
    line: "Quiet, equal, defensive or tactical. Some have no trick at all, like a real game.",
  },
  {
    id: "NEXT_MOVE",
    group: "Everyday",
    title: "Next move",
    line: "One position, one decision. Only the move is checked.",
  },
  {
    id: "FIND_THE_WIN",
    group: "Situations",
    title: "Find the win",
    line: "You’re told you’re winning. Prove it with a forcing line.",
  },
  {
    id: "RESOURCE_HUNT",
    group: "Situations",
    title: "Resource hunt",
    line: "It looks lost. Find the move that keeps you in the game.",
  },
  {
    id: "CLEAN_CONVERSION",
    group: "Situations",
    title: "Clean conversion",
    line: "You’re better. Win without giving counterplay.",
  },
];

const ASK_MODES: readonly AssistanceMode[] = ["GUIDED", "STANDARD"];

function drillTitle(id: string | null): string {
  return DRILLS.find((d) => d.id === id)?.title ?? "Mixed";
}

function RowBody({
  art,
  title,
  line,
  tag,
}: {
  art: DrillArtId;
  title: ReactNode;
  line: ReactNode;
  tag?: ReactNode;
}) {
  return (
    <>
      <DrillArt id={art} />
      <span>
        <span className="co-row-t">
          {title}
          {tag}
        </span>
        <span className="co-row-l">{line}</span>
      </span>
    </>
  );
}

function RowEnd({ status }: { status?: string | null | undefined }) {
  return (
    <span className="co-row-end">
      {status ? <span>{status}</span> : null}
      <Chevron />
    </span>
  );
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

  const planCmdRef = useRef<string | null>(null);
  const lessonGenRef = useRef(0);
  const askRef = useRef<HTMLDivElement>(null);
  const tabRefs = useRef<
    Partial<Record<DrillsTabId, HTMLButtonElement | null>>
  >({});

  const activeTab: DrillsTabId = parseDrillsTab(
    search,
    typeof window !== "undefined" ? window.location.hash : "",
  );

  const selectTab = (tab: DrillsTabId) => {
    navigate(buildDrillsTabHref(tab, search), { replace: true });
  };

  const handleTabKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    index: number,
  ) => {
    const nextIdx = nextDrillsTabIndex(index, event.key, DRILLS_TAB_IDS.length);
    if (nextIdx === null) return;
    const nextTab = DRILLS_TAB_IDS[nextIdx];
    if (!nextTab) return;
    event.preventDefault();
    selectTab(nextTab);
    tabRefs.current[nextTab]?.focus();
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
      setNotice("Adaptive plan built from your current evidence.");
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
        launchIntoSession(run, `${lesson.title} · ${drill.title}`, "lesson");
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

  const goTo = (e: MouseEvent<HTMLAnchorElement>, href: string) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) {
      return;
    }
    e.preventDefault();
    navigate(href);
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

  const renderDrillRow = (d: DrillSpec) => {
    const locked = Boolean(
      d.proFeature && entitlement && !entitlement.features[d.proFeature],
    );
    const busy = busyKey === `drill-${d.id}`;
    const body = (
      <RowBody
        art={d.id}
        title={d.title}
        line={d.line}
        tag={locked ? <ProChip /> : null}
      />
    );
    if (locked) {
      return (
        <a
          key={d.id}
          className="co-row"
          id={`d-${d.id}`}
          href={planHref}
          onClick={(e) => goTo(e, planHref)}
        >
          {body}
          <RowEnd />
        </a>
      );
    }
    const asking = askFor === d.id;
    return (
      <div key={d.id}>
        <button
          type="button"
          className="co-row"
          id={`d-${d.id}`}
          disabled={busy}
          aria-expanded={d.excludesStrict ? asking : undefined}
          onClick={() => void handleStartDrill(d, mode)}
        >
          {body}
          <RowEnd status={busy ? "Starting…" : null} />
        </button>
        {asking ? (
          <div className="co-ask" ref={askRef}>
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
      </div>
    );
  };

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
          sub="One format at a time, with the same order of feedback."
          tool={
            session.kind === "SIGNED_OUT" && !fixturePreset ? null : (
              <ModeSeg
                value={mode}
                onChange={changeMode}
                label="Mode for drills"
              />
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
          <section className="co-card" role="status" aria-busy="true">
            <span className="sr-only">Loading drills…</span>
            <div className="co-skel" aria-hidden="true">
              <i />
              <i />
              <i />
            </div>
          </section>
        ) : error ? (
          <ErrorState
            title="Could not load Drills"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : session.kind === "SIGNED_OUT" && !fixturePreset ? (
          <section className="co-card co-state">
            <h2 className="co-card-t">Try a position or sign in</h2>
            <p className="co-line">
              Sign in to keep drills, lessons and tests in one place.
            </p>
            <div className="co-panel-actions">
              <LinkButton
                variant="primary"
                href={buildAppHref("/start", search)}
              >
                Try a position
              </LinkButton>
              <Button onClick={onSignIn}>Sign in</Button>
            </div>
          </section>
        ) : (
          <>
            <div
              className="ui-tabs dr-tabs"
              role="tablist"
              aria-label="Study sections"
              data-testid="drills-tabs"
            >
              {tabsMeta.map((tab, idx) => {
                const selected = activeTab === tab.id;
                return (
                  <button
                    key={tab.id}
                    ref={(el) => {
                      tabRefs.current[tab.id] = el;
                    }}
                    type="button"
                    role="tab"
                    id={`drills-tab-${tab.id}`}
                    data-testid={`drills-tab-${tab.id}`}
                    aria-selected={selected}
                    aria-controls={`drills-panel-${tab.id}`}
                    tabIndex={selected ? 0 : -1}
                    onClick={() => selectTab(tab.id)}
                    onKeyDown={(e) => handleTabKeyDown(e, idx)}
                  >
                    <span>{tab.label}</span>
                    {tab.count !== null ? (
                      <span className="ui-tab-n">{tab.count}</span>
                    ) : null}
                  </button>
                );
              })}
            </div>

            <div
              className="dr-tabpanel"
              role="tabpanel"
              id={`drills-panel-${activeTab}`}
              aria-labelledby={`drills-tab-${activeTab}`}
              data-testid={`drills-panel-${activeTab}`}
            >
              {activeTab === "drills" ? (
                <>
                  <section
                    className="co-card ui-card co-pick"
                    aria-label="Picked for you"
                  >
                    <div className="co-pick-row">
                      <DrillArt id="MIXED" />
                      <div>
                        <p className="co-pick-k">Picked for you</p>
                        <h2 className="co-pick-t">
                          {pick ? "A moment from your games" : "Mixed"}
                        </h2>
                        <p className="co-pick-why">
                          {pick
                            ? `${pluralize(unattemptedPersonal.length, "position", "positions")} from your games waiting for a first attempt.`
                            : "A broad mix keeps your training honest."}
                        </p>
                      </div>
                      <div className="co-pick-go">
                        <Button
                          variant="primary"
                          disabled={pickBusy}
                          onClick={() =>
                            void (pick
                              ? handleStartPick(pick)
                              : handleStartDrill(mixedDrill, mode))
                          }
                        >
                          <span className="sb-i" aria-hidden="true">
                            <PlayIcon />
                          </span>
                          {pickBusy ? "Starting…" : "Start"}
                        </Button>
                        {isPro ? (
                          <Button
                            disabled={busyKey === "plan"}
                            onClick={() => void handleBuildAdaptivePlan()}
                          >
                            {busyKey === "plan"
                              ? "Planning…"
                              : plan
                                ? "Refresh adaptive plan"
                                : "Build adaptive plan"}
                          </Button>
                        ) : entitlement ? (
                          <LinkButton href={planHref}>
                            Adaptive queue <ProChip />
                          </LinkButton>
                        ) : null}
                      </div>
                    </div>
                    {plan ? (
                      <div className="co-pick-plan">
                        <p>
                          <b>Adaptive plan</b> · {plan.minutes} min ·{" "}
                          {pluralize(plan.slots.length, "slot", "slots")}
                        </p>
                        {Array.isArray(plan.reasons) &&
                        plan.reasons.length > 0 ? (
                          <p>{plan.reasons.join(" · ")}</p>
                        ) : null}
                        <div className="co-panel-actions">
                          {plan.slots.length > 0 ? (
                            <Button
                              size="sm"
                              variant="primary"
                              disabled={busyKey === "plan-start"}
                              onClick={() => void handleStartAdaptivePlan()}
                            >
                              {busyKey === "plan-start"
                                ? "Starting…"
                                : "Start plan"}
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
                      </div>
                    ) : null}
                  </section>

                  {GROUPS.map((group) => (
                    <section
                      key={group}
                      className="co-sec"
                      aria-labelledby={`g-${group}`}
                    >
                      <SectionTitle id={`g-${group}`} title={group} />
                      <div className="co-card ui-card co-rows">
                        {DRILLS.filter((d) => d.group === group).map(
                          renderDrillRow,
                        )}
                      </div>
                    </section>
                  ))}
                </>
              ) : null}

              {activeTab === "lessons" ? (
                <section aria-labelledby="g-lessons">
                  <SectionTitle
                    id="g-lessons"
                    title="Curriculum lessons"
                    aside={
                      lessonsCatalog.length > 0
                        ? pluralize(lessonsCatalog.length, "lesson", "lessons")
                        : undefined
                    }
                  />
                  {lessonError ? (
                    <p className="co-line err-text">{lessonError}</p>
                  ) : null}
                  {lessonsCatalog.length === 0 ? (
                    <div className="co-card ui-card co-state">
                      <h3 className="co-card-t">No lessons published yet</h3>
                      <p className="co-line">
                        Structured theme lessons appear here with worked board
                        examples and practice sets.
                      </p>
                    </div>
                  ) : (
                    <div className="co-card ui-card co-rows">
                      {lessonsCatalog.map((item) => {
                        const open = openLessonTheme === item.theme;
                        const busy = busyKey === `lesson-${item.theme}`;
                        return (
                          <div
                            key={item.lessonVersionId}
                            id={`lesson-${item.theme}`}
                          >
                            <button
                              type="button"
                              className="co-row"
                              aria-expanded={open}
                              disabled={busy}
                              onClick={() => toggleLesson(item.theme)}
                            >
                              <RowBody
                                art="LESSON"
                                title={item.title}
                                line={`${skillLabel(item.skill)} · ${pluralize(item.boards, "board", "boards")}`}
                              />
                              <RowEnd status={busy ? "Loading…" : null} />
                            </button>
                            {open && openLesson ? (
                              <section
                                className="co-panel"
                                aria-label={`${openLesson.title} lesson`}
                              >
                                {openLesson.summary ? (
                                  <p className="co-line">
                                    {openLesson.summary}
                                  </p>
                                ) : null}
                                {openLesson.sections?.map((s, idx) => (
                                  <div key={idx}>
                                    <strong>{s.heading}</strong>
                                    <p className="co-line">{s.body}</p>
                                  </div>
                                ))}
                                {activeBoard ? (
                                  <figure className="co-example">
                                    <Board
                                      fen={activeBoard.rootFen}
                                      label={`${openLesson.title} board ${lessonBoardIdx + 1}`}
                                    />
                                    <figcaption>
                                      <span>
                                        {activeBoard.caption ??
                                          `Board ${lessonBoardIdx + 1}`}
                                      </span>
                                      {openLesson.boards &&
                                      openLesson.boards.length > 1 ? (
                                        <span className="co-panel-actions">
                                          <Button
                                            size="sm"
                                            variant="quiet"
                                            disabled={lessonBoardIdx === 0}
                                            onClick={() =>
                                              setLessonBoardIdx((i) =>
                                                Math.max(0, i - 1),
                                              )
                                            }
                                          >
                                            Previous board
                                          </Button>
                                          <Button
                                            size="sm"
                                            variant="quiet"
                                            disabled={
                                              lessonBoardIdx >=
                                              openLesson.boards.length - 1
                                            }
                                            onClick={() =>
                                              setLessonBoardIdx((i) =>
                                                Math.min(
                                                  (openLesson.boards?.length ??
                                                    1) - 1,
                                                  i + 1,
                                                ),
                                              )
                                            }
                                          >
                                            Next board
                                          </Button>
                                        </span>
                                      ) : null}
                                    </figcaption>
                                  </figure>
                                ) : null}
                                {openLesson.practiceItems.length > 0 ? (
                                  <Rows ruled>
                                    {openLesson.practiceItems.map((pi) => (
                                      <Row
                                        key={pi.ordinal}
                                        title={
                                          pi.label ??
                                          `Position ${pi.ordinal + 1}`
                                        }
                                        sub={drillTitle(pi.drill)}
                                        trailing={
                                          <Button
                                            size="sm"
                                            disabled={
                                              busyKey ===
                                              `lesson-item-${pi.ordinal}`
                                            }
                                            onClick={() =>
                                              void handleStartLessonItem(
                                                openLesson,
                                                pi.ordinal,
                                                pi.label,
                                              )
                                            }
                                          >
                                            {busyKey ===
                                            `lesson-item-${pi.ordinal}`
                                              ? "Starting…"
                                              : "Practise"}
                                          </Button>
                                        }
                                      />
                                    ))}
                                  </Rows>
                                ) : (
                                  <p className="co-line">
                                    Reading only, for now.
                                  </p>
                                )}
                              </section>
                            ) : null}
                          </div>
                        );
                      })}
                    </div>
                  )}
                </section>
              ) : null}

              {activeTab === "openings" ? (
                <DrillsOpeningsPanel
                  session={session}
                  search={search}
                  fixturePreset={fixturePreset}
                  entitlement={entitlement}
                  mode={mode}
                  editorBoardMode="GUIDED"
                  onNotice={setNotice}
                  onCountChange={setOpeningsCount}
                />
              ) : null}

              {activeTab === "benchmarks" ? (
                <div className="dr-bench-stack" id="unseen-tests">
                  <section
                    className="co-card ui-card co-pick"
                    aria-labelledby="dr-bench-h"
                  >
                    <div className="co-pick-row">
                      <DrillArt id="BENCHMARK" />
                      <div>
                        <p className="co-pick-k">Unseen benchmark test</p>
                        <h2 className="co-pick-t" id="dr-bench-h">
                          {benchLocked
                            ? "Unseen test"
                            : openBlockId
                              ? "Unseen test in progress"
                              : benchStatus?.baselineExists
                                ? "Unseen retest"
                                : "Unseen baseline test"}
                        </h2>
                        <p className="co-pick-why">
                          {benchLocked
                            ? "Fixed conditions, positions you haven’t seen."
                            : openBlockId
                              ? activeBench
                                ? `Position ${activeBench.currentOrdinal + 1} of ${activeBench.totalItems}. Resolve each item to advance.`
                                : "An unseen test is currently open."
                              : benchStartable
                                ? `Ready to take · ${pluralize(benchStatus?.unseenFormCount ?? 0, "unseen form", "unseen forms")} under fixed conditions.`
                                : benchStatus?.baselineExists &&
                                    benchStatus.nextEligibleAt
                                  ? `Next retest eligible from ${formatDayMonth(benchStatus.nextEligibleAt)}.`
                                  : "No unseen form available right now."}
                        </p>
                      </div>
                      <div className="co-pick-go">
                        {benchLocked ? (
                          <LinkButton href={planHref}>
                            Unlock tests <ProChip />
                          </LinkButton>
                        ) : openBlockId ? (
                          <Button
                            variant="primary"
                            disabled={busyKey === "bench-next"}
                            onClick={() => void handleNextBenchmark()}
                          >
                            {busyKey === "bench-next"
                              ? "Loading…"
                              : "Next item"}
                          </Button>
                        ) : benchStartable ? (
                          <Button
                            variant="primary"
                            disabled={busyKey === "bench-start"}
                            onClick={() => void handleStartBenchmark()}
                          >
                            <span className="sb-i" aria-hidden="true">
                              <PlayIcon />
                            </span>
                            {busyKey === "bench-start"
                              ? "Starting…"
                              : benchStatus?.baselineExists
                                ? "Start retest"
                                : "Start baseline"}
                          </Button>
                        ) : null}
                      </div>
                    </div>

                    {openBlockId && !benchLocked ? (
                      <div className="co-pick-plan">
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
                      </div>
                    ) : null}
                  </section>

                  <section className="co-sec" aria-labelledby="dr-bench-hist">
                    <SectionTitle
                      id="dr-bench-hist"
                      title="Baseline & retest history"
                      aside={
                        benchResults.length > 0
                          ? pluralize(
                              benchResults.length,
                              "completed test",
                              "completed tests",
                            )
                          : undefined
                      }
                    />
                    <div className="co-card ui-card">
                      {benchResults.length === 0 ? (
                        <p className="co-line">
                          No completed unseen tests yet. Your baseline and
                          follow-up retests will be logged here.
                        </p>
                      ) : (
                        <Rows ruled>
                          {benchResults.map((res) => (
                            <Row
                              key={res.resultId}
                              title={
                                res.kind === "BASELINE"
                                  ? "Baseline"
                                  : res.kind === "RETEST"
                                    ? "Retest"
                                    : "Incomplete"
                              }
                              sub={`${formatDayMonth(res.createdAt)} · ${pluralize(res.servedMembers, "position", "positions")}${res.labelNote ? ` · ${res.labelNote}` : ""}`}
                              trailing={
                                res.figures ? (
                                  <span className="co-num">
                                    {res.figures.score}/{res.figures.maxScore}
                                  </span>
                                ) : null
                              }
                            />
                          ))}
                        </Rows>
                      )}
                    </div>
                  </section>
                </div>
              ) : null}

              {activeTab === "kept" ? (
                <section aria-labelledby="g-kept">
                  <SectionTitle
                    id="g-kept"
                    title="Kept positions"
                    aside={
                      kept.keptPositions.length > 0
                        ? `${kept.keptPositions.length} kept · ${keptReady} ready`
                        : undefined
                    }
                  />
                  <div className="co-card ui-card">
                    {kept.keptPositions.length === 0 ? (
                      <div className="co-state">
                        <h3 className="co-card-t">No kept positions yet</h3>
                        <p className="co-line">
                          Keep a position from its post-commit receipt to return
                          to it for spaced review here.
                        </p>
                      </div>
                    ) : (
                      <Rows ruled>
                        {kept.keptPositions.map((k) => (
                          <Row
                            key={k.itemId}
                            title={drillTitle(k.drill)}
                            sub={`Kept ${formatDayMonth(k.keptAt)} · ${k.available ? "Ready" : "Unavailable"}`}
                            trailing={
                              <span className="co-panel-actions">
                                {k.available && k.positionId ? (
                                  <Button
                                    size="sm"
                                    disabled={
                                      busyKey === `kept-start-${k.itemId}`
                                    }
                                    onClick={() => void handleStartKept(k)}
                                  >
                                    {busyKey === `kept-start-${k.itemId}`
                                      ? "Starting…"
                                      : "Practise"}
                                  </Button>
                                ) : null}
                                <Button
                                  size="sm"
                                  variant="quiet"
                                  disabled={busyKey === `kept-${k.itemId}`}
                                  onClick={() =>
                                    void handleRemoveKept(k.itemId)
                                  }
                                >
                                  Remove
                                </Button>
                              </span>
                            }
                          />
                        ))}
                      </Rows>
                    )}
                  </div>
                </section>
              ) : null}
            </div>
          </>
        )}
      </main>
    </div>
  );
}
