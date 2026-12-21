import type {
  BlindCheckView,
  ImmediateReviewView,
  LearnerReviewView,
  OperationalView,
  PinpointView,
  ReceiptView,
  RunStartView,
  SelfCheckView,
  SnapshotAnswer,
  SparringView,
  TrainingHistory,
} from "@chess2gm/contracts";
type PositionHistory = TrainingHistory;
import { TrainingSnapshotSchema } from "@chess2gm/contracts";
import {
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from "react";
import {
  ApiClientError,
  acknowledgeHelp,
  cancelJob,
  closeBenchmark,
  confirmBlindCheck,
  createChallenge,
  fetchEntitlement,
  fetchJobProgress,
  fetchPersonalListSafe,
  fetchProgressionSafe,
  fetchReceipt,
  fetchReview,
  fetchRunStart,
  giveUpRun,
  keepRunPosition,
  leavePlayout,
  loadDraft,
  makeCommandKey,
  nextBenchmarkItem,
  recoverSubmission,
  requestHelp,
  retryPlayout,
  saveDraft,
  startNextPractice,
  startPlanSlotRun,
  startPlayout,
  startRun,
  submitChallengeAttempt,
  submitPlayoutMove,
  submitRun,
} from "./sessionApi";
import type {
  ConsistencySummary,
  EntitlementView,
  PlayOutAttemptView,
  SessionState,
} from "../../api/schemas";
import { WebFeedbackAdapter } from "../../platform/feedback";
import { LocalStoragePreferences } from "../../platform/preferences";
import { AppBar } from "../../components/AppBar";
import { Button, LinkButton } from "../../components/Button";
import {
  AnchorIcon,
  ClockIcon,
  FlipIcon,
  NextIcon,
  NoteIcon,
  PauseIcon,
  PlayIcon,
  PlusIcon,
  PrevIcon,
  ShortcutsIcon,
  StillBoardMark,
  TrashIcon,
} from "../../components/Icons";
import {
  InteractiveBoard,
  type BoardTraceCue,
  type GhostOverlay,
  type GuidedArrow,
} from "../../components/InteractiveBoard";
import { MaterialStrip } from "../../components/MaterialStrip";
import {
  classifyIllegalMove,
  deriveTreeLegality,
  fenPieces,
  fenTurn,
  formatMoveSan,
  legalDestsFrom,
  legalMoversTo,
  replayLine,
  tryMove,
  type LegalMoverOption,
} from "../../lib/domainClient";
import { ASSISTANCE_MODES, MODE_ABOUT, modeLabel } from "../../lib/format";
import {
  buildAppHref,
  navigate,
  parseAssistanceMode,
  type AssistanceMode,
  type FixturePreset,
} from "../../lib/router";
import { TreeRail } from "../capture/TreeRail";
import {
  clearStoredCommandKey,
  getOrCreateCommandKey,
  loadActiveBenchmark,
  loadAnchors,
  loadLocalDraft,
  loadRunStart,
  loadSessionQueue,
  loadWorkbenchPrefs,
  saveActiveBenchmark,
  saveAnchors,
  saveLocalDraft,
  saveRunStart,
  saveSessionQueue,
  saveWorkbenchPrefs,
  type CheckpointAnchor,
  type SessionQueueEntry,
  type SessionQueueState,
  type WorkbenchPrefs,
} from "../capture/localStore";
import {
  createInitialTreeState,
  displayMoveLabel,
  firstLeafInSubtree,
  formatEvalGlyph,
  formatUciCoord,
  pathToNode,
  restoreFromSnapshot,
  rootCandidateOf,
  toTrainingSnapshot,
  treeReducer,
  type DeclaredEval,
  type MoveInputKind,
  type TreeState,
} from "../capture/treeState";
import { assistanceSpec } from "../capture/visualPolicy";
import { AuditStatusCard } from "./AuditStatusCard";
import {
  BlindCheckPanel,
  PinpointPanel,
  SelfCheckPanel,
  SparringPanel,
} from "./DiscoveryPanels";
import { countCandidatePlies } from "../capture/treeMicroscope";
import { PlayOutPanel } from "./PlayOutPanel";
import { ImmediateReviewPanel, ReceiptPanel } from "./ReceiptPanel";
import { formatCandidateTabContent, type ReceiptTrack } from "./receiptModel";
import { SessionSummary } from "./SessionSummary";
import { ShortcutSheet } from "./ShortcutSheet";
import { isMacPlatform, useWorkbenchShortcuts } from "./useWorkbenchShortcuts";

const DEFAULT_ROOT_FEN =
  "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const DEFAULT_HISTORY: PositionHistory = {
  startFen: DEFAULT_ROOT_FEN,
  moves: [],
  completeness: "COMPLETE",
};

const DRILL_TITLES: Record<string, string> = {
  MIXED: "Mixed",
  NEXT_MOVE: "Next move",
  FIND_THE_WIN: "Find the win",
  QUESTION: "Prove your answer",
  RESOURCE_HUNT: "Resource hunt",
  CLEAN_CONVERSION: "Clean conversion",
  CHECKPOINT_369: "3 · 6 · 9",
  TIMED_MIXED_BLOCK: "Timed mixed block",
  ASSISTED_EVAL_BAR: "Evaluation bar",
  PLAY_OUT: "Play out",
};

function drillTitle(drill: string): string {
  return DRILL_TITLES[drill] ?? drill;
}

function modeLevel(mode: AssistanceMode): number {
  const vis = assistanceSpec(mode).visual;
  if (vis.ghostPieces) return 1;
  if (vis.strictSquareCuesOnly) return 3;
  return 2;
}

const BAND_OPTIONS: ReadonlyArray<{
  band: "WHITE_BETTER" | "EQUAL" | "BLACK_BETTER";
  label: string;
}> = [
  { band: "WHITE_BETTER", label: "White is better" },
  { band: "EQUAL", label: "Equal" },
  { band: "BLACK_BETTER", label: "Black is better" },
];

function formatClosedAnswerLabel(
  answer: SnapshotAnswer,
  options: ReadonlyArray<{ id: string; text: string }>,
  pawnSan: string | null,
  useCoordinates: boolean,
): string {
  switch (answer.type) {
    case "BAND":
      return (
        BAND_OPTIONS.find((o) => o.band === answer.band)?.label ?? answer.band
      );
    case "SQUARE":
    case "PIECE":
      return answer.square;
    case "PAWN_MOVE":
      return useCoordinates
        ? formatUciCoord(answer.move)
        : (pawnSan ?? formatUciCoord(answer.move));
    case "PLAN":
      return (
        options.find((o) => o.id === answer.optionId)?.text ?? answer.optionId
      );
  }
}

function makeClientId(prefix: string): string {
  if (
    typeof crypto !== "undefined" &&
    typeof crypto.randomUUID === "function"
  ) {
    return `${prefix}-${crypto.randomUUID()}`;
  }
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 9)}`;
}

function buildFallbackRunStart(
  runId: string,
  mode: AssistanceMode,
  rootFen: string,
  positionId = `pos-${runId}`,
  history: PositionHistory = {
    startFen: rootFen,
    moves: [],
    completeness: "COMPLETE",
  },
): RunStartView {
  return {
    runId,
    mode,
    drill: "MIXED",
    position: {
      positionId,
      rootFen,
      history,
    },
    runContext: {
      purpose: "PRACTICE",
      effectiveReviewPolicy: "STAGED",
      countsTowardMastery: true,
    },
    exercise: null,
  };
}

const routeStartKeys = new Map<string, string>();

function routeStartKey(scope: string, prefix: string): string {
  const existing = routeStartKeys.get(scope);
  if (existing) return existing;
  const created = makeCommandKey(prefix);
  routeStartKeys.set(scope, created);
  return created;
}

async function startQueueEntry(
  sessionId: string,
  index: number,
  entry: SessionQueueEntry,
  mode: AssistanceMode,
): Promise<{ started: RunStartView; cmdScope: string }> {
  if (entry.source === "plan") {
    if (!entry.planId || entry.ordinal === undefined) {
      throw new Error("Plan slot details are missing.");
    }
    const cmdScope = `plan:${entry.planId}:${entry.ordinal}:${mode}`;
    try {
      const started = await startPlanSlotRun(entry.planId, entry.ordinal, {
        commandKey: getOrCreateCommandKey(cmdScope, "plan-run"),
        mode,
      });
      return { started, cmdScope };
    } catch (err) {
      if (err instanceof ApiClientError && !err.retryable) {
        clearStoredCommandKey(cmdScope);
      }
      throw err;
    }
  }
  if (entry.source === "curated") {
    const cmdScope = `queue:${sessionId}:${index}:${mode}`;
    try {
      const started = await startNextPractice({
        commandKey: getOrCreateCommandKey(cmdScope, "practice"),
        mode,
      });
      return { started, cmdScope };
    } catch (err) {
      if (err instanceof ApiClientError && !err.retryable) {
        clearStoredCommandKey(cmdScope);
      }
      throw err;
    }
  }
  if (!entry.positionId) {
    throw new Error("Position ID is missing for this queued entry.");
  }
  const cmdScope = `queue:${sessionId}:${index}:${mode}`;
  try {
    const started = await startRun({
      commandKey: getOrCreateCommandKey(cmdScope, "start-next"),
      positionId: entry.positionId,
      exerciseVersionId: entry.exerciseVersionId,
      mode,
      drill: entry.drill,
      linkedRunId: null,
      purpose: entry.purpose,
    });
    return { started, cmdScope };
  } catch (err) {
    if (err instanceof ApiClientError && !err.retryable) {
      clearStoredCommandKey(cmdScope);
    }
    throw err;
  }
}

export function SessionScreen({
  session,
  search,
  runIdFromPath,
  isSummaryRoute,
  fixturePreset,
  onNavigate,
  onSignOut,
}: {
  session: SessionState;
  search: string;
  runIdFromPath: string | null;
  isSummaryRoute: boolean;
  fixturePreset: FixturePreset | null;
  onNavigate: (href: string, replace?: boolean) => void;
  onSignOut: () => Promise<void>;
}) {
  const searchParams = useMemo(() => new URLSearchParams(search), [search]);
  const queryRunId = searchParams.get("runId");
  const routeMode = useMemo<AssistanceMode>(
    () => parseAssistanceMode(search),
    [search],
  );

  const activeRunId = runIdFromPath ?? queryRunId;
  const isSummaryView =
    isSummaryRoute || searchParams.get("view") === "summary";

  const [prefs, setPrefs] = useState<WorkbenchPrefs>(() =>
    loadWorkbenchPrefs(),
  );
  const [queue, setQueue] = useState<SessionQueueState | null>(() =>
    loadSessionQueue(),
  );
  const [entitlement, setEntitlement] = useState<EntitlementView | null>(null);
  const [consistency, setConsistency] = useState<ConsistencySummary | null>(
    null,
  );

  const [runStart, setRunStart] = useState<RunStartView | null>(null);
  const [review, setReview] = useState<LearnerReviewView | null>(null);
  const [receipt, setReceipt] = useState<ReceiptView | null>(null);
  const [playOut, setPlayOut] = useState<PlayOutAttemptView | null>(null);

  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [emptySessionReason, setEmptySessionReason] = useState<string | null>(
    null,
  );
  const [quotaBlockReason, setQuotaBlockReason] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [offlineSaved, setOfflineSaved] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [paused, setPaused] = useState(false);

  const [treeState, dispatchTree] = useReducer(treeReducer, undefined, () =>
    createInitialTreeState({
      runId: activeRunId ?? "pending",
      positionId: "pending",
      mode: routeMode,
      drill: "MIXED",
      rootFen: DEFAULT_ROOT_FEN,
      history: DEFAULT_HISTORY,
    }),
  );
  const feedbackRef = useRef<WebFeedbackAdapter | null>(null);
  if (feedbackRef.current === null && typeof window !== "undefined") {
    feedbackRef.current = new WebFeedbackAdapter({
      preferences: new LocalStoragePreferences(),
      isReducedMotion: () =>
        loadWorkbenchPrefs().motionPref === "off" ||
        window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    });
  }
  const prevMoveCountRef = useRef(0);
  const moveNodeCount = Object.keys(treeState.nodes).length;
  useEffect(() => {
    if (
      moveNodeCount > prevMoveCountRef.current &&
      prevMoveCountRef.current > 0
    ) {
      feedbackRef.current?.moveEntered();
    }
    prevMoveCountRef.current = moveNodeCount;
  }, [moveNodeCount]);

  const [selectedOrigin, setSelectedOrigin] = useState<string | null>(null);
  const [trace, setTrace] = useState<BoardTraceCue | null>(null);
  const [guidedDests, setGuidedDests] = useState<string[]>([]);
  const [disambiguation, setDisambiguation] = useState<
    LegalMoverOption[] | null
  >(null);
  const [promotionPending, setPromotionPending] = useState<{
    from: string;
    to: string;
    input: "DRAG" | "ORIGIN_TARGET_TAP" | "DESTINATION_TAP";
    side: "w" | "b";
  } | null>(null);
  const [illegalPulse, setIllegalPulse] = useState<{
    key: number;
    sq: string | null;
  }>({
    key: 0,
    sq: null,
  });

  const [showTreeMap, setShowTreeMap] = useState(false);
  const [checkpointMode, setCheckpointMode] = useState(false);
  const [noteOpen, setNoteOpen] = useState(false);
  const [modeMenu, setModeMenu] = useState<{
    top: number;
    right: number;
  } | null>(null);
  const modeChipRef = useRef<HTMLButtonElement>(null);
  const modeMenuRef = useRef<HTMLDivElement>(null);
  const [anchors, setAnchors] = useState<CheckpointAnchor[]>([]);
  const [coordInput, setCoordInput] = useState("");
  const [confirmModalOpen, setConfirmModalOpen] = useState(false);
  const [singleCandReminder, setSingleCandReminder] = useState(false);
  const [zenMode, setZenMode] = useState(false);
  const [userFlipped, setUserFlipped] = useState(false);
  const [shortcutSheetOpen, setShortcutSheetOpen] = useState(false);
  const [liveAnnouncement, setLiveAnnouncement] = useState("");
  const boardStageRef = useRef<HTMLElement>(null);
  const boardCapRef = useRef<HTMLDivElement>(null);
  const isMac = useMemo(() => isMacPlatform(), []);

  const [isRevising, setIsRevising] = useState(false);
  const [blindRevisionPending, setBlindRevisionPending] = useState(false);
  const [seeingPinpointBoard, setSeeingPinpointBoard] = useState(false);
  const [sparringMoves, setSparringMoves] = useState<string[]>([]);
  const [sparringFen, setSparringFen] = useState<string | null>(null);
  const [sparringFeedback, setSparringFeedback] = useState<string | null>(null);
  const [kept, setKept] = useState(false);
  const [mastered, setMastered] = useState(false);

  const [replayPly, setReplayPly] = useState(0);
  const [receiptTrack, setReceiptTrack] = useState<ReceiptTrack>("CRITICAL");
  const [receiptAltIndex, setReceiptAltIndex] = useState(0);
  const [receiptPreviewFen, setReceiptPreviewFen] = useState<string | null>(
    null,
  );
  const [eyeBreakSeconds, setEyeBreakSeconds] = useState<number | null>(null);
  const [closedAnswerSan, setClosedAnswerSan] = useState<string | null>(null);

  const draftIdRef = useRef<string | null>(null);
  const draftRevisionRef = useRef<number>(0);
  const lastSavedSnapshotRef = useRef<string>("");
  const pendingSaveTimerRef = useRef<number | null>(null);
  const elapsedStartRef = useRef<number>(Date.now());
  const accumulatedElapsedMsRef = useRef<number>(0);
  const [elapsedSeconds, setElapsedSeconds] = useState(0);

  const latestSubmissionIdRef = useRef<string | null>(null);
  const sparringGenRef = useRef<number>(0);
  const lastEyeBreakAtRef = useRef<number>(Date.now());
  const pendingSubmissionRef = useRef<{
    fingerprint: string;
    submissionId: string;
    idempotencyKey: string;
  } | null>(null);
  const pendingCmdKeysRef = useRef<Map<string, string>>(new Map());

  const isFixtureSession = Boolean(import.meta.env.DEV && fixturePreset);

  const getElapsedMs = useCallback(() => {
    if (paused) return accumulatedElapsedMsRef.current;
    return (
      accumulatedElapsedMsRef.current + (Date.now() - elapsedStartRef.current)
    );
  }, [paused]);

  const stableCommandKey = useCallback((actionTag: string, scope: string) => {
    const key = `${actionTag}:${scope}`;
    const existing = pendingCmdKeysRef.current.get(key);
    if (existing) return existing;
    const created = makeCommandKey(actionTag);
    pendingCmdKeysRef.current.set(key, created);
    return created;
  }, []);

  const clearCommandKey = useCallback((actionTag: string, scope: string) => {
    pendingCmdKeysRef.current.delete(`${actionTag}:${scope}`);
  }, []);

  const updatePrefs = useCallback((patch: Partial<WorkbenchPrefs>) => {
    setPrefs((prev) => {
      const next = { ...prev, ...patch };
      saveWorkbenchPrefs(next);
      return next;
    });
  }, []);

  // Keep elapsed clock ticking when not paused or resolved.
  const isResolvedOrImmediate =
    receipt !== null || review?.stage === "IMMEDIATE_REVIEW";
  useEffect(() => {
    if (paused || loading || isSummaryView || isResolvedOrImmediate) return;
    elapsedStartRef.current = Date.now();
    const timer = window.setInterval(() => {
      const ms =
        accumulatedElapsedMsRef.current +
        (Date.now() - elapsedStartRef.current);
      setElapsedSeconds(Math.floor(ms / 1000));
    }, 1000);
    return () => {
      accumulatedElapsedMsRef.current += Date.now() - elapsedStartRef.current;
      window.clearInterval(timer);
    };
  }, [paused, loading, isSummaryView, isResolvedOrImmediate]);

  // Eye break countdown timer.
  useEffect(() => {
    if (eyeBreakSeconds === null || eyeBreakSeconds <= 0) return;
    const timer = window.setTimeout(() => {
      setEyeBreakSeconds((s) => (s !== null ? Math.max(0, s - 1) : null));
    }, 1000);
    return () => window.clearTimeout(timer);
  }, [eyeBreakSeconds]);

  const hydrateFromSnapshot = useCallback(
    async (
      run: RunStartView,
      snapshotJson: string | null,
      notesMap: Record<string, string> = {},
    ) => {
      if (!snapshotJson) {
        const fresh = createInitialTreeState({
          runId: run.runId,
          positionId: run.position.positionId,
          mode: run.mode,
          drill: run.drill,
          rootFen: run.position.rootFen,
          history: run.position.history,
        });
        dispatchTree({ type: "RESTORE", state: fresh });
        return;
      }
      try {
        const parsed = TrainingSnapshotSchema.parse(JSON.parse(snapshotJson));
        const restored = restoreFromSnapshot(parsed, notesMap);
        const wireNodes = Object.fromEntries(
          Object.entries(restored.nodes).map(([id, n]) => [
            id,
            {
              nodeId: n.nodeId,
              parentId: n.parentId,
              ply: n.ply,
              mode: n.mode,
              move: n.move,
              declaredEval: n.declaredEval,
              strictlyLegal: n.strictlyLegal,
              strictFen: n.strictFen,
              firstCorruptionPly: n.firstCorruptionPly,
              corruption: n.corruption,
              children: n.children,
              enteredAtMs: n.enteredAtMs,
              input: n.input,
            },
          ]),
        );
        const facts = await deriveTreeLegality(
          restored.rootFen,
          restored.history,
          wireNodes,
        );
        const sans: Record<string, string> = {};
        for (const [id, node] of Object.entries(restored.nodes)) {
          if (id === "root" || !node.move || !node.parentId) continue;
          const parentFact = facts[node.parentId];
          if (parentFact?.strictlyLegal && parentFact.strictFen) {
            sans[id] = await formatMoveSan(parentFact.strictFen, node.move);
          }
        }
        const withFacts = treeReducer(restored, {
          type: "APPLY_LEGALITY",
          facts,
          sans,
        });
        dispatchTree({ type: "RESTORE", state: withFacts });
      } catch {
        const fresh = createInitialTreeState({
          runId: run.runId,
          positionId: run.position.positionId,
          mode: run.mode,
          drill: run.drill,
          rootFen: run.position.rootFen,
          history: run.position.history,
        });
        dispatchTree({ type: "RESTORE", state: fresh });
      }
    },
    [],
  );

  // Sync review + optional receipt when runId changes or fixture loads.
  useEffect(() => {
    let active = true;
    const controller = new AbortController();

    async function boot() {
      if (isSummaryView) {
        if (import.meta.env.DEV && fixturePreset) {
          const fx = await import("../../dev/fixtures");
          if (!active) return;
          const summaryFx = fx.getFixtureSessionSummary?.(fixturePreset);
          if (summaryFx) {
            setQueue(summaryFx.queue);
            setConsistency(summaryFx.consistency);
          }
        }
        setLoading(false);
        return;
      }

      setLoading(true);
      setLoadError(null);
      setEmptySessionReason(null);
      setQuotaBlockReason(null);

      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../../dev/fixtures");
        if (!active) return;
        const wb = fx.getFixtureWorkbench?.(fixturePreset);
        if (wb) {
          setRunStart(wb.runStart);
          setReview(wb.review);
          setReceipt(wb.receipt ?? null);
          setPlayOut(wb.playOut ?? null);
          setEntitlement(wb.entitlement ?? null);
          setConsistency(fx.FIXTURE_CONSISTENCY);
          await hydrateFromSnapshot(wb.runStart, wb.draftSnapshot ?? null);
          setLoading(false);
          return;
        }
      }

      const [ent, prog] = await Promise.all([
        fetchEntitlement(controller.signal).catch(() => null),
        fetchProgressionSafe(controller.signal),
      ]);
      if (!active) return;
      if (ent) setEntitlement(ent);
      if (prog) setConsistency(prog.consistency);

      let targetRunId = activeRunId;
      let startView: RunStartView | null = targetRunId
        ? loadRunStart(targetRunId)
        : null;

      if (!targetRunId) {
        const requestedPositionId = searchParams.get("positionId");
        const requestedExerciseVersionId =
          searchParams.get("exerciseVersionId");
        if (
          requestedPositionId ||
          (typeof window !== "undefined" &&
            window.location.pathname === "/session/new")
        ) {
          try {
            const started = await startRun({
              commandKey: stableCommandKey(
                "start-url",
                `${requestedPositionId ?? "new"}:${requestedExerciseVersionId ?? ""}:${routeMode}`,
              ),
              positionId: requestedPositionId ?? "pos-1",
              exerciseVersionId: requestedExerciseVersionId ?? null,
              mode: routeMode,
              drill: "MIXED",
              linkedRunId: null,
              purpose: "PRACTICE",
            });
            if (!active) return;
            targetRunId = started.runId;
            startView = started;
            saveRunStart(started);
            onNavigate(
              buildAppHref(
                `/session/${encodeURIComponent(started.runId)}`,
                search,
              ),
              true,
            );
          } catch (err) {
            if (!active) return;
            setLoadError(
              err instanceof ApiClientError
                ? err.message
                : "Could not start this calculation session right now.",
            );
            setLoading(false);
            return;
          }
        }
      }

      if (!targetRunId) {
        const storedQueue = loadSessionQueue();
        const queuedEntry = storedQueue?.entries[storedQueue.currentIndex];
        if (queuedEntry?.runId) {
          targetRunId = queuedEntry.runId;
          startView = loadRunStart(targetRunId);
        } else {
          if (
            ent &&
            ent.features.dailyAuditLimit > 0 &&
            ent.features.dailyAuditsUsed >= ent.features.dailyAuditLimit
          ) {
            setQuotaBlockReason(
              `You have used ${ent.features.dailyAuditsUsed} of ${ent.features.dailyAuditLimit} free analyzed positions today. Upgrade to Pro or return tomorrow.`,
            );
            setLoading(false);
            return;
          }

          const queuedStarts =
            storedQueue &&
            queuedEntry &&
            (queuedEntry.source === "plan" ||
              queuedEntry.source === "curated" ||
              Boolean(queuedEntry.positionId));

          if (queuedStarts && storedQueue && queuedEntry) {
            try {
              const { started, cmdScope } = await startQueueEntry(
                storedQueue.sessionId,
                storedQueue.currentIndex,
                queuedEntry,
                storedQueue.mode,
              );
              if (!active) return;
              saveRunStart(started);
              startView = started;
              targetRunId = started.runId;
              const updatedEntries = storedQueue.entries.map((entry, idx) =>
                idx === storedQueue.currentIndex
                  ? { ...entry, runId: started.runId, drill: started.drill }
                  : entry,
              );
              const nextQueue = { ...storedQueue, entries: updatedEntries };
              saveSessionQueue(nextQueue);
              setQueue(nextQueue);
              clearStoredCommandKey(cmdScope);
              onNavigate(
                buildAppHref(`/session/${started.runId}`, search),
                true,
              );
            } catch (err) {
              if (!active) return;
              if (
                err instanceof ApiClientError &&
                err.status === 422 &&
                err.code === "NO_CURATED_CONTENT"
              ) {
                if (storedQueue.currentIndex > 0) {
                  const finishedQueue = {
                    ...storedQueue,
                    entries: storedQueue.entries.slice(
                      0,
                      storedQueue.currentIndex,
                    ),
                  };
                  saveSessionQueue(finishedQueue);
                  setQueue(finishedQueue);
                  onNavigate(buildAppHref("/session/summary", search), true);
                  setLoading(false);
                  return;
                }
                setEmptySessionReason(
                  "No new positions right now. Import games to train on your own moments.",
                );
                setLoading(false);
                return;
              }
              if (err instanceof ApiClientError && err.status === 402) {
                setQuotaBlockReason(err.message);
              } else {
                setLoadError(
                  err instanceof Error
                    ? err.message
                    : "Could not start the training position.",
                );
              }
              setLoading(false);
              return;
            }
          } else {
            let posId = searchParams.get("positionId") ?? null;
            let exVersionId = searchParams.get("exerciseVersionId") ?? null;
            const drill = searchParams.get("drill") ?? "MIXED";

            if (!posId) {
              const personal = await fetchPersonalListSafe(controller.signal);
              if (!active) return;
              const nextPersonal =
                personal?.items.find((i) => !i.attempted) ?? personal?.items[0];
              if (nextPersonal) {
                posId = nextPersonal.positionId;
                exVersionId = nextPersonal.exerciseVersionId;
              }
            }

            const routeScope = `${routeMode}:${posId ?? "curated"}`;
            try {
              const created = posId
                ? await startRun({
                    commandKey: routeStartKey(routeScope, "start-run"),
                    positionId: posId,
                    exerciseVersionId: exVersionId,
                    mode: routeMode,
                    drill,
                    linkedRunId: null,
                    purpose: "PRACTICE",
                  })
                : await startNextPractice({
                    commandKey: routeStartKey(routeScope, "start-curated"),
                    mode: routeMode,
                  });
              if (!active) return;
              routeStartKeys.delete(routeScope);
              saveRunStart(created);
              startView = created;
              targetRunId = created.runId;
              onNavigate(
                buildAppHref(`/session/${created.runId}`, search),
                true,
              );
            } catch (err) {
              if (!active) return;
              if (
                err instanceof ApiClientError &&
                err.status === 422 &&
                err.code === "NO_CURATED_CONTENT"
              ) {
                setEmptySessionReason(
                  "No new positions right now. Import games to train on your own moments.",
                );
              } else if (err instanceof ApiClientError && err.status === 402) {
                setQuotaBlockReason(err.message);
              } else {
                setLoadError(
                  err instanceof Error
                    ? err.message
                    : "Could not start the training position.",
                );
              }
              setLoading(false);
              return;
            }
          }
        }
      }

      if (!targetRunId) {
        setLoading(false);
        return;
      }

      try {
        let networkFailureFallback = false;
        if (!startView) {
          try {
            startView = await fetchRunStart(targetRunId, controller.signal);
            if (!active) return;
            saveRunStart(startView);
          } catch (err) {
            if (!active || controller.signal.aborted) return;
            if (err instanceof ApiClientError && err.status === 404) {
              setLoadError(
                "This position isn't available. Start a new session from Today.",
              );
              setLoading(false);
              return;
            }
            if (
              err instanceof ApiClientError &&
              err.code === "NETWORK_UNAVAILABLE"
            ) {
              networkFailureFallback = true;
            } else {
              setLoadError(
                err instanceof Error
                  ? err.message
                  : "Could not load session state.",
              );
              setLoading(false);
              return;
            }
          }
        }

        const [rev, serverDraft] = await Promise.all([
          fetchReview(targetRunId, controller.signal),
          loadDraft(targetRunId, controller.signal).catch(() => null),
        ]);
        if (!active) return;

        const localBackup = loadLocalDraft(targetRunId);
        const chosenSnapshotJson =
          localBackup && localBackup.dirty
            ? localBackup.snapshot
            : (serverDraft?.snapshot ?? localBackup?.snapshot ?? null);

        if (serverDraft) {
          draftIdRef.current = serverDraft.draftId;
          draftRevisionRef.current = serverDraft.revision;
          lastSavedSnapshotRef.current = serverDraft.snapshot;
        } else if (localBackup) {
          draftIdRef.current = localBackup.draftId;
          draftRevisionRef.current = localBackup.revision;
        } else {
          draftIdRef.current = null;
          draftRevisionRef.current = 0;
          lastSavedSnapshotRef.current = "";
        }

        if (!startView && networkFailureFallback && chosenSnapshotJson) {
          try {
            const parsedSnap = TrainingSnapshotSchema.parse(
              JSON.parse(chosenSnapshotJson),
            );
            startView = buildFallbackRunStart(
              targetRunId,
              rev.mode,
              parsedSnap.rootFen,
              parsedSnap.positionId,
              parsedSnap.history,
            );
          } catch {
            // Fall through to receipt or default fallback below.
          }
        }

        let resolvedReceipt: ReceiptView | null = null;
        if (rev.stage === "RECEIPT") {
          try {
            resolvedReceipt = await fetchReceipt(
              targetRunId,
              controller.signal,
            );
          } catch {
            resolvedReceipt = rev;
          }
          if (!active) return;
          if (!startView && networkFailureFallback) {
            startView = buildFallbackRunStart(
              targetRunId,
              rev.mode,
              (resolvedReceipt ?? rev).rootFen,
            );
          }
        }

        if (!startView) {
          setLoadError(
            "This position isn't available. Start a new session from Today.",
          );
          setLoading(false);
          return;
        }

        saveRunStart(startView);
        setRunStart(startView);
        setReview(rev);
        setReceipt(resolvedReceipt);
        setAnchors(loadAnchors(targetRunId));

        if ("latestSubmissionId" in rev && rev.latestSubmissionId) {
          latestSubmissionIdRef.current = rev.latestSubmissionId;
        } else if ("submissionId" in rev && rev.submissionId) {
          latestSubmissionIdRef.current = rev.submissionId;
        } else {
          latestSubmissionIdRef.current = null;
        }

        if (rev.stage === "SPARRING") {
          setSparringFen(rev.currentFen);
          setSparringMoves([]);
        }

        await hydrateFromSnapshot(startView, chosenSnapshotJson);
      } catch (err) {
        if (!active || controller.signal.aborted) return;
        if (err instanceof ApiClientError && err.status === 404) {
          setLoadError(
            "This position isn't available. Start a new session from Today.",
          );
        } else {
          setLoadError(
            err instanceof Error
              ? err.message
              : "Could not load session state.",
          );
        }
      } finally {
        if (active) setLoading(false);
      }
    }

    void boot();
    return () => {
      active = false;
      controller.abort();
    };
  }, [
    activeRunId,
    fixturePreset,
    hydrateFromSnapshot,
    isSummaryView,
    onNavigate,
    routeMode,
    search,
    searchParams,
  ]);

  // Poll AUDITING job until stage advances.
  useEffect(() => {
    if (isFixtureSession || !runStart || review?.stage !== "AUDITING") return;
    let active = true;
    const controller = new AbortController();
    let timerId: number | null = null;

    async function poll(delayMs: number) {
      timerId = window.setTimeout(async () => {
        if (!active || !runStart || review?.stage !== "AUDITING") return;
        let nextDelay = Math.min(15000, Math.max(500, delayMs * 1.5));
        try {
          if (review.jobId) {
            const job = await fetchJobProgress(review.jobId, controller.signal);
            if (!active) return;
            nextDelay = Math.min(
              15000,
              Math.max(job.retryAfterMs || 0, delayMs * 1.5),
            );
            if (
              job.state === "COMPLETE" ||
              (job.kind === "AUDIT" && job.state === "PARTIAL") ||
              job.state === "FAILED" ||
              job.state === "CANCELLED"
            ) {
              const updated = await fetchReview(
                runStart.runId,
                controller.signal,
              );
              if (!active) return;
              if (updated.stage === "RECEIPT") {
                const rcpt = await fetchReceipt(
                  runStart.runId,
                  controller.signal,
                ).catch(() => updated);
                if (!active) return;
                setReceipt(rcpt);
              }
              setReview(updated);
              return;
            }
          } else {
            const updated = await fetchReview(
              runStart.runId,
              controller.signal,
            );
            if (!active) return;
            if (updated.stage !== "AUDITING") {
              if (updated.stage === "RECEIPT") {
                const rcpt = await fetchReceipt(
                  runStart.runId,
                  controller.signal,
                ).catch(() => updated);
                if (!active) return;
                setReceipt(rcpt);
              }
              setReview(updated);
              return;
            }
          }
        } catch {
          // Transient polling error retries with backoff.
        }
        if (active) void poll(nextDelay);
      }, delayMs);
    }

    void poll(Math.max(400, review.retryAfterMs ?? 700));
    return () => {
      active = false;
      controller.abort();
      if (timerId !== null) window.clearTimeout(timerId);
    };
  }, [isFixtureSession, review, runStart]);

  // Serialize and compute exact WASM legality before saving or submitting.
  const prepareValidatedSnapshot = useCallback(
    async (
      state: TreeState,
      lifecycle: "DRAFT" | "SUBMITTED",
    ): Promise<{ snapshotJson: string; syncedState: TreeState }> => {
      const wireNodes = Object.fromEntries(
        Object.entries(state.nodes).map(([id, n]) => [
          id,
          {
            nodeId: n.nodeId,
            parentId: n.parentId,
            ply: n.ply,
            mode: n.mode,
            move: n.move,
            declaredEval: n.declaredEval,
            strictlyLegal: n.strictlyLegal,
            strictFen: n.strictFen,
            firstCorruptionPly: n.firstCorruptionPly,
            corruption: n.corruption,
            children: n.children,
            enteredAtMs: n.enteredAtMs,
            input: n.input,
          },
        ]),
      );
      const facts = await deriveTreeLegality(
        state.rootFen,
        state.history,
        wireNodes,
      );
      const synced = treeReducer(state, { type: "APPLY_LEGALITY", facts });
      dispatchTree({ type: "APPLY_LEGALITY", facts });
      const snap = toTrainingSnapshot(synced, lifecycle, getElapsedMs());
      return { snapshotJson: JSON.stringify(snap), syncedState: synced };
    },
    [getElapsedMs],
  );

  // Determine if the user is actively editing in workbench mode.
  const canEditWorkbench =
    !isFixtureSession &&
    !loading &&
    runStart !== null &&
    (review?.stage === "ANALYZING" || isRevising);

  // Debounced autosave to backend + synchronous local backup.
  useEffect(() => {
    if (!runStart || !canEditWorkbench) return;
    const isEmptyRoot =
      treeState.candidateIds.length === 0 &&
      treeState.closedAnswer === null &&
      treeState.reasonChoiceId === null &&
      treeState.freeTextReason.trim() === "";
    if (isEmptyRoot) return;

    let cancelled = false;
    if (pendingSaveTimerRef.current !== null) {
      window.clearTimeout(pendingSaveTimerRef.current);
    }

    pendingSaveTimerRef.current = window.setTimeout(async () => {
      try {
        const { snapshotJson } = await prepareValidatedSnapshot(
          treeState,
          "DRAFT",
        );
        if (cancelled) return;
        if (snapshotJson === lastSavedSnapshotRef.current) return;

        saveLocalDraft({
          runId: runStart.runId,
          draftId: draftIdRef.current,
          revision: draftRevisionRef.current,
          snapshot: snapshotJson,
          dirty: true,
          savedAtMs: Date.now(),
        });

        const res = await saveDraft(runStart.runId, {
          commandKey: makeCommandKey("draft"),
          draftId: draftIdRef.current,
          expectedRevision: draftRevisionRef.current,
          snapshot: snapshotJson,
        });
        if (cancelled) return;
        draftIdRef.current = res.draftId;
        draftRevisionRef.current = res.revision;
        lastSavedSnapshotRef.current = snapshotJson;
        setOfflineSaved(false);
        saveLocalDraft({
          runId: runStart.runId,
          draftId: res.draftId,
          revision: res.revision,
          snapshot: snapshotJson,
          dirty: false,
          savedAtMs: Date.now(),
        });
      } catch (err) {
        if (cancelled) return;
        if (
          err instanceof ApiClientError &&
          err.code === "NETWORK_UNAVAILABLE"
        ) {
          setOfflineSaved(true);
        } else if (
          err instanceof ApiClientError &&
          (err.status === 409 || err.code === "DRAFT_CONFLICT")
        ) {
          try {
            const fresh = await loadDraft(runStart.runId);
            if (!cancelled && fresh) {
              draftIdRef.current = fresh.draftId;
              draftRevisionRef.current = fresh.revision;
              setNotice(
                "Draft was updated in another tab. Re-synced draft revision; your latest edit will save on the next change.",
              );
            }
          } catch {
            if (!cancelled) {
              setNotice(
                "Draft revision conflict detected. Reload if changes do not sync.",
              );
            }
          }
        }
      }
    }, 1200);

    return () => {
      cancelled = true;
      if (pendingSaveTimerRef.current !== null) {
        window.clearTimeout(pendingSaveTimerRef.current);
      }
    };
  }, [canEditWorkbench, prepareValidatedSnapshot, runStart, treeState]);

  const currentStage = playOut ? "PLAY_OUT" : (review?.stage ?? "ANALYZING");

  const mode = runStart?.mode ?? treeState.mode;
  const spec = assistanceSpec(mode);
  const notationFormat: "SAN" | "COORDINATES" = spec.visual.maskNotation
    ? "COORDINATES"
    : "SAN";
  const closedPrompt = runStart?.exercise?.prompt?.closedAnswer ?? null;
  const closedType = closedPrompt?.type ?? null;
  const isClosedPrompt = closedPrompt !== null;
  const isAnalyzingClosed =
    isClosedPrompt && (currentStage === "ANALYZING" || isRevising);
  const curNode = treeState.nodes[treeState.curNodeId] ?? treeState.nodes.root;
  const activePath = useMemo(
    () => pathToNode(treeState.nodes, treeState.curNodeId),
    [treeState.nodes, treeState.curNodeId],
  );
  const legalBaseFen =
    curNode?.strictlyLegal && curNode.strictFen
      ? curNode.strictFen
      : treeState.rootFen;

  useEffect(() => {
    setSelectedOrigin(null);
    setPromotionPending(null);
    setDisambiguation(null);
    setCoordInput("");
    setSingleCandReminder(false);
    setConfirmModalOpen(false);
    setCheckpointMode(false);
    setNoteOpen(false);
    setClosedAnswerSan(null);
    setPlayOut(null);
    setKept(false);
    setMastered(false);
    setReplayPly(0);
    setReceiptTrack("CRITICAL");
    setReceiptAltIndex(0);
    setReceiptPreviewFen(null);
    setIsRevising(false);
    setBlindRevisionPending(false);
    setSeeingPinpointBoard(false);
    setSparringMoves([]);
    setSparringFen(null);
    setSparringFeedback(null);
    setTrace(null);
    setOfflineSaved(false);
    setPaused(false);
    pendingSubmissionRef.current = null;
    accumulatedElapsedMsRef.current = 0;
    elapsedStartRef.current = Date.now();
    setElapsedSeconds(0);
  }, [runStart?.runId]);

  useEffect(() => {
    const ans = treeState.closedAnswer;
    if (!ans || ans.type !== "PAWN_MOVE" || notationFormat === "COORDINATES") {
      setClosedAnswerSan(null);
      return;
    }
    let active = true;
    void formatMoveSan(treeState.rootFen, ans.move)
      .then((san) => {
        if (active) setClosedAnswerSan(san);
      })
      .catch(() => {
        if (active) setClosedAnswerSan(null);
      });
    return () => {
      active = false;
    };
  }, [notationFormat, treeState.closedAnswer, treeState.rootFen]);

  // Guided destination dots when an origin square is selected.
  useEffect(() => {
    if (
      !selectedOrigin ||
      !spec.visual.legalDestDots ||
      (currentStage !== "ANALYZING" && !isRevising) ||
      (isClosedPrompt && closedType !== "PAWN_MOVE") ||
      (closedType === "PAWN_MOVE" &&
        fenPieces(treeState.rootFen).get(selectedOrigin)?.[1] !== "p")
    ) {
      setGuidedDests([]);
      return;
    }
    let active = true;
    void legalDestsFrom(legalBaseFen, selectedOrigin).then((list) => {
      if (active) {
        setGuidedDests(list.map((m) => m.uci.slice(2, 4)));
      }
    });
    return () => {
      active = false;
    };
  }, [
    selectedOrigin,
    spec.visual.legalDestDots,
    legalBaseFen,
    currentStage,
    isRevising,
    isClosedPrompt,
    closedType,
    treeState.rootFen,
  ]);

  // Guided ghost pieces + variation/candidate arrows.
  const guidedGhosts = useMemo<GhostOverlay[]>(() => {
    if (!spec.visual.ghostPieces || currentStage !== "ANALYZING") {
      if (!isRevising || !spec.visual.ghostPieces) return [];
    }
    if (!curNode || curNode.nodeId === "root" || !curNode.strictFen) return [];
    const rootP = fenPieces(treeState.rootFen);
    const curP = fenPieces(curNode.strictFen);
    const ghosts: GhostOverlay[] = [];
    for (const [sq, pc] of rootP) {
      if (curP.get(sq) !== pc) {
        ghosts.push({ square: sq, piece: pc, kind: "moved" });
      }
    }
    for (const [sq, pc] of curP) {
      if (rootP.get(sq) !== pc) {
        ghosts.push({ square: sq, piece: pc, kind: "captured" });
      }
    }
    return ghosts;
  }, [
    spec.visual.ghostPieces,
    currentStage,
    isRevising,
    curNode,
    treeState.rootFen,
  ]);

  const guidedArrows = useMemo<GuidedArrow[]>(() => {
    if (!spec.visual.numberedCandidateArrows) return [];
    if (currentStage !== "ANALYZING" && !isRevising) return [];
    const arrows: GuidedArrow[] = [];
    if (curNode?.nodeId === "root" || activePath.length <= 1) {
      treeState.candidateIds.forEach((id, idx) => {
        const mv = treeState.nodes[id]?.move;
        if (mv) {
          arrows.push({
            from: mv.slice(0, 2),
            to: mv.slice(2, 4),
            kind: idx === 0 ? "you" : "alt",
            badge: String(idx + 1),
          });
        }
      });
    } else if (spec.visual.variationLines) {
      for (let i = 1; i < activePath.length; i += 1) {
        const mv = activePath[i]?.move;
        if (mv) {
          arrows.push({
            from: mv.slice(0, 2),
            to: mv.slice(2, 4),
            kind: i === activePath.length - 1 ? "you" : "alt",
          });
        }
      }
    }
    return arrows;
  }, [
    spec.visual.numberedCandidateArrows,
    spec.visual.variationLines,
    currentStage,
    isRevising,
    curNode?.nodeId,
    activePath,
    treeState.candidateIds,
    treeState.nodes,
  ]);

  const commitStrictMove = useCallback(
    async (
      from: string,
      to: string,
      promo: string | undefined,
      input: "DRAG" | "ORIGIN_TARGET_TAP" | "DESTINATION_TAP",
    ) => {
      const uci = promo ? `${from}${to}${promo}` : `${from}${to}`;
      const parentId = treeState.curNodeId;
      const parent = treeState.nodes[parentId];

      let strictlyLegal = false;
      let strictFen: string | null = null;
      let firstCorruptionPly: number | null =
        parent?.firstCorruptionPly ?? null;
      let corruption = parent?.corruption ? "INHERITED" : null;

      if (parent?.strictlyLegal && parent.strictFen) {
        const check = await tryMove(parent.strictFen, from, to, promo);
        if (check.kind === "legal") {
          strictlyLegal = true;
          strictFen = check.move.lastLegalFen;
          firstCorruptionPly = null;
          corruption = null;
        } else {
          // Strict OTB: never reveal legality or gate promotion prompts on strictFen mid-calculation.
          strictlyLegal = false;
          strictFen = null;
          firstCorruptionPly = (parent.ply ?? 0) + 1;
          corruption =
            (await classifyIllegalMove(parent.strictFen, uci)) ??
            "ILLEGAL_GEOMETRY";
        }
      }

      dispatchTree({
        type: "APPEND",
        parentId,
        uci,
        san: null,
        input,
        strictlyLegal,
        strictFen,
        firstCorruptionPly,
        corruption: corruption as
          | "GHOST_ORIGIN"
          | "PIN_BREACH"
          | "BLOCKED_RAY"
          | "UNRESOLVED_CHECK"
          | "ILLEGAL_GEOMETRY"
          | "INHERITED"
          | null,
        enteredAtMs: Math.round(getElapsedMs()),
      });
    },
    [getElapsedMs, treeState.curNodeId, treeState.nodes],
  );

  const handleSparringOrPlayoutMove = useCallback(
    async (from: string, to: string, promo?: "q" | "r" | "b" | "n") => {
      const liveFen =
        currentStage === "PLAY_OUT" ? playOut?.currentFen : sparringFen;
      if (!liveFen) return;

      const check = await tryMove(liveFen, from, to, promo);
      if (check.kind === "illegal") {
        setIllegalPulse((p) => ({ key: p.key + 1, sq: to }));
        return;
      }
      if (check.kind === "needs_promotion") {
        setPromotionPending({
          from,
          to,
          input: "ORIGIN_TARGET_TAP",
          side: fenTurn(liveFen),
        });
        return;
      }

      if (currentStage === "SPARRING") {
        setSparringMoves((prev) => [...prev, check.uci]);
        setSparringFen(check.fen);
        setSparringFeedback(null);
      } else if (currentStage === "PLAY_OUT" && playOut) {
        if (isFixtureSession) {
          setPlayOut({
            ...playOut,
            currentFen: check.fen,
            lastMove: check.uci,
            playerMoves: [...playOut.playerMoves, check.uci],
            ply: playOut.ply + 1,
          });
          return;
        }
        setBusyAction("playout-move");
        try {
          const next = await submitPlayoutMove(playOut.attemptId, {
            commandKey: makeCommandKey("playout-mv"),
            move: check.uci,
          });
          setPlayOut(next);
        } catch (err) {
          setNotice(err instanceof Error ? err.message : "Move rejected.");
        } finally {
          setBusyAction(null);
        }
      }
    },
    [currentStage, isFixtureSession, playOut, sparringFen],
  );

  const handleSquarePick = useCallback(
    (sq: string) => {
      if (
        !isAnalyzingClosed ||
        spec.requireExplicitCoordinates ||
        (closedType !== "SQUARE" && closedType !== "PIECE")
      ) {
        return;
      }
      if (closedType === "SQUARE") {
        dispatchTree({
          type: "SET_CLOSED_ANSWER",
          answer: { type: "SQUARE", square: sq },
        });
        return;
      }
      if (!fenPieces(treeState.rootFen).has(sq)) {
        setIllegalPulse((p) => ({ key: p.key + 1, sq }));
        return;
      }
      dispatchTree({
        type: "SET_CLOSED_ANSWER",
        answer: { type: "PIECE", square: sq },
      });
    },
    [
      closedType,
      isAnalyzingClosed,
      spec.requireExplicitCoordinates,
      treeState.rootFen,
    ],
  );

  const handleMoveAttempt = useCallback(
    async (attempt: {
      from: string;
      to: string;
      input: "DRAG" | "ORIGIN_TARGET_TAP";
    }) => {
      if (currentStage === "SPARRING" || currentStage === "PLAY_OUT") {
        await handleSparringOrPlayoutMove(attempt.from, attempt.to);
        return;
      }
      if (currentStage !== "ANALYZING" && !isRevising) return;

      if (isClosedPrompt) {
        if (closedType !== "PAWN_MOVE" || spec.requireExplicitCoordinates) {
          return;
        }
        const piece = fenPieces(treeState.rootFen).get(attempt.from);
        if (!piece || piece[1] !== "p") {
          setIllegalPulse((p) => ({ key: p.key + 1, sq: attempt.to }));
          return;
        }
        const check = await tryMove(
          treeState.rootFen,
          attempt.from,
          attempt.to,
        );
        if (check.kind === "illegal") {
          setIllegalPulse((p) => ({ key: p.key + 1, sq: attempt.to }));
          return;
        }
        if (check.kind === "needs_promotion") {
          setPromotionPending({
            from: attempt.from,
            to: attempt.to,
            input: attempt.input,
            side: fenTurn(treeState.rootFen),
          });
          return;
        }
        setTrace({ from: attempt.from, to: attempt.to, key: Date.now() });
        dispatchTree({
          type: "SET_CLOSED_ANSWER",
          answer: { type: "PAWN_MOVE", move: check.uci },
        });
        return;
      }

      if (spec.legality === "RELAXED") {
        await commitStrictMove(
          attempt.from,
          attempt.to,
          undefined,
          attempt.input,
        );
        return;
      }

      const check = await tryMove(legalBaseFen, attempt.from, attempt.to);
      if (check.kind === "illegal") {
        setIllegalPulse((p) => ({ key: p.key + 1, sq: attempt.to }));
        return;
      }
      if (check.kind === "needs_promotion") {
        setPromotionPending({
          from: attempt.from,
          to: attempt.to,
          input: attempt.input,
          side: fenTurn(legalBaseFen),
        });
        return;
      }
      const san = await formatMoveSan(legalBaseFen, check.uci);
      setTrace({ from: attempt.from, to: attempt.to, key: Date.now() });
      dispatchTree({
        type: "APPEND",
        parentId: treeState.curNodeId,
        uci: check.uci,
        san,
        input: attempt.input,
        strictlyLegal: true,
        strictFen: check.fen,
        firstCorruptionPly: null,
        corruption: null,
        enteredAtMs: Math.round(getElapsedMs()),
      });
    },
    [
      closedType,
      commitStrictMove,
      currentStage,
      getElapsedMs,
      handleSparringOrPlayoutMove,
      isClosedPrompt,
      isRevising,
      legalBaseFen,
      spec.legality,
      spec.requireExplicitCoordinates,
      treeState.curNodeId,
      treeState.rootFen,
    ],
  );

  const handleDestinationTap = useCallback(
    async (dest: string) => {
      if (!spec.allowDestinationAuto) return;
      if (currentStage === "SPARRING" || currentStage === "PLAY_OUT") {
        const liveFen =
          currentStage === "PLAY_OUT" ? playOut?.currentFen : sparringFen;
        if (!liveFen) return;
        const movers = await legalMoversTo(liveFen, dest);
        if (movers.length === 1) {
          await handleSparringOrPlayoutMove(movers[0]!.from, dest);
        } else if (movers.length > 1) {
          setDisambiguation(movers);
        }
        return;
      }
      if (currentStage !== "ANALYZING" && !isRevising) return;

      if (isClosedPrompt) {
        if (closedType !== "PAWN_MOVE" || spec.requireExplicitCoordinates) {
          return;
        }
        const pawnMovers = (
          await legalMoversTo(treeState.rootFen, dest)
        ).filter((m) => m.piece[1] === "p");
        if (pawnMovers.length === 0) return;
        if (pawnMovers.length > 1) {
          setDisambiguation(pawnMovers);
          return;
        }
        const opt = pawnMovers[0]!;
        if (opt.isPromotion) {
          setPromotionPending({
            from: opt.from,
            to: dest,
            input: "DESTINATION_TAP",
            side: fenTurn(treeState.rootFen),
          });
          return;
        }
        setTrace({ from: opt.from, to: dest, key: Date.now() });
        dispatchTree({
          type: "SET_CLOSED_ANSWER",
          answer: { type: "PAWN_MOVE", move: opt.uci },
        });
        return;
      }

      const movers = await legalMoversTo(legalBaseFen, dest);
      if (movers.length === 0) return;
      if (movers.length > 1) {
        setDisambiguation(movers);
        return;
      }
      const opt = movers[0]!;
      if (opt.isPromotion) {
        setPromotionPending({
          from: opt.from,
          to: dest,
          input: "DESTINATION_TAP",
          side: fenTurn(legalBaseFen),
        });
        return;
      }
      const san = await formatMoveSan(legalBaseFen, opt.uci);
      setTrace({ from: opt.from, to: dest, key: Date.now() });
      dispatchTree({
        type: "APPEND",
        parentId: treeState.curNodeId,
        uci: opt.uci,
        san,
        input: "DESTINATION_TAP",
        strictlyLegal: true,
        strictFen: opt.fen,
        firstCorruptionPly: null,
        corruption: null,
        enteredAtMs: Math.round(getElapsedMs()),
      });
    },
    [
      closedType,
      currentStage,
      getElapsedMs,
      handleSparringOrPlayoutMove,
      isClosedPrompt,
      isRevising,
      legalBaseFen,
      playOut?.currentFen,
      sparringFen,
      spec.allowDestinationAuto,
      spec.requireExplicitCoordinates,
      treeState.curNodeId,
      treeState.rootFen,
    ],
  );

  const handleChooseDisambiguation = async (opt: LegalMoverOption) => {
    setDisambiguation(null);
    const dest = opt.uci.slice(2, 4);
    if (currentStage === "SPARRING" || currentStage === "PLAY_OUT") {
      await handleSparringOrPlayoutMove(opt.from, dest);
      return;
    }
    if (isClosedPrompt) {
      if (closedType !== "PAWN_MOVE" || spec.requireExplicitCoordinates) {
        return;
      }
      if (opt.isPromotion) {
        setPromotionPending({
          from: opt.from,
          to: dest,
          input: "DESTINATION_TAP",
          side: fenTurn(treeState.rootFen),
        });
        return;
      }
      setTrace({ from: opt.from, to: dest, key: Date.now() });
      dispatchTree({
        type: "SET_CLOSED_ANSWER",
        answer: { type: "PAWN_MOVE", move: opt.uci },
      });
      return;
    }
    if (opt.isPromotion) {
      setPromotionPending({
        from: opt.from,
        to: dest,
        input: "DESTINATION_TAP",
        side: fenTurn(legalBaseFen),
      });
      return;
    }
    const san = await formatMoveSan(legalBaseFen, opt.uci);
    setTrace({ from: opt.from, to: dest, key: Date.now() });
    dispatchTree({
      type: "APPEND",
      parentId: treeState.curNodeId,
      uci: opt.uci,
      san,
      input: "DESTINATION_TAP",
      strictlyLegal: true,
      strictFen: opt.fen,
      firstCorruptionPly: null,
      corruption: null,
      enteredAtMs: Math.round(getElapsedMs()),
    });
  };

  const handleChoosePromotion = async (promo: "q" | "r" | "b" | "n") => {
    const pending = promotionPending;
    if (!pending) return;
    setPromotionPending(null);
    if (currentStage === "SPARRING" || currentStage === "PLAY_OUT") {
      await handleSparringOrPlayoutMove(pending.from, pending.to, promo);
      return;
    }
    if (isClosedPrompt) {
      if (closedType !== "PAWN_MOVE" || spec.requireExplicitCoordinates) {
        return;
      }
      const check = await tryMove(
        treeState.rootFen,
        pending.from,
        pending.to,
        promo,
      );
      if (check.kind !== "legal") return;
      setTrace({ from: pending.from, to: pending.to, key: Date.now() });
      dispatchTree({
        type: "SET_CLOSED_ANSWER",
        answer: { type: "PAWN_MOVE", move: check.uci },
      });
      return;
    }
    if (spec.legality === "RELAXED") {
      await commitStrictMove(pending.from, pending.to, promo, pending.input);
      return;
    }
    const check = await tryMove(legalBaseFen, pending.from, pending.to, promo);
    if (check.kind !== "legal") return;
    const san = await formatMoveSan(legalBaseFen, check.uci);
    setTrace({ from: pending.from, to: pending.to, key: Date.now() });
    dispatchTree({
      type: "APPEND",
      parentId: treeState.curNodeId,
      uci: check.uci,
      san,
      input: pending.input,
      strictlyLegal: true,
      strictFen: check.fen,
      firstCorruptionPly: null,
      corruption: null,
      enteredAtMs: Math.round(getElapsedMs()),
    });
  };

  const handleToggleCheckpointSquare = (sq: string) => {
    if (!runStart || spec.visual.checkpointMode === "NONE") return;
    const existing = anchors.find((a) => a.nodeId === treeState.curNodeId);
    const prevSquares = existing?.squares ?? [];
    const nextSquares = prevSquares.includes(sq)
      ? prevSquares.filter((s) => s !== sq)
      : [...prevSquares, sq];
    const verified =
      spec.visual.checkpointMode === "VERIFIED_ANCHORS"
        ? Boolean(curNode?.strictFen && fenPieces(curNode.strictFen).has(sq))
        : null;
    const updated: CheckpointAnchor[] = [
      ...anchors.filter((a) => a.nodeId !== treeState.curNodeId),
      {
        nodeId: treeState.curNodeId,
        ply: curNode?.ply ?? 0,
        squares: nextSquares,
        verified,
      },
    ];
    setAnchors(updated);
    saveAnchors(runStart.runId, updated);
  };

  const handleStrictCoordSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (isClosedPrompt) {
      if (closedType === "SQUARE" || closedType === "PIECE") {
        const cleanSq = coordInput.trim().toLowerCase();
        if (!/^[a-h][1-8]$/.test(cleanSq)) return;
        setCoordInput("");
        dispatchTree({
          type: "SET_CLOSED_ANSWER",
          answer: { type: closedType, square: cleanSq },
        });
        return;
      }
      if (closedType === "PAWN_MOVE") {
        const cleanMove = coordInput
          .trim()
          .toLowerCase()
          .replace(/[^a-h1-8qrbn]/g, "");
        if (!/^[a-h][1-8][a-h][1-8][qrbn]?$/.test(cleanMove)) return;
        setCoordInput("");
        dispatchTree({
          type: "SET_CLOSED_ANSWER",
          answer: { type: "PAWN_MOVE", move: cleanMove },
        });
        return;
      }
      return;
    }
    const clean = coordInput
      .trim()
      .toLowerCase()
      .replace(/[^a-h1-8qrbn]/g, "");
    if (!/^[a-h][1-8][a-h][1-8][qrbn]?$/.test(clean)) return;
    const from = clean.slice(0, 2);
    const to = clean.slice(2, 4);
    const promo = clean.length === 5 ? clean[4] : undefined;
    setCoordInput("");
    if (spec.legality === "RELAXED") {
      await commitStrictMove(from, to, promo, "ORIGIN_TARGET_TAP");
    } else {
      const check = await tryMove(legalBaseFen, from, to, promo);
      if (check.kind === "legal") {
        const san = await formatMoveSan(legalBaseFen, check.uci);
        setTrace({ from, to, key: Date.now() });
        dispatchTree({
          type: "APPEND",
          parentId: treeState.curNodeId,
          uci: check.uci,
          san,
          input: "ORIGIN_TARGET_TAP",
          strictlyLegal: true,
          strictFen: check.fen,
          firstCorruptionPly: null,
          corruption: null,
          enteredAtMs: Math.round(getElapsedMs()),
        });
      }
    }
  };

  const executeCommit = useCallback(async () => {
    if (!runStart) return;
    if (isFixtureSession) {
      setNotice("Fixture preview: submission actions require the live server.");
      setConfirmModalOpen(false);
      return;
    }

    if (pendingSaveTimerRef.current !== null) {
      window.clearTimeout(pendingSaveTimerRef.current);
      pendingSaveTimerRef.current = null;
    }
    setConfirmModalOpen(false);
    setSingleCandReminder(false);
    setBusyAction("commit");
    setNotice(null);

    try {
      const { snapshotJson } = await prepareValidatedSnapshot(
        treeState,
        "SUBMITTED",
      );
      const prevSubId = latestSubmissionIdRef.current;
      const fingerprint = `${runStart.runId}|${prevSubId ?? "initial"}|${blindRevisionPending}|${snapshotJson}`;
      let pending = pendingSubmissionRef.current;
      if (!pending || pending.fingerprint !== fingerprint) {
        pending = {
          fingerprint,
          submissionId: makeClientId("sub"),
          idempotencyKey: makeCommandKey("submit"),
        };
        pendingSubmissionRef.current = pending;
      }

      const res = await submitRun(runStart.runId, {
        submissionId: pending.submissionId,
        idempotencyKey: pending.idempotencyKey,
        expectedPreviousSubmissionId: prevSubId,
        snapshot: snapshotJson,
        blindRevision: blindRevisionPending,
      });

      pendingSubmissionRef.current = null;
      latestSubmissionIdRef.current = pending.submissionId;
      setIsRevising(false);
      setBlindRevisionPending(false);

      if (res.kind === "immediate") {
        setReview({ ...res.data, stage: "IMMEDIATE_REVIEW" });
        return;
      }

      const refreshed = await fetchReview(runStart.runId);
      if (refreshed.stage === "RECEIPT") {
        const rcpt = await fetchReceipt(runStart.runId).catch(() => refreshed);
        setReceipt(rcpt);
      }
      setReview(refreshed);
    } catch (err) {
      if (err instanceof ApiClientError && err.code === "STALE_SUBMISSION") {
        const latest = await fetchReview(runStart.runId).catch(() => null);
        if (latest) {
          setReview(latest);
          if (latest.stage === "RECEIPT") {
            const rcpt = await fetchReceipt(runStart.runId).catch(() => latest);
            setReceipt(rcpt);
          }
        }
        setNotice(err.message);
      } else {
        setNotice(
          err instanceof Error
            ? err.message
            : "Could not submit your analysis.",
        );
      }
    } finally {
      setBusyAction(null);
    }
  }, [
    blindRevisionPending,
    isFixtureSession,
    prepareValidatedSnapshot,
    runStart,
    treeState,
  ]);

  const handleCommitClick = () => {
    const hasClosedAnswer = treeState.closedAnswer !== null;
    if (isClosedPrompt && !hasClosedAnswer) {
      setNotice("Select an answer before committing.");
      return;
    }
    if (
      !isClosedPrompt &&
      treeState.candidateIds.length === 0 &&
      !hasClosedAnswer
    ) {
      setNotice("Play at least one candidate move before committing.");
      return;
    }
    if (
      spec.visual.preCommitReminder &&
      treeState.candidateIds.length === 1 &&
      !hasClosedAnswer &&
      !singleCandReminder
    ) {
      setSingleCandReminder(true);
      return;
    }
    if (spec.visual.confirmSheet) {
      setConfirmModalOpen(true);
      return;
    }
    void executeCommit();
  };

  const handleConfirmBlindCheck = async () => {
    if (!runStart || review?.stage !== "BLIND_CHECK") return;
    if (isFixtureSession) return;
    setBusyAction("blind-confirm");
    setNotice(null);
    const scope = `${runStart.runId}:${review.submissionId}`;
    try {
      await confirmBlindCheck(
        runStart.runId,
        stableCommandKey("blind-confirm", scope),
      );
      clearCommandKey("blind-confirm", scope);
      const next = await fetchReview(runStart.runId);
      if (next.stage === "RECEIPT") {
        const rcpt = await fetchReceipt(runStart.runId).catch(() => next);
        setReceipt(rcpt);
      }
      setReview(next);
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "Confirm failed.");
    } finally {
      setBusyAction(null);
    }
  };

  const handleGiveUp = async () => {
    if (!runStart) return;
    if (isFixtureSession) return;
    setBusyAction("give-up");
    setNotice(null);
    try {
      await giveUpRun(
        runStart.runId,
        stableCommandKey("give-up", runStart.runId),
      );
      clearCommandKey("give-up", runStart.runId);
      const next = await fetchReview(runStart.runId);
      if (next.stage === "RECEIPT") {
        setReceipt(await fetchReceipt(runStart.runId).catch(() => next));
      }
      setReview(next);
      setIsRevising(false);
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "Could not end run.");
    } finally {
      setBusyAction(null);
    }
  };

  const handleRequestHelp = async (tier: "PINPOINT" | "GEOMETRIC_HINT") => {
    if (!runStart) return;
    const expectedSubId =
      review && "submissionId" in review
        ? review.submissionId
        : latestSubmissionIdRef.current;
    if (!expectedSubId) return;
    setBusyAction("help");
    setNotice(null);
    const scope = `${runStart.runId}:${expectedSubId}:${tier}`;
    try {
      const pinpoint = await requestHelp(runStart.runId, {
        commandKey: stableCommandKey("help", scope),
        expectedSubmissionId: expectedSubId,
        tier,
      });
      clearCommandKey("help", scope);
      setReview({ ...pinpoint, stage: "PINPOINT" });
      setSeeingPinpointBoard(false);
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "Could not load clue.");
    } finally {
      setBusyAction(null);
    }
  };

  const handleAcknowledgeHelp = useCallback(
    async (eventId: string) => {
      if (isFixtureSession) return;
      try {
        await acknowledgeHelp(eventId);
      } catch {
        // Acknowledgement failure stays non-blocking.
      }
    },
    [isFixtureSession],
  );

  const handleStartSparring = async () => {
    if (!runStart || review?.stage !== "PINPOINT") return;
    const targetFaultIds =
      review.breakdownFaultIds && review.breakdownFaultIds.length > 0
        ? [...review.breakdownFaultIds]
        : review.faultIds && review.faultIds.length > 0
          ? [...review.faultIds]
          : review.breakdownFaultId
            ? [review.breakdownFaultId]
            : [];
    if (targetFaultIds.length === 0) return;
    if (isFixtureSession) return;
    setBusyAction("sparring-start");
    setNotice(null);
    const scope = `${runStart.runId}:${review.assistanceEventId}`;
    try {
      const sparring = await createChallenge(runStart.runId, {
        commandKey: stableCommandKey("sparring-start", scope),
        helpEventId: review.assistanceEventId,
        faultIds: targetFaultIds,
      });
      clearCommandKey("sparring-start", scope);
      setReview({ ...sparring, stage: "SPARRING" });
      setSparringFen(sparring.currentFen);
      setSparringMoves([]);
      setSparringFeedback(null);
      setSeeingPinpointBoard(false);
    } catch (err) {
      setNotice(
        err instanceof Error ? err.message : "Could not start sparring.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleSubmitSparringAttempt = async () => {
    if (
      !runStart ||
      review?.stage !== "SPARRING" ||
      sparringMoves.length === 0
    ) {
      return;
    }
    setBusyAction("sparring-submit");
    setNotice(null);
    const scope = `${review.challengeId}:${sparringMoves.join(",")}`;
    try {
      const res = await submitChallengeAttempt(review.challengeId, {
        commandKey: stableCommandKey("sparring-att", scope),
        moves: sparringMoves,
      });
      clearCommandKey("sparring-att", scope);
      if (res.resolved || res.repaired) {
        const next = await fetchReview(runStart.runId);
        if (next.stage === "RECEIPT") {
          const rcpt = await fetchReceipt(runStart.runId).catch(() => next);
          setReceipt(rcpt);
        }
        setSparringMoves([]);
        setReview(next);
        return;
      }
      setSparringFen(res.resultingFen || review.currentFen);
      setSparringMoves([]);
      setSparringFeedback(
        res.message ??
          (res.repaired
            ? "Good repair — continuing check."
            : "Try a stronger continuation."),
      );
    } catch (err) {
      setSparringFeedback(
        err instanceof Error ? err.message : "Could not verify attempt.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleKeep = async () => {
    if (!runStart || isFixtureSession) return;
    setBusyAction("keep");
    try {
      await keepRunPosition(
        runStart.runId,
        stableCommandKey("keep", runStart.runId),
      );
      setKept(true);
    } catch (err) {
      setNotice(
        err instanceof Error ? err.message : "Could not keep position.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleStartPlayOut = async () => {
    if (!runStart || isFixtureSession) return;
    setBusyAction("playout-start");
    try {
      const attempt = await startPlayout(runStart.runId, {
        commandKey: stableCommandKey("playout-start", runStart.runId),
      });
      setPlayOut(attempt);
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "Play-out unavailable.");
    } finally {
      setBusyAction(null);
    }
  };

  const handleFinishPosition = useCallback(async () => {
    if (!runStart) return;
    if (isFixtureSession) {
      onNavigate(buildAppHref("/session/summary", search));
      return;
    }

    const activeBench = loadActiveBenchmark();
    if (activeBench && activeBench.currentRunId === runStart.runId) {
      setBusyAction("next");
      try {
        const res = await nextBenchmarkItem(
          activeBench.blockId,
          stableCommandKey(
            "bench-next",
            `${activeBench.blockId}:${runStart.runId}`,
          ),
        );
        if (res.done || !res.run) {
          await closeBenchmark(activeBench.blockId, {
            commandKey: stableCommandKey("bench-close", activeBench.blockId),
            abandoned: false,
          });
          saveActiveBenchmark(null);
          onNavigate(`${buildAppHref("/drills", search)}#unseen-tests`);
          return;
        }
        saveActiveBenchmark({
          ...activeBench,
          currentOrdinal: res.currentOrdinal,
          totalItems: res.totalItems,
          currentRunId: res.run.runId,
        });
        saveRunStart(res.run);
        onNavigate(
          buildAppHref(
            `/session/${encodeURIComponent(res.run.runId)}?from=drills`,
            search,
          ),
        );
        return;
      } catch (err) {
        setNotice(
          err instanceof Error
            ? err.message
            : "Could not advance benchmark test right now.",
        );
        return;
      } finally {
        setBusyAction(null);
      }
    }

    const currentQueue = loadSessionQueue();
    const activeEntry = currentQueue?.entries[currentQueue.currentIndex];
    const belongsToQueue = Boolean(
      currentQueue &&
      activeEntry &&
      (activeEntry.runId === runStart.runId || activeEntry.runId === null),
    );
    if (currentQueue && belongsToQueue) {
      const updatedEntries = currentQueue.entries.map((entry, idx) =>
        idx === currentQueue.currentIndex
          ? {
              ...entry,
              runId: runStart.runId,
              outcome:
                receipt?.resolution.outcome ??
                (review?.stage === "IMMEDIATE_REVIEW"
                  ? review.resolutionOutcome
                  : undefined),
              initialFault: receipt?.initialAudit?.primaryFault ?? null,
            }
          : entry,
      );
      const nextIndex = currentQueue.currentIndex + 1;
      const recordedQueue: SessionQueueState = {
        ...currentQueue,
        entries: updatedEntries,
      };
      saveSessionQueue(recordedQueue);
      setQueue(recordedQueue);

      if (nextIndex >= updatedEntries.length) {
        const finishedQueue: SessionQueueState = {
          ...recordedQueue,
          currentIndex: nextIndex,
        };
        saveSessionQueue(finishedQueue);
        setQueue(finishedQueue);
        onNavigate(buildAppHref("/session/summary", search));
        return;
      }

      if (
        entitlement &&
        entitlement.features.dailyAuditLimit > 0 &&
        entitlement.features.dailyAuditsUsed >=
          entitlement.features.dailyAuditLimit
      ) {
        const trimmedQueue: SessionQueueState = {
          ...recordedQueue,
          currentIndex: nextIndex,
          entries: updatedEntries.slice(0, nextIndex),
        };
        saveSessionQueue(trimmedQueue);
        setQueue(trimmedQueue);
        setQuotaBlockReason(
          "You have reached today's free limit of analyzed positions. Here is your summary so far.",
        );
        onNavigate(buildAppHref("/session/summary", search));
        return;
      }

      const nextEntry = updatedEntries[nextIndex]!;
      try {
        const { started, cmdScope } = await startQueueEntry(
          currentQueue.sessionId,
          nextIndex,
          nextEntry,
          currentQueue.mode,
        );
        saveRunStart(started);
        const withRunEntries = updatedEntries.map((entry, idx) =>
          idx === nextIndex
            ? { ...entry, runId: started.runId, drill: started.drill }
            : entry,
        );
        const advancedQueue: SessionQueueState = {
          ...currentQueue,
          currentIndex: nextIndex,
          entries: withRunEntries,
        };
        saveSessionQueue(advancedQueue);
        setQueue(advancedQueue);
        clearStoredCommandKey(cmdScope);
        if (
          prefs.eyeBreaks &&
          Date.now() - lastEyeBreakAtRef.current >= 20 * 60 * 1000
        ) {
          lastEyeBreakAtRef.current = Date.now();
          setEyeBreakSeconds(20);
        }
        onNavigate(buildAppHref(`/session/${started.runId}`, search));
      } catch (err) {
        if (
          err instanceof ApiClientError &&
          ((err.status === 422 && err.code === "NO_CURATED_CONTENT") ||
            err.status === 402)
        ) {
          const trimmedQueue: SessionQueueState = {
            ...recordedQueue,
            currentIndex: nextIndex,
            entries: updatedEntries.slice(0, nextIndex),
          };
          saveSessionQueue(trimmedQueue);
          setQueue(trimmedQueue);
          onNavigate(buildAppHref("/session/summary", search));
        } else {
          setNotice(
            err instanceof Error
              ? err.message
              : "Could not start next position.",
          );
        }
      }
      return;
    }

    const fallbackSummary: SessionQueueState = {
      sessionId: `single-${runStart.runId}`,
      mode: runStart.mode,
      planId: null,
      minutes: null,
      currentIndex: 1,
      startedAtMs: Date.now() - getElapsedMs(),
      entries: [
        {
          runId: runStart.runId,
          positionId: runStart.position.positionId,
          exerciseVersionId: null,
          drill: runStart.drill,
          purpose: "PRACTICE",
          label: "Position 1",
          source: "personal",
          minutes: null,
          outcome:
            receipt?.resolution.outcome ??
            (review?.stage === "IMMEDIATE_REVIEW"
              ? review.resolutionOutcome
              : "INITIAL_SUCCESS"),
          initialFault: receipt?.initialAudit?.primaryFault ?? null,
        },
      ],
    };
    saveSessionQueue(fallbackSummary);
    setQueue(fallbackSummary);
    onNavigate(buildAppHref("/session/summary", search));
  }, [
    entitlement,
    getElapsedMs,
    isFixtureSession,
    onNavigate,
    prefs.eyeBreaks,
    receipt,
    review,
    runStart,
    search,
  ]);

  const editable = currentStage === "ANALYZING" || isRevising;

  // Reset manual board flip when starting a new position.
  useEffect(() => {
    setUserFlipped(false);
  }, [runStart?.runId]);

  // Size the board to the largest square that fits the board column without page scroll.
  useEffect(() => {
    const stageEl = boardStageRef.current;
    if (!stageEl) return;
    const updateSize = () => {
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const r = stageEl.getBoundingClientRect();
      const capH = boardCapRef.current?.getBoundingClientRect().height ?? 36;
      const stripsH = vw < 768 ? 44 : 58;
      let w: number;
      if (vw < 768) {
        w = Math.min(
          r.width || document.documentElement.clientWidth - 24,
          Math.floor(vh * 0.46),
        );
      } else if (vw < 1024) {
        w = Math.min(r.width || document.documentElement.clientWidth - 24, 640);
      } else if (zenMode) {
        w = Math.min(r.width, vh - 84 - stripsH, 780);
      } else {
        w = Math.min(r.width, r.height - capH - stripsH - 4);
      }
      const bs = Math.max(220, Math.floor(w));
      stageEl.style.setProperty("--sb-bs", `${bs}px`);
      stageEl.style.setProperty("--sb-bw", `${bs}px`);
    };
    updateSize();
    const ro = new ResizeObserver(updateSize);
    ro.observe(stageEl);
    window.addEventListener("resize", updateSize);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", updateSize);
    };
  }, [
    loading,
    runStart?.runId,
    treeState.candidateIds.length,
    currentStage,
    isRevising,
    zenMode,
  ]);

  const commitDisabled =
    busyAction !== null ||
    (isClosedPrompt
      ? treeState.closedAnswer === null
      : treeState.candidateIds.length === 0 && treeState.closedAnswer === null);

  const activeReceiptLineLength =
    receiptTrack === "ATTEMPT"
      ? (receipt?.playerLines[0]?.length ?? 0)
      : receiptTrack === "ALT"
        ? (receipt?.alternatives[receiptAltIndex]?.moves.length ?? 0)
        : (receipt?.bestLine?.length ?? 0);

  const { undoPrune, pruneWithUndo, handleUndoPrune } = useWorkbenchShortcuts({
    runId: runStart?.runId ?? null,
    treeState,
    notationStyle: prefs.notationStyle,
    editable,
    isClosedPrompt,
    commitEnabled: !commitDisabled,
    currentStage,
    seeingPinpointBoard,
    replayPly,
    receiptBestLineLength: activeReceiptLineLength,
    confirmModalOpen,
    singleCandReminder,
    checkpointMode,
    zenMode,
    shortcutSheetOpen,
    paused,
    eyeBreakOpen: eyeBreakSeconds !== null,
    onSelectNode: (nodeId) => {
      setSelectedOrigin(null);
      dispatchTree({ type: "SWITCH", nodeId });
    },
    onPruneNode: (nodeId) => {
      setSelectedOrigin(null);
      dispatchTree({ type: "PRUNE", nodeId });
    },
    onRestoreTree: (prevState) => {
      setSelectedOrigin(null);
      dispatchTree({ type: "RESTORE", state: prevState });
    },
    onCommit: handleCommitClick,
    onReplayPlyChange: setReplayPly,
    onReturnPinpointToRoot: () => setSeeingPinpointBoard(false),
    onCloseConfirmModal: () => setConfirmModalOpen(false),
    onDismissReminder: () => setSingleCandReminder(false),
    onExitCheckpoint: () => setCheckpointMode(false),
    onToggleZen: () =>
      setZenMode((prev) => {
        const next = !prev;
        setLiveAnnouncement(next ? "Zen mode enabled." : "Zen mode exited.");
        return next;
      }),
    onExitZen: () => {
      setZenMode(false);
      setLiveAnnouncement("Zen mode exited.");
    },
    onToggleFlip: () =>
      setUserFlipped((prev) => {
        const next = !prev;
        setLiveAnnouncement("Board flipped.");
        return next;
      }),
    onToggleShortcutSheet: () => setShortcutSheetOpen((prev) => !prev),
    onCloseShortcutSheet: () => setShortcutSheetOpen(false),
    onAnnounce: setLiveAnnouncement,
  });

  useEffect(() => {
    if (!modeMenu) return;
    modeMenuRef.current
      ?.querySelector<HTMLButtonElement>(
        '[aria-checked="true"], button:not(:disabled)',
      )
      ?.focus();
    const onPointerDown = (e: PointerEvent) => {
      const target = e.target as Node;
      if (
        modeMenuRef.current?.contains(target) ||
        modeChipRef.current?.contains(target)
      ) {
        return;
      }
      setModeMenu(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setModeMenu(null);
      modeChipRef.current?.focus();
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [modeMenu]);

  const handleModeSwitch = async (nextMode: AssistanceMode) => {
    setModeMenu(null);
    if (!runStart || nextMode === mode || isFixtureSession) return;
    setBusyAction("switch-mode");
    try {
      const linked = await startRun({
        commandKey: makeCommandKey("link-mode"),
        positionId: runStart.position.positionId,
        exerciseVersionId: null,
        mode: nextMode,
        drill: runStart.drill,
        linkedRunId: runStart.runId,
        purpose: "PRACTICE",
      });
      saveRunStart(linked);
      onNavigate(buildAppHref(`/session/${linked.runId}`, search));
    } catch (err) {
      setNotice(err instanceof Error ? err.message : "Could not switch mode.");
    } finally {
      setBusyAction(null);
    }
  };

  if (isSummaryView) {
    return (
      <SessionSummary
        session={session}
        search={search}
        queue={queue}
        consistency={consistency}
        onSignOut={onSignOut}
      />
    );
  }

  // Compute displayed board FEN and interaction rules based strictly on active stage.
  let boardFen = treeState.rootFen;
  let boardInteractive = currentStage === "ANALYZING" || isRevising;
  let boardLegalBase: string | null = legalBaseFen;
  let boardHighlightSquares: string[] = [];
  let boardLastMove: [string, string] | null = null;

  if (isAnalyzingClosed) {
    if (
      closedType === "BAND" ||
      closedType === "PLAN" ||
      spec.requireExplicitCoordinates
    ) {
      boardInteractive = false;
    } else {
      boardInteractive = true;
      boardLegalBase = treeState.rootFen;
      if (
        (closedType === "SQUARE" || closedType === "PIECE") &&
        (treeState.closedAnswer?.type === "SQUARE" ||
          treeState.closedAnswer?.type === "PIECE") &&
        !spec.visual.strictSquareCuesOnly
      ) {
        boardHighlightSquares = [treeState.closedAnswer.square];
      } else if (
        closedType === "PAWN_MOVE" &&
        treeState.closedAnswer?.type === "PAWN_MOVE" &&
        !spec.visual.strictSquareCuesOnly
      ) {
        boardLastMove = [
          treeState.closedAnswer.move.slice(0, 2),
          treeState.closedAnswer.move.slice(2, 4),
        ];
      }
    }
  }

  if (!isRevising) {
    if (currentStage === "PINPOINT" && review?.stage === "PINPOINT") {
      boardInteractive = false;
      boardFen = seeingPinpointBoard ? review.currentFen : treeState.rootFen;
      if (review.assistanceTier === "GEOMETRIC_HINT") {
        boardHighlightSquares = review.highlightSquares;
      }
    } else if (currentStage === "SPARRING" && review?.stage === "SPARRING") {
      boardInteractive = true;
      boardFen = sparringFen ?? review.currentFen;
      boardLegalBase = boardFen;
    } else if (currentStage === "PLAY_OUT" && playOut) {
      boardInteractive =
        playOut.endedAtMs === null &&
        !playOut.outcome &&
        busyAction === null &&
        !playOut.engineVerificationPending;
      boardFen = playOut.currentFen;
      boardLegalBase = boardFen;
      if (playOut.lastMove && playOut.lastMove.length >= 4) {
        boardLastMove = [
          playOut.lastMove.slice(0, 2),
          playOut.lastMove.slice(2, 4),
        ];
      }
    } else if (currentStage === "RECEIPT" && receipt) {
      boardInteractive = false;
      boardFen = receiptPreviewFen ?? receipt.rootFen;
    } else if (
      currentStage === "AUDITING" ||
      currentStage === "RECOVERABLE_ERROR" ||
      currentStage === "BLIND_CHECK" ||
      currentStage === "SELF_CHECK" ||
      currentStage === "IMMEDIATE_REVIEW"
    ) {
      boardInteractive = false;
      boardFen = treeState.rootFen;
    }
  }

  const rootTurn = fenTurn(treeState.rootFen);
  const flipped = (rootTurn === "b") !== userFlipped;
  const committedCandId =
    treeState.committedNodeId ?? treeState.candidateIds[0] ?? null;
  const activeCandidateNode = committedCandId
    ? (treeState.nodes[committedCandId] ?? null)
    : null;

  const activeAnchorSquares =
    anchors.find((a) => a.nodeId === treeState.curNodeId)?.squares ?? [];

  const isLastInQueue =
    !queue || queue.currentIndex >= queue.entries.length - 1;

  const isRunError = Boolean(
    loading || quotaBlockReason || emptySessionReason || loadError || !runStart,
  );

  if (isRunError) {
    return (
      <div className="scr wb-scr" data-mode={mode}>
        <AppBar
          variant="app"
          current="today"
          session={session}
          search={search}
          consistency={consistency}
          onSignIn={() => {}}
          onSignOut={onSignOut}
        />

        {notice ? (
          <div className="notice-bar" role="status">
            <p>{notice}</p>
            <Button size="sm" onClick={() => setNotice(null)}>
              Dismiss
            </Button>
          </div>
        ) : null}

        {loading ? (
          <main className="wb-state">
            <div className="state-box" role="status">
              <p>Opening position…</p>
            </div>
          </main>
        ) : quotaBlockReason ? (
          <main className="wb-state">
            <div className="state-box">
              <h1>Daily free limit reached</h1>
              <p>{quotaBlockReason}</p>
              <div className="cta">
                <LinkButton
                  variant="primary"
                  href={buildAppHref("/today", search)}
                >
                  Back to Today
                </LinkButton>
              </div>
            </div>
          </main>
        ) : emptySessionReason ? (
          <main className="wb-state">
            <div className="state-box">
              <h1>No position ready</h1>
              <p>{emptySessionReason}</p>
              <div className="cta">
                <LinkButton
                  variant="primary"
                  href={buildAppHref("/today", search)}
                >
                  Go to Today
                </LinkButton>
              </div>
            </div>
          </main>
        ) : (
          <main className="wb-state">
            <div className="state-box" role="alert">
              <h1>Could not open session</h1>
              <p>{loadError ?? "This position isn't available."}</p>
              <div className="cta">
                <LinkButton
                  variant="primary"
                  href={buildAppHref("/today", search)}
                >
                  Back to Today
                </LinkButton>
              </div>
            </div>
          </main>
        )}
      </div>
    );
  }

  const fromDrills =
    searchParams.get("from") === "drills" ||
    queue?.entries[queue.currentIndex]?.source === "lesson";
  const backTarget = fromDrills ? "/drills" : "/today";
  const backHref = buildAppHref(backTarget, search);
  const backAriaLabel = fromDrills
    ? "Back to Drills. This position stays unfinished."
    : "Back to Today. This position stays unfinished.";

  const activeCandId =
    rootCandidateOf(treeState.nodes, treeState.curNodeId) ??
    treeState.candidateIds[0] ??
    null;
  const linesHidden = spec.visual.maskNotation;
  const showTabs =
    !isClosedPrompt &&
    treeState.candidateIds.length > 0 &&
    currentStage !== "RECEIPT" &&
    currentStage !== "SPARRING" &&
    currentStage !== "PLAY_OUT";

  const onMove = editable && treeState.curNodeId !== "root";
  const curCandidateIdx = activeCandId
    ? treeState.candidateIds.indexOf(activeCandId)
    : -1;
  const curTurnLabel =
    ((rootTurn === "w" ? 0 : 1) + (curNode?.ply ?? 0)) % 2 === 0
      ? "White"
      : "Black";
  const rootTurnLabel = rootTurn === "w" ? "White" : "Black";
  const currentQueueIndex = queue
    ? Math.min(queue.currentIndex, Math.max(0, queue.entries.length - 1))
    : 0;
  const isReviewPosition = runStart?.runContext.purpose === "REVIEW";

  const selectNode = (id: string) => {
    setSelectedOrigin(null);
    dispatchTree({ type: "SWITCH", nodeId: id });
  };

  const isLiveMaterialStage =
    !isRevising &&
    (currentStage === "RECEIPT" ||
      currentStage === "SPARRING" ||
      currentStage === "PLAY_OUT");
  const materialFen = isLiveMaterialStage ? boardFen : treeState.rootFen;
  const topMaterialSide = flipped ? "w" : "b";
  const bottomMaterialSide = flipped ? "b" : "w";
  const isReceiptOffRoot = currentStage === "RECEIPT" && replayPly > 0;

  let boardRightCap: React.ReactNode = (
    <span className="ctx-x">Pieces stay put</span>
  );
  if (isReceiptOffRoot) {
    boardRightCap = (
      <button
        type="button"
        className="rcpt-root-pill"
        data-testid="board-return-root"
        onClick={() => setReplayPly(0)}
      >
        <span>↩ Return to root</span>
        <span aria-hidden="true">·</span>
        <kbd className="ui-kbd" aria-hidden="true">
          Esc
        </kbd>
      </button>
    );
  } else if (currentStage === "RECEIPT") {
    boardRightCap = (
      <span className="ctx-x">
        {receiptTrack === "ATTEMPT"
          ? "Attempt 1 · live scrub"
          : "Critical line · live scrub"}
      </span>
    );
  } else if (currentStage === "SPARRING" || currentStage === "PLAY_OUT") {
    boardRightCap = <span className="view">Live board · pieces move</span>;
  } else if (currentStage === "PINPOINT" && seeingPinpointBoard) {
    boardRightCap = (
      <span className="view">Coach view · critical position</span>
    );
  }

  return (
    <div
      className={zenMode ? "scr sb-desk is-zen" : "scr sb-desk"}
      data-mode={mode}
      data-zen={zenMode ? "true" : "false"}
    >
      {zenMode ? (
        <button
          type="button"
          className="sb-zen-exit"
          data-testid="zen-exit-pill"
          aria-label="Exit Zen mode"
          onClick={() => {
            setZenMode(false);
            setLiveAnnouncement("Zen mode exited.");
          }}
        >
          <span>Exit Zen</span>
          <span aria-hidden="true">·</span>
          <kbd className="ui-kbd" aria-hidden="true">
            Z
          </kbd>
        </button>
      ) : null}
      <header className="sb-bar">
        <a
          className="sb-wordmark"
          href={backHref}
          aria-label={backAriaLabel}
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
            onNavigate(backHref);
          }}
        >
          <StillBoardMark />
        </a>

        {queue && queue.entries.length > 0 ? (
          <div
            className="sb-pips"
            aria-label={`Position ${currentQueueIndex + 1} of ${queue.entries.length}`}
          >
            {queue.entries.map((_, i) => (
              <i
                key={i}
                className={
                  i < currentQueueIndex
                    ? "done"
                    : i === currentQueueIndex
                      ? "now"
                      : undefined
                }
              />
            ))}
            <span>
              {currentQueueIndex + 1} of {queue.entries.length}
            </span>
            {runStart && runStart.drill !== "MIXED" ? (
              <b className="sb-drilltag">{drillTitle(runStart.drill)}</b>
            ) : null}
          </div>
        ) : runStart && runStart.drill !== "MIXED" ? (
          <div className="sb-pips">
            <b className="sb-drilltag">{drillTitle(runStart.drill)}</b>
          </div>
        ) : (
          <span />
        )}

        <div className="sb-bar-end">
          {prefs.showClock ? (
            <span className="sb-timebtn sb-num">
              {Math.floor(elapsedSeconds / 60)}:
              {String(elapsedSeconds % 60).padStart(2, "0")}
            </span>
          ) : null}
          <button
            type="button"
            className="sb-iconbtn"
            aria-pressed={prefs.showClock}
            aria-label={prefs.showClock ? "Hide the clock" : "Show the clock"}
            title={prefs.showClock ? "Hide the clock" : "Show the clock"}
            onClick={() => updatePrefs({ showClock: !prefs.showClock })}
          >
            <ClockIcon />
          </button>

          <button
            ref={modeChipRef}
            type="button"
            className="sb-modechip"
            aria-haspopup="menu"
            aria-expanded={modeMenu !== null}
            aria-label={`Assistance mode: ${modeLabel(mode)}`}
            disabled={busyAction === "switch-mode"}
            onClick={(e) => {
              if (modeMenu) {
                setModeMenu(null);
                return;
              }
              const r = e.currentTarget.getBoundingClientRect();
              setModeMenu({
                top: r.bottom + 8,
                right: Math.max(8, window.innerWidth - r.right),
              });
            }}
          >
            <span className="lv" aria-hidden="true">
              {[1, 2, 3].map((l) => (
                <i
                  key={l}
                  className={l <= modeLevel(mode) ? "on" : undefined}
                />
              ))}
            </span>
            <span className="sb-ml">{modeLabel(mode)}</span>
          </button>
          {modeMenu ? (
            <div
              ref={modeMenuRef}
              className="sb-menu"
              role="menu"
              aria-label="Assistance mode"
              style={{ top: `${modeMenu.top}px`, right: `${modeMenu.right}px` }}
            >
              <p className="sb-menu-note">
                This position runs in {modeLabel(mode)}. Switching starts a new
                linked run; this run’s evidence is kept.
              </p>
              {ASSISTANCE_MODES.map((m) => {
                const blocked =
                  runStart?.drill === "ASSISTED_EVAL_BAR" &&
                  !assistanceSpec(m).allowsEvalBarDrill;
                return (
                  <button
                    key={m}
                    type="button"
                    role="menuitemradio"
                    aria-checked={m === mode}
                    disabled={blocked}
                    onClick={() => void handleModeSwitch(m)}
                  >
                    <b>{modeLabel(m)}</b>
                    <span>{blocked ? "Not in this drill" : MODE_ABOUT[m]}</span>
                  </button>
                );
              })}
            </div>
          ) : null}

          <button
            type="button"
            className="sb-iconbtn"
            aria-pressed={shortcutSheetOpen}
            aria-label="Keyboard shortcuts (?)"
            title="Keyboard shortcuts (?)"
            data-testid="shortcuts-btn"
            onClick={() => setShortcutSheetOpen((v) => !v)}
          >
            <ShortcutsIcon />
          </button>

          <button
            type="button"
            className="sb-iconbtn"
            aria-pressed={paused}
            aria-label={paused ? "Resume" : "Pause and hide the board"}
            title={paused ? "Resume" : "Pause"}
            onClick={() => {
              setPaused((p) => {
                const next = !p;
                setLiveAnnouncement(
                  next ? "Session paused." : "Session resumed.",
                );
                return next;
              });
            }}
          >
            <PauseIcon />
          </button>
        </div>
      </header>

      <div className="sb-stage">
        <section
          ref={boardStageRef}
          className="sb-stage-board"
          aria-label="Board"
        >
          <div
            ref={boardCapRef}
            className={showTabs ? "sb-board-cap has-tabs" : "sb-board-cap"}
          >
            {showTabs ? (
              <>
                <div
                  className="sb-ctabs"
                  role="tablist"
                  aria-label="Candidate moves"
                >
                  {treeState.candidateIds.map((candId, idx) => {
                    const node = treeState.nodes[candId];
                    if (!node) return null;
                    const leaf = firstLeafInSubtree(treeState.nodes, candId);
                    const isActive = activeCandId === candId;
                    const tag = String.fromCharCode(65 + (idx % 26));
                    const plyCount = countCandidatePlies(
                      treeState.nodes,
                      candId,
                    );
                    const tab = formatCandidateTabContent({
                      tag,
                      moveLabel: displayMoveLabel(node, spec.notationFormat),
                      evalGlyph: formatEvalGlyph(
                        (leaf?.declaredEval ??
                          node.declaredEval) as DeclaredEval | null,
                      ),
                      plyCount,
                      maskNotation: linesHidden,
                    });
                    return (
                      <button
                        key={candId}
                        type="button"
                        role="tab"
                        aria-selected={isActive}
                        aria-label={tab.ariaLabel}
                        data-masked-tab={tab.isMasked ? "true" : undefined}
                        data-testid={`cand-tab-${tag}`}
                        className="sb-ctab"
                        onClick={() => selectNode(candId)}
                      >
                        <span className="k">{tab.tag}</span>
                        <span
                          className={
                            tab.isMasked ? "sb-ctab-plies sb-num" : undefined
                          }
                        >
                          {tab.text}
                        </span>
                        {tab.evalGlyph ? (
                          <span className="ev">{tab.evalGlyph}</span>
                        ) : null}
                      </button>
                    );
                  })}
                  {editable ? (
                    <button
                      type="button"
                      className="sb-ctab add"
                      aria-pressed={treeState.curNodeId === "root"}
                      aria-label="New branch from start"
                      title="New branch from start (Home)"
                      onClick={() => selectNode("root")}
                    >
                      <PlusIcon />
                      <span>New line</span>
                    </button>
                  ) : null}
                </div>
                <span className="sb-cap-right">
                  <span className="ctx">
                    <span className="turn">
                      <i className={rootTurn} />
                      {rootTurnLabel} to move
                    </span>
                  </span>
                  <button
                    type="button"
                    className="sb-cap-flip"
                    aria-pressed={userFlipped}
                    aria-label="Flip board (F)"
                    title="Flip board (F)"
                    data-testid="flip-board-btn"
                    onClick={() => {
                      setUserFlipped((v) => !v);
                      setLiveAnnouncement("Board flipped.");
                    }}
                  >
                    <FlipIcon />
                    <span>Flip</span>
                  </button>
                </span>
              </>
            ) : (
              <>
                <span className="turn">
                  <i className={rootTurn} />
                  {rootTurnLabel} to move
                </span>
                <span className="sb-cap-right">
                  {boardRightCap}
                  <button
                    type="button"
                    className="sb-cap-flip"
                    aria-pressed={userFlipped}
                    aria-label="Flip board (F)"
                    title="Flip board (F)"
                    data-testid="flip-board-btn"
                    onClick={() => {
                      setUserFlipped((v) => !v);
                      setLiveAnnouncement("Board flipped.");
                    }}
                  >
                    <FlipIcon />
                    <span>Flip</span>
                  </button>
                </span>
              </>
            )}
          </div>

          <MaterialStrip
            fen={materialFen}
            side={topMaterialSide}
            position="top"
            fenSource={isLiveMaterialStage ? "live" : "root"}
          />

          <div className="sb-boardhost">
            <InteractiveBoard
              fen={boardFen}
              legalBaseFen={boardLegalBase}
              mode={mode}
              interactionMode={
                currentStage === "SPARRING" || currentStage === "PLAY_OUT"
                  ? "STANDARD"
                  : mode
              }
              interactive={
                boardInteractive && !paused && eyeBreakSeconds === null
              }
              flipped={flipped}
              selectedOrigin={selectedOrigin}
              trace={trace}
              highlightSquares={boardHighlightSquares}
              lastMoveSquares={boardLastMove}
              guidedGhosts={guidedGhosts}
              guidedArrows={guidedArrows}
              guidedDests={guidedDests}
              checkpointMode={checkpointMode}
              checkpointSquares={activeAnchorSquares}
              onToggleCheckpointSquare={handleToggleCheckpointSquare}
              squarePickMode={
                isAnalyzingClosed &&
                !spec.requireExplicitCoordinates &&
                (closedType === "SQUARE" || closedType === "PIECE")
              }
              onSquarePick={handleSquarePick}
              disambiguationOptions={disambiguation}
              onChooseDisambiguation={(opt) =>
                void handleChooseDisambiguation(opt)
              }
              onCancelDisambiguation={() => setDisambiguation(null)}
              promotionPending={promotionPending}
              onChoosePromotion={(p) => void handleChoosePromotion(p)}
              onCancelPromotion={() => setPromotionPending(null)}
              onOriginSelect={setSelectedOrigin}
              onMoveAttempt={(att) => void handleMoveAttempt(att)}
              onDestinationTap={(sq) => void handleDestinationTap(sq)}
              illegalPulseKey={illegalPulse.key}
              illegalPulseSq={illegalPulse.sq}
              veiled={paused || eyeBreakSeconds !== null}
              offRoot={isReceiptOffRoot}
              veilNote={
                eyeBreakSeconds !== null
                  ? `Eye break · ${eyeBreakSeconds}s`
                  : paused
                    ? "Paused"
                    : ""
              }
              label="Training board"
            />
          </div>

          <MaterialStrip
            fen={materialFen}
            side={bottomMaterialSide}
            position="bottom"
            fenSource={isLiveMaterialStage ? "live" : "root"}
          />
        </section>

        <aside className="sb-nb" aria-label="Your analysis">
          <div className="sb-nb-now">
            {currentStage === "AUDITING" ||
            currentStage === "RECOVERABLE_ERROR" ? (
              <>
                <div className="where">
                  <span className="sb-chip coach">
                    {currentStage === "RECOVERABLE_ERROR"
                      ? "Interrupted"
                      : "Checking"}
                  </span>
                </div>
                <div className="what">
                  {currentStage === "RECOVERABLE_ERROR"
                    ? "The check did not finish"
                    : "Checking your analysis"}
                </div>
                <p className="hint">Your submitted analysis is saved safely.</p>
              </>
            ) : !isRevising && currentStage === "BLIND_CHECK" ? (
              <>
                <div className="where">
                  <span className="sb-chip coach">Before feedback</span>
                </div>
                <div className="what">Review your analysis</div>
                <p className="hint">
                  Attempt 1 is locked. Take one final unassisted look.
                </p>
              </>
            ) : !isRevising && currentStage === "SELF_CHECK" ? (
              <>
                <div className="where">
                  <span className="sb-chip coach">Self-check</span>
                </div>
                <div className="what">Check your analysis</div>
                <p className="hint">
                  Review forcing replies and leaf verdicts before asking for
                  help.
                </p>
              </>
            ) : !isRevising &&
              currentStage === "PINPOINT" &&
              review?.stage === "PINPOINT" ? (
              <>
                <div className="where">
                  <span className="sb-chip coach">Where to look</span>
                </div>
                <div className="what">Divergence pinpoint</div>
                <p className="hint">{review.question}</p>
              </>
            ) : !isRevising && currentStage === "SPARRING" ? (
              <>
                <div className="where">
                  <span className="sb-chip coach">Live board</span>
                </div>
                <div className="what">
                  {fenTurn(boardFen) === "w" ? "White" : "Black"} to move
                </div>
                <p className="hint">
                  Play the reply directly on the board, then submit it.
                </p>
              </>
            ) : currentStage === "PLAY_OUT" && playOut ? (
              <>
                <div className="where">
                  <span className="sb-chip coach">Live board</span>
                </div>
                <div className="what">
                  {playOut.outcome ? "Play-out finished" : "Play out"}
                </div>
                <p className="hint">Target: {playOut.targetBand}</p>
              </>
            ) : currentStage === "RECEIPT" ||
              currentStage === "IMMEDIATE_REVIEW" ? (
              <>
                <div className="where">
                  {queue && queue.entries.length > 0
                    ? `Position ${currentQueueIndex + 1} of ${queue.entries.length} · resolved`
                    : "Resolved"}
                </div>
                <div className="what">
                  {currentStage === "IMMEDIATE_REVIEW"
                    ? "Immediate check"
                    : "Your receipt"}
                </div>
              </>
            ) : curNode && curNode.nodeId !== "root" && !isClosedPrompt ? (
              <>
                <div className="where">
                  <span>
                    Line{" "}
                    {curCandidateIdx >= 0
                      ? String.fromCharCode(65 + (curCandidateIdx % 26))
                      : "A"}{" "}
                    · move {Math.max(1, activePath.length - 1)}
                  </span>
                  <span className="sb-depth" aria-hidden="true">
                    {activePath.slice(1, 15).map((n) => (
                      <i
                        key={n.nodeId}
                        className={
                          (n.ply + (rootTurn === "b" ? 1 : 0)) % 2 === 1
                            ? rootTurn === "w"
                              ? "y"
                              : "t"
                            : rootTurn === "b"
                              ? "y"
                              : "t"
                        }
                      />
                    ))}
                  </span>
                </div>
                <div className="what">
                  <span>
                    {spec.visual.maskNotation
                      ? `Ply ${curNode.ply} · •••`
                      : `After ${displayMoveLabel(curNode, notationFormat)}`}
                  </span>
                  <span className="tomove">{curTurnLabel} to move</span>
                </div>
              </>
            ) : (
              <>
                <div className="where">
                  {isReviewPosition ? (
                    <span className="sb-chip coach">Review</span>
                  ) : (
                    <span className="sb-tag">New position</span>
                  )}
                  {isRevising ? (
                    <span className="sb-tag">
                      {blindRevisionPending
                        ? "Revision · Attempt 2"
                        : "New attempt · Attempt 1 stays saved"}
                    </span>
                  ) : null}
                </div>
                <div className="what">{rootTurnLabel} to move</div>
                <p className="hint">
                  {runStart?.exercise?.prompt?.question ??
                    (spec.requireExplicitCoordinates
                      ? "Name the square a piece leaves, then where it lands. Nothing is checked until you submit."
                      : "Play your ideas on the board. The pieces stay put; every line is written down.")}
                </p>
              </>
            )}
          </div>

          <div className="sb-nb-body">
            {notice ? (
              <div className="notice-bar m-0" role="status">
                <p>{notice}</p>
                <Button size="sm" onClick={() => setNotice(null)}>
                  Dismiss
                </Button>
              </div>
            ) : null}

            {offlineSaved ? (
              <div className="notice-bar m-0" role="status">
                <p>
                  Offline — your draft is saved on this device and will sync
                  when reconnected.
                </p>
              </div>
            ) : null}

            {currentStage === "AUDITING" ||
            currentStage === "RECOVERABLE_ERROR" ? (
              <AuditStatusCard
                view={
                  review as OperationalView & {
                    stage: "AUDITING" | "RECOVERABLE_ERROR";
                  }
                }
                busy={busyAction !== null}
                onCancelJob={async (jobId) => {
                  if (isFixtureSession) return;
                  setBusyAction("cancel");
                  try {
                    await cancelJob(jobId);
                    const next = await fetchReview(runStart!.runId);
                    setReview(next);
                  } catch (err) {
                    setNotice(
                      err instanceof Error
                        ? err.message
                        : "Could not cancel analysis job.",
                    );
                  } finally {
                    setBusyAction(null);
                  }
                }}
                onRecover={async (subId) => {
                  if (isFixtureSession) return;
                  setBusyAction("recover");
                  try {
                    await recoverSubmission(subId, makeCommandKey("recover"));
                    const next = await fetchReview(runStart!.runId);
                    setReview(next);
                  } catch (err) {
                    setNotice(
                      err instanceof Error
                        ? err.message
                        : "Could not recover analysis.",
                    );
                  } finally {
                    setBusyAction(null);
                  }
                }}
                onGiveUp={() => void handleGiveUp()}
                onLeave={() => onNavigate(backHref)}
              />
            ) : !isRevising &&
              currentStage === "BLIND_CHECK" &&
              review?.stage === "BLIND_CHECK" ? (
              <BlindCheckPanel
                view={review as BlindCheckView}
                committedLabel={
                  activeCandidateNode?.san ?? activeCandidateNode?.move ?? null
                }
                lineSummary={
                  curNode && curNode.nodeId !== "root"
                    ? pathToNode(treeState.nodes, curNode.nodeId)
                        .slice(1)
                        .map((n) => n.san ?? n.move ?? "")
                        .join(" ")
                    : null
                }
                busy={busyAction !== null}
                onConfirm={() => void handleConfirmBlindCheck()}
                onRevise={() => {
                  setIsRevising(true);
                  setBlindRevisionPending(true);
                  setSingleCandReminder(false);
                }}
                onGiveUp={() => void handleGiveUp()}
                onLeave={() => onNavigate(backHref)}
              />
            ) : !isRevising &&
              currentStage === "SELF_CHECK" &&
              review?.stage === "SELF_CHECK" ? (
              <SelfCheckPanel
                view={review as SelfCheckView}
                busy={busyAction !== null}
                onStartRevision={() => {
                  setIsRevising(true);
                  setBlindRevisionPending(false);
                  setSingleCandReminder(false);
                }}
                onRequestHelp={() => void handleRequestHelp("PINPOINT")}
                onGiveUp={() => void handleGiveUp()}
                onLeave={() => onNavigate(backHref)}
              />
            ) : !isRevising &&
              currentStage === "PINPOINT" &&
              review?.stage === "PINPOINT" ? (
              <PinpointPanel
                view={review as PinpointView}
                seeingBoard={seeingPinpointBoard}
                busy={busyAction !== null}
                onToggleSeeBoard={() => setSeeingPinpointBoard((v) => !v)}
                onAcknowledge={handleAcknowledgeHelp}
                onStartRevision={() => {
                  setIsRevising(true);
                  setBlindRevisionPending(false);
                  setSingleCandReminder(false);
                }}
                onRequestStrongerHint={() =>
                  void handleRequestHelp("GEOMETRIC_HINT")
                }
                onStartSparring={
                  review.faultIds.length > 0
                    ? () => void handleStartSparring()
                    : undefined
                }
                onGiveUp={() => void handleGiveUp()}
              />
            ) : !isRevising &&
              currentStage === "SPARRING" &&
              review?.stage === "SPARRING" ? (
              <SparringPanel
                view={review as SparringView}
                stagedMoves={sparringMoves}
                feedback={sparringFeedback}
                busy={busyAction !== null}
                onUndoMove={() => {
                  const next = sparringMoves.slice(0, -1);
                  const gen = ++sparringGenRef.current;
                  setSparringMoves(next);
                  if (next.length === 0) {
                    setSparringFen(review.currentFen);
                    return;
                  }
                  void replayLine(review.currentFen, next)
                    .then((r) => {
                      if (sparringGenRef.current === gen) {
                        setSparringFen(r.lastLegalFen);
                      }
                    })
                    .catch(() => {
                      if (sparringGenRef.current === gen) {
                        setSparringFen(review.currentFen);
                      }
                    });
                }}
                onClearMoves={() => {
                  sparringGenRef.current += 1;
                  setSparringMoves([]);
                  setSparringFen(review.currentFen);
                }}
                onSubmitAttempt={() => void handleSubmitSparringAttempt()}
                onRequestHint={() => void handleRequestHelp("GEOMETRIC_HINT")}
                onGiveUp={() => void handleGiveUp()}
                onLeave={() => onNavigate(backHref)}
              />
            ) : currentStage === "PLAY_OUT" && playOut ? (
              <PlayOutPanel
                attempt={playOut}
                startFen={receipt?.rootFen ?? treeState.rootFen}
                busy={busyAction !== null}
                onRetry={async () => {
                  if (isFixtureSession || !runStart) return;
                  setBusyAction("playout-retry");
                  try {
                    setPlayOut(
                      await retryPlayout(
                        runStart.runId,
                        makeCommandKey("playout-retry"),
                      ),
                    );
                  } catch (err) {
                    setNotice(
                      err instanceof Error
                        ? err.message
                        : "Could not restart play-out.",
                    );
                  } finally {
                    setBusyAction(null);
                  }
                }}
                onLeave={async () => {
                  if (isFixtureSession) {
                    setPlayOut(null);
                    return;
                  }
                  setBusyAction("playout-leave");
                  try {
                    await leavePlayout(
                      playOut.attemptId,
                      makeCommandKey("playout-leave"),
                    );
                    setPlayOut(null);
                  } catch (err) {
                    setNotice(
                      err instanceof Error
                        ? err.message
                        : "Could not exit play-out.",
                    );
                  } finally {
                    setBusyAction(null);
                  }
                }}
                onReturnToReceipt={() => setPlayOut(null)}
              />
            ) : currentStage === "RECEIPT" && receipt ? (
              <ReceiptPanel
                receipt={receipt}
                canPlayOut={Boolean(entitlement?.features.playOut)}
                kept={kept}
                mastered={mastered}
                busy={busyAction !== null}
                replayPly={replayPly}
                activeTrack={receiptTrack}
                activeAltIndex={receiptAltIndex}
                elapsedMs={elapsedSeconds > 0 ? elapsedSeconds * 1000 : null}
                drill={runStart?.drill ?? null}
                notationStyle={prefs.notationStyle}
                onReplayPlyChange={setReplayPly}
                onTrackChange={(track, altIdx) => {
                  setReceiptTrack(track);
                  if (altIdx !== undefined) setReceiptAltIndex(altIdx);
                }}
                onPreviewFenChange={setReceiptPreviewFen}
                onKeep={() => void handleKeep()}
                onToggleMastered={() => setMastered((m) => !m)}
                onStartPlayOut={() => void handleStartPlayOut()}
              />
            ) : currentStage === "IMMEDIATE_REVIEW" &&
              review?.stage === "IMMEDIATE_REVIEW" ? (
              <ImmediateReviewPanel
                review={review as ImmediateReviewView}
                rootFen={treeState.rootFen}
                kept={kept}
                busy={busyAction !== null}
                onKeep={() => void handleKeep()}
              />
            ) : (
              <>
                {closedPrompt ? (
                  <div className="sb-qcard">
                    <p className="wb-tool-label">Answer</p>
                    {closedPrompt.type === "BAND" ? (
                      <div
                        className="wb-closed-opts"
                        role="group"
                        aria-label="Answer"
                      >
                        {BAND_OPTIONS.map((opt) => {
                          const active =
                            treeState.closedAnswer?.type === "BAND" &&
                            treeState.closedAnswer.band === opt.band;
                          return (
                            <button
                              key={opt.band}
                              type="button"
                              aria-pressed={active}
                              className={
                                active ? "wb-mini-btn is-on" : "wb-mini-btn"
                              }
                              onClick={() =>
                                dispatchTree({
                                  type: "SET_CLOSED_ANSWER",
                                  answer: { type: "BAND", band: opt.band },
                                })
                              }
                            >
                              {opt.label}
                            </button>
                          );
                        })}
                      </div>
                    ) : closedPrompt.type === "PLAN" ? (
                      <div
                        className="wb-closed-opts"
                        role="group"
                        aria-label="Answer"
                      >
                        {closedPrompt.options.map((opt) => {
                          const active =
                            treeState.closedAnswer?.type === "PLAN" &&
                            treeState.closedAnswer.optionId === opt.id;
                          return (
                            <button
                              key={opt.id}
                              type="button"
                              aria-pressed={active}
                              className={
                                active ? "wb-mini-btn is-on" : "wb-mini-btn"
                              }
                              onClick={() =>
                                dispatchTree({
                                  type: "SET_CLOSED_ANSWER",
                                  answer: {
                                    type: "PLAN",
                                    optionId: opt.id,
                                  },
                                })
                              }
                            >
                              {opt.text}
                            </button>
                          );
                        })}
                      </div>
                    ) : (
                      <div className="wb-closed-opts">
                        <span
                          className="wb-closed-value"
                          data-testid="closed-answer-value"
                        >
                          {treeState.closedAnswer
                            ? formatClosedAnswerLabel(
                                treeState.closedAnswer,
                                closedPrompt.options,
                                closedAnswerSan,
                                notationFormat === "COORDINATES",
                              )
                            : spec.requireExplicitCoordinates
                              ? "—"
                              : closedPrompt.type === "PIECE"
                                ? "Select a piece"
                                : closedPrompt.type === "SQUARE"
                                  ? "Select a square"
                                  : "Play a pawn move"}
                        </span>
                      </div>
                    )}
                  </div>
                ) : null}

                {!isClosedPrompt ? (
                  <TreeRail
                    state={treeState}
                    showTreeMap={showTreeMap}
                    onToggleTreeMap={() => setShowTreeMap((v) => !v)}
                    checkpointCount={anchors.length}
                    checkpointMode={checkpointMode}
                    onToggleCheckpointMode={() => setCheckpointMode((v) => !v)}
                    noteOpen={noteOpen}
                    onSelectNode={selectNode}
                    onDeclareEval={(id, code) =>
                      dispatchTree({
                        type: "DECLARE_EVAL",
                        nodeId: id,
                        evalCode: code,
                      })
                    }
                    onSetNote={(id, note) =>
                      dispatchTree({ type: "SET_NOTE", nodeId: id, note })
                    }
                    onTransferToRoot={(candId) =>
                      dispatchTree({
                        type: "TRANSFER_TO_ROOT",
                        candidateId: candId,
                      })
                    }
                  />
                ) : null}

                {spec.requireExplicitCoordinates &&
                (!isClosedPrompt ||
                  closedType === "SQUARE" ||
                  closedType === "PIECE" ||
                  closedType === "PAWN_MOVE") ? (
                  <form
                    className="wb-coord-form"
                    onSubmit={(e) => void handleStrictCoordSubmit(e)}
                  >
                    <label className="wb-coord-label">
                      <span>
                        {closedType === "SQUARE" || closedType === "PIECE"
                          ? "Coordinate square"
                          : "Coordinate move"}
                      </span>
                      <input
                        type="text"
                        value={coordInput}
                        onChange={(e) => setCoordInput(e.target.value)}
                        placeholder={
                          closedType === "SQUARE" || closedType === "PIECE"
                            ? "e4"
                            : "e2e4 or e7e8q"
                        }
                        maxLength={
                          closedType === "SQUARE" || closedType === "PIECE"
                            ? 2
                            : 6
                        }
                        spellCheck={false}
                        autoComplete="off"
                      />
                    </label>
                    <Button size="sm" type="submit">
                      Record
                    </Button>
                  </form>
                ) : null}
              </>
            )}
          </div>

          <div className="sb-nb-dock">
            {undoPrune && editable ? (
              <div
                className="sb-undo-strip"
                role="status"
                data-testid="undo-prune-strip"
              >
                <span className="sb-undo-msg">{undoPrune.label}</span>
                <button
                  type="button"
                  className="sb-undo-btn"
                  data-testid="undo-prune-btn"
                  onClick={handleUndoPrune}
                >
                  <span>Undo</span>
                  <kbd className="ui-kbd" aria-hidden="true">
                    {isMac ? "⌘Z" : "Ctrl+Z"}
                  </kbd>
                </button>
              </div>
            ) : null}

            <div className="sb-nb-foot">
              {singleCandReminder && editable ? (
                <div className="wb-reminder" role="status">
                  <p>
                    One candidate so far. Look for another, or confirm to send
                    it as is.
                  </p>
                </div>
              ) : null}

              {currentStage === "RECEIPT" && receipt ? (
                <div className="sb-foot-row">
                  {activeReceiptLineLength > 0 ? (
                    <span className="sb-stepbtns">
                      <button
                        type="button"
                        className="sb-iconbtn"
                        aria-label="Previous move"
                        title="Previous move (←)"
                        disabled={replayPly <= 0}
                        onClick={() => setReplayPly((p) => Math.max(0, p - 1))}
                      >
                        <PrevIcon />
                      </button>
                      <button
                        type="button"
                        className="sb-iconbtn"
                        aria-label="Next move"
                        title="Next move (→)"
                        disabled={replayPly >= activeReceiptLineLength}
                        onClick={() =>
                          setReplayPly((p) =>
                            Math.min(activeReceiptLineLength, p + 1),
                          )
                        }
                      >
                        <NextIcon />
                      </button>
                    </span>
                  ) : null}
                  <Button
                    variant="primary"
                    className="sb-grow"
                    disabled={busyAction !== null}
                    onClick={() => void handleFinishPosition()}
                  >
                    {isLastInQueue ? "Finish session" : "Next position"}
                    <span className="sb-i" aria-hidden="true">
                      <NextIcon />
                    </span>
                  </Button>
                </div>
              ) : currentStage === "IMMEDIATE_REVIEW" &&
                review?.stage === "IMMEDIATE_REVIEW" ? (
                <div className="sb-foot-row">
                  <Button
                    variant="primary"
                    className="sb-grow"
                    disabled={busyAction !== null}
                    onClick={() => void handleFinishPosition()}
                  >
                    {isLastInQueue ? "Finish session" : "Next position"}
                    <span className="sb-i" aria-hidden="true">
                      <NextIcon />
                    </span>
                  </Button>
                </div>
              ) : currentStage === "PLAY_OUT" &&
                playOut &&
                (playOut.outcome || playOut.endedAtMs !== null) ? (
                <div className="sb-foot-row">
                  <Button
                    variant="primary"
                    className="sb-grow"
                    disabled={busyAction !== null}
                    onClick={() => void handleFinishPosition()}
                  >
                    {isLastInQueue ? "Finish session" : "Next position"}
                    <span className="sb-i" aria-hidden="true">
                      <NextIcon />
                    </span>
                  </Button>
                </div>
              ) : editable ? (
                <div className="sb-foot-row">
                  {!isClosedPrompt ? (
                    <>
                      <span className="sb-stepbtns">
                        <button
                          type="button"
                          className="sb-iconbtn"
                          aria-label="Back a ply"
                          title="Back a ply (←)"
                          disabled={!curNode?.parentId}
                          onClick={() =>
                            curNode?.parentId && selectNode(curNode.parentId)
                          }
                        >
                          <PrevIcon />
                        </button>
                        <button
                          type="button"
                          className="sb-iconbtn"
                          aria-label="Forward a ply"
                          title="Forward a ply (→)"
                          disabled={!curNode?.children.length}
                          onClick={() =>
                            curNode?.children[0] &&
                            selectNode(curNode.children[0])
                          }
                        >
                          <NextIcon />
                        </button>
                      </span>
                      <span className="sb-stepbtns sb-tools2">
                        <button
                          type="button"
                          className="sb-iconbtn"
                          aria-label="Note on this move"
                          aria-pressed={noteOpen}
                          title="Note on this move"
                          disabled={!onMove}
                          onClick={() => setNoteOpen((v) => !v)}
                        >
                          <NoteIcon />
                        </button>
                        {spec.visual.checkpointMode !== "NONE" ? (
                          <button
                            type="button"
                            className="sb-iconbtn"
                            aria-label={
                              spec.visual.checkpointMode === "VERIFIED_ANCHORS"
                                ? "Checkpoint"
                                : "Anchor"
                            }
                            aria-pressed={checkpointMode}
                            title={
                              spec.visual.checkpointMode === "VERIFIED_ANCHORS"
                                ? "Checkpoint"
                                : "Anchor"
                            }
                            disabled={!onMove}
                            onClick={() => setCheckpointMode((v) => !v)}
                          >
                            <AnchorIcon />
                          </button>
                        ) : null}
                        <button
                          type="button"
                          className="sb-iconbtn"
                          aria-label="Delete move"
                          title="Delete move and everything after it"
                          disabled={!onMove}
                          onClick={() => {
                            if (!onMove || !curNode) return;
                            pruneWithUndo(curNode.nodeId);
                          }}
                        >
                          <TrashIcon />
                        </button>
                      </span>
                    </>
                  ) : null}

                  <Button
                    variant="primary"
                    className="sb-grow"
                    shortcut={isMac ? "⌘↵" : "Ctrl↵"}
                    disabled={commitDisabled}
                    onClick={handleCommitClick}
                  >
                    {busyAction === "commit"
                      ? "Committing…"
                      : singleCandReminder
                        ? "Confirm and commit"
                        : isRevising
                          ? "Commit new attempt"
                          : "Commit"}
                  </Button>
                  {isRevising ? (
                    <Button
                      disabled={busyAction !== null}
                      onClick={() => {
                        setIsRevising(false);
                        setBlindRevisionPending(false);
                      }}
                    >
                      Cancel
                    </Button>
                  ) : null}
                </div>
              ) : null}
            </div>
          </div>
        </aside>

        {paused ? (
          <div className="sb-paused" role="dialog" aria-label="Paused">
            <div className="sb-paused-in">
              <div className="sb-h2">Paused</div>
              <p className="sb-lede">
                The board is hidden while you’re away, and the clock is stopped.
              </p>
              <Button
                variant="primary"
                size="lg"
                onClick={() => {
                  setPaused(false);
                  setLiveAnnouncement("Session resumed.");
                }}
              >
                <span className="sb-i" aria-hidden="true">
                  <PlayIcon />
                </span>
                Resume
              </Button>
            </div>
          </div>
        ) : null}
      </div>

      <div className="sr-only" aria-live="polite" aria-atomic="true">
        {liveAnnouncement}
      </div>

      {confirmModalOpen ? (
        <div
          className="wb-modal-bg"
          role="dialog"
          aria-modal="true"
          aria-label="Confirm submission"
        >
          <div className="wb-modal">
            <h2>
              Lock in Attempt {latestSubmissionIdRef.current ? "revision" : "1"}
              ?
            </h2>
            <p>
              {latestSubmissionIdRef.current
                ? "This records a new attempt. Your Attempt 1 submission remains unchanged."
                : "Your first submission will be recorded permanently for review and progress tracking."}
            </p>
            {treeState.closedAnswer ? (
              <p className="wb-modal-choice">
                Answer:{" "}
                <strong>
                  {formatClosedAnswerLabel(
                    treeState.closedAnswer,
                    closedPrompt?.options ?? [],
                    closedAnswerSan,
                    notationFormat === "COORDINATES",
                  )}
                </strong>
              </p>
            ) : (
              <p className="wb-modal-choice">
                Main move:{" "}
                <strong>
                  {spec.visual.maskNotation
                    ? "Selected (masked until commit)"
                    : (activeCandidateNode?.san ??
                      activeCandidateNode?.move ??
                      "Selected")}
                </strong>{" "}
                ({treeState.candidateIds.length}{" "}
                {treeState.candidateIds.length === 1
                  ? "candidate"
                  : "candidates"}
                )
              </p>
            )}
            <div className="wb-stage-actions">
              <Button
                variant="primary"
                disabled={busyAction !== null}
                onClick={() => void executeCommit()}
              >
                Commit now
              </Button>
              <Button onClick={() => setConfirmModalOpen(false)}>
                Keep analyzing
              </Button>
            </div>
          </div>
        </div>
      ) : null}

      {eyeBreakSeconds !== null ? (
        <div
          className="wb-modal-bg"
          role="dialog"
          aria-modal="true"
          aria-label="Eye break"
        >
          <div className="wb-modal">
            <h2>20-second eye break</h2>
            <p>
              Look away from the screen at something 20 feet away before the
              next position begins.
            </p>
            <p className="wb-break-timer">{eyeBreakSeconds}s</p>
            <div className="wb-stage-actions">
              <Button
                variant="primary"
                onClick={() => setEyeBreakSeconds(null)}
              >
                {eyeBreakSeconds === 0 ? "Continue" : "Skip break"}
              </Button>
            </div>
          </div>
        </div>
      ) : null}
      <ShortcutSheet
        open={shortcutSheetOpen}
        isMac={isMac}
        onClose={() => setShortcutSheetOpen(false)}
      />
    </div>
  );
}
