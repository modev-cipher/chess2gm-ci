import {
  TrainingSnapshotSchema,
  getAssistancePolicy,
  parseSnapshotJson,
  type CommitSubmissionResult,
  type EvidenceDrill,
  type EvidenceMode,
  type RunStartView,
  type TrainingSnapshot,
} from "@chess2gm/contracts";
import type { ApiPort, ApiResult } from "../../platform/api";
import type {
  LocalDraftRecord,
  LocalRepository,
  LocalStorageErrorCode,
} from "../../platform/local";
import type { TreeState } from "../capture/tree.state";

export const PRE_COMMIT_REMINDER_TEXT =
  "Have you checked the opponent's best reply?";

let fallbackIdCounter = 1;

export function createClientId(prefix: string): string {
  const randomUuid =
    typeof globalThis !== "undefined" &&
    globalThis.crypto !== undefined &&
    typeof globalThis.crypto.randomUUID === "function"
      ? globalThis.crypto.randomUUID()
      : null;
  if (randomUuid) {
    return `${prefix}-${randomUuid}`;
  }
  return `${prefix}-${Date.now()}-${fallbackIdCounter++}`;
}

export interface ActiveClockState {
  readonly accumulatedMs: number;
  readonly activeStartedAtMs: number | null;
}

export function createActiveClock(
  initialMs = 0,
  nowMs: number | null = null,
): ActiveClockState {
  return {
    accumulatedMs: Math.max(0, Math.trunc(initialMs)),
    activeStartedAtMs: nowMs,
  };
}

export function pauseActiveClock(
  clock: ActiveClockState,
  nowMs: number,
): ActiveClockState {
  if (clock.activeStartedAtMs === null) {
    return clock;
  }
  const delta = Math.max(0, Math.trunc(nowMs - clock.activeStartedAtMs));
  return {
    accumulatedMs: clock.accumulatedMs + delta,
    activeStartedAtMs: null,
  };
}

export function resumeActiveClock(
  clock: ActiveClockState,
  nowMs: number,
): ActiveClockState {
  if (clock.activeStartedAtMs !== null) {
    return clock;
  }
  return {
    accumulatedMs: clock.accumulatedMs,
    activeStartedAtMs: nowMs,
  };
}

export function readActiveElapsedMs(
  clock: ActiveClockState,
  nowMs: number,
): number {
  if (clock.activeStartedAtMs === null) {
    return clock.accumulatedMs;
  }
  const delta = Math.max(0, Math.trunc(nowMs - clock.activeStartedAtMs));
  return clock.accumulatedMs + delta;
}

export type DraftSyncStatus =
  "IDLE" | "SAVING" | "SAVED" | "OFFLINE_LOCAL" | "FORKED_CONFLICT" | "ERROR";

export interface DraftSyncState {
  readonly draftId: string | null;
  readonly revision: number;
  readonly status: DraftSyncStatus;
  readonly unsent: boolean;
  readonly lastSavedAtMs: number | null;
  readonly lastError: string | null;
  readonly forkedFromDraftId: string | null;
  readonly pendingCommandKey: string | null;
  readonly pendingSnapshotJson: string | null;
  readonly localStorageError: LocalStorageErrorCode | null;
}

export function createDraftSyncState(
  init?: Partial<
    Pick<
      DraftSyncState,
      | "draftId"
      | "revision"
      | "unsent"
      | "pendingCommandKey"
      | "pendingSnapshotJson"
      | "localStorageError"
    >
  >,
): DraftSyncState {
  return {
    draftId: init?.draftId ?? null,
    revision: init?.revision ?? 0,
    status: "IDLE",
    unsent: init?.unsent ?? false,
    lastSavedAtMs: null,
    lastError: null,
    forkedFromDraftId: null,
    pendingCommandKey: init?.pendingCommandKey ?? null,
    pendingSnapshotJson: init?.pendingSnapshotJson ?? null,
    localStorageError: init?.localStorageError ?? null,
  };
}

export interface PersistDraftInput {
  readonly runId: string;
  readonly snapshotJson: string;
  readonly syncState: DraftSyncState;
  readonly api: ApiPort;
  readonly localRepo: LocalRepository;
  readonly commandKey?: string;
  readonly nowMs?: number;
}

export async function persistDraft(
  input: PersistDraftInput,
): Promise<DraftSyncState> {
  const nowMs = input.nowMs ?? Date.now();
  const reusableKey =
    input.syncState.pendingCommandKey !== null &&
    input.syncState.pendingSnapshotJson === input.snapshotJson
      ? input.syncState.pendingCommandKey
      : null;
  const commandKey =
    input.commandKey ?? reusableKey ?? createClientId("cmd-draft");

  const localRecord: LocalDraftRecord = {
    runId: input.runId,
    draftId: input.syncState.draftId,
    revision: input.syncState.revision,
    commandKey,
    snapshot: input.snapshotJson,
    unsent: true,
    updatedAtMs: nowMs,
  };
  const localWrite = await input.localRepo.putDraft(localRecord);
  const localStorageError: LocalStorageErrorCode | null = localWrite.ok
    ? null
    : localWrite.code;

  const apiRes = await input.api.saveDraft(input.runId, {
    commandKey,
    draftId: input.syncState.draftId,
    expectedRevision: input.syncState.revision,
    snapshot: input.snapshotJson,
  });

  if (!apiRes.ok) {
    const offlineOrTransient =
      apiRes.error.status === 0 ||
      apiRes.error.status === 503 ||
      apiRes.error.retryable;
    return {
      ...input.syncState,
      status:
        localStorageError !== null
          ? "ERROR"
          : offlineOrTransient
            ? "OFFLINE_LOCAL"
            : "ERROR",
      unsent: true,
      lastError: apiRes.error.code,
      pendingCommandKey: commandKey,
      pendingSnapshotJson: input.snapshotJson,
      localStorageError,
    };
  }

  const markRes = await input.localRepo.markSent(
    input.runId,
    apiRes.data.draftId,
    apiRes.data.revision,
  );
  const finalLocalError: LocalStorageErrorCode | null = markRes.ok
    ? localStorageError
    : markRes.code;

  return {
    draftId: apiRes.data.draftId,
    revision: apiRes.data.revision,
    status: apiRes.data.forked ? "FORKED_CONFLICT" : "SAVED",
    unsent: false,
    lastSavedAtMs: nowMs,
    lastError: null,
    forkedFromDraftId: apiRes.data.forked ? input.syncState.draftId : null,
    pendingCommandKey: null,
    pendingSnapshotJson: null,
    localStorageError: finalLocalError,
  };
}

export interface LoadedSessionDraft {
  readonly source: "SERVER" | "LOCAL";
  readonly snapshot: TrainingSnapshot;
  readonly syncState: DraftSyncState;
  readonly hasServerConflict: boolean;
}

function tryParseSnapshot(raw: string): TrainingSnapshot | null {
  try {
    return TrainingSnapshotSchema.parse(parseSnapshotJson(raw));
  } catch {
    return null;
  }
}

export async function loadSessionDraft(input: {
  readonly runId: string;
  readonly api: ApiPort;
  readonly localRepo: LocalRepository;
}): Promise<LoadedSessionDraft | null> {
  const [localRes, serverRes] = await Promise.all([
    input.localRepo.getDraft(input.runId),
    input.api.loadDraft(input.runId),
  ]);

  const localStorageError: LocalStorageErrorCode | null = localRes.ok
    ? null
    : localRes.code;
  const localRecord = localRes.ok ? localRes.value : null;
  const localSnapshot = localRecord
    ? tryParseSnapshot(localRecord.snapshot)
    : null;
  const serverData = serverRes.ok ? serverRes.data : null;
  const serverSnapshot = serverData
    ? tryParseSnapshot(serverData.snapshot)
    : null;

  if (localRecord && localSnapshot && localRecord.unsent) {
    return {
      source: "LOCAL",
      snapshot: localSnapshot,
      syncState: {
        draftId: localRecord.draftId,
        revision: localRecord.revision,
        status: serverRes.ok ? "IDLE" : "OFFLINE_LOCAL",
        unsent: true,
        lastSavedAtMs: localRecord.updatedAtMs,
        lastError: serverRes.ok ? null : serverRes.error.code,
        forkedFromDraftId: null,
        pendingCommandKey: localRecord.commandKey,
        pendingSnapshotJson: localRecord.snapshot,
        localStorageError,
      },
      hasServerConflict: Boolean(serverData && serverData.conflicts.length > 0),
    };
  }

  if (serverData && serverSnapshot) {
    if (
      localRecord &&
      localSnapshot &&
      localRecord.revision > serverData.revision
    ) {
      return {
        source: "LOCAL",
        snapshot: localSnapshot,
        syncState: {
          draftId: localRecord.draftId,
          revision: localRecord.revision,
          status: "SAVED",
          unsent: false,
          lastSavedAtMs: localRecord.updatedAtMs,
          lastError: null,
          forkedFromDraftId: null,
          pendingCommandKey: null,
          pendingSnapshotJson: null,
          localStorageError,
        },
        hasServerConflict: serverData.conflicts.length > 0,
      };
    }

    return {
      source: "SERVER",
      snapshot: serverSnapshot,
      syncState: {
        draftId: serverData.draftId,
        revision: serverData.revision,
        status: "SAVED",
        unsent: false,
        lastSavedAtMs: null,
        lastError: null,
        forkedFromDraftId: null,
        pendingCommandKey: null,
        pendingSnapshotJson: null,
        localStorageError,
      },
      hasServerConflict: serverData.conflicts.length > 0,
    };
  }

  if (localRecord && localSnapshot) {
    return {
      source: "LOCAL",
      snapshot: localSnapshot,
      syncState: {
        draftId: localRecord.draftId,
        revision: localRecord.revision,
        status: localRecord.unsent ? "OFFLINE_LOCAL" : "SAVED",
        unsent: localRecord.unsent,
        lastSavedAtMs: localRecord.updatedAtMs,
        lastError: null,
        forkedFromDraftId: null,
        pendingCommandKey: localRecord.unsent ? localRecord.commandKey : null,
        pendingSnapshotJson: localRecord.unsent ? localRecord.snapshot : null,
        localStorageError,
      },
      hasServerConflict: false,
    };
  }

  return null;
}

export function shouldShowPreCommitReminder(input: {
  readonly mode: EvidenceMode | string;
  readonly candidateCount: number;
  readonly reminderShownForRun: boolean;
}): boolean {
  const policy = getAssistancePolicy(input.mode);
  if (!policy.preCommitReminder) {
    return false;
  }
  if (input.reminderShownForRun) {
    return false;
  }
  return input.candidateCount === 1;
}

export type CommitStatus =
  | "IDLE"
  | "REMINDER"
  | "VALIDATING"
  | "SUBMITTING"
  | "RECEIVED"
  | "STALE_CONFLICT"
  | "RETRYABLE_ERROR"
  | "ERROR";

export interface CommitState {
  readonly status: CommitStatus;
  readonly reminderShownForRun: boolean;
  readonly pendingSubmissionId: string | null;
  readonly pendingIdempotencyKey: string | null;
  readonly pendingSnapshotJson: string | null;
  readonly expectedPreviousSubmissionId: string | null;
  readonly receivedResult: CommitSubmissionResult | null;
  readonly errorCode: string | null;
  readonly errorMessage: string | null;
}

export function createCommitState(
  expectedPreviousSubmissionId: string | null = null,
): CommitState {
  return {
    status: "IDLE",
    reminderShownForRun: false,
    pendingSubmissionId: null,
    pendingIdempotencyKey: null,
    pendingSnapshotJson: null,
    expectedPreviousSubmissionId,
    receivedResult: null,
    errorCode: null,
    errorMessage: null,
  };
}

export function initiateCommit(
  commitState: CommitState,
  input: {
    readonly mode: EvidenceMode;
    readonly candidateCount: number;
    readonly committedNodeId: string | null;
  },
): { readonly state: CommitState; readonly shouldSubmitNow: boolean } {
  if (
    input.committedNodeId === null ||
    commitState.status === "RECEIVED" ||
    commitState.status === "SUBMITTING" ||
    commitState.status === "VALIDATING"
  ) {
    return { state: commitState, shouldSubmitNow: false };
  }

  if (
    commitState.status === "RETRYABLE_ERROR" &&
    commitState.pendingIdempotencyKey !== null
  ) {
    return { state: commitState, shouldSubmitNow: true };
  }

  if (
    shouldShowPreCommitReminder({
      mode: input.mode,
      candidateCount: input.candidateCount,
      reminderShownForRun: commitState.reminderShownForRun,
    })
  ) {
    return {
      state: {
        ...commitState,
        status: "REMINDER",
        reminderShownForRun: true,
        errorCode: null,
        errorMessage: null,
      },
      shouldSubmitNow: false,
    };
  }

  return { state: commitState, shouldSubmitNow: true };
}

export function cancelCommitReminder(commitState: CommitState): CommitState {
  if (commitState.status !== "REMINDER") return commitState;
  return {
    ...commitState,
    status: "IDLE",
  };
}

export function confirmCommitReminder(commitState: CommitState): CommitState {
  if (commitState.status !== "REMINDER") return commitState;
  return {
    ...commitState,
    status: "IDLE",
    reminderShownForRun: true,
  };
}

export function invalidatePendingCommitOnEdit(
  commitState: CommitState,
): CommitState {
  if (
    commitState.status === "IDLE" &&
    commitState.pendingIdempotencyKey === null
  ) {
    return commitState;
  }
  if (commitState.status === "RECEIVED") {
    return commitState;
  }
  return {
    ...commitState,
    status: "IDLE",
    pendingSubmissionId: null,
    pendingIdempotencyKey: null,
    pendingSnapshotJson: null,
    errorCode: null,
    errorMessage: null,
  };
}

function buildSubmittedSnapshotFromTree(
  treeState: TreeState,
  elapsedMs: number,
): TrainingSnapshot {
  const root = Object.hasOwn(treeState.nodes, "root")
    ? treeState.nodes.root
    : undefined;
  const candidateIds = root ? [...root.children] : [...treeState.candidateIds];
  return TrainingSnapshotSchema.parse({
    schemaVersion: "2.0.0",
    treeId: treeState.treeId,
    runId: treeState.runId,
    positionId: treeState.positionId,
    mode: treeState.mode,
    lifecycle: "SUBMITTED",
    rootFen: treeState.rootFen,
    drill: treeState.drill,
    nodes: { ...treeState.nodes },
    candidateIds,
    committedNodeId: treeState.committedNodeId,
    question: treeState.question,
    elapsedMs: Math.max(0, Math.trunc(elapsedMs)),
    history: treeState.history,
  });
}

export interface ExecuteCommitInput {
  readonly runId: string;
  readonly treeState: TreeState;
  readonly elapsedMs: number;
  readonly commitState: CommitState;
  readonly api: ApiPort;
  readonly blindRevision?: boolean;
  readonly validateInWorker?: (snapshotJson: string) => Promise<void>;
  readonly generateId?: (prefix: string) => string;
}

export async function executeCommit(
  input: ExecuteCommitInput,
): Promise<CommitState> {
  const { commitState, treeState, runId, api } = input;
  if (commitState.status === "RECEIVED") {
    return commitState;
  }
  if (treeState.committedNodeId === null) {
    return {
      ...commitState,
      status: "ERROR",
      errorCode: "NO_CANDIDATE_COMMITTED",
      errorMessage: "Select a candidate move to commit before submitting.",
    };
  }

  const genId = input.generateId ?? createClientId;
  const submissionId = commitState.pendingSubmissionId ?? genId("sub");
  const idempotencyKey = commitState.pendingIdempotencyKey ?? genId("idem");
  const expectedPreviousSubmissionId = commitState.expectedPreviousSubmissionId;

  let snapshotJson = commitState.pendingSnapshotJson;
  if (snapshotJson === null) {
    try {
      const snapshot = buildSubmittedSnapshotFromTree(
        treeState,
        input.elapsedMs,
      );
      snapshotJson = JSON.stringify(snapshot);
    } catch {
      return {
        ...commitState,
        status: "ERROR",
        errorCode: "INVALID_SNAPSHOT",
        errorMessage: "Current tree cannot be submitted yet.",
      };
    }
  }

  if (input.validateInWorker) {
    try {
      await input.validateInWorker(snapshotJson);
    } catch {
      return {
        ...commitState,
        status: "ERROR",
        pendingSubmissionId: null,
        pendingIdempotencyKey: null,
        pendingSnapshotJson: null,
        errorCode: "WORKER_VALIDATION_FAILED",
        errorMessage: "Submission failed local chess validation.",
      };
    }
  }

  const res = await api.commitSubmission(runId, {
    submissionId,
    idempotencyKey,
    expectedPreviousSubmissionId,
    snapshot: snapshotJson,
    ...(input.blindRevision ? { blindRevision: true } : {}),
  });

  if (res.ok) {
    const isAsync = "submissionId" in res.data;
    return {
      ...commitState,
      status: "RECEIVED",
      pendingSubmissionId: null,
      pendingIdempotencyKey: null,
      pendingSnapshotJson: null,
      expectedPreviousSubmissionId: isAsync
        ? res.data.submissionId
        : commitState.expectedPreviousSubmissionId,
      receivedResult: res.data,
      errorCode: null,
      errorMessage: null,
    };
  }

  if (res.error.status === 409 && res.error.code === "STALE_SUBMISSION") {
    return {
      ...commitState,
      status: "STALE_CONFLICT",
      pendingSubmissionId: null,
      pendingIdempotencyKey: null,
      pendingSnapshotJson: null,
      errorCode: res.error.code,
      errorMessage:
        "Another device or tab committed first. Your draft has been kept.",
    };
  }

  if (
    res.error.status === 503 ||
    res.error.status === 0 ||
    res.error.retryable
  ) {
    return {
      ...commitState,
      status: "RETRYABLE_ERROR",
      pendingSubmissionId: submissionId,
      pendingIdempotencyKey: idempotencyKey,
      pendingSnapshotJson: snapshotJson,
      errorCode: res.error.code,
      errorMessage:
        "Submission could not be confirmed. Your draft has been kept—retry to send again.",
    };
  }

  return {
    ...commitState,
    status: "ERROR",
    pendingSubmissionId: null,
    pendingIdempotencyKey: null,
    pendingSnapshotJson: null,
    errorCode: res.error.code,
    errorMessage: `Submission could not be accepted (${res.error.code}). Your draft has been kept.`,
  };
}

export function isModeChangeLocked(
  nodes: Readonly<Record<string, unknown>>,
): boolean {
  return Object.keys(nodes).length > 1;
}

export async function requestLinkedModeChange(input: {
  readonly currentRunId: string;
  readonly positionId: string;
  readonly targetMode: EvidenceMode;
  readonly drill: EvidenceDrill;
  readonly api: ApiPort;
  readonly exerciseVersionId?: string | null;
  readonly purpose?:
    | "PRACTICE"
    | "LESSON_ATTEMPT"
    | "REVIEW"
    | "MASTERY_CHECK"
    | "BENCHMARK"
    | "CALIBRATION";
  readonly commandKey?: string;
}): Promise<ApiResult<RunStartView>> {
  return input.api.startRun({
    commandKey: input.commandKey ?? createClientId("cmd-mode-run"),
    positionId: input.positionId,
    exerciseVersionId: input.exerciseVersionId ?? null,
    mode: input.targetMode,
    drill: input.drill,
    linkedRunId: input.currentRunId,
    purpose: input.purpose ?? "PRACTICE",
  });
}
