import {
  ActiveImportResponseSchema,
  ArchiveListViewSchema,
  CheckpointResponseSchema,
  HomeViewSchema,
  ImmediateReviewViewSchema,
  LearnerReviewViewSchema,
  PlayoutResponseSchema,
  ProgressSummaryResponseSchema as ContractProgressSummaryResponseSchema,
  ReceiptViewSchema,
  RunStartViewSchema as ContractRunStartViewSchema,
  type ActiveImportResponse,
  type ArchiveListView,
  type CheckpointResponse,
  type HomeView,
  type ImmediateReviewView,
  type LearnerReviewView,
  type PinpointView,
  PinpointViewSchema,
  type PlayoutResponse,
  type ProgressSummaryResponse as ContractProgressSummaryResponse,
  type ReceiptView,
  type RunStartView,
  type SparringView,
  SparringViewSchema,
} from "@chess2gm/contracts";
import { z } from "zod";
import {
  ApiErrorEnvelopeSchema,
  AuthStartResponseSchema,
  BaselinesResponseSchema,
  BenchmarkCloseResponseSchema,
  BenchmarkNextResponseSchema,
  BenchmarkResultsResponseSchema,
  BenchmarkStartResponseSchema,
  BenchmarkStatusSchema,
  BillingPlansResponseSchema,
  BlindCheckConfirmResponseSchema,
  ChallengeAttemptResponseSchema,
  CheckoutResponseSchema,
  ClaimOutcomeSchema,
  CompleteSignInResponseSchema,
  DraftLoadResponseSchema,
  DraftSaveResponseSchema,
  EntitlementViewSchema,
  ErasureStartResponseSchema,
  ExportJobViewSchema,
  GameAnalyzeResponseSchema,
  GameMeasuresResponseSchema,
  GamesListResponseSchema,
  GiveUpResponseSchema,
  GoalCreateResponseSchema,
  GoalDeleteResponseSchema,
  GoalsListResponseSchema,
  GuestCreateResponseSchema,
  HandoffAckSchema,
  HandoffCommitSchema,
  HandoffPrepareSchema,
  HelpAckResponseSchema,
  ImportCancelResponseSchema,
  ImportProgressResponseSchema,
  ImportStartResponseSchema,
  JobCancelResponseSchema,
  JobProgressResponseSchema,
  KeepPositionResponseSchema,
  KeptListResponseSchema,
  KeptRemoveResponseSchema,
  LessonsListResponseSchema,
  LessonViewSchema,
  OpenRunsListResponseSchema,
  PersonalListResponseSchema,
  PlanResponseSchema,
  PlayOutAttemptViewSchema,
  PortalResponseSchema,
  PracticeLevelResponseSchema,
  PracticeQueueResponseSchema,
  ProgressSummaryResponseSchema,
  ProgressionResponseSchema,
  RepertoireImportResponseSchema,
  RepertoireListResponseSchema,
  RepertoireMoveSchema,
  RepertoireProposalsResponseSchema,
  RevokeAllResponseSchema,
  RunStartViewSchema,
  SessionResponseSchema,
  SignOutResponseSchema,
  SubmissionAcceptedSchema,
  SubmissionRecoverResponseSchema,
  WeeklyTargetResponseSchema,
  type ApiAssistanceMode,
  type BaselinesResponse,
  type BenchmarkCloseResponse,
  type BenchmarkNextResponse,
  type BenchmarkResultView,
  type BenchmarkStartResponse,
  type BenchmarkStatus,
  type BillingPlan,
  type ChallengeAttemptResponse,
  type CheckoutResponse,
  type ClaimOutcome,
  type ConsistencySummary,
  type DraftLoadResponse,
  type DraftSaveResponse,
  type EntitlementView,
  type ExportJobView,
  type GameAnalyzeResponse,
  type GameMeasuresResponse,
  type GamesListResponse,
  type GoalView,
  type ImportProgressResponse,
  type JobProgressResponse,
  type KeptListResponse,
  type LessonsListResponse,
  type LessonView,
  type OpenRunsListResponse,
  type PersonalListResponse,
  type PlanResponse,
  type PlayOutAttemptView,
  type PracticeLevel,
  type PracticeLevelResponse,
  type PracticeQueueResponse,
  type ProgressSummaryResponse,
  type ProgressionResponse,
  type RepertoireImportResponse,
  type RepertoireMove,
  type RepertoireProposal,
  type SessionState,
  type SubmissionAccepted,
} from "./schemas";

export class ApiClientError extends Error {
  readonly status: number;
  readonly code: string;
  readonly retryable: boolean;

  constructor(
    status: number,
    code: string,
    retryable: boolean,
    message: string,
  ) {
    super(message);
    this.status = status;
    this.code = code;
    this.retryable = retryable;
  }
}

function apiBase(): string {
  return import.meta.env.VITE_API_BASE_URL ?? "/api";
}

export function makeCommandKey(prefix: string): string {
  if (
    typeof crypto !== "undefined" &&
    typeof crypto.randomUUID === "function"
  ) {
    return `${prefix}-${crypto.randomUUID()}`;
  }
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

async function parseErrorEnvelope(
  response: Response,
): Promise<{ code: string; retryable: boolean }> {
  try {
    const raw: unknown = await response.json();
    const parsed = ApiErrorEnvelopeSchema.safeParse(raw);
    if (parsed.success) return parsed.data.error;
  } catch {
    // Non-JSON error body.
  }
  return {
    code: `HTTP_${response.status}`,
    retryable: response.status >= 500,
  };
}

function isAbortError(err: unknown, signal?: AbortSignal | null): boolean {
  if (signal?.aborted) return true;
  return (
    (err instanceof DOMException && err.name === "AbortError") ||
    (err instanceof Error && err.name === "AbortError")
  );
}

export async function apiFetchVoid(
  path: string,
  init?: RequestInit,
): Promise<void> {
  const headers = new Headers(init?.headers);
  if (init?.body && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  let response: Response;
  try {
    response = await fetch(`${apiBase()}${path}`, {
      credentials: "include",
      ...init,
      headers,
    });
  } catch (err) {
    if (isAbortError(err, init?.signal)) throw err;
    throw new ApiClientError(
      0,
      "NETWORK_UNAVAILABLE",
      true,
      "Could not reach the chess2gm server.",
    );
  }
  if (!response.ok) {
    const err = await parseErrorEnvelope(response);
    throw new ApiClientError(
      response.status,
      err.code,
      err.retryable,
      describeApiError(response.status, err.code),
    );
  }
}

export async function apiFetchJson<T>(
  path: string,
  schema: z.ZodType<T>,
  init?: RequestInit,
): Promise<T> {
  const headers = new Headers(init?.headers);
  if (init?.body && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  let response: Response;
  try {
    response = await fetch(`${apiBase()}${path}`, {
      credentials: "include",
      ...init,
      headers,
    });
  } catch (err) {
    if (isAbortError(err, init?.signal)) throw err;
    throw new ApiClientError(
      0,
      "NETWORK_UNAVAILABLE",
      true,
      "Could not reach the chess2gm server.",
    );
  }
  if (!response.ok) {
    const err = await parseErrorEnvelope(response);
    throw new ApiClientError(
      response.status,
      err.code,
      err.retryable,
      describeApiError(response.status, err.code),
    );
  }
  let raw: unknown;
  try {
    raw = await response.json();
  } catch {
    throw new ApiClientError(
      response.status,
      "INVALID_RESPONSE",
      true,
      "The server returned an unreadable response.",
    );
  }
  const parsed = schema.safeParse(raw);
  if (!parsed.success) {
    throw new ApiClientError(
      response.status,
      "SCHEMA_MISMATCH",
      false,
      "The server response did not match the expected contract.",
    );
  }
  return parsed.data;
}

export function describeApiError(status: number, code: string): string {
  if (status === 401 || code === "UNAUTHORIZED") {
    return "You are signed out.";
  }
  if (status === 402 || code === "PAYMENT_REQUIRED") {
    return "You have reached today's free limit or this feature requires Pro.";
  }
  if (code === "STALE_SUBMISSION" || code === "DRAFT_CONFLICT") {
    return "Your analysis state updated elsewhere. Reloading the latest state.";
  }
  if (code === "BLIND_CHECK_PENDING") {
    return "Confirm or revise your analysis before viewing feedback.";
  }
  if (code === "RUN_ALREADY_RESOLVED") {
    return "This position is already resolved.";
  }
  if (code === "INVALID_FAULT_IDS") {
    return "Sparring could not start from this pinpoint payload alone.";
  }
  if (code === "IDEMPOTENCY_CONFLICT") {
    return "This request conflicted with a previous start. Try again.";
  }
  if (code === "NO_CURATED_CONTENT") {
    return "No new positions right now. Import games to train on your own moments.";
  }
  if (code === "GUEST_DECISION_PENDING") {
    return "You have guest practice on this device waiting to be attached or set aside.";
  }
  if (code === "IDENTITY_UNAVAILABLE") {
    return "Sign-in is not configured on this server yet.";
  }
  if (code === "EVALUATOR_UNAVAILABLE") {
    return "Checking is unavailable right now. Your analysis is saved; try again shortly.";
  }
  if (code === "DATABASE_UNAVAILABLE" || code === "DATABASE_ERROR") {
    return "The database is unavailable right now.";
  }
  if (code === "RATE_LIMITED") {
    return "Too many requests. Please wait a moment and try again.";
  }
  if (code === "IMPORT_USERNAME_INVALID") {
    return "Usernames must be 2–30 characters using letters, numbers, hyphens or underscores.";
  }
  if (code === "IMPORT_ALREADY_ACTIVE") {
    return "A game import is already running.";
  }
  if (code === "ACCOUNT_REQUIRED") {
    return "Create or sign in to an account before subscribing.";
  }
  if (code === "PRO_REQUIRED") {
    return "This feature requires Pro.";
  }
  if (code === "BILLING_UNAVAILABLE" || code === "BILLING_ERROR") {
    return "Billing is unavailable right now.";
  }
  if (code === "BILLING_CUSTOMER_NOT_FOUND") {
    return "No active billing profile was found for this account yet.";
  }
  if (code === "CONFIRMATION_REQUIRED") {
    return "Type the exact confirmation phrase to erase this data.";
  }
  if (code === "EXPORT_EXPIRED") {
    return "This export archive has expired. Create a new export to download it.";
  }
  if (code === "BENCHMARK_RETEST_TOO_SOON") {
    return "It is too soon for a benchmark retest.";
  }
  if (code === "BENCHMARK_NO_UNSEEN_FORMS") {
    return "No unseen benchmark forms are available right now.";
  }
  if (code === "BENCHMARK_OPEN_SESSION_EXISTS") {
    return "An unseen benchmark session is already in progress.";
  }
  if (code === "INVALID_OR_EXPIRED_CHALLENGE") {
    return "That sign-in link or code is invalid or expired.";
  }
  if (code === "ORIGIN_FORBIDDEN") {
    return "The server doesn’t accept requests from this web address. Open chess2gm at its usual address and try again.";
  }
  if (code === "DEMO_ONLY") {
    return "This isn’t part of the demo data.";
  }
  if (status >= 500) {
    return "The chess2gm server is temporarily unavailable.";
  }
  return "Something went wrong. Try again in a moment.";
}

export async function fetchSession(
  signal?: AbortSignal,
): Promise<SessionState> {
  try {
    return await apiFetchJson("/session", SessionResponseSchema, {
      ...(signal ? { signal } : {}),
    });
  } catch (err) {
    if (err instanceof ApiClientError && err.status === 401) {
      return { kind: "SIGNED_OUT" };
    }
    throw err;
  }
}

export async function createGuest(): Promise<{ principalId: string }> {
  return apiFetchJson("/guests", GuestCreateResponseSchema, {
    method: "POST",
    body: JSON.stringify({ transport: "cookie" }),
  });
}

export async function startGoogleSignIn(redirectPath: string): Promise<{
  accepted: boolean;
  state: string;
  authorizationUrl?: string | undefined;
}> {
  return apiFetchJson("/auth/google/start", AuthStartResponseSchema, {
    method: "POST",
    body: JSON.stringify({ transport: "cookie", redirectPath }),
  });
}

export async function startMagicLinkSignIn(
  email: string,
  redirectPath: string,
): Promise<{
  accepted: boolean;
  state: string;
}> {
  return apiFetchJson("/auth/magic-link/start", AuthStartResponseSchema, {
    method: "POST",
    body: JSON.stringify({
      transport: "cookie",
      email: email.trim(),
      redirectPath,
    }),
  });
}

export async function startTestSignIn(
  subject: string,
  email?: string,
): Promise<{
  accepted: boolean;
  state: string;
}> {
  return apiFetchJson("/auth/test/start", AuthStartResponseSchema, {
    method: "POST",
    body: JSON.stringify(
      email
        ? { transport: "cookie", subject: subject.trim(), email: email.trim() }
        : { transport: "cookie", subject: subject.trim() },
    ),
  });
}

export async function completeSignIn(
  provider: string,
  params: {
    state: string;
    code?: string | undefined;
    token?: string | undefined;
  },
): Promise<{
  kind: "ACCOUNT";
  accountId: string;
  principalId: string | null;
  expiresAt: string;
  guestDecisionPending: boolean;
}> {
  return apiFetchJson(
    `/auth/${encodeURIComponent(provider)}/complete`,
    CompleteSignInResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({
        transport: "cookie",
        state: params.state,
        ...(params.code ? { code: params.code } : {}),
        ...(params.token ? { token: params.token } : {}),
      }),
    },
  );
}

export async function signOut(proof?: string): Promise<{
  signedOut: boolean;
  restoredPrincipalId?: string | undefined;
}> {
  return apiFetchJson("/session/sign-out", SignOutResponseSchema, {
    method: "POST",
    ...(proof ? { body: JSON.stringify({ proof }) } : {}),
  });
}

export async function prepareSignOutRestore() {
  return apiFetchJson("/session/sign-out/prepare", HandoffPrepareSchema, {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export async function ackSignOutRestore() {
  return apiFetchJson("/session/sign-out/ack", HandoffAckSchema, {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export async function revokeAllSessions(): Promise<{
  revokedSessions: number;
}> {
  return apiFetchJson("/account/revoke-all", RevokeAllResponseSchema, {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export async function claimGuestHistory(): Promise<ClaimOutcome> {
  return apiFetchJson("/account/claim", ClaimOutcomeSchema, {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export async function prepareGuestSetAside() {
  return apiFetchJson(
    "/account/guest/set-aside/prepare",
    HandoffPrepareSchema,
    {
      method: "POST",
      body: JSON.stringify({}),
    },
  );
}

export async function commitGuestSetAside(proof?: string) {
  return apiFetchJson("/account/guest/set-aside", HandoffCommitSchema, {
    method: "POST",
    body: JSON.stringify(proof ? { proof } : {}),
  });
}

export async function ackGuestSetAside() {
  return apiFetchJson("/account/guest/set-aside/ack", HandoffAckSchema, {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export async function createAccountExport(): Promise<ExportJobView> {
  return apiFetchJson("/account/export", ExportJobViewSchema, {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export async function fetchAccountExport(
  exportId: string,
  signal?: AbortSignal,
): Promise<ExportJobView> {
  return apiFetchJson(
    `/account/export/${encodeURIComponent(exportId)}`,
    ExportJobViewSchema,
    signal ? { signal } : undefined,
  );
}

export async function eraseAccount(confirmation: string) {
  return apiFetchJson("/account/erase", ErasureStartResponseSchema, {
    method: "POST",
    body: JSON.stringify({ confirmation }),
  });
}

export async function eraseGuestData(confirmation: string) {
  return apiFetchJson("/account/guest/erase", ErasureStartResponseSchema, {
    method: "POST",
    body: JSON.stringify({ confirmation }),
  });
}

export async function fetchBillingPlans(
  signal?: AbortSignal,
): Promise<BillingPlan[]> {
  const res = await apiFetchJson("/billing/plans", BillingPlansResponseSchema, {
    ...(signal ? { signal } : {}),
  });
  return res.plans;
}

export async function createCheckout(params: {
  planKey: string;
  idempotencyKey: string;
  successUrl?: string | undefined;
}): Promise<CheckoutResponse> {
  return apiFetchJson("/billing/checkout", CheckoutResponseSchema, {
    method: "POST",
    body: JSON.stringify({
      planKey: params.planKey,
      idempotencyKey: params.idempotencyKey,
      ...(params.successUrl ? { successUrl: params.successUrl } : {}),
    }),
  });
}

export async function createBillingPortal(): Promise<{ portalUrl: string }> {
  return apiFetchJson("/billing/portal", PortalResponseSchema, {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export async function startGameImport(
  platform: "LICHESS" | "CHESS_COM",
  username: string,
  commandKey: string = makeCommandKey("import"),
  maxGames?: number,
): Promise<{ importId: string; state: string }> {
  return apiFetchJson("/imports", ImportStartResponseSchema, {
    method: "POST",
    body: JSON.stringify({
      commandKey,
      platform,
      username: username.trim(),
      ...(maxGames !== undefined ? { maxGames } : {}),
    }),
  });
}

export async function fetchImportProgress(
  importId: string,
  signal?: AbortSignal,
): Promise<ImportProgressResponse> {
  return apiFetchJson(
    `/imports/${encodeURIComponent(importId)}`,
    ImportProgressResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function cancelImport(
  importId: string,
): Promise<{ state: string }> {
  return apiFetchJson(
    `/imports/${encodeURIComponent(importId)}/cancel`,
    ImportCancelResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({}),
    },
  );
}

export async function fetchGamesPage(
  limit: number,
  offset: number,
  signal?: AbortSignal,
): Promise<GamesListResponse> {
  return apiFetchJson(
    `/games?limit=${limit}&offset=${offset}`,
    GamesListResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function analyzeGames(
  sourceGameIds: string[],
): Promise<GameAnalyzeResponse> {
  return apiFetchJson("/games/analyze", GameAnalyzeResponseSchema, {
    method: "POST",
    body: JSON.stringify({ sourceGameIds }),
  });
}

export async function fetchGameMeasures(
  gameId: string,
  signal?: AbortSignal,
): Promise<GameMeasuresResponse> {
  return apiFetchJson(
    `/games/${encodeURIComponent(gameId)}/measures`,
    GameMeasuresResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchGameBaselines(
  signal?: AbortSignal,
): Promise<BaselinesResponse> {
  return apiFetchJson(
    "/games/baselines",
    BaselinesResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchPersonalPositions(
  signal?: AbortSignal,
): Promise<PersonalListResponse> {
  return apiFetchJson(
    "/personal",
    PersonalListResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchGoals(signal?: AbortSignal): Promise<{
  goals: GoalView[];
  consistency: ConsistencySummary;
}> {
  return apiFetchJson(
    "/goals",
    GoalsListResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function createGoal(params: {
  kind: string;
  detail: Record<string, unknown>;
  weightingEnabled: boolean;
}): Promise<{ goalId: string }> {
  return apiFetchJson("/goals", GoalCreateResponseSchema, {
    method: "POST",
    body: JSON.stringify(params),
  });
}

export async function deleteGoal(goalId: string): Promise<{ ended: boolean }> {
  return apiFetchJson(
    `/goals/${encodeURIComponent(goalId)}`,
    GoalDeleteResponseSchema,
    {
      method: "DELETE",
    },
  );
}

export async function updateWeeklyTarget(params: {
  targetDays: number;
  timezone: string;
  enabled: boolean;
}): Promise<{ consistency: ConsistencySummary }> {
  return apiFetchJson("/goals/weekly-target", WeeklyTargetResponseSchema, {
    method: "PUT",
    body: JSON.stringify(params),
  });
}

export async function removeKeptPosition(
  itemId: string,
): Promise<{ removed: boolean; itemId: string }> {
  return apiFetchJson(
    `/kept/${encodeURIComponent(itemId)}`,
    KeptRemoveResponseSchema,
    { method: "DELETE" },
  );
}

export async function fetchBenchmarkStatus(
  signal?: AbortSignal,
): Promise<BenchmarkStatus> {
  return apiFetchJson(
    "/benchmarks/status",
    BenchmarkStatusSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchBenchmarkResults(
  signal?: AbortSignal,
): Promise<BenchmarkResultView[]> {
  const res = await apiFetchJson(
    "/benchmarks/results",
    BenchmarkResultsResponseSchema,
    signal ? { signal } : undefined,
  );
  return res.results;
}

export async function startBenchmark(params: {
  commandKey: string;
  mode: ApiAssistanceMode;
  deviceClass?: string | undefined;
  timeLimits?: string | null | undefined;
}): Promise<BenchmarkStartResponse> {
  return apiFetchJson("/benchmarks", BenchmarkStartResponseSchema, {
    method: "POST",
    body: JSON.stringify({
      commandKey: params.commandKey,
      mode: params.mode,
      ...(params.deviceClass ? { deviceClass: params.deviceClass } : {}),
      ...(params.timeLimits !== undefined
        ? { timeLimits: params.timeLimits }
        : {}),
    }),
  });
}

export async function nextBenchmarkItem(
  blockId: string,
  commandKey: string,
): Promise<BenchmarkNextResponse> {
  return apiFetchJson(
    `/benchmarks/${encodeURIComponent(blockId)}/next`,
    BenchmarkNextResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({ commandKey }),
    },
  );
}

export async function closeBenchmark(
  blockId: string,
  params: { commandKey: string; abandoned?: boolean | undefined },
): Promise<BenchmarkCloseResponse> {
  return apiFetchJson(
    `/benchmarks/${encodeURIComponent(blockId)}/close`,
    BenchmarkCloseResponseSchema,
    {
      method: "POST",
      body: JSON.stringify(params),
    },
  );
}

export async function fetchRepertoireMoves(
  side?: "w" | "b",
  signal?: AbortSignal,
): Promise<RepertoireMove[]> {
  const query = side ? `?side=${side}` : "";
  const res = await apiFetchJson(
    `/repertoire${query}`,
    RepertoireListResponseSchema,
    signal ? { signal } : undefined,
  );
  return res.moves;
}

export async function putRepertoireMove(params: {
  side: "w" | "b";
  rootFen: string;
  moveUci: string;
}): Promise<RepertoireMove> {
  return apiFetchJson("/repertoire/moves", RepertoireMoveSchema, {
    method: "PUT",
    body: JSON.stringify(params),
  });
}

export async function deleteRepertoireMove(moveId: string): Promise<void> {
  await apiFetchVoid(`/repertoire/moves/${encodeURIComponent(moveId)}`, {
    method: "DELETE",
  });
}

export async function importRepertoirePgn(params: {
  commandKey: string;
  side: "w" | "b";
  pgn: string;
}): Promise<RepertoireImportResponse> {
  return apiFetchJson("/repertoire/import", RepertoireImportResponseSchema, {
    method: "POST",
    body: JSON.stringify(params),
  });
}

export async function fetchRepertoireProposals(
  side?: "w" | "b",
  signal?: AbortSignal,
): Promise<{ proposals: RepertoireProposal[]; exposuresRecorded: number }> {
  const query = side ? `?side=${side}` : "";
  return apiFetchJson(
    `/repertoire/proposals${query}`,
    RepertoireProposalsResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function startRepertoireRecall(params: {
  commandKey: string;
  mode: ApiAssistanceMode;
  side?: "w" | "b" | undefined;
  positionKey?: string | undefined;
}): Promise<RunStartView> {
  return apiFetchJson("/repertoire/recall", ContractRunStartViewSchema, {
    method: "POST",
    body: JSON.stringify({
      commandKey: params.commandKey,
      mode: params.mode,
      ...(params.side ? { side: params.side } : {}),
      ...(params.positionKey ? { positionKey: params.positionKey } : {}),
    }),
  });
}

export async function fetchProgression(
  signal?: AbortSignal,
): Promise<ProgressionResponse> {
  return apiFetchJson(
    "/progression",
    ProgressionResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchProgressBundle(signal?: AbortSignal): Promise<{
  summary: ProgressSummaryResponse;
  progression: ProgressionResponse;
}> {
  const init = signal ? { signal } : undefined;
  const [summary, progression] = await Promise.all([
    apiFetchJson("/progress/summary", ProgressSummaryResponseSchema, init),
    apiFetchJson("/progression", ProgressionResponseSchema, init),
  ]);
  return { summary, progression };
}

export async function fetchTodayBundle(signal?: AbortSignal): Promise<{
  progression: ProgressionResponse;
  games: GamesListResponse;
  personal: PersonalListResponse;
}> {
  const init = signal ? { signal } : undefined;
  const [progression, games, personal] = await Promise.all([
    apiFetchJson("/progression", ProgressionResponseSchema, init),
    apiFetchJson("/games?limit=50", GamesListResponseSchema, init),
    apiFetchJson("/personal", PersonalListResponseSchema, init),
  ]);
  return { progression, games, personal };
}

export async function fetchEntitlement(
  signal?: AbortSignal,
): Promise<EntitlementView> {
  return apiFetchJson(
    "/billing/entitlement",
    EntitlementViewSchema,
    signal ? { signal } : undefined,
  );
}

export async function createPlan(
  minutes: number,
  commandKey: string,
): Promise<PlanResponse> {
  return apiFetchJson("/plans", PlanResponseSchema, {
    method: "POST",
    body: JSON.stringify({ commandKey, minutes }),
  });
}

export async function startPlanSlotRun(
  planId: string,
  ordinal: number,
  params: {
    commandKey: string;
    mode: ApiAssistanceMode;
  },
): Promise<RunStartView> {
  return apiFetchJson(
    `/plans/${encodeURIComponent(planId)}/slots/${ordinal}/runs`,
    ContractRunStartViewSchema,
    {
      method: "POST",
      body: JSON.stringify({
        commandKey: params.commandKey,
        mode: params.mode,
      }),
    },
  );
}

export async function fetchPracticeQueue(
  modeOrSignal?: ApiAssistanceMode | AbortSignal,
  maybeSignal?: AbortSignal,
): Promise<PracticeQueueResponse> {
  const mode = typeof modeOrSignal === "string" ? modeOrSignal : undefined;
  const signal = typeof modeOrSignal === "string" ? maybeSignal : modeOrSignal;
  const query = mode ? `?mode=${encodeURIComponent(mode)}` : "";
  return apiFetchJson(
    `/practice/queue${query}`,
    PracticeQueueResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchPracticeLevel(
  signal?: AbortSignal,
): Promise<PracticeLevelResponse> {
  return apiFetchJson(
    "/practice/level",
    PracticeLevelResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function savePracticeLevel(params: {
  commandKey: string;
  level: PracticeLevel;
}): Promise<PracticeLevelResponse> {
  return apiFetchJson("/practice/level", PracticeLevelResponseSchema, {
    method: "PUT",
    body: JSON.stringify(params),
  });
}

export async function startNextPractice(params: {
  commandKey: string;
  mode: ApiAssistanceMode;
}): Promise<RunStartView> {
  return apiFetchJson("/practice/next", ContractRunStartViewSchema, {
    method: "POST",
    body: JSON.stringify({
      commandKey: params.commandKey,
      mode: params.mode,
    }),
  });
}

export async function fetchOpenRuns(
  signal?: AbortSignal,
): Promise<OpenRunsListResponse> {
  return apiFetchJson(
    "/runs",
    OpenRunsListResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchRunStart(
  runId: string,
  signal?: AbortSignal,
): Promise<RunStartView> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}`,
    ContractRunStartViewSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchLessons(
  signal?: AbortSignal,
): Promise<LessonsListResponse> {
  return apiFetchJson(
    "/lessons",
    LessonsListResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchKept(
  signal?: AbortSignal,
): Promise<KeptListResponse> {
  return apiFetchJson(
    "/kept",
    KeptListResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function keepRunPosition(
  runId: string,
  commandKey: string,
): Promise<{ kept: boolean; itemId: string; runId: string }> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/keep`,
    KeepPositionResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({ commandKey }),
    },
  );
}

export async function fetchLessonByTheme(
  theme: string,
  durationMs?: number,
  signal?: AbortSignal,
): Promise<LessonView> {
  const query = durationMs ? `?durationMs=${durationMs}` : "";
  return apiFetchJson(
    `/lessons/${encodeURIComponent(theme)}${query}`,
    LessonViewSchema,
    signal ? { signal } : undefined,
  );
}

export async function startLessonItemRun(
  lessonVersionId: string,
  ordinal: number,
  mode: ApiAssistanceMode,
  commandKey: string,
  linkedRunId: string | null = null,
): Promise<RunStartView> {
  const body =
    linkedRunId !== null
      ? { commandKey, mode, linkedRunId }
      : { commandKey, mode };
  return apiFetchJson(
    `/lessons/${encodeURIComponent(lessonVersionId)}/items/${ordinal}/run`,
    ContractRunStartViewSchema,
    {
      method: "POST",
      body: JSON.stringify(body),
    },
  );
}

export async function startRun(params: {
  commandKey: string;
  positionId: string;
  exerciseVersionId: string | null;
  mode: ApiAssistanceMode;
  drill: string;
  linkedRunId: string | null;
  purpose?: "PRACTICE" | "REVIEW";
}): Promise<RunStartView> {
  const payload =
    params.purpose !== undefined
      ? {
          commandKey: params.commandKey,
          positionId: params.positionId,
          exerciseVersionId: params.exerciseVersionId,
          mode: params.mode,
          drill: params.drill,
          linkedRunId: params.linkedRunId,
          purpose: params.purpose,
        }
      : {
          commandKey: params.commandKey,
          positionId: params.positionId,
          exerciseVersionId: params.exerciseVersionId,
          mode: params.mode,
          drill: params.drill,
          linkedRunId: params.linkedRunId,
        };
  return apiFetchJson("/runs", ContractRunStartViewSchema, {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export async function loadDraft(
  runId: string,
  signal?: AbortSignal,
): Promise<DraftLoadResponse | null> {
  try {
    return await apiFetchJson(
      `/runs/${encodeURIComponent(runId)}/draft`,
      DraftLoadResponseSchema,
      signal ? { signal } : undefined,
    );
  } catch (err) {
    if (err instanceof ApiClientError && err.status === 404) {
      return null;
    }
    throw err;
  }
}

export async function saveDraft(
  runId: string,
  params: {
    commandKey: string;
    draftId: string | null;
    expectedRevision: number;
    snapshot: string;
  },
): Promise<DraftSaveResponse> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/draft`,
    DraftSaveResponseSchema,
    {
      method: "PUT",
      body: JSON.stringify({
        commandKey: params.commandKey,
        draftId: params.draftId,
        expectedRevision: params.expectedRevision,
        snapshot: params.snapshot,
      }),
    },
  );
}

export type SubmitRunResult =
  | { kind: "accepted"; data: SubmissionAccepted }
  | { kind: "immediate"; data: ImmediateReviewView };

const SubmitUnionSchema = z.union([
  ImmediateReviewViewSchema,
  SubmissionAcceptedSchema,
]);

export async function submitRun(
  runId: string,
  params: {
    submissionId: string;
    idempotencyKey: string;
    expectedPreviousSubmissionId: string | null;
    snapshot: string;
    blindRevision?: boolean;
  },
): Promise<SubmitRunResult> {
  const payload = params.blindRevision
    ? {
        submissionId: params.submissionId,
        idempotencyKey: params.idempotencyKey,
        expectedPreviousSubmissionId: params.expectedPreviousSubmissionId,
        snapshot: params.snapshot,
        blindRevision: true,
      }
    : {
        submissionId: params.submissionId,
        idempotencyKey: params.idempotencyKey,
        expectedPreviousSubmissionId: params.expectedPreviousSubmissionId,
        snapshot: params.snapshot,
      };
  const parsed = await apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/submissions`,
    SubmitUnionSchema,
    {
      method: "POST",
      body: JSON.stringify(payload),
    },
  );
  if ("stage" in parsed) {
    return { kind: "immediate", data: parsed };
  }
  return { kind: "accepted", data: parsed };
}

export async function fetchJobProgress(
  jobId: string,
  signal?: AbortSignal,
): Promise<JobProgressResponse> {
  return apiFetchJson(
    `/jobs/${encodeURIComponent(jobId)}`,
    JobProgressResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function cancelJob(jobId: string): Promise<{ state: string }> {
  return apiFetchJson(
    `/jobs/${encodeURIComponent(jobId)}/cancel`,
    JobCancelResponseSchema,
    { method: "POST" },
  );
}

export async function recoverSubmission(
  submissionId: string,
  commandKey: string,
): Promise<{ submissionId: string; jobId: string | null; state: string }> {
  return apiFetchJson(
    `/submissions/${encodeURIComponent(submissionId)}/recover`,
    SubmissionRecoverResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({ commandKey }),
    },
  );
}

export async function fetchReview(
  runId: string,
  signal?: AbortSignal,
): Promise<LearnerReviewView> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/review`,
    LearnerReviewViewSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchReceipt(
  runId: string,
  signal?: AbortSignal,
): Promise<ReceiptView> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/receipt`,
    ReceiptViewSchema,
    signal ? { signal } : undefined,
  );
}

export async function confirmBlindCheck(
  runId: string,
  commandKey: string,
): Promise<{ runId: string; confirmed: boolean }> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/blind-check`,
    BlindCheckConfirmResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({ commandKey, action: "CONFIRM" }),
    },
  );
}

export async function giveUpRun(
  runId: string,
  commandKey: string,
): Promise<{ runId: string; outcome: "GIVEN_UP"; eventId: string }> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/give-up`,
    GiveUpResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({ commandKey }),
    },
  );
}

export async function requestHelp(
  runId: string,
  params: {
    commandKey: string;
    expectedSubmissionId: string;
    tier: "PINPOINT" | "GEOMETRIC_HINT";
  },
): Promise<PinpointView> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/help`,
    PinpointViewSchema,
    {
      method: "POST",
      body: JSON.stringify({
        commandKey: params.commandKey,
        expectedSubmissionId: params.expectedSubmissionId,
        tier: params.tier,
      }),
    },
  );
}

export async function acknowledgeHelp(
  eventId: string,
): Promise<{ eventId: string; acknowledgedAtMs: number }> {
  return apiFetchJson(
    `/help/${encodeURIComponent(eventId)}/ack`,
    HelpAckResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({}),
    },
  );
}

export async function createChallenge(
  runId: string,
  params: {
    commandKey: string;
    helpEventId: string;
    faultIds: string[];
  },
): Promise<SparringView> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/challenges`,
    SparringViewSchema,
    {
      method: "POST",
      body: JSON.stringify({
        commandKey: params.commandKey,
        helpEventId: params.helpEventId,
        faultIds: params.faultIds,
      }),
    },
  );
}

export async function submitChallengeAttempt(
  challengeId: string,
  params: { commandKey: string; moves: string[] },
): Promise<ChallengeAttemptResponse> {
  return apiFetchJson(
    `/challenges/${encodeURIComponent(challengeId)}/attempts`,
    ChallengeAttemptResponseSchema,
    {
      method: "POST",
      body: JSON.stringify({
        commandKey: params.commandKey,
        moves: params.moves,
      }),
    },
  );
}

export async function startPlayout(
  runId: string,
  params: { commandKey: string; targetBand?: "WIN" | "HOLD" },
): Promise<PlayOutAttemptView> {
  const body = params.targetBand
    ? { commandKey: params.commandKey, targetBand: params.targetBand }
    : { commandKey: params.commandKey };
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/playout`,
    PlayOutAttemptViewSchema,
    {
      method: "POST",
      body: JSON.stringify(body),
    },
  );
}

export async function submitPlayoutMove(
  attemptId: string,
  params: { commandKey: string; move: string },
): Promise<PlayOutAttemptView> {
  return apiFetchJson(
    `/playouts/${encodeURIComponent(attemptId)}/moves`,
    PlayOutAttemptViewSchema,
    {
      method: "POST",
      body: JSON.stringify({
        commandKey: params.commandKey,
        move: params.move,
      }),
    },
  );
}

export async function leavePlayout(
  attemptId: string,
  commandKey: string,
): Promise<PlayOutAttemptView> {
  return apiFetchJson(
    `/playouts/${encodeURIComponent(attemptId)}/leave`,
    PlayOutAttemptViewSchema,
    {
      method: "POST",
      body: JSON.stringify({ commandKey }),
    },
  );
}

export async function retryPlayout(
  runId: string,
  commandKey: string,
): Promise<PlayOutAttemptView> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/playout/retry`,
    PlayOutAttemptViewSchema,
    {
      method: "POST",
      body: JSON.stringify({ commandKey }),
    },
  );
}

export async function fetchHome(signal?: AbortSignal): Promise<HomeView> {
  return apiFetchJson("/home", HomeViewSchema, signal ? { signal } : undefined);
}

export async function fetchArchive(
  params?: { limit?: number; offset?: number; skill?: string },
  signal?: AbortSignal,
): Promise<ArchiveListView> {
  const qs = new URLSearchParams();
  if (params?.limit !== undefined) qs.set("limit", String(params.limit));
  if (params?.offset !== undefined) qs.set("offset", String(params.offset));
  if (params?.skill) qs.set("skill", params.skill);
  const suffix = qs.size > 0 ? `?${qs.toString()}` : "";
  return apiFetchJson(
    `/archive${suffix}`,
    ArchiveListViewSchema,
    signal ? { signal } : undefined,
  );
}

export async function overridePlan(
  planId: string,
  params: {
    commandKey: string;
    skill?: string | null;
    depth?: string | null;
    sessionMinutes?: number | null;
  },
): Promise<PlanResponse> {
  return apiFetchJson(
    `/plans/${encodeURIComponent(planId)}/override`,
    PlanResponseSchema,
    {
      method: "POST",
      body: JSON.stringify(params),
    },
  );
}

export async function declareCheckpoint(
  runId: string,
  params: {
    commandKey: string;
    nodeId: string;
    moves: string[];
    expectedFen?: string;
    label?: string;
  },
): Promise<CheckpointResponse> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/checkpoints`,
    CheckpointResponseSchema,
    {
      method: "POST",
      body: JSON.stringify(params),
    },
  );
}

export async function fetchActiveImport(
  signal?: AbortSignal,
): Promise<ActiveImportResponse> {
  return apiFetchJson(
    "/imports/active",
    ActiveImportResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function fetchProgressSummaryContract(
  signal?: AbortSignal,
): Promise<ContractProgressSummaryResponse> {
  return apiFetchJson(
    "/progress/summary",
    ContractProgressSummaryResponseSchema,
    signal ? { signal } : undefined,
  );
}

export async function startPlayoutContract(
  runId: string,
  params: { commandKey: string; targetBand?: "WIN" | "HOLD" },
): Promise<PlayoutResponse> {
  const body = params.targetBand
    ? { commandKey: params.commandKey, targetBand: params.targetBand }
    : { commandKey: params.commandKey };
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/playout`,
    PlayoutResponseSchema,
    { method: "POST", body: JSON.stringify(body) },
  );
}

export async function submitPlayoutMoveContract(
  attemptId: string,
  params: { commandKey: string; move: string },
): Promise<PlayoutResponse> {
  return apiFetchJson(
    `/playouts/${encodeURIComponent(attemptId)}/moves`,
    PlayoutResponseSchema,
    { method: "POST", body: JSON.stringify(params) },
  );
}

export async function leavePlayoutContract(
  attemptId: string,
  commandKey: string,
): Promise<PlayoutResponse> {
  return apiFetchJson(
    `/playouts/${encodeURIComponent(attemptId)}/leave`,
    PlayoutResponseSchema,
    { method: "POST", body: JSON.stringify({ commandKey }) },
  );
}

export async function retryPlayoutContract(
  runId: string,
  commandKey: string,
): Promise<PlayoutResponse> {
  return apiFetchJson(
    `/runs/${encodeURIComponent(runId)}/playout/retry`,
    PlayoutResponseSchema,
    { method: "POST", body: JSON.stringify({ commandKey }) },
  );
}
