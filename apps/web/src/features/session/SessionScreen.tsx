import {
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from "react";
import {
  EvidenceModeSchema,
  type ChallengeAttemptResult,
  type EvidenceDrill,
  type EvidenceMode,
  type LearnerReviewView,
  type RunStartView,
  type TrainingNode,
} from "@chess2gm/contracts";
import { useRouter } from "../../app/RouterContext";
import {
  createApiPort,
  isFixtureQuery,
  type ApiPort,
} from "../../platform/api";
import {
  FixtureApiAdapter,
  type FixtureScenario,
} from "../../platform/api.fixture";
import { WebFeedbackAdapter, type FeedbackPort } from "../../platform/feedback";
import type { LocalRepository } from "../../platform/local";
import { createLocalRepository } from "../../platform/local.idb";
import {
  LocalStoragePreferences,
  PREFERENCE_KEYS,
} from "../../platform/preferences";
import { Board } from "../board/Board";
import { clearCachedHomePlan } from "../home/home.state";
import type { BoardOverlay } from "../board/board.types";
import type { BoardInputEvent } from "../board/input.state";
import { Checkpoint } from "../capture/Checkpoint";
import { DisambiguationChooser } from "../capture/Disambiguation";
import { EvalPicker } from "../capture/EvalPicker";
import { MentalBoard } from "../capture/MentalBoard";
import { PromotionChooser } from "../capture/Promotion";
import { TreeNavigator } from "../capture/TreeNavigator";
import {
  WorkerDomainAdapter,
  type DomainAdapter,
} from "../capture/domainClient";
import {
  resolveAssisted,
  type PromotionPiece,
} from "../capture/entry.assisted";
import {
  createStrictEntryState,
  handleStrictCancel,
  handleStrictDrag,
  handleStrictTap,
  type StrictEntryState,
} from "../capture/entry.strict";
import {
  createTreeState,
  getSiblingInfo,
  getTreeLineNodes,
  piecesFromFen,
  reduceTreeState,
  toDraftSnapshot,
  type DeclaredEval,
  type TreeInputKind,
  type TreeState,
} from "../capture/tree.state";
import { capturePolicy, type LastEnteredMove } from "../capture/visual.policy";
import {
  AnalysisReceipt,
  type ReceiptInspectTarget,
} from "../review/AnalysisReceipt";
import { BlindCheckPanel } from "../review/BlindCheckPanel";
import { HistoryScrubber, type HistoryFrame } from "../review/HistoryScrubber";
import { ImmediateReviewPanel } from "../review/ImmediateReviewPanel";
import { PinpointPanel } from "../review/PinpointPanel";
import { SelfCheckPanel } from "../review/SelfCheckPanel";
import {
  SparringPanel,
  type SparringGeometricHint,
  type SparringMoveStep,
} from "../review/SparringPanel";
import { getReviewPollingPlan } from "../review/review.state";
import { CommitBar } from "./CommitBar";
import { ModeChip } from "./ModeChip";
import {
  cancelCommitReminder,
  confirmCommitReminder,
  createActiveClock,
  createClientId,
  createCommitState,
  createDraftSyncState,
  executeCommit,
  initiateCommit,
  invalidatePendingCommitOnEdit,
  isModeChangeLocked,
  loadSessionDraft,
  pauseActiveClock,
  persistDraft,
  readActiveElapsedMs,
  requestLinkedModeChange,
  resumeActiveClock,
  type ActiveClockState,
  type CommitState,
  type DraftSyncState,
} from "./session.state";

const PRESET_FENS: Readonly<Record<string, string>> = {
  start: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
  castling: "4k3/8/8/8/8/8/8/4K2R w K - 0 1",
  "en-passant": "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
  promotion: "4k3/P7/8/8/8/8/8/4K3 w - - 0 1",
  disambiguation: "4k3/8/8/8/8/8/1N3N2/4K3 w - - 0 1",
  pin: "k3r3/8/8/8/8/8/4R3/4K3 w - - 0 1",
};

const pendingRunStarts = new Map<string, RunStartView>();

export function registerPendingRunStart(run: RunStartView): void {
  pendingRunStarts.set(run.runId, run);
}

interface QueryConfig {
  readonly mode: EvidenceMode;
  readonly rootFen: string;
  readonly positionId: string;
  readonly exerciseVersionId: string | null;
  readonly drill: EvidenceDrill;
  readonly orientation: "white" | "black";
  readonly focusNodeId: string | undefined;
  readonly fixture: boolean;
  readonly scenario: FixtureScenario | undefined;
}

function readSessionQuery(): QueryConfig {
  if (typeof window === "undefined") {
    return {
      mode: "STANDARD",
      rootFen: PRESET_FENS.start!,
      positionId: "pos-1",
      exerciseVersionId: null,
      drill: "MIXED",
      orientation: "white",
      focusNodeId: undefined,
      fixture: false,
      scenario: undefined,
    };
  }
  const params = new URLSearchParams(window.location.search);
  const parsedMode = EvidenceModeSchema.safeParse(params.get("mode"));
  const mode: EvidenceMode = parsedMode.success ? parsedMode.data : "STANDARD";
  const preset = params.get("preset") ?? "start";
  const rootFen = PRESET_FENS[preset] ?? PRESET_FENS.start!;
  const positionId =
    params.get("positionId") ??
    (preset !== "start" && Object.hasOwn(PRESET_FENS, preset)
      ? `pos-${preset}`
      : "pos-1");
  const rawExerciseVersionId = params.get("exerciseVersionId")?.trim() ?? "";
  const exerciseVersionId =
    rawExerciseVersionId.length > 0 ? rawExerciseVersionId : null;
  const orientation = params.get("orientation") === "black" ? "black" : "white";
  const focusParam = params.get("focus") ?? undefined;
  const rawScenario = params.get("scenario");
  const scenario: FixtureScenario | undefined =
    rawScenario === "sound" ||
    rawScenario === "flawed" ||
    rawScenario === "give-up" ||
    rawScenario === "recoverable-error" ||
    rawScenario === "immediate"
      ? rawScenario
      : undefined;
  return {
    mode,
    rootFen,
    positionId,
    exerciseVersionId,
    drill: "MIXED",
    orientation,
    focusNodeId: focusParam,
    fixture: isFixtureQuery(window.location.search),
    scenario,
  };
}

interface PendingPromotion {
  readonly from: string;
  readonly to: string;
  readonly input: TreeInputKind;
  readonly choices: readonly PromotionPiece[];
}

interface PendingDisambiguation {
  readonly to: string;
  readonly origins: readonly string[];
}

function fenSideToMove(fen: string | null): "w" | "b" {
  const parts = fen?.trim().split(/\s+/);
  return parts?.[1] === "b" ? "b" : "w";
}

function ownPieceColorForTurn(
  treeState: TreeState,
  square: string,
): "w" | "b" | null {
  const piece = treeState.mentalPieces[square];
  if (!piece) return null;
  const color = piece[0];
  return color === "w" || color === "b" ? color : null;
}

export interface SessionScreenProps {
  readonly runId: string;
  readonly api?: ApiPort;
  readonly localRepo?: LocalRepository;
  readonly domain?: DomainAdapter;
  readonly feedback?: FeedbackPort;
}

export function SessionScreen({
  runId,
  api,
  localRepo,
  domain,
  feedback,
}: SessionScreenProps) {
  const { navigate } = useRouter();
  const query = useMemo(() => readSessionQuery(), [runId]);

  const apiPort = useMemo(() => api ?? createApiPort(), [api, query.fixture]);
  const localRepository = useMemo(
    () => localRepo ?? createLocalRepository(),
    [localRepo],
  );
  const preferencesPort = useMemo(() => new LocalStoragePreferences(), []);
  const ownedDomain = useMemo(
    () => (domain ? null : new WorkerDomainAdapter()),
    [domain],
  );
  const domainAdapter = domain ?? ownedDomain!;
  const feedbackPort = useMemo(
    () => feedback ?? new WebFeedbackAdapter({ preferences: preferencesPort }),
    [feedback, preferencesPort],
  );

  useEffect(() => {
    return () => {
      ownedDomain?.dispose();
    };
  }, [ownedDomain]);

  const [treeState, dispatchTree] = useReducer(
    reduceTreeState,
    { runId, query },
    ({ runId: initialRunId, query: q }) => {
      const pending = pendingRunStarts.get(initialRunId);
      if (pending) {
        return createTreeState({
          treeId: `tree-${pending.runId}`,
          runId: pending.runId,
          positionId: pending.position.positionId,
          mode: pending.mode,
          rootFen: pending.position.rootFen,
          drill: pending.drill === "PLAY_OUT" ? "MIXED" : pending.drill,
          history: pending.position.history,
        });
      }
      return createTreeState({
        treeId: `tree-${initialRunId}`,
        runId: initialRunId,
        positionId: q.positionId,
        mode: q.mode,
        rootFen: q.rootFen,
        drill: q.drill,
      });
    },
  );

  const [draftSync, setDraftSync] = useState<DraftSyncState>(() =>
    createDraftSyncState(),
  );
  const [commitState, setCommitState] = useState<CommitState>(() =>
    createCommitState(),
  );
  const [elapsedMs, setElapsedMs] = useState(0);
  const [hasElapsedTiming, setHasElapsedTiming] = useState(false);
  const [ready, setReady] = useState(runId !== "new");
  const [connectionNotice, setConnectionNotice] = useState<string | null>(null);
  const [conflictNotice, setConflictNotice] = useState<string | null>(null);
  const [modeSwitching, setModeSwitching] = useState(false);
  const [modeError, setModeError] = useState<string | null>(null);

  const [assistedOrigin, setAssistedOrigin] = useState<string | null>(null);
  const [strictState, setStrictState] = useState<StrictEntryState>(
    createStrictEntryState,
  );
  const [pendingPromotion, setPendingPromotion] =
    useState<PendingPromotion | null>(null);
  const [pendingDisambiguation, setPendingDisambiguation] =
    useState<PendingDisambiguation | null>(null);
  const [rejectionMessage, setRejectionMessage] = useState<string | null>(null);
  const [lastEnteredMove, setLastEnteredMove] =
    useState<LastEnteredMove | null>(null);
  const [traceKey, setTraceKey] = useState<number | null>(null);
  const [sanByNodeId, setSanByNodeId] = useState<
    Readonly<Record<string, string>>
  >({});
  const [legalMovesRevision, setLegalMovesRevision] = useState(0);
  const [zenMode, setZenMode] = useState(false);
  const [shortcutSheetOpen, setShortcutSheetOpen] = useState(false);
  const [soundEnabled, setSoundEnabled] = useState<boolean>(
    () => preferencesPort.get<boolean>(PREFERENCE_KEYS.soundEnabled) ?? false,
  );
  const shortcutSheetRef = useRef<HTMLDivElement | null>(null);

  const [reviewView, setReviewView] = useState<LearnerReviewView | null>(null);
  const [isEditingReviewTree, setIsEditingReviewTree] = useState(false);
  const [blindRevisionPending, setBlindRevisionPending] = useState(false);
  const [reviewBusy, setReviewBusy] = useState(false);
  const [reviewError, setReviewError] = useState<string | null>(null);
  const [pollTick, setPollTick] = useState(0);

  const [sparringSteps, setSparringSteps] = useState<
    readonly SparringMoveStep[]
  >([]);
  const [sparringOrigin, setSparringOrigin] = useState<string | null>(null);
  const [sparringHint, setSparringHint] =
    useState<SparringGeometricHint | null>(null);
  const [sparringFeedback, setSparringFeedback] =
    useState<ChallengeAttemptResult | null>(null);
  const [sparringError, setSparringError] = useState<string | null>(null);
  const [sparringBusy, setSparringBusy] = useState(false);
  const [confirmRecoverGiveUp, setConfirmRecoverGiveUp] = useState(false);
  const [receiptSandboxOpen, setReceiptSandboxOpen] = useState(false);
  const [receiptInspect, setReceiptInspect] =
    useState<ReceiptInspectTarget | null>(null);
  const [receiptInspectFen, setReceiptInspectFen] = useState<string | null>(
    null,
  );
  const [keptItemId, setKeptItemId] = useState<string | null>(null);
  const [keepBusy, setKeepBusy] = useState(false);
  const [receiptActionError, setReceiptActionError] = useState<string | null>(
    null,
  );
  const [historyFrame, setHistoryFrame] = useState<HistoryFrame | null>(null);
  const [runPurpose, setRunPurpose] =
    useState<RunStartView["runContext"]["purpose"]>("PRACTICE");
  const reviewCommandKeysRef = useRef<Record<string, string>>({});

  const treeStateRef = useRef(treeState);
  treeStateRef.current = treeState;
  const draftSyncRef = useRef(draftSync);
  draftSyncRef.current = draftSync;
  const commitStateRef = useRef(commitState);
  commitStateRef.current = commitState;

  const clockRef = useRef<ActiveClockState>(
    createActiveClock(
      0,
      typeof document === "undefined" || document.visibilityState === "visible"
        ? Date.now()
        : null,
    ),
  );
  const dirtyRef = useRef(false);
  const saveTimerRef = useRef<number | null>(null);
  const saveQueueRef = useRef<Promise<DraftSyncState>>(
    Promise.resolve(draftSync),
  );
  const strictQueueRef = useRef<Promise<void>>(Promise.resolve());
  const legalMovesCacheRef = useRef<Map<string, readonly string[]>>(new Map());
  const traceCounterRef = useRef(1);
  const runGenerationRef = useRef(0);

  const policy = capturePolicy(treeState.mode);

  useEffect(() => {
    const updateClock = () => {
      setElapsedMs(readActiveElapsedMs(clockRef.current, Date.now()));
    };
    const onVisibilityChange = () => {
      const now = Date.now();
      clockRef.current =
        document.visibilityState === "visible"
          ? resumeActiveClock(clockRef.current, now)
          : pauseActiveClock(clockRef.current, now);
      updateClock();
    };
    document.addEventListener("visibilitychange", onVisibilityChange);
    const interval = window.setInterval(updateClock, 1000);
    return () => {
      document.removeEventListener("visibilitychange", onVisibilityChange);
      window.clearInterval(interval);
    };
  }, []);

  useEffect(() => {
    const gen = ++runGenerationRef.current;
    setReady(false);
    setRunPurpose("PRACTICE");
    setHasElapsedTiming(false);
    pollErrorCountRef.current = 0;
    pollDelayOverrideMsRef.current = null;
    if (saveTimerRef.current !== null) {
      window.clearTimeout(saveTimerRef.current);
      saveTimerRef.current = null;
    }
    dirtyRef.current = false;
    legalMovesCacheRef.current.clear();
    setAssistedOrigin(null);
    setStrictState(createStrictEntryState());
    setPendingPromotion(null);
    setPendingDisambiguation(null);
    setRejectionMessage(null);
    setLastEnteredMove(null);
    setTraceKey(null);
    setSanByNodeId({});
    setConnectionNotice(null);
    setConflictNotice(null);
    setModeError(null);
    setReviewView(null);
    setIsEditingReviewTree(false);
    setBlindRevisionPending(false);
    setReviewBusy(false);
    setReviewError(null);
    setConfirmRecoverGiveUp(false);
    setSparringSteps([]);
    setSparringOrigin(null);
    setSparringHint(null);
    setSparringFeedback(null);
    setSparringError(null);
    setSparringBusy(false);
    setReceiptSandboxOpen(false);
    setReceiptInspect(null);
    setReceiptInspectFen(null);
    setKeptItemId(null);
    setReceiptActionError(null);
    setHistoryFrame(null);
    reviewCommandKeysRef.current = {};

    const bootstrap = async () => {
      if (apiPort instanceof FixtureApiAdapter) {
        apiPort.seedPosition(query.positionId, query.rootFen);
        if (query.scenario) {
          apiPort.setScenario(query.scenario);
        }
      }

      const sessionRes = await apiPort.ensureSession();
      if (runGenerationRef.current !== gen) return;
      if (!sessionRes.ok) {
        setConnectionNotice(
          "Session API is currently unavailable; changes are kept locally.",
        );
      }

      if (runId === "new") {
        setReady(false);
        const started = await apiPort.startRun({
          commandKey: createClientId("cmd-start"),
          positionId: query.positionId,
          exerciseVersionId: query.exerciseVersionId,
          mode: query.mode,
          drill: query.drill,
          linkedRunId: null,
          purpose: "PRACTICE",
        });
        if (runGenerationRef.current !== gen) return;
        if (started.ok) {
          pendingRunStarts.set(started.data.runId, started.data);
          navigate(
            `/session/${encodeURIComponent(started.data.runId)}${window.location.search}`,
            { replace: true },
          );
        } else {
          setConnectionNotice(
            `Could not start run on server (${started.error.code}).`,
          );
          setReady(true);
        }
        return;
      }

      const pendingStart = pendingRunStarts.get(runId);
      if (pendingStart) {
        pendingRunStarts.delete(runId);
        setRunPurpose(pendingStart.runContext.purpose);
        const freshTree = createTreeState({
          treeId: `tree-${pendingStart.runId}`,
          runId: pendingStart.runId,
          positionId: pendingStart.position.positionId,
          mode: pendingStart.mode,
          rootFen: pendingStart.position.rootFen,
          drill:
            pendingStart.drill === "PLAY_OUT" ? "MIXED" : pendingStart.drill,
          history: pendingStart.position.history,
        });
        dispatchTree({
          type: "RESTORE",
          snapshot: toDraftSnapshot(freshTree, 0),
          ...(query.focusNodeId !== undefined
            ? { focusNodeId: query.focusNodeId }
            : {}),
        });
        clockRef.current = createActiveClock(
          0,
          document.visibilityState === "visible" ? Date.now() : null,
        );
        setElapsedMs(0);
        setHasElapsedTiming(true);
        setDraftSync(createDraftSyncState());
        setCommitState(createCommitState());
        setReady(true);
        return;
      }

      const loaded = await loadSessionDraft({
        runId,
        api: apiPort,
        localRepo: localRepository,
      });
      if (runGenerationRef.current !== gen) return;

      if (loaded) {
        if (apiPort instanceof FixtureApiAdapter) {
          apiPort.hydrateRunFromLocal(loaded.snapshot, {
            draftId: loaded.syncState.draftId,
            revision: loaded.syncState.revision,
          });
        }
        dispatchTree({
          type: "RESTORE",
          snapshot: loaded.snapshot,
          ...(query.focusNodeId !== undefined
            ? { focusNodeId: query.focusNodeId }
            : {}),
        });
        clockRef.current = createActiveClock(
          loaded.snapshot.elapsedMs,
          document.visibilityState === "visible" ? Date.now() : null,
        );
        setElapsedMs(loaded.snapshot.elapsedMs);
        setHasElapsedTiming(true);
        setDraftSync(loaded.syncState);
        draftSyncRef.current = loaded.syncState;
        if (loaded.hasServerConflict) {
          setConflictNotice(
            "A conflict draft from another device was detected on the server.",
          );
        }
        if (loaded.syncState.unsent) {
          dirtyRef.current = true;
        }
      } else {
        const freshTree = createTreeState({
          treeId: `tree-${runId}`,
          runId,
          positionId: query.positionId,
          mode: query.mode,
          rootFen: query.rootFen,
          drill: query.drill,
        });
        if (apiPort instanceof FixtureApiAdapter) {
          apiPort.hydrateRunFromLocal(toDraftSnapshot(freshTree, 0));
        }
        dispatchTree({
          type: "RESTORE",
          snapshot: toDraftSnapshot(freshTree, 0),
        });
        clockRef.current = createActiveClock(
          0,
          document.visibilityState === "visible" ? Date.now() : null,
        );
        setElapsedMs(0);
        setDraftSync(createDraftSyncState());
      }

      const reviewRes = await apiPort.getReview(runId);
      if (runGenerationRef.current !== gen) return;

      if (reviewRes.ok && reviewRes.data.stage !== "ANALYZING") {
        const rv = reviewRes.data;
        if (!loaded) {
          setHasElapsedTiming(false);
          const restoredRootFen =
            rv.stage === "RECEIPT"
              ? rv.rootFen
              : rv.stage === "SPARRING" && rv.currentFen
                ? rv.currentFen
                : null;
          if (restoredRootFen) {
            const restoredTree = createTreeState({
              treeId: `tree-${runId}`,
              runId,
              positionId: query.positionId,
              mode: rv.mode,
              rootFen: restoredRootFen,
              drill: query.drill,
            });
            dispatchTree({
              type: "RESTORE",
              snapshot: toDraftSnapshot(restoredTree, 0),
            });
          }
        }
        setReviewView(rv);
        if (
          rv.stage === "AUDITING" &&
          rv.latestSubmissionId &&
          rv.jobId &&
          rv.attemptIndex
        ) {
          const restoredCommit = createCommitState(rv.latestSubmissionId);
          setCommitState({
            ...restoredCommit,
            status: "RECEIVED",
            receivedResult: {
              submissionId: rv.latestSubmissionId,
              jobId: rv.jobId,
              attemptIndex: rv.attemptIndex,
              duplicate: false,
            },
          });
        } else if (rv.stage === "RECOVERABLE_ERROR") {
          setCommitState(createCommitState(rv.latestSubmissionId));
        } else if ("submissionId" in rv) {
          setCommitState(createCommitState(rv.submissionId));
        } else if (rv.stage === "RECEIPT") {
          setCommitState(createCommitState(rv.resolution.finalSubmissionId));
        } else {
          setCommitState(createCommitState());
        }
      } else {
        if (!loaded) {
          setHasElapsedTiming(true);
        }
        setCommitState(createCommitState());
      }

      setReady(true);
    };

    void bootstrap();
    return () => {
      runGenerationRef.current += 1;
    };
  }, [runId, apiPort, localRepository, navigate, query]);

  useEffect(() => {
    if (reviewView?.stage === "RECEIPT") {
      clearCachedHomePlan();
    }
    if (reviewView?.stage !== "RECOVERABLE_ERROR") {
      setConfirmRecoverGiveUp(false);
    }
    if (reviewView?.stage !== "SPARRING") {
      setSparringHint(null);
    }
  }, [reviewView?.stage]);

  const flushDraftSave = useCallback(async (): Promise<number | null> => {
    if (saveTimerRef.current !== null) {
      window.clearTimeout(saveTimerRef.current);
      saveTimerRef.current = null;
    }
    if (runId === "new") return null;

    const gen = runGenerationRef.current;
    const currentTree = treeStateRef.current;
    const currentSync = draftSyncRef.current;
    if (!dirtyRef.current && !currentSync.unsent && currentSync.revision > 0) {
      return currentSync.revision;
    }

    const retryingSameUnsent =
      !dirtyRef.current &&
      currentSync.unsent &&
      currentSync.pendingSnapshotJson !== null &&
      currentSync.pendingCommandKey !== null;

    const snapshotJson = retryingSameUnsent
      ? currentSync.pendingSnapshotJson!
      : JSON.stringify(
          toDraftSnapshot(
            currentTree,
            readActiveElapsedMs(clockRef.current, Date.now()),
          ),
        );
    const commandKey =
      retryingSameUnsent ||
      (currentSync.pendingSnapshotJson === snapshotJson &&
        currentSync.pendingCommandKey !== null)
        ? currentSync.pendingCommandKey!
        : undefined;
    dirtyRef.current = false;

    const nextSync = await (saveQueueRef.current = saveQueueRef.current
      .catch(() => draftSyncRef.current)
      .then(() => {
        if (runGenerationRef.current !== gen) {
          return draftSyncRef.current;
        }
        return persistDraft({
          runId,
          snapshotJson,
          syncState: draftSyncRef.current,
          api: apiPort,
          localRepo: localRepository,
          ...(commandKey !== undefined ? { commandKey } : {}),
        });
      })
      .catch((): DraftSyncState => ({
        ...draftSyncRef.current,
        unsent: true,
        status: "OFFLINE_LOCAL",
      })));
    if (runGenerationRef.current !== gen) {
      return null;
    }
    draftSyncRef.current = nextSync;
    setDraftSync(nextSync);
    if (nextSync.status === "FORKED_CONFLICT") {
      setConflictNotice(
        "Draft saved as a new conflict branch because another session updated it.",
      );
    }
    return nextSync.unsent ? null : nextSync.revision;
  }, [apiPort, localRepository, runId]);

  const scheduleAutosave = useCallback(
    (nextTree: TreeState) => {
      if (runId === "new") return;
      const gen = runGenerationRef.current;
      dirtyRef.current = true;
      const activeElapsed = readActiveElapsedMs(clockRef.current, Date.now());
      const snapshotJson = JSON.stringify(
        toDraftSnapshot(nextTree, activeElapsed),
      );
      const currentSync = draftSyncRef.current;
      const commandKey = createClientId("cmd-draft");
      const pendingSync: DraftSyncState = {
        ...currentSync,
        unsent: true,
        status: currentSync.status === "SAVING" ? "SAVING" : "IDLE",
        pendingCommandKey: commandKey,
        pendingSnapshotJson: snapshotJson,
      };
      draftSyncRef.current = pendingSync;
      setDraftSync(pendingSync);

      void localRepository
        .putDraft({
          runId,
          draftId: currentSync.draftId,
          revision: currentSync.revision,
          commandKey,
          snapshot: snapshotJson,
          unsent: true,
          updatedAtMs: Date.now(),
        })
        .then((res) => {
          if (runGenerationRef.current !== gen) return;
          if (!res.ok) {
            setDraftSync((prev) => {
              const updated: DraftSyncState = {
                ...prev,
                localStorageError: res.code,
              };
              draftSyncRef.current = updated;
              return updated;
            });
          } else if (draftSyncRef.current.localStorageError !== null) {
            setDraftSync((prev) => {
              const updated: DraftSyncState = {
                ...prev,
                localStorageError: null,
              };
              draftSyncRef.current = updated;
              return updated;
            });
          }
        })
        .catch(() => undefined);

      if (saveTimerRef.current !== null) {
        window.clearTimeout(saveTimerRef.current);
      }
      saveTimerRef.current = window.setTimeout(() => {
        saveTimerRef.current = null;
        if (runGenerationRef.current !== gen) return;
        void flushDraftSave();
      }, 250);
    },
    [flushDraftSave, localRepository, runId],
  );

  useEffect(() => {
    if (!ready || runId === "new" || commitState.status === "RECEIVED") return;
    if (draftSyncRef.current.unsent) {
      void flushDraftSave();
    }
    const handleOnline = () => {
      if (draftSyncRef.current.unsent) {
        void flushDraftSave();
      }
    };
    window.addEventListener("online", handleOnline);
    return () => {
      window.removeEventListener("online", handleOnline);
    };
  }, [commitState.status, flushDraftSave, ready, runId]);

  useEffect(() => {
    return () => {
      if (saveTimerRef.current !== null) {
        window.clearTimeout(saveTimerRef.current);
      }
    };
  }, []);

  const applyTreeAction = useCallback(
    (action: Parameters<typeof reduceTreeState>[1], mutatesDraft: boolean) => {
      const current = treeStateRef.current;
      const next = reduceTreeState(current, action);
      treeStateRef.current = next;
      dispatchTree(action);
      if (mutatesDraft && next !== current && next.lastRefusal === null) {
        setCommitState((prev) => invalidatePendingCommitOnEdit(prev));
        scheduleAutosave(next);
      }
      return next;
    },
    [scheduleAutosave],
  );

  const getLegalMovesFor = useCallback(
    async (fen: string): Promise<readonly string[]> => {
      const cached = legalMovesCacheRef.current.get(fen);
      if (cached) return cached;
      const moves = await domainAdapter.legalMoves(fen);
      legalMovesCacheRef.current.set(fen, moves);
      setLegalMovesRevision((prev) => prev + 1);
      return moves;
    },
    [domainAdapter],
  );

  useEffect(() => {
    if (!policy.validateLegality || !treeState.strictFen) return;
    if (legalMovesCacheRef.current.has(treeState.strictFen)) return;
    let cancelled = false;
    const targetFen = treeState.strictFen;
    void domainAdapter
      .legalMoves(targetFen)
      .then((moves) => {
        if (!cancelled) {
          legalMovesCacheRef.current.set(targetFen, moves);
          setLegalMovesRevision((prev) => prev + 1);
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [policy.validateLegality, treeState.strictFen, domainAdapter]);

  const recordVisualEntry = useCallback(
    (uci: string) => {
      setLastEnteredMove({ from: uci.slice(0, 2), to: uci.slice(2, 4) });
      setTraceKey(traceCounterRef.current++);
      feedbackPort.moveEntered();
    },
    [feedbackPort],
  );

  const commitAssistedMove = useCallback(
    async (uci: string, input: TreeInputKind, timestampMs: number) => {
      const currentFen = treeStateRef.current.strictFen;
      if (!currentFen) return;
      const gen = runGenerationRef.current;
      const applied = await domainAdapter.applyMove(currentFen, uci);
      if (
        runGenerationRef.current !== gen ||
        treeStateRef.current.strictFen !== currentFen
      ) {
        return;
      }
      const nextTree = applyTreeAction(
        {
          type: "APPEND",
          move: uci,
          input,
          enteredAtMs: timestampMs,
          legality: {
            strictlyLegal: true,
            strictFen: applied.fen,
            firstCorruptionPly: null,
            corruption: null,
          },
        },
        true,
      );
      if (applied.san) {
        const nodeId = nextTree.currentId;
        const san = applied.san;
        setSanByNodeId((prev) =>
          prev[nodeId] === san ? prev : { ...prev, [nodeId]: san },
        );
      }
      setAssistedOrigin(null);
      setPendingPromotion(null);
      setPendingDisambiguation(null);
      setRejectionMessage(null);
      recordVisualEntry(uci);
    },
    [applyTreeAction, domainAdapter, recordVisualEntry],
  );

  const commitStrictMove = useCallback(
    (uci: string, input: TreeInputKind, timestampMs: number) => {
      setStrictState(createStrictEntryState());
      setPendingPromotion(null);
      setPendingDisambiguation(null);
      setRejectionMessage(null);
      recordVisualEntry(uci);

      const gen = runGenerationRef.current;
      strictQueueRef.current = strictQueueRef.current
        .catch(() => undefined)
        .then(async () => {
          if (runGenerationRef.current !== gen) return;
          const current = treeStateRef.current;
          const parent = current.nodes[current.currentId];
          if (!parent) return;

          if (!parent.strictlyLegal || parent.strictFen === null) {
            applyTreeAction(
              {
                type: "APPEND",
                move: uci,
                input,
                enteredAtMs: timestampMs,
                legality: {
                  strictlyLegal: false,
                  strictFen: null,
                  firstCorruptionPly: parent.firstCorruptionPly ?? parent.ply,
                  corruption: "INHERITED",
                },
              },
              true,
            );
            return;
          }

          try {
            const applied = await domainAdapter.applyMove(
              parent.strictFen,
              uci,
            );
            if (runGenerationRef.current !== gen) return;
            const nextTree = applyTreeAction(
              {
                type: "APPEND",
                move: uci,
                input,
                enteredAtMs: timestampMs,
                legality: {
                  strictlyLegal: true,
                  strictFen: applied.fen,
                  firstCorruptionPly: null,
                  corruption: null,
                },
              },
              true,
            );
            if (applied.san) {
              const nodeId = nextTree.currentId;
              const san = applied.san;
              setSanByNodeId((prev) =>
                prev[nodeId] === san ? prev : { ...prev, [nodeId]: san },
              );
            }
          } catch {
            const corruption = await domainAdapter
              .classifyIllegal(parent.strictFen, uci)
              .catch(() => null);
            if (runGenerationRef.current !== gen) return;
            applyTreeAction(
              {
                type: "APPEND",
                move: uci,
                input,
                enteredAtMs: timestampMs,
                legality: {
                  strictlyLegal: false,
                  strictFen: null,
                  firstCorruptionPly: parent.ply + 1,
                  corruption: corruption ?? "ILLEGAL_GEOMETRY",
                },
              },
              true,
            );
          }
        })
        .catch(() => undefined);
    },
    [applyTreeAction, domainAdapter, recordVisualEntry],
  );

  const handleBoardInput = useCallback(
    (event: BoardInputEvent) => {
      if (commitStateRef.current.status === "RECEIVED") {
        return;
      }
      if (pendingPromotion || pendingDisambiguation) {
        if (event.type === "CANCEL") {
          setPendingPromotion(null);
          setPendingDisambiguation(null);
          setAssistedOrigin(null);
          setStrictState(handleStrictCancel().state);
        }
        return;
      }

      if (!policy.validateLegality) {
        if (event.type === "CANCEL") {
          setStrictState(handleStrictCancel().state);
          return;
        }
        const result =
          event.type === "TAP"
            ? handleStrictTap(
                strictState,
                treeStateRef.current.mentalPieces,
                event.square,
              )
            : handleStrictDrag(
                treeStateRef.current.mentalPieces,
                event.from,
                event.to,
              );
        setStrictState(result.state);
        if (result.kind === "PROMOTE") {
          setPendingPromotion({
            from: result.from,
            to: result.to,
            input: result.input,
            choices: result.choices,
          });
        } else if (result.kind === "COMMIT") {
          commitStrictMove(result.uci, result.input, event.timestampMs);
        }
        return;
      }

      if (event.type === "CANCEL") {
        setAssistedOrigin(null);
        setRejectionMessage(null);
        return;
      }

      const currentFen = treeStateRef.current.strictFen;
      if (!currentFen) return;

      if (event.type === "DRAG") {
        setAssistedOrigin(null);
        const gen = runGenerationRef.current;
        void getLegalMovesFor(currentFen)
          .then((legalMoves) => {
            if (
              runGenerationRef.current !== gen ||
              treeStateRef.current.strictFen !== currentFen
            ) {
              return;
            }
            const resolution = resolveAssisted(
              currentFen,
              legalMoves,
              event.from,
              event.to,
            );
            if (resolution.kind === "MOVE") {
              void commitAssistedMove(
                resolution.uci,
                "DRAG",
                event.timestampMs,
              );
            } else if (resolution.kind === "PROMOTE") {
              setRejectionMessage(null);
              setPendingPromotion({
                from: resolution.from,
                to: resolution.to,
                input: "DRAG",
                choices: resolution.choices,
              });
            } else if (resolution.kind === "REJECT") {
              setRejectionMessage(resolution.message);
            }
          })
          .catch(() => {});
        return;
      }

      if (assistedOrigin === null) {
        const turn = fenSideToMove(currentFen);
        if (ownPieceColorForTurn(treeStateRef.current, event.square) === turn) {
          setRejectionMessage(null);
          setAssistedOrigin(event.square);
          return;
        }
        const gen = runGenerationRef.current;
        void getLegalMovesFor(currentFen)
          .then((legalMoves) => {
            if (
              runGenerationRef.current !== gen ||
              treeStateRef.current.strictFen !== currentFen
            ) {
              return;
            }
            const resolution = resolveAssisted(
              currentFen,
              legalMoves,
              null,
              event.square,
            );
            if (resolution.kind === "MOVE") {
              void commitAssistedMove(
                resolution.uci,
                "DESTINATION_TAP",
                event.timestampMs,
              );
            } else if (resolution.kind === "PROMOTE") {
              setRejectionMessage(null);
              setPendingPromotion({
                from: resolution.from,
                to: resolution.to,
                input: "DESTINATION_TAP",
                choices: resolution.choices,
              });
            } else if (resolution.kind === "DISAMBIGUATE") {
              setRejectionMessage(null);
              setPendingDisambiguation({
                to: resolution.to,
                origins: resolution.origins,
              });
            } else {
              setRejectionMessage(resolution.message);
            }
          })
          .catch(() => {});
        return;
      }

      if (event.square === assistedOrigin) {
        setAssistedOrigin(null);
        return;
      }

      const fromSquare = assistedOrigin;
      setAssistedOrigin(null);
      const gen = runGenerationRef.current;
      void getLegalMovesFor(currentFen)
        .then((legalMoves) => {
          if (
            runGenerationRef.current !== gen ||
            treeStateRef.current.strictFen !== currentFen
          ) {
            return;
          }
          const resolution = resolveAssisted(
            currentFen,
            legalMoves,
            fromSquare,
            event.square,
          );
          if (resolution.kind === "MOVE") {
            void commitAssistedMove(
              resolution.uci,
              "ORIGIN_TARGET_TAP",
              event.timestampMs,
            );
          } else if (resolution.kind === "PROMOTE") {
            setRejectionMessage(null);
            setPendingPromotion({
              from: resolution.from,
              to: resolution.to,
              input: "ORIGIN_TARGET_TAP",
              choices: resolution.choices,
            });
          } else if (resolution.kind === "REJECT") {
            setRejectionMessage(resolution.message);
          }
        })
        .catch(() => {});
    },
    [
      assistedOrigin,
      commitAssistedMove,
      commitStrictMove,
      getLegalMovesFor,
      pendingDisambiguation,
      pendingPromotion,
      policy.validateLegality,
      strictState,
    ],
  );

  const sparringActive =
    !isEditingReviewTree &&
    historyFrame === null &&
    (reviewView?.stage === "SPARRING" ||
      (reviewView?.stage === "RECEIPT" && receiptSandboxOpen));

  const sparringStartFen =
    reviewView?.stage === "SPARRING"
      ? reviewView.currentFen
      : reviewView?.stage === "RECEIPT"
        ? reviewView.rootFen
        : treeState.rootFen;
  const sparringCurrentFen =
    sparringSteps[sparringSteps.length - 1]?.fen ?? sparringStartFen;
  const sparringCurrentPieces = useMemo(
    () => piecesFromFen(sparringCurrentFen),
    [sparringCurrentFen],
  );

  const sparringCurrentFenRef = useRef(sparringCurrentFen);
  sparringCurrentFenRef.current = sparringCurrentFen;
  const sparringBusyRef = useRef(sparringBusy);
  sparringBusyRef.current = sparringBusy;

  const commitSparringMove = useCallback(
    async (uci: string) => {
      if (sparringBusyRef.current) return;
      const baseFen = sparringCurrentFenRef.current;
      const gen = runGenerationRef.current;
      try {
        const applied = await domainAdapter.applyMove(baseFen, uci);
        if (
          runGenerationRef.current !== gen ||
          sparringBusyRef.current ||
          sparringCurrentFenRef.current !== baseFen
        ) {
          return;
        }
        sparringCurrentFenRef.current = applied.fen;
        setSparringSteps((prev) => [
          ...prev,
          { uci, san: applied.san ?? null, fen: applied.fen },
        ]);
        setSparringOrigin(null);
        setSparringFeedback(null);
        setSparringError(null);
        delete reviewCommandKeysRef.current.sparringAttempt;
        feedbackPort.moveEntered();
      } catch {
        if (
          runGenerationRef.current !== gen ||
          sparringCurrentFenRef.current !== baseFen
        ) {
          return;
        }
        setSparringError("That move is not legal from this position.");
      }
    },
    [domainAdapter, feedbackPort],
  );

  const handleSparringBoardInput = useCallback(
    (event: BoardInputEvent) => {
      if (sparringBusy) return;
      if (pendingPromotion || pendingDisambiguation) {
        if (event.type === "CANCEL") {
          setPendingPromotion(null);
          setPendingDisambiguation(null);
          setSparringOrigin(null);
        }
        return;
      }
      if (event.type === "CANCEL") {
        setSparringOrigin(null);
        setSparringError(null);
        return;
      }

      const currentFen = sparringCurrentFen;
      if (event.type === "DRAG") {
        setSparringOrigin(null);
        const gen = runGenerationRef.current;
        void getLegalMovesFor(currentFen)
          .then((legalMoves) => {
            if (
              runGenerationRef.current !== gen ||
              sparringBusyRef.current ||
              sparringCurrentFenRef.current !== currentFen
            ) {
              return;
            }
            const resolution = resolveAssisted(
              currentFen,
              legalMoves,
              event.from,
              event.to,
            );
            if (resolution.kind === "MOVE") {
              void commitSparringMove(resolution.uci);
            } else if (resolution.kind === "PROMOTE") {
              setSparringError(null);
              setPendingPromotion({
                from: resolution.from,
                to: resolution.to,
                input: "DRAG",
                choices: resolution.choices,
              });
            } else if (resolution.kind === "REJECT") {
              setSparringError(resolution.message);
            }
          })
          .catch(() => {});
        return;
      }

      if (sparringOrigin === null) {
        const turn = fenSideToMove(currentFen);
        const piece = sparringCurrentPieces[event.square];
        const color = piece?.[0];
        if (color === turn) {
          setSparringError(null);
          setSparringOrigin(event.square);
          return;
        }
        const gen = runGenerationRef.current;
        void getLegalMovesFor(currentFen)
          .then((legalMoves) => {
            if (
              runGenerationRef.current !== gen ||
              sparringBusyRef.current ||
              sparringCurrentFenRef.current !== currentFen
            ) {
              return;
            }
            const resolution = resolveAssisted(
              currentFen,
              legalMoves,
              null,
              event.square,
            );
            if (resolution.kind === "MOVE") {
              void commitSparringMove(resolution.uci);
            } else if (resolution.kind === "PROMOTE") {
              setSparringError(null);
              setPendingPromotion({
                from: resolution.from,
                to: resolution.to,
                input: "DESTINATION_TAP",
                choices: resolution.choices,
              });
            } else if (resolution.kind === "DISAMBIGUATE") {
              setSparringError(null);
              setPendingDisambiguation({
                to: resolution.to,
                origins: resolution.origins,
              });
            } else {
              setSparringError(resolution.message);
            }
          })
          .catch(() => {});
        return;
      }

      if (event.square === sparringOrigin) {
        setSparringOrigin(null);
        return;
      }

      const fromSquare = sparringOrigin;
      setSparringOrigin(null);
      const gen = runGenerationRef.current;
      void getLegalMovesFor(currentFen)
        .then((legalMoves) => {
          if (
            runGenerationRef.current !== gen ||
            sparringBusyRef.current ||
            sparringCurrentFenRef.current !== currentFen
          ) {
            return;
          }
          const resolution = resolveAssisted(
            currentFen,
            legalMoves,
            fromSquare,
            event.square,
          );
          if (resolution.kind === "MOVE") {
            void commitSparringMove(resolution.uci);
          } else if (resolution.kind === "PROMOTE") {
            setSparringError(null);
            setPendingPromotion({
              from: resolution.from,
              to: resolution.to,
              input: "ORIGIN_TARGET_TAP",
              choices: resolution.choices,
            });
          } else if (resolution.kind === "REJECT") {
            setSparringError(resolution.message);
          }
        })
        .catch(() => {});
    },
    [
      commitSparringMove,
      getLegalMovesFor,
      pendingDisambiguation,
      pendingPromotion,
      sparringBusy,
      sparringCurrentFen,
      sparringCurrentPieces,
      sparringOrigin,
    ],
  );

  const handleSelectDisambiguation = useCallback(
    (origin: string) => {
      if (!pendingDisambiguation) return;
      const currentFen = sparringActive
        ? sparringCurrentFen
        : treeStateRef.current.strictFen;
      if (!currentFen) return;
      const targetSquare = pendingDisambiguation.to;
      setPendingDisambiguation(null);
      const gen = runGenerationRef.current;
      void getLegalMovesFor(currentFen)
        .then((legalMoves) => {
          if (runGenerationRef.current !== gen) return;
          const resolution = resolveAssisted(
            currentFen,
            legalMoves,
            origin,
            targetSquare,
          );
          const now = Math.round(performance.now());
          if (resolution.kind === "MOVE") {
            if (sparringActive) {
              void commitSparringMove(resolution.uci);
            } else {
              void commitAssistedMove(resolution.uci, "DESTINATION_TAP", now);
            }
          } else if (resolution.kind === "PROMOTE") {
            setPendingPromotion({
              from: resolution.from,
              to: resolution.to,
              input: "DESTINATION_TAP",
              choices: resolution.choices,
            });
          } else if (resolution.kind === "REJECT") {
            if (sparringActive) {
              setSparringError(resolution.message);
            } else {
              setRejectionMessage(resolution.message);
            }
          }
        })
        .catch(() => {});
    },
    [
      commitAssistedMove,
      commitSparringMove,
      getLegalMovesFor,
      pendingDisambiguation,
      sparringActive,
      sparringCurrentFen,
    ],
  );

  const handleSelectPromotion = useCallback(
    (piece: PromotionPiece) => {
      if (!pendingPromotion) return;
      const uci = `${pendingPromotion.from}${pendingPromotion.to}${piece}`;
      const input = pendingPromotion.input;
      const now = Math.round(performance.now());
      setPendingPromotion(null);
      if (sparringActive) {
        void commitSparringMove(uci);
      } else if (policy.validateLegality) {
        void commitAssistedMove(uci, input, now);
      } else {
        commitStrictMove(uci, input, now);
      }
    },
    [
      commitAssistedMove,
      commitSparringMove,
      commitStrictMove,
      pendingPromotion,
      policy.validateLegality,
      sparringActive,
    ],
  );

  const runCommit = useCallback(async () => {
    const gen = runGenerationRef.current;
    await strictQueueRef.current;
    if (runGenerationRef.current !== gen) return;
    if (saveTimerRef.current !== null) {
      window.clearTimeout(saveTimerRef.current);
      saveTimerRef.current = null;
    }
    if (dirtyRef.current && runId !== "new") {
      await flushDraftSave().catch(() => null);
      if (runGenerationRef.current !== gen) return;
    }

    const latestTree = treeStateRef.current;
    const activeElapsed = readActiveElapsedMs(clockRef.current, Date.now());
    setElapsedMs(activeElapsed);
    setHasElapsedTiming(true);
    setCommitState((prev) => ({
      ...prev,
      status: "SUBMITTING",
      errorCode: null,
      errorMessage: null,
    }));

    const nextCommit = await executeCommit({
      runId,
      treeState: latestTree,
      elapsedMs: activeElapsed,
      commitState: commitStateRef.current,
      api: apiPort,
      blindRevision: blindRevisionPending,
      ...(domainAdapter.validateSnapshot
        ? {
            validateInWorker: async (snapshotJson: string) => {
              await domainAdapter.validateSnapshot!(snapshotJson);
            },
          }
        : {}),
    });
    if (runGenerationRef.current !== gen) return;
    commitStateRef.current = nextCommit;
    setCommitState(nextCommit);
    if (nextCommit.status === "RECEIVED" && nextCommit.receivedResult) {
      feedbackPort.actionConfirmed();
      setIsEditingReviewTree(false);
      setBlindRevisionPending(false);
      setReviewError(null);
      setConfirmRecoverGiveUp(false);
      setSparringHint(null);
      if ("stage" in nextCommit.receivedResult) {
        setReviewView(nextCommit.receivedResult);
      } else {
        const asyncRes = nextCommit.receivedResult;
        const revRes = await apiPort.getReview(runId);
        if (runGenerationRef.current !== gen) return;
        if (revRes.ok) {
          setReviewView(revRes.data);
        } else {
          setReviewView({
            schemaVersion: "2.0.0",
            stage: "AUDITING",
            runId,
            mode: latestTree.mode,
            latestSubmissionId: asyncRes.submissionId,
            attemptIndex: asyncRes.attemptIndex,
            jobId: asyncRes.jobId,
            retryAfterMs: 1000,
            actions: ["LEAVE", "GIVE_UP"],
          });
        }
      }
    }
  }, [
    apiPort,
    blindRevisionPending,
    domainAdapter,
    feedbackPort,
    flushDraftSave,
    runId,
  ]);

  const pollErrorCountRef = useRef(0);
  const pollDelayOverrideMsRef = useRef<number | null>(null);

  useEffect(() => {
    if (!ready || runId === "new" || isEditingReviewTree) return;
    const plan = getReviewPollingPlan(reviewView);
    if (plan.target === "NONE") {
      pollErrorCountRef.current = 0;
      pollDelayOverrideMsRef.current = null;
      return;
    }

    let cancelled = false;
    const delayMs =
      pollDelayOverrideMsRef.current !== null
        ? Math.max(plan.intervalMs, pollDelayOverrideMsRef.current)
        : plan.intervalMs;

    const timer = window.setTimeout(() => {
      pollDelayOverrideMsRef.current = null;
      const poll = async () => {
        if (plan.target === "REVIEW") {
          const res = await apiPort.getReview(runId);
          if (cancelled) return;
          if (res.ok) {
            pollErrorCountRef.current = 0;
            setReviewView(res.data);
          } else {
            if (
              !res.error.retryable &&
              res.error.status >= 400 &&
              res.error.status < 500
            ) {
              return;
            }
            pollErrorCountRef.current = Math.min(
              pollErrorCountRef.current + 1,
              5,
            );
            pollDelayOverrideMsRef.current = Math.min(
              15_000,
              plan.intervalMs * 2 ** pollErrorCountRef.current,
            );
          }
          setPollTick((n) => n + 1);
          return;
        }
        const progress = await apiPort.getJobProgress(plan.jobId);
        if (cancelled) return;
        if (progress.ok) {
          pollErrorCountRef.current = 0;
          const st = progress.data.state;
          if (
            st === "COMPLETE" ||
            st === "PARTIAL" ||
            st === "FAILED" ||
            st === "CANCELLED"
          ) {
            const rev = await apiPort.getReview(runId);
            if (!cancelled && rev.ok) {
              setReviewView(rev.data);
              return;
            }
          } else if (
            typeof progress.data.retryAfterMs === "number" &&
            progress.data.retryAfterMs > 0
          ) {
            pollDelayOverrideMsRef.current = progress.data.retryAfterMs;
          }
        } else {
          if (
            !progress.error.retryable &&
            progress.error.status >= 400 &&
            progress.error.status < 500
          ) {
            return;
          }
          pollErrorCountRef.current = Math.min(
            pollErrorCountRef.current + 1,
            5,
          );
          pollDelayOverrideMsRef.current = Math.min(
            15_000,
            plan.intervalMs * 2 ** pollErrorCountRef.current,
          );
        }
        setPollTick((n) => n + 1);
      };
      void poll();
    }, delayMs);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [apiPort, isEditingReviewTree, pollTick, ready, reviewView, runId]);

  const stableReviewKey = useCallback((slot: string): string => {
    const existing = reviewCommandKeysRef.current[slot];
    if (existing) return existing;
    const created = createClientId(`cmd-${slot}`);
    reviewCommandKeysRef.current[slot] = created;
    return created;
  }, []);

  const refreshReview = useCallback(async () => {
    const gen = runGenerationRef.current;
    const res = await apiPort.getReview(runId);
    if (runGenerationRef.current !== gen) return res;
    if (res.ok) {
      setReviewView(res.data);
    }
    return res;
  }, [apiPort, runId]);

  const handleBlindConfirm = useCallback(async () => {
    const gen = runGenerationRef.current;
    setReviewBusy(true);
    setReviewError(null);
    const key = stableReviewKey("confirm");
    try {
      const res = await apiPort.confirmBlindCheck(runId, key);
      if (runGenerationRef.current !== gen) return;
      if (!res.ok) {
        setReviewError(`Could not confirm analysis (${res.error.code}).`);
        return;
      }
      delete reviewCommandKeysRef.current.confirm;
      await refreshReview();
    } finally {
      if (runGenerationRef.current === gen) {
        setReviewBusy(false);
      }
    }
  }, [apiPort, refreshReview, runId, stableReviewKey]);

  const handleBlindRevise = useCallback(() => {
    if (reviewView?.stage !== "BLIND_CHECK") return;
    setReviewError(null);
    setIsEditingReviewTree(true);
    setBlindRevisionPending(true);
    const reset = createCommitState(reviewView.submissionId);
    commitStateRef.current = reset;
    setCommitState(reset);
  }, [reviewView]);

  const handleEditFromReview = useCallback(() => {
    if (
      !reviewView ||
      (reviewView.stage !== "SELF_CHECK" && reviewView.stage !== "PINPOINT")
    ) {
      return;
    }
    setReviewError(null);
    setIsEditingReviewTree(true);
    setBlindRevisionPending(false);
    const reset = createCommitState(reviewView.submissionId);
    commitStateRef.current = reset;
    setCommitState(reset);
  }, [reviewView]);

  const handleGiveUp = useCallback(async () => {
    const gen = runGenerationRef.current;
    setReviewBusy(true);
    setReviewError(null);
    setConfirmRecoverGiveUp(false);
    const key = stableReviewKey("giveUp");
    try {
      const res = await apiPort.giveUp(runId, key);
      if (runGenerationRef.current !== gen) return;
      if (!res.ok) {
        setReviewError(`Could not reveal solution (${res.error.code}).`);
        return;
      }
      delete reviewCommandKeysRef.current.giveUp;
      await refreshReview();
    } finally {
      if (runGenerationRef.current === gen) {
        setReviewBusy(false);
      }
    }
  }, [apiPort, refreshReview, runId, stableReviewKey]);

  const handleRecoverAudit = useCallback(async () => {
    if (
      reviewView?.stage !== "RECOVERABLE_ERROR" ||
      !reviewView.latestSubmissionId
    ) {
      return;
    }
    const gen = runGenerationRef.current;
    setReviewBusy(true);
    setReviewError(null);
    setConfirmRecoverGiveUp(false);
    const key = stableReviewKey("recover");
    try {
      const res = await apiPort.recoverSubmission(
        reviewView.latestSubmissionId,
        key,
      );
      if (runGenerationRef.current !== gen) return;
      if (!res.ok) {
        setReviewError(`Could not retry audit (${res.error.code}).`);
        return;
      }
      delete reviewCommandKeysRef.current.recover;
      await refreshReview();
    } finally {
      if (runGenerationRef.current === gen) {
        setReviewBusy(false);
      }
    }
  }, [apiPort, refreshReview, reviewView, stableReviewKey]);

  const handleRequestHelp = useCallback(
    async (tier: "PINPOINT" | "GEOMETRIC_HINT") => {
      if (
        !reviewView ||
        (reviewView.stage !== "SELF_CHECK" &&
          reviewView.stage !== "PINPOINT" &&
          reviewView.stage !== "SPARRING")
      ) {
        return;
      }
      const gen = runGenerationRef.current;
      const requestedFromStage = reviewView.stage;
      setReviewBusy(true);
      setReviewError(null);
      const slot = tier === "PINPOINT" ? "pinpoint" : "geometric";
      const key = stableReviewKey(slot);
      try {
        const res = await apiPort.requestHelp(runId, {
          commandKey: key,
          expectedSubmissionId: reviewView.submissionId,
          tier,
        });
        if (runGenerationRef.current !== gen) return;
        if (!res.ok) {
          setReviewError(`Could not fetch hint (${res.error.code}).`);
          return;
        }
        delete reviewCommandKeysRef.current[slot];
        if (requestedFromStage === "SPARRING" && tier === "GEOMETRIC_HINT") {
          setSparringHint({
            assistanceEventId: res.data.assistanceEventId,
            highlightSquares: res.data.highlightSquares,
            question: res.data.question,
          });
          void apiPort
            .acknowledgeHelp(res.data.assistanceEventId)
            .catch(() => {});
          return;
        }
        setReviewView({ ...res.data, stage: "PINPOINT" });
      } finally {
        if (runGenerationRef.current === gen) {
          setReviewBusy(false);
        }
      }
    },
    [apiPort, reviewView, runId, stableReviewKey],
  );

  const handleAcknowledgeHelp = useCallback(
    (eventId: string) => {
      void apiPort.acknowledgeHelp(eventId).catch(() => {});
    },
    [apiPort],
  );

  const handleStartSparring = useCallback(async () => {
    if (reviewView?.stage !== "PINPOINT") return;
    const targetFaultIds =
      reviewView.breakdownFaultIds && reviewView.breakdownFaultIds.length > 0
        ? [...reviewView.breakdownFaultIds]
        : reviewView.breakdownFaultId
          ? [reviewView.breakdownFaultId]
          : [];
    if (targetFaultIds.length === 0) {
      setReviewError(
        "Sparring is unavailable for this audit because no fault target was recorded.",
      );
      return;
    }
    const gen = runGenerationRef.current;
    setReviewBusy(true);
    setReviewError(null);
    const key = stableReviewKey("sparring");
    try {
      const res = await apiPort.createChallenge(runId, {
        commandKey: key,
        helpEventId: reviewView.assistanceEventId,
        faultIds: targetFaultIds,
      });
      if (runGenerationRef.current !== gen) return;
      if (!res.ok) {
        setReviewError(`Could not start sparring (${res.error.code}).`);
        return;
      }
      delete reviewCommandKeysRef.current.sparring;
      setSparringSteps([]);
      setSparringOrigin(null);
      setSparringHint(null);
      setSparringFeedback(null);
      setSparringError(null);
      setReviewView({ ...res.data, stage: "SPARRING" });
    } finally {
      if (runGenerationRef.current === gen) {
        setReviewBusy(false);
      }
    }
  }, [apiPort, reviewView, runId, stableReviewKey]);

  const handleSubmitSparringAttempt = useCallback(async () => {
    if (reviewView?.stage !== "SPARRING" || sparringSteps.length === 0) return;
    const gen = runGenerationRef.current;
    setSparringBusy(true);
    setSparringError(null);
    const key = stableReviewKey("sparringAttempt");
    try {
      const res = await apiPort.submitChallengeAttempt(reviewView.challengeId, {
        commandKey: key,
        moves: sparringSteps.map((step) => step.uci),
      });
      if (runGenerationRef.current !== gen) return;
      if (!res.ok) {
        setSparringError(`Could not verify continuation (${res.error.code}).`);
        return;
      }
      setSparringFeedback(res.data);
      if (res.data.verificationStatus === "UNAVAILABLE") {
        // Preserve player's line and idempotency key so retryable timeout can be retried cleanly.
        return;
      }
      delete reviewCommandKeysRef.current.sparringAttempt;
      if (res.data.repaired) {
        setSparringSteps([]);
        setSparringOrigin(null);
        setSparringHint(null);
        await refreshReview();
      } else {
        setSparringSteps([]);
        setSparringOrigin(null);
      }
    } finally {
      if (runGenerationRef.current === gen) {
        setSparringBusy(false);
      }
    }
  }, [apiPort, refreshReview, reviewView, sparringSteps, stableReviewKey]);

  const handleKeepToggle = useCallback(async () => {
    const gen = runGenerationRef.current;
    setKeepBusy(true);
    setReceiptActionError(null);
    try {
      if (keptItemId) {
        const res = await apiPort.removeKeptItem(keptItemId);
        if (runGenerationRef.current !== gen) return;
        if (!res.ok) {
          setReceiptActionError(`Could not archive (${res.error.code}).`);
          return;
        }
        setKeptItemId(null);
      } else {
        const key = stableReviewKey("keep");
        const res = await apiPort.keepRunPosition(runId, key);
        if (runGenerationRef.current !== gen) return;
        if (!res.ok) {
          setReceiptActionError(
            `Could not queue spaced retest (${res.error.code}).`,
          );
          return;
        }
        delete reviewCommandKeysRef.current.keep;
        setKeptItemId(res.data.itemId);
      }
    } finally {
      if (runGenerationRef.current === gen) {
        setKeepBusy(false);
      }
    }
  }, [apiPort, keptItemId, runId, stableReviewKey]);

  useEffect(() => {
    if (reviewView?.stage !== "RECEIPT" || !receiptInspect) {
      setReceiptInspectFen(null);
      return;
    }
    let cancelled = false;
    const replayMoves = async () => {
      let cursor = reviewView.rootFen;
      for (const uci of receiptInspect.moves.slice(0, receiptInspect.ply)) {
        const applied = await domainAdapter.applyMove(cursor, uci);
        cursor = applied.fen;
      }
      if (!cancelled) {
        setReceiptInspectFen(cursor);
      }
    };
    void replayMoves().catch(() => {
      if (!cancelled) setReceiptInspectFen(reviewView.rootFen);
    });
    return () => {
      cancelled = true;
    };
  }, [domainAdapter, receiptInspect, reviewView]);

  const handleCommitClick = useCallback(() => {
    const decision = initiateCommit(commitStateRef.current, {
      mode: treeStateRef.current.mode,
      candidateCount: treeStateRef.current.candidateIds.length,
      committedNodeId: treeStateRef.current.committedNodeId,
    });
    commitStateRef.current = decision.state;
    setCommitState(decision.state);
    if (decision.shouldSubmitNow) {
      void runCommit();
    }
  }, [runCommit]);

  const handleConfirmReminder = useCallback(() => {
    const next = confirmCommitReminder(commitStateRef.current);
    commitStateRef.current = next;
    setCommitState(next);
    void runCommit();
  }, [runCommit]);

  const handleCancelReminder = useCallback(() => {
    const next = cancelCommitReminder(commitStateRef.current);
    commitStateRef.current = next;
    setCommitState(next);
  }, []);

  const handleConfirmModeChange = useCallback(
    async (targetMode: EvidenceMode) => {
      const gen = runGenerationRef.current;
      setModeSwitching(true);
      setModeError(null);
      try {
        await flushDraftSave().catch(() => null);
        if (runGenerationRef.current !== gen) return;
        const res = await requestLinkedModeChange({
          currentRunId: runId,
          positionId: treeStateRef.current.positionId,
          targetMode,
          drill: treeStateRef.current.drill,
          purpose: runPurpose,
          api: apiPort,
        });
        if (runGenerationRef.current !== gen) return;
        if (!res.ok) {
          setModeError(`Could not start linked run (${res.error.code}).`);
          return;
        }
        pendingRunStarts.set(res.data.runId, res.data);
        const params = new URLSearchParams(window.location.search);
        if (params.has("mode")) {
          params.set("mode", res.data.mode);
        }
        const suffix = params.toString();
        navigate(
          `/session/${encodeURIComponent(res.data.runId)}${suffix ? `?${suffix}` : ""}`,
        );
      } finally {
        if (runGenerationRef.current === gen) {
          setModeSwitching(false);
        }
      }
    },
    [apiPort, flushDraftSave, navigate, runId, runPurpose],
  );

  const lineNodes = useMemo(() => getTreeLineNodes(treeState), [treeState]);
  const currentNode = Object.hasOwn(treeState.nodes, treeState.currentId)
    ? treeState.nodes[treeState.currentId]
    : undefined;
  const committedNode =
    treeState.committedNodeId !== null &&
    Object.hasOwn(treeState.nodes, treeState.committedNodeId)
      ? treeState.nodes[treeState.committedNodeId]
      : undefined;

  const pendingOrigin = policy.validateLegality
    ? assistedOrigin
    : strictState.phase === "originSelected"
      ? strictState.origin
      : null;

  const activePromotionPieces = sparringActive
    ? sparringCurrentPieces
    : treeState.mentalPieces;
  const activePromotionFen = sparringActive
    ? sparringCurrentFen
    : treeState.strictFen;
  const promotionColor: "w" | "b" = pendingPromotion
    ? activePromotionPieces[pendingPromotion.from]?.[0] === "b"
      ? "b"
      : fenSideToMove(activePromotionFen)
    : "w";

  const isLockedSubmitted = commitState.status === "RECEIVED";
  const modeLocked = isModeChangeLocked(treeState.nodes);
  const activeReviewStage =
    !isEditingReviewTree &&
    reviewView !== null &&
    reviewView.stage !== "ANALYZING"
      ? reviewView.stage
      : null;
  const showCaptureWorkbench =
    activeReviewStage === null || activeReviewStage === "AUDITING";
  const canEditCaptureTree =
    showCaptureWorkbench && (activeReviewStage === null || isEditingReviewTree);
  const canEditCaptureTreeRef = useRef(canEditCaptureTree);
  canEditCaptureTreeRef.current = canEditCaptureTree;
  const strictHasOriginRef = useRef(strictState.phase !== "idle");
  strictHasOriginRef.current = strictState.phase !== "idle";

  const toggleSoundMute = useCallback(() => {
    setSoundEnabled((prev) => {
      const next = !prev;
      preferencesPort.set(PREFERENCE_KEYS.soundEnabled, next);
      return next;
    });
  }, [preferencesPort]);

  useEffect(() => {
    if (shortcutSheetOpen) {
      shortcutSheetRef.current?.focus();
    }
  }, [shortcutSheetOpen]);

  useEffect(() => {
    const handleGlobalKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Shift") return;
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }

      if (shortcutSheetOpen) {
        if (event.key === "Escape") {
          event.preventDefault();
          setShortcutSheetOpen(false);
        } else if (
          event.key === "?" &&
          !event.ctrlKey &&
          !event.metaKey &&
          !event.altKey
        ) {
          event.preventDefault();
          setShortcutSheetOpen(false);
        }
        return;
      }

      if (
        event.key === "Escape" &&
        !pendingPromotion &&
        !pendingDisambiguation &&
        !assistedOrigin &&
        !strictHasOriginRef.current &&
        !sparringOrigin &&
        hasOffRootReturnRef.current
      ) {
        event.preventDefault();
        handleReturnToRootRef.current();
        return;
      }

      if (
        event.key === "?" &&
        !event.ctrlKey &&
        !event.metaKey &&
        !event.altKey
      ) {
        event.preventDefault();
        setShortcutSheetOpen(true);
        return;
      }

      if (
        (event.key === "z" || event.key === "Z") &&
        !event.ctrlKey &&
        !event.metaKey &&
        !event.altKey
      ) {
        event.preventDefault();
        setZenMode((prev) => !prev);
        return;
      }

      if (
        (event.key === "m" || event.key === "M") &&
        !event.ctrlKey &&
        !event.metaKey &&
        !event.altKey
      ) {
        event.preventDefault();
        toggleSoundMute();
        return;
      }

      if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
        if (
          canEditCaptureTreeRef.current &&
          ready &&
          commitStateRef.current.status !== "RECEIVED" &&
          treeStateRef.current.committedNodeId !== null
        ) {
          event.preventDefault();
          handleCommitClick();
        }
        return;
      }

      if (
        canEditCaptureTreeRef.current &&
        ready &&
        commitStateRef.current.status !== "RECEIVED" &&
        event.altKey &&
        !event.ctrlKey &&
        !event.metaKey &&
        (event.key === "ArrowLeft" || event.key === "ArrowRight")
      ) {
        const sibInfo = getSiblingInfo(
          treeStateRef.current,
          treeStateRef.current.currentId,
        );
        if (sibInfo && sibInfo.siblings.length > 1) {
          event.preventDefault();
          const delta = event.key === "ArrowLeft" ? -1 : 1;
          const count = sibInfo.siblings.length;
          const nextIdx = (sibInfo.index + delta + count) % count;
          const nextNode = sibInfo.siblings[nextIdx];
          if (nextNode) {
            setAssistedOrigin(null);
            setStrictState(createStrictEntryState());
            setRejectionMessage(null);
            applyTreeAction({ type: "SWITCH", nodeId: nextNode.nodeId }, false);
          }
        }
        return;
      }

      if (
        event.key === "Backspace" &&
        !event.ctrlKey &&
        !event.metaKey &&
        !event.altKey &&
        !event.shiftKey &&
        canEditCaptureTreeRef.current &&
        ready &&
        commitStateRef.current.status !== "RECEIVED" &&
        !pendingPromotion &&
        !pendingDisambiguation
      ) {
        const current =
          treeStateRef.current.nodes[treeStateRef.current.currentId];
        if (current && current.nodeId !== "root") {
          event.preventDefault();
          setAssistedOrigin(null);
          setStrictState(createStrictEntryState());
          setRejectionMessage(null);
          if (current.children.length === 0) {
            applyTreeAction({ type: "PRUNE", nodeId: current.nodeId }, true);
          } else if (current.parentId !== null) {
            applyTreeAction(
              { type: "SWITCH", nodeId: current.parentId },
              false,
            );
          }
        }
      }
    };

    window.addEventListener("keydown", handleGlobalKeyDown);
    return () => {
      window.removeEventListener("keydown", handleGlobalKeyDown);
    };
  }, [
    applyTreeAction,
    assistedOrigin,
    handleCommitClick,
    pendingDisambiguation,
    pendingPromotion,
    ready,
    shortcutSheetOpen,
    sparringOrigin,
    toggleSoundMute,
  ]);

  const legalTargets = useMemo(() => {
    if (
      policy.visualAssistance !== "LEARNING_AIDS" ||
      !assistedOrigin ||
      !treeState.strictFen
    ) {
      return undefined;
    }
    const cached = legalMovesCacheRef.current.get(treeState.strictFen);
    if (!cached) return undefined;
    const destinations = new Set<string>();
    for (const uci of cached) {
      if (uci.startsWith(assistedOrigin) && uci.length >= 4) {
        destinations.add(uci.slice(2, 4));
      }
    }
    return Array.from(destinations);
  }, [
    assistedOrigin,
    legalMovesRevision,
    policy.visualAssistance,
    treeState.strictFen,
  ]);

  const cursorSummary = useMemo(() => {
    if (!currentNode || currentNode.ply <= 0 || !currentNode.move) {
      return null;
    }
    const rootTurn = fenSideToMove(treeState.rootFen);
    const movedSide =
      currentNode.ply % 2 === 1
        ? rootTurn === "w"
          ? "White"
          : "Black"
        : rootTurn === "w"
          ? "Black"
          : "White";
    const moveText = sanByNodeId[currentNode.nodeId] ?? currentNode.move;
    return `Ply ${currentNode.ply} · ${movedSide} · ${moveText}`;
  }, [currentNode, sanByNodeId, treeState.rootFen]);

  const isExploringSideline = useMemo(() => {
    for (let i = 0; i < lineNodes.length - 1; i++) {
      const parent = lineNodes[i]!;
      const child = lineNodes[i + 1]!;
      if (parent.children.length <= 1) continue;
      const primaryChildId =
        parent.nodeId === "root" && treeState.committedNodeId !== null
          ? treeState.committedNodeId
          : parent.children[0];
      if (primaryChildId !== child.nodeId) {
        return true;
      }
    }
    return false;
  }, [lineNodes, treeState.committedNodeId]);

  const handleReturnToRoot = useCallback(() => {
    if (historyFrame !== null) {
      setHistoryFrame(null);
      return;
    }
    if (receiptInspect !== null) {
      setReceiptInspect(null);
      return;
    }
    if (sparringSteps.length > 0) {
      delete reviewCommandKeysRef.current.sparringAttempt;
      setSparringSteps([]);
      setSparringOrigin(null);
      setSparringError(null);
      return;
    }
    if (receiptSandboxOpen) {
      setReceiptSandboxOpen(false);
      setSparringOrigin(null);
      setSparringError(null);
      return;
    }
    if (isExploringSideline) {
      setAssistedOrigin(null);
      setStrictState(createStrictEntryState());
      applyTreeAction({ type: "SWITCH", nodeId: "root" }, false);
    }
  }, [
    applyTreeAction,
    historyFrame,
    isExploringSideline,
    receiptInspect,
    receiptSandboxOpen,
    sparringSteps.length,
  ]);

  const hasOffRootReturn =
    historyFrame !== null ||
    receiptInspect !== null ||
    sparringSteps.length > 0 ||
    receiptSandboxOpen ||
    (showCaptureWorkbench && isExploringSideline);

  const handleReturnToRootRef = useRef(handleReturnToRoot);
  handleReturnToRootRef.current = handleReturnToRoot;
  const hasOffRootReturnRef = useRef(hasOffRootReturn);
  hasOffRootReturnRef.current = hasOffRootReturn;

  const unverdictedLeafCount = useMemo(() => {
    let count = 0;
    for (const node of Object.values(treeState.nodes)) {
      if (
        node.ply > 0 &&
        node.children.length === 0 &&
        node.declaredEval === null
      ) {
        count += 1;
      }
    }
    return count;
  }, [treeState.nodes]);

  const pinpointLineNodes = useMemo(() => {
    if (reviewView?.stage !== "PINPOINT") return [];
    const nodes = treeState.nodes;
    const targetId = reviewView.breakdownNodeId;
    if (targetId !== "root" && Object.hasOwn(nodes, targetId)) {
      const up: TrainingNode[] = [];
      let cur: string | null = targetId;
      const seen = new Set<string>();
      while (cur && !seen.has(cur) && Object.hasOwn(nodes, cur)) {
        seen.add(cur);
        const node: TrainingNode | undefined = nodes[cur];
        if (!node) break;
        up.push(node);
        cur = node.parentId;
      }
      up.reverse();
      let down: string | undefined = nodes[targetId]?.children[0];
      while (down && !seen.has(down) && Object.hasOwn(nodes, down)) {
        seen.add(down);
        const node: TrainingNode | undefined = nodes[down];
        if (!node) break;
        up.push(node);
        down = node.children[0];
      }
      return up;
    }
    return lineNodes;
  }, [lineNodes, reviewView, treeState.nodes]);

  const sparringOverlays = useMemo<readonly BoardOverlay[]>(() => {
    const out: BoardOverlay[] = [];
    if (reviewView?.stage === "SPARRING" && sparringHint) {
      for (const sq of sparringHint.highlightSquares) {
        out.push({ kind: "highlight", square: sq, tone: "coach" });
      }
    }
    if (sparringOrigin) {
      out.push({ kind: "highlight", square: sparringOrigin, tone: "neutral" });
    }
    const lastStep = sparringSteps[sparringSteps.length - 1];
    if (lastStep && lastStep.uci.length >= 4) {
      out.push({
        kind: "arrow",
        from: lastStep.uci.slice(0, 2),
        to: lastStep.uci.slice(2, 4),
        tone: "you",
      });
    }
    return out;
  }, [reviewView?.stage, sparringHint, sparringOrigin, sparringSteps]);

  const sparringOffRoot =
    sparringSteps.length > 0 ||
    (reviewView?.stage === "RECEIPT" && receiptSandboxOpen);

  const maskNotation = policy.visualAssistance === "REGISTRATION_ONLY";
  const evalMoveLabel = currentNode?.move
    ? (sanByNodeId[currentNode.nodeId] ?? currentNode.move)
    : null;

  return (
    <section
      className="page-section session-page-root"
      aria-labelledby="session-heading"
      {...(zenMode ? { "data-zen-mode": "true" } : {})}
    >
      <div className="page-header session-page-header">
        <div>
          <h1 id="session-heading">Session</h1>
          <p className="page-lead">Session run: {runId}</p>
        </div>

        <div className="session-header-controls">
          <div className="session-utility-bar">
            <button
              type="button"
              className="control-btn session-utility-btn"
              aria-pressed={soundEnabled}
              onClick={toggleSoundMute}
              data-testid="session-audio-status"
            >
              {soundEnabled ? "Sound: On" : "Audio: Muted"}
            </button>
            <button
              type="button"
              className="control-btn session-utility-btn"
              aria-pressed={zenMode}
              onClick={() => setZenMode((prev) => !prev)}
              data-testid="session-zen-toggle"
            >
              Zen
            </button>
            <button
              type="button"
              className="control-btn session-utility-btn"
              aria-expanded={shortcutSheetOpen}
              onClick={() => setShortcutSheetOpen((prev) => !prev)}
              data-testid="shortcut-sheet-toggle"
            >
              ?
            </button>
          </div>

          <ModeChip
            mode={treeState.mode}
            locked={modeLocked}
            disabled={!ready || isLockedSubmitted || runPurpose === "BENCHMARK"}
            switching={modeSwitching}
            errorMessage={modeError}
            onConfirmModeChange={handleConfirmModeChange}
          />
        </div>
      </div>

      {connectionNotice ? (
        <div
          className="session-notice"
          role="status"
          data-testid="session-connection-notice"
        >
          {connectionNotice}
        </div>
      ) : null}

      {conflictNotice ? (
        <div
          className="session-notice"
          role="status"
          data-testid="session-conflict-notice"
        >
          {conflictNotice}
        </div>
      ) : null}

      {treeState.lastRefusal ? (
        <div
          className="capture-rejection"
          role="status"
          data-testid="tree-refusal"
        >
          {treeState.lastRefusal.message}
        </div>
      ) : null}

      <div className="session-workbench">
        <div className="capture-board-stage">
          {historyFrame !== null ? (
            <>
              <Board
                pieces={piecesFromFen(historyFrame.fen)}
                orientation={query.orientation}
                dimmed={true}
                interactive={false}
                label="History replay board"
              />
              <button
                type="button"
                className="return-to-root-pill"
                data-testid="return-to-root-btn"
                onClick={handleReturnToRoot}
              >
                ↩ Return to Root (Esc)
              </button>
            </>
          ) : sparringActive ? (
            <>
              <Board
                pieces={sparringCurrentPieces}
                overlays={sparringOverlays}
                orientation={query.orientation}
                dimmed={sparringOffRoot}
                interactive={!sparringBusy}
                onInput={handleSparringBoardInput}
                label="Sparring board"
              />
              {sparringOffRoot ? (
                <button
                  type="button"
                  className="return-to-root-pill"
                  data-testid="return-to-root-btn"
                  onClick={handleReturnToRoot}
                >
                  ↩ Return to Root (Esc)
                </button>
              ) : null}
            </>
          ) : activeReviewStage === "PINPOINT" &&
            reviewView?.stage === "PINPOINT" ? (
            <Board
              pieces={piecesFromFen(reviewView.currentFen)}
              overlays={
                reviewView.assistanceTier === "GEOMETRIC_HINT"
                  ? reviewView.highlightSquares.map((sq) => ({
                      kind: "highlight" as const,
                      square: sq,
                      tone: "coach" as const,
                    }))
                  : []
              }
              orientation={query.orientation}
              interactive={false}
              label="Pinpoint board"
            />
          ) : activeReviewStage === "RECEIPT" &&
            reviewView?.stage === "RECEIPT" ? (
            <>
              <Board
                pieces={piecesFromFen(receiptInspectFen ?? reviewView.rootFen)}
                orientation={query.orientation}
                dimmed={receiptInspect !== null}
                interactive={false}
                label="Analysis receipt board"
              />
              {receiptInspect !== null ? (
                <button
                  type="button"
                  className="return-to-root-pill"
                  data-testid="return-to-root-btn"
                  onClick={handleReturnToRoot}
                >
                  ↩ Return to Root (Esc)
                </button>
              ) : null}
            </>
          ) : activeReviewStage !== null && activeReviewStage !== "AUDITING" ? (
            <Board
              pieces={treeState.rootPieces}
              orientation={query.orientation}
              interactive={false}
              label="Root position"
            />
          ) : (
            <>
              <MentalBoard
                rootPieces={treeState.rootPieces}
                mode={treeState.mode}
                lineNodes={lineNodes}
                lastEnteredMove={lastEnteredMove}
                traceKey={traceKey}
                pendingOrigin={pendingOrigin}
                {...(legalTargets !== undefined ? { legalTargets } : {})}
                cursorSummary={cursorSummary}
                dimmed={isExploringSideline}
                orientation={query.orientation}
                interactive={ready && !isLockedSubmitted}
                onInput={handleBoardInput}
              />
              {isExploringSideline ? (
                <button
                  type="button"
                  className="return-to-root-pill"
                  data-testid="return-to-root-btn"
                  onClick={handleReturnToRoot}
                >
                  ↩ Return to Root (Esc)
                </button>
              ) : null}
            </>
          )}

          <HistoryScrubber
            history={treeState.history}
            domain={domainAdapter}
            activePlyIndex={historyFrame?.plyIndex ?? null}
            onSelectFrame={setHistoryFrame}
          />

          <PromotionChooser
            open={pendingPromotion !== null}
            color={promotionColor}
            square={pendingPromotion?.to ?? "a8"}
            orientation={query.orientation}
            choices={pendingPromotion?.choices ?? ["q", "r", "b", "n"]}
            onSelect={handleSelectPromotion}
            onCancel={() => {
              setPendingPromotion(null);
              setAssistedOrigin(null);
              setSparringOrigin(null);
              setStrictState(createStrictEntryState());
            }}
          />

          <DisambiguationChooser
            open={pendingDisambiguation !== null}
            to={pendingDisambiguation?.to ?? "a1"}
            origins={pendingDisambiguation?.origins ?? []}
            pieces={activePromotionPieces}
            onSelect={handleSelectDisambiguation}
            onCancel={() => {
              setPendingDisambiguation(null);
              setAssistedOrigin(null);
              setSparringOrigin(null);
            }}
          />
        </div>

        <div className="session-sidebar">
          {!isEditingReviewTree && reviewView?.stage === "RECOVERABLE_ERROR" ? (
            <section
              className="review-card"
              aria-label="Recoverable audit error"
              data-testid="review-recoverable-error"
            >
              <div className="review-card-header">
                <h2>Audit interrupted</h2>
                <span className="review-stage-badge">Recoverable</span>
              </div>
              <p className="review-neutral-copy">
                The analysis audit did not complete. Retry the audit without
                losing your submitted tree.
              </p>
              {reviewError ? (
                <div className="session-inline-error" role="status">
                  {reviewError}
                </div>
              ) : null}
              <div className="review-actions-row">
                <button
                  type="button"
                  className="commit-submit-btn"
                  disabled={reviewBusy}
                  data-testid="recover-audit-btn"
                  onClick={() => void handleRecoverAudit()}
                >
                  Retry audit
                </button>
                {!confirmRecoverGiveUp ? (
                  <button
                    type="button"
                    className="control-btn review-danger-btn"
                    disabled={reviewBusy}
                    data-testid="recover-give-up-btn"
                    onClick={() => setConfirmRecoverGiveUp(true)}
                  >
                    Give up
                  </button>
                ) : null}
              </div>

              {confirmRecoverGiveUp ? (
                <div
                  className="review-confirm-dialog"
                  role="alertdialog"
                  aria-label="Confirm give up"
                  data-testid="recover-give-up-confirm-dialog"
                >
                  <p className="review-confirm-copy">
                    Reveal the verified solution and close this run as given up?
                  </p>
                  <div className="review-confirm-actions">
                    <button
                      type="button"
                      className="control-btn review-danger-btn"
                      disabled={reviewBusy}
                      data-testid="recover-confirm-give-up"
                      onClick={() => {
                        setConfirmRecoverGiveUp(false);
                        void handleGiveUp();
                      }}
                    >
                      Confirm give up
                    </button>
                    <button
                      type="button"
                      className="control-btn"
                      disabled={reviewBusy}
                      data-testid="recover-cancel-give-up"
                      onClick={() => setConfirmRecoverGiveUp(false)}
                    >
                      Cancel
                    </button>
                  </div>
                </div>
              ) : null}
            </section>
          ) : null}

          {!isEditingReviewTree && reviewView?.stage === "BLIND_CHECK" ? (
            <BlindCheckPanel
              view={reviewView}
              busy={reviewBusy}
              errorMessage={reviewError}
              onConfirm={() => void handleBlindConfirm()}
              onRevise={handleBlindRevise}
              onGiveUp={() => void handleGiveUp()}
              onLeave={() => navigate("/")}
            />
          ) : null}

          {!isEditingReviewTree && reviewView?.stage === "SELF_CHECK" ? (
            <SelfCheckPanel
              view={reviewView}
              busy={reviewBusy}
              errorMessage={reviewError}
              onEditRetry={handleEditFromReview}
              onRequestPinpoint={() => void handleRequestHelp("PINPOINT")}
              onGiveUp={() => void handleGiveUp()}
              onLeave={() => navigate("/")}
            />
          ) : null}

          {!isEditingReviewTree && reviewView?.stage === "PINPOINT" ? (
            <PinpointPanel
              view={reviewView}
              lineNodes={pinpointLineNodes}
              sanByNodeId={sanByNodeId}
              maskNotation={false}
              busy={reviewBusy}
              errorMessage={reviewError}
              onAcknowledgeHelp={handleAcknowledgeHelp}
              onRequestGeometric={() =>
                void handleRequestHelp("GEOMETRIC_HINT")
              }
              onStartSparring={() => void handleStartSparring()}
              onEditTree={handleEditFromReview}
              onGiveUp={() => void handleGiveUp()}
            />
          ) : null}

          {!isEditingReviewTree && reviewView?.stage === "SPARRING" ? (
            <SparringPanel
              mode="server"
              view={reviewView}
              moves={sparringSteps}
              lastFeedback={sparringFeedback}
              geometricHint={sparringHint}
              busy={sparringBusy || reviewBusy}
              errorMessage={sparringError ?? reviewError}
              canRequestGeometric={sparringHint === null}
              onSubmitAttempt={() => void handleSubmitSparringAttempt()}
              onUndoMove={() => {
                delete reviewCommandKeysRef.current.sparringAttempt;
                setSparringSteps((prev) => prev.slice(0, -1));
                setSparringOrigin(null);
                setSparringError(null);
              }}
              onResetToStart={() => {
                delete reviewCommandKeysRef.current.sparringAttempt;
                setSparringSteps([]);
                setSparringOrigin(null);
                setSparringError(null);
              }}
              onRequestGeometric={() =>
                void handleRequestHelp("GEOMETRIC_HINT")
              }
              onGiveUp={() => void handleGiveUp()}
              onLeave={() => navigate("/")}
            />
          ) : null}

          {!isEditingReviewTree && reviewView?.stage === "RECEIPT" ? (
            <>
              {receiptSandboxOpen ? (
                <SparringPanel
                  mode="sandbox"
                  moves={sparringSteps}
                  lastFeedback={null}
                  errorMessage={sparringError}
                  onUndoMove={() => {
                    setSparringSteps((prev) => prev.slice(0, -1));
                    setSparringOrigin(null);
                    setSparringError(null);
                  }}
                  onResetToStart={() => {
                    setSparringSteps([]);
                    setSparringOrigin(null);
                    setSparringError(null);
                  }}
                  onCloseSandbox={() => {
                    setReceiptSandboxOpen(false);
                    setSparringSteps([]);
                    setSparringOrigin(null);
                    setSparringError(null);
                  }}
                />
              ) : null}

              {/* Post-receipt play-out is gated until T-028-08 adds a dedicated play-out run spawn flow. */}
              <AnalysisReceipt
                receipt={reviewView}
                elapsedMs={hasElapsedTiming ? elapsedMs : null}
                keptItemId={keptItemId}
                keepBusy={keepBusy}
                actionError={receiptActionError}
                inspectTarget={receiptInspect}
                onInspectMove={(target) => {
                  setHistoryFrame(null);
                  setReceiptSandboxOpen(false);
                  setReceiptInspect(target);
                }}
                onKeepToggle={() => void handleKeepToggle()}
                onTestMyIdea={() => {
                  setHistoryFrame(null);
                  setReceiptInspect(null);
                  setSparringSteps([]);
                  setSparringOrigin(null);
                  setSparringError(null);
                  setReceiptSandboxOpen(true);
                }}
              />
            </>
          ) : null}

          {!isEditingReviewTree && reviewView?.stage === "IMMEDIATE_REVIEW" ? (
            <ImmediateReviewPanel view={reviewView} />
          ) : null}

          {showCaptureWorkbench ? (
            <>
              {policy.validateLegality && rejectionMessage ? (
                <div
                  className="capture-rejection"
                  role="status"
                  aria-live="polite"
                  data-testid="capture-rejection"
                >
                  {rejectionMessage}
                </div>
              ) : null}

              <TreeNavigator
                state={treeState}
                disabled={!ready || isLockedSubmitted}
                maskNotation={maskNotation}
                sanByNodeId={sanByNodeId}
                onSwitch={(nodeId) => {
                  setAssistedOrigin(null);
                  setStrictState(createStrictEntryState());
                  setRejectionMessage(null);
                  applyTreeAction({ type: "SWITCH", nodeId }, false);
                }}
                onForkAt={(nodeId) => {
                  setAssistedOrigin(null);
                  setStrictState(createStrictEntryState());
                  setRejectionMessage(null);
                  applyTreeAction({ type: "FORK_AT", nodeId }, false);
                }}
                onPrune={(nodeId) => {
                  applyTreeAction({ type: "PRUNE", nodeId }, true);
                }}
                onMarkCandidate={(nodeId) => {
                  applyTreeAction({ type: "MARK_CANDIDATE", nodeId }, true);
                }}
                onCommitCandidate={(nodeId) => {
                  applyTreeAction({ type: "COMMIT_CANDIDATE", nodeId }, true);
                }}
              />

              <EvalPicker
                value={
                  (currentNode?.declaredEval as DeclaredEval | null) ?? null
                }
                {...(currentNode?.move && evalMoveLabel
                  ? {
                      targetLabel: maskNotation
                        ? `Ply ${currentNode.ply}: •••`
                        : `Ply ${currentNode.ply}: ${evalMoveLabel}`,
                    }
                  : { targetLabel: "Root position" })}
                disabled={!ready || isLockedSubmitted}
                onChange={(declaredEval) => {
                  applyTreeAction(
                    {
                      type: "DECLARE",
                      nodeId: treeState.currentId,
                      declaredEval,
                    },
                    true,
                  );
                }}
              />

              <Checkpoint
                runId={runId}
                mode={treeState.mode}
                nodeId={treeState.currentId}
                draftRevision={draftSync.revision}
                api={apiPort}
                disabled={!ready || isLockedSubmitted || runId === "new"}
                onEnsureSavedDraft={flushDraftSave}
              />

              <CommitBar
                committedNodeId={treeState.committedNodeId}
                committedMoveLabel={
                  committedNode?.move
                    ? maskNotation
                      ? "•••"
                      : (sanByNodeId[committedNode.nodeId] ??
                        committedNode.move)
                    : null
                }
                draftSync={draftSync}
                commitState={commitState}
                elapsedMs={elapsedMs}
                unverdictedLeafCount={unverdictedLeafCount}
                disabled={!ready || runId === "new"}
                onCommitClick={handleCommitClick}
                onConfirmReminder={handleConfirmReminder}
                onCancelReminder={handleCancelReminder}
                onRetryCommit={() => void runCommit()}
                onSaveNow={() => void flushDraftSave()}
              />
            </>
          ) : null}
        </div>
      </div>

      {shortcutSheetOpen ? (
        <div
          className="shortcut-sheet-backdrop"
          onClick={() => setShortcutSheetOpen(false)}
        >
          <div
            ref={shortcutSheetRef}
            className="shortcut-sheet"
            role="dialog"
            aria-modal="true"
            aria-label="Keyboard shortcuts"
            tabIndex={-1}
            data-testid="shortcut-sheet"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="shortcut-sheet-header">
              <h2>Keyboard shortcuts</h2>
              <button
                type="button"
                className="control-btn"
                onClick={() => setShortcutSheetOpen(false)}
                data-testid="shortcut-sheet-close"
              >
                Close
              </button>
            </div>
            <dl className="shortcut-sheet-list">
              <div className="shortcut-sheet-row">
                <dt>
                  <kbd>Alt</kbd> + <kbd>←</kbd> / <kbd>→</kbd>
                </dt>
                <dd>Cycle sibling branches</dd>
              </div>
              <div className="shortcut-sheet-row">
                <dt>
                  <kbd>Backspace</kbd>
                </dt>
                <dd>Undo leaf move or step back</dd>
              </div>
              <div className="shortcut-sheet-row">
                <dt>
                  <kbd>Z</kbd>
                </dt>
                <dd>Toggle Zen mode</dd>
              </div>
              <div className="shortcut-sheet-row">
                <dt>
                  <kbd>M</kbd>
                </dt>
                <dd>Toggle audio mute</dd>
              </div>
              <div className="shortcut-sheet-row">
                <dt>
                  <kbd>Ctrl</kbd>/<kbd>⌘</kbd> + <kbd>Enter</kbd>
                </dt>
                <dd>Commit selected candidate</dd>
              </div>
              <div className="shortcut-sheet-row">
                <dt>
                  <kbd>?</kbd>
                </dt>
                <dd>Show or hide this shortcut sheet</dd>
              </div>
            </dl>
          </div>
        </div>
      ) : null}
    </section>
  );
}
