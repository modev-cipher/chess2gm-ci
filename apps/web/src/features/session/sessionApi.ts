export {
  ApiClientError,
  acknowledgeHelp,
  cancelJob,
  closeBenchmark,
  confirmBlindCheck,
  createChallenge,
  fetchEntitlement,
  fetchJobProgress,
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
} from "../../api/client";
import { fetchTodayBundle } from "../../api/client";
import type {
  PersonalListResponse,
  ProgressionResponse,
} from "../../api/schemas";

export async function fetchPersonalListSafe(
  signal?: AbortSignal,
): Promise<PersonalListResponse | null> {
  try {
    const bundle = await fetchTodayBundle(signal);
    return bundle.personal;
  } catch {
    return null;
  }
}

export async function fetchProgressionSafe(
  signal?: AbortSignal,
): Promise<ProgressionResponse | null> {
  try {
    const bundle = await fetchTodayBundle(signal);
    return bundle.progression;
  } catch {
    return null;
  }
}
