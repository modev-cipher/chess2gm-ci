import {
  AccountExportStartResponseSchema,
  AccountExportStatusSchema,
  ActiveImportResponseSchema,
  AnalyzeGamesResponseSchema,
  ArchiveListViewSchema,
  BillingEntitlementSchema,
  BillingPlansResponseSchema,
  BillingPortalResponseSchema,
  CancelImportResponseSchema,
  CancelJobResultSchema,
  ChallengeAttemptResultSchema,
  CheckpointResponseSchema,
  CommitSubmissionResultSchema,
  ConfirmBlindCheckResultSchema,
  CreateCheckoutResponseSchema,
  CreateGoalResponseSchema,
  DeleteGoalResponseSchema,
  ErasureStartResponseSchema,
  GameBaselinesResponseSchema,
  GameMeasuresResponseSchema,
  GamesListResponseSchema,
  GiveUpResultSchema,
  GoalsListResponseSchema,
  GuestCreatedViewSchema,
  HealthResponseSchema,
  HelpAckResultSchema,
  HomeViewSchema,
  ImportProgressViewSchema,
  JobProgressViewSchema,
  KeepPositionResponseSchema,
  KeptPositionsResponseSchema,
  LearnerReviewViewSchema,
  LoadDraftResultSchema,
  PersonalListResponseSchema,
  PinpointViewSchema,
  PlanViewSchema,
  PlayoutResponseSchema,
  PracticeSessionNextResultSchema,
  PracticeSessionSummarySchema,
  PracticeSessionViewSchema,
  ProgressSummaryResponseSchema,
  ProgressionResponseSchema,
  ReceiptEndpointResponseSchema,
  RecoverJobResultSchema,
  RemoveKeptResponseSchema,
  RunStartViewSchema,
  SaveDraftResultSchema,
  SessionIdentityViewSchema,
  SparringViewSchema,
  StartImportResponseSchema,
  WeeklyTargetResponseSchema,
  type AccountExportStartResponse,
  type AccountExportStatus,
  type ActiveImportResponse,
  type AnalyzeGamesResponse,
  type ArchiveListView,
  type BillingEntitlement,
  type BillingPlansResponse,
  type BillingPortalResponse,
  type CancelImportResponse,
  type CancelJobResult,
  type ChallengeAttemptResult,
  type CheckpointResponse,
  type CommitSubmissionRequest,
  type CommitSubmissionResult,
  type ConfirmBlindCheckResult,
  type CreateChallengeRequest,
  type CreateCheckoutRequest,
  type CreateCheckoutResponse,
  type CreateGoalRequest,
  type CreateGoalResponse,
  type CreatePlanRequest,
  type CreatePracticeSessionRequest,
  type DeclareCheckpointRequest,
  type DeleteGoalResponse,
  type EraseGuestRequest,
  type ErasureStartResponse,
  type GameBaselinesResponse,
  type GameMeasuresResponse,
  type GamesListResponse,
  type GiveUpResult,
  type GoalsListResponse,
  type GuestCreatedView,
  type HealthResponse,
  type HelpAckResult,
  type HomeView,
  type ImportProgressView,
  type JobProgressView,
  type KeepPositionResponse,
  type KeptPositionsResponse,
  type LearnerReviewView,
  type LoadDraftResult,
  type NextPracticeSessionRunRequest,
  type OverridePlanRequest,
  type PersonalListResponse,
  type PinpointView,
  type PlanView,
  type PlayoutResponse,
  type PracticeSessionNextResult,
  type PracticeSessionSummary,
  type PracticeSessionView,
  type ProgressSummaryResponse,
  type ProgressionResponse,
  type ReceiptView,
  type RecoverJobResult,
  type RemoveKeptResponse,
  type RequestHelpRequest,
  type RunStartView,
  type SaveDraftRequest,
  type SaveDraftResult,
  type SessionIdentityView,
  type SparringView,
  type StartImportRequest,
  type StartImportResponse,
  type StartPlayoutRequest,
  type StartRunRequest,
  type SubmitChallengeAttemptRequest,
  type WeeklyTargetRequest,
  type WeeklyTargetResponse,
} from "@chess2gm/contracts";
import { z } from "zod";
import { FixtureApiAdapter, type FixtureScenario } from "./api.fixture";

export interface ApiErrorEnvelope {
  readonly code: string;
  readonly retryable: boolean;
  readonly status: number;
}

export type ApiResult<T> =
  | { readonly ok: true; readonly data: T }
  | { readonly ok: false; readonly error: ApiErrorEnvelope };

export interface ListArchiveParams {
  readonly cursor?: string | null;
  readonly limit?: number;
}

export interface ListGamesParams {
  readonly limit?: number;
  readonly offset?: number;
}

export interface ApiPort {
  health(): Promise<ApiResult<HealthResponse>>;
  getSession(): Promise<ApiResult<SessionIdentityView>>;
  createGuest(): Promise<ApiResult<GuestCreatedView>>;
  ensureSession(): Promise<ApiResult<SessionIdentityView>>;
  getHome(): Promise<ApiResult<HomeView>>;
  createPlan(input: CreatePlanRequest): Promise<ApiResult<PlanView>>;
  overridePlan(
    planId: string,
    input: OverridePlanRequest,
  ): Promise<ApiResult<PlanView>>;
  createPracticeSession(
    input: CreatePracticeSessionRequest,
  ): Promise<ApiResult<PracticeSessionView>>;
  getPracticeSession(
    sessionId: string,
  ): Promise<ApiResult<PracticeSessionView>>;
  nextPracticeSessionRun(
    sessionId: string,
    input: NextPracticeSessionRunRequest,
  ): Promise<ApiResult<PracticeSessionNextResult>>;
  endPracticeSession(
    sessionId: string,
    commandKey: string,
  ): Promise<ApiResult<PracticeSessionView>>;
  getPracticeSessionSummary(
    sessionId: string,
  ): Promise<ApiResult<PracticeSessionSummary>>;
  listArchive(params?: ListArchiveParams): Promise<ApiResult<ArchiveListView>>;
  listGames(params?: ListGamesParams): Promise<ApiResult<GamesListResponse>>;
  analyzeGames(
    sourceGameIds: readonly string[],
  ): Promise<ApiResult<AnalyzeGamesResponse>>;
  getGameMeasures(gameId: string): Promise<ApiResult<GameMeasuresResponse>>;
  getGameBaselines(): Promise<ApiResult<GameBaselinesResponse>>;
  startImport(
    input: StartImportRequest,
  ): Promise<ApiResult<StartImportResponse>>;
  getActiveImport(): Promise<ApiResult<ActiveImportResponse>>;
  getImportProgress(importId: string): Promise<ApiResult<ImportProgressView>>;
  cancelImport(importId: string): Promise<ApiResult<CancelImportResponse>>;
  listPersonal(): Promise<ApiResult<PersonalListResponse>>;
  listGoals(): Promise<ApiResult<GoalsListResponse>>;
  createGoal(input: CreateGoalRequest): Promise<ApiResult<CreateGoalResponse>>;
  deleteGoal(goalId: string): Promise<ApiResult<DeleteGoalResponse>>;
  putWeeklyTarget(
    input: WeeklyTargetRequest,
  ): Promise<ApiResult<WeeklyTargetResponse>>;
  getProgressSummary(): Promise<ApiResult<ProgressSummaryResponse>>;
  getProgression(): Promise<ApiResult<ProgressionResponse>>;
  getBillingPlans(): Promise<ApiResult<BillingPlansResponse>>;
  getBillingEntitlement(): Promise<ApiResult<BillingEntitlement>>;
  createBillingCheckout(
    input: CreateCheckoutRequest,
  ): Promise<ApiResult<CreateCheckoutResponse>>;
  createBillingPortal(): Promise<ApiResult<BillingPortalResponse>>;
  startExport(): Promise<ApiResult<AccountExportStartResponse>>;
  getExport(exportId: string): Promise<ApiResult<AccountExportStatus>>;
  eraseAccount(confirmation: string): Promise<ApiResult<ErasureStartResponse>>;
  eraseGuest(
    input: EraseGuestRequest,
  ): Promise<ApiResult<ErasureStartResponse>>;
  startRun(input: StartRunRequest): Promise<ApiResult<RunStartView>>;
  saveDraft(
    runId: string,
    input: SaveDraftRequest,
  ): Promise<ApiResult<SaveDraftResult>>;
  loadDraft(runId: string): Promise<ApiResult<LoadDraftResult>>;
  commitSubmission(
    runId: string,
    input: CommitSubmissionRequest,
  ): Promise<ApiResult<CommitSubmissionResult>>;
  declareCheckpoint(
    runId: string,
    input: DeclareCheckpointRequest,
  ): Promise<ApiResult<CheckpointResponse>>;
  getReview(runId: string): Promise<ApiResult<LearnerReviewView>>;
  getReceipt(runId: string): Promise<ApiResult<ReceiptView>>;
  confirmBlindCheck(
    runId: string,
    commandKey: string,
  ): Promise<ApiResult<ConfirmBlindCheckResult>>;
  giveUp(runId: string, commandKey: string): Promise<ApiResult<GiveUpResult>>;
  getJobProgress(jobId: string): Promise<ApiResult<JobProgressView>>;
  cancelJob(jobId: string): Promise<ApiResult<CancelJobResult>>;
  recoverSubmission(
    submissionId: string,
    commandKey: string,
  ): Promise<ApiResult<RecoverJobResult>>;
  requestHelp(
    runId: string,
    input: RequestHelpRequest,
  ): Promise<ApiResult<PinpointView>>;
  acknowledgeHelp(eventId: string): Promise<ApiResult<HelpAckResult>>;
  createChallenge(
    runId: string,
    input: CreateChallengeRequest,
  ): Promise<ApiResult<SparringView>>;
  submitChallengeAttempt(
    challengeId: string,
    input: SubmitChallengeAttemptRequest,
  ): Promise<ApiResult<ChallengeAttemptResult>>;
  keepRunPosition(
    runId: string,
    commandKey: string,
  ): Promise<ApiResult<KeepPositionResponse>>;
  listKeptItems(): Promise<ApiResult<KeptPositionsResponse>>;
  removeKeptItem(itemId: string): Promise<ApiResult<RemoveKeptResponse>>;
  startPlayout(
    runId: string,
    input: StartPlayoutRequest,
  ): Promise<ApiResult<PlayoutResponse>>;
}

const ServerErrorBodySchema = z
  .object({
    error: z
      .object({
        code: z.string().min(1),
        retryable: z.boolean(),
      })
      .strict(),
  })
  .strict();

export interface HttpApiAdapterOptions {
  readonly baseUrl?: string;
  readonly fetch?: typeof globalThis.fetch;
}

function resolveDefaultBaseUrl(): string {
  const configured = import.meta.env?.VITE_API_BASE_URL;
  return typeof configured === "string" && configured.length > 0
    ? configured
    : "/api";
}

function normalizeBaseUrl(baseUrl: string): string {
  return baseUrl.endsWith("/") ? baseUrl.slice(0, -1) : baseUrl;
}

const inFlightEnsureByBaseUrl = new Map<
  string,
  Promise<ApiResult<SessionIdentityView>>
>();

export class HttpApiAdapter implements ApiPort {
  private readonly baseUrl: string;
  private readonly fetchFn: typeof globalThis.fetch;

  constructor(options: HttpApiAdapterOptions = {}) {
    this.baseUrl = normalizeBaseUrl(options.baseUrl ?? resolveDefaultBaseUrl());
    this.fetchFn = options.fetch ?? globalThis.fetch.bind(globalThis);
  }

  private async request<T>(
    path: string,
    init: {
      readonly method: "GET" | "POST" | "PUT" | "DELETE";
      readonly body?: unknown;
    },
    schema: z.ZodType<T>,
  ): Promise<ApiResult<T>> {
    const requestInit: RequestInit = {
      method: init.method,
      credentials: "include",
    };
    if (init.body !== undefined) {
      requestInit.headers = { "Content-Type": "application/json" };
      requestInit.body = JSON.stringify(init.body);
    }

    let response: Response;
    try {
      response = await this.fetchFn(`${this.baseUrl}${path}`, requestInit);
    } catch {
      return {
        ok: false,
        error: {
          code: "NETWORK_ERROR",
          retryable: true,
          status: 0,
        },
      };
    }

    let rawJson: unknown = null;
    try {
      rawJson = await response.json();
    } catch {
      rawJson = null;
    }

    if (!response.ok) {
      const parsedError = ServerErrorBodySchema.safeParse(rawJson);
      if (parsedError.success) {
        return {
          ok: false,
          error: {
            code: parsedError.data.error.code,
            retryable: parsedError.data.error.retryable,
            status: response.status,
          },
        };
      }
      return {
        ok: false,
        error: {
          code: "HTTP_ERROR",
          retryable: response.status >= 500 || response.status === 429,
          status: response.status,
        },
      };
    }

    const parsedBody = schema.safeParse(rawJson);
    if (!parsedBody.success) {
      return {
        ok: false,
        error: {
          code: "INVALID_RESPONSE",
          retryable: false,
          status: response.status,
        },
      };
    }

    return { ok: true, data: parsedBody.data };
  }

  health(): Promise<ApiResult<HealthResponse>> {
    return this.request(
      "/health/live",
      { method: "GET" },
      HealthResponseSchema,
    );
  }

  getSession(): Promise<ApiResult<SessionIdentityView>> {
    return this.request(
      "/session",
      { method: "GET" },
      SessionIdentityViewSchema,
    );
  }

  createGuest(): Promise<ApiResult<GuestCreatedView>> {
    return this.request(
      "/guests",
      { method: "POST", body: { transport: "cookie" } },
      GuestCreatedViewSchema,
    );
  }

  ensureSession(): Promise<ApiResult<SessionIdentityView>> {
    const existingFlight = inFlightEnsureByBaseUrl.get(this.baseUrl);
    if (existingFlight) {
      return existingFlight;
    }
    const flight = (async (): Promise<ApiResult<SessionIdentityView>> => {
      const existing = await this.getSession();
      if (existing.ok || existing.error.status !== 401) {
        return existing;
      }
      const guest = await this.createGuest();
      if (!guest.ok) {
        return guest;
      }
      return {
        ok: true,
        data: {
          kind: "GUEST",
          principalId: guest.data.principalId,
        },
      };
    })().finally(() => {
      if (inFlightEnsureByBaseUrl.get(this.baseUrl) === flight) {
        inFlightEnsureByBaseUrl.delete(this.baseUrl);
      }
    });
    inFlightEnsureByBaseUrl.set(this.baseUrl, flight);
    return flight;
  }

  startRun(input: StartRunRequest): Promise<ApiResult<RunStartView>> {
    return this.request(
      "/runs",
      { method: "POST", body: input },
      RunStartViewSchema,
    );
  }

  saveDraft(
    runId: string,
    input: SaveDraftRequest,
  ): Promise<ApiResult<SaveDraftResult>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/draft`,
      { method: "PUT", body: input },
      SaveDraftResultSchema,
    );
  }

  loadDraft(runId: string): Promise<ApiResult<LoadDraftResult>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/draft`,
      { method: "GET" },
      LoadDraftResultSchema,
    );
  }

  commitSubmission(
    runId: string,
    input: CommitSubmissionRequest,
  ): Promise<ApiResult<CommitSubmissionResult>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/submissions`,
      { method: "POST", body: input },
      CommitSubmissionResultSchema,
    );
  }

  declareCheckpoint(
    runId: string,
    input: DeclareCheckpointRequest,
  ): Promise<ApiResult<CheckpointResponse>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/checkpoints`,
      { method: "POST", body: input },
      CheckpointResponseSchema,
    );
  }

  getReview(runId: string): Promise<ApiResult<LearnerReviewView>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/review`,
      { method: "GET" },
      LearnerReviewViewSchema,
    );
  }

  getReceipt(runId: string): Promise<ApiResult<ReceiptView>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/receipt`,
      { method: "GET" },
      ReceiptEndpointResponseSchema,
    );
  }

  confirmBlindCheck(
    runId: string,
    commandKey: string,
  ): Promise<ApiResult<ConfirmBlindCheckResult>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/blind-check`,
      { method: "POST", body: { commandKey, action: "CONFIRM" } },
      ConfirmBlindCheckResultSchema,
    );
  }

  giveUp(runId: string, commandKey: string): Promise<ApiResult<GiveUpResult>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/give-up`,
      { method: "POST", body: { commandKey } },
      GiveUpResultSchema,
    );
  }

  getJobProgress(jobId: string): Promise<ApiResult<JobProgressView>> {
    return this.request(
      `/jobs/${encodeURIComponent(jobId)}`,
      { method: "GET" },
      JobProgressViewSchema,
    );
  }

  cancelJob(jobId: string): Promise<ApiResult<CancelJobResult>> {
    return this.request(
      `/jobs/${encodeURIComponent(jobId)}/cancel`,
      { method: "POST" },
      CancelJobResultSchema,
    );
  }

  recoverSubmission(
    submissionId: string,
    commandKey: string,
  ): Promise<ApiResult<RecoverJobResult>> {
    return this.request(
      `/submissions/${encodeURIComponent(submissionId)}/recover`,
      { method: "POST", body: { commandKey } },
      RecoverJobResultSchema,
    );
  }

  requestHelp(
    runId: string,
    input: RequestHelpRequest,
  ): Promise<ApiResult<PinpointView>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/help`,
      { method: "POST", body: input },
      PinpointViewSchema,
    );
  }

  acknowledgeHelp(eventId: string): Promise<ApiResult<HelpAckResult>> {
    return this.request(
      `/help/${encodeURIComponent(eventId)}/ack`,
      { method: "POST" },
      HelpAckResultSchema,
    );
  }

  createChallenge(
    runId: string,
    input: CreateChallengeRequest,
  ): Promise<ApiResult<SparringView>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/challenges`,
      { method: "POST", body: input },
      SparringViewSchema,
    );
  }

  submitChallengeAttempt(
    challengeId: string,
    input: SubmitChallengeAttemptRequest,
  ): Promise<ApiResult<ChallengeAttemptResult>> {
    return this.request(
      `/challenges/${encodeURIComponent(challengeId)}/attempts`,
      { method: "POST", body: input },
      ChallengeAttemptResultSchema,
    );
  }

  keepRunPosition(
    runId: string,
    commandKey: string,
  ): Promise<ApiResult<KeepPositionResponse>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/keep`,
      { method: "POST", body: { commandKey } },
      KeepPositionResponseSchema,
    );
  }

  listKeptItems(): Promise<ApiResult<KeptPositionsResponse>> {
    return this.request(
      "/kept",
      { method: "GET" },
      KeptPositionsResponseSchema,
    );
  }

  removeKeptItem(itemId: string): Promise<ApiResult<RemoveKeptResponse>> {
    return this.request(
      `/kept/${encodeURIComponent(itemId)}`,
      { method: "DELETE" },
      RemoveKeptResponseSchema,
    );
  }

  startPlayout(
    runId: string,
    input: StartPlayoutRequest,
  ): Promise<ApiResult<PlayoutResponse>> {
    return this.request(
      `/runs/${encodeURIComponent(runId)}/playout`,
      { method: "POST", body: input },
      PlayoutResponseSchema,
    );
  }

  getHome(): Promise<ApiResult<HomeView>> {
    return this.request("/home", { method: "GET" }, HomeViewSchema);
  }

  createPlan(input: CreatePlanRequest): Promise<ApiResult<PlanView>> {
    return this.request(
      "/plans",
      { method: "POST", body: input },
      PlanViewSchema,
    );
  }

  overridePlan(
    planId: string,
    input: OverridePlanRequest,
  ): Promise<ApiResult<PlanView>> {
    return this.request(
      `/plans/${encodeURIComponent(planId)}/override`,
      { method: "POST", body: input },
      PlanViewSchema,
    );
  }

  createPracticeSession(
    input: CreatePracticeSessionRequest,
  ): Promise<ApiResult<PracticeSessionView>> {
    return this.request(
      "/sessions",
      { method: "POST", body: input },
      PracticeSessionViewSchema,
    );
  }

  getPracticeSession(
    sessionId: string,
  ): Promise<ApiResult<PracticeSessionView>> {
    return this.request(
      `/sessions/${encodeURIComponent(sessionId)}`,
      { method: "GET" },
      PracticeSessionViewSchema,
    );
  }

  nextPracticeSessionRun(
    sessionId: string,
    input: NextPracticeSessionRunRequest,
  ): Promise<ApiResult<PracticeSessionNextResult>> {
    return this.request(
      `/sessions/${encodeURIComponent(sessionId)}/next`,
      { method: "POST", body: input },
      PracticeSessionNextResultSchema,
    );
  }

  endPracticeSession(
    sessionId: string,
    commandKey: string,
  ): Promise<ApiResult<PracticeSessionView>> {
    return this.request(
      `/sessions/${encodeURIComponent(sessionId)}/end`,
      { method: "POST", body: { commandKey } },
      PracticeSessionViewSchema,
    );
  }

  getPracticeSessionSummary(
    sessionId: string,
  ): Promise<ApiResult<PracticeSessionSummary>> {
    return this.request(
      `/sessions/${encodeURIComponent(sessionId)}/summary`,
      { method: "GET" },
      PracticeSessionSummarySchema,
    );
  }

  listArchive(params?: ListArchiveParams): Promise<ApiResult<ArchiveListView>> {
    const query = new URLSearchParams();
    if (params?.cursor) query.set("cursor", params.cursor);
    if (params?.limit !== undefined) query.set("limit", String(params.limit));
    const qs = query.toString();
    return this.request(
      qs ? `/archive?${qs}` : "/archive",
      { method: "GET" },
      ArchiveListViewSchema,
    );
  }

  listGames(params?: ListGamesParams): Promise<ApiResult<GamesListResponse>> {
    const query = new URLSearchParams();
    if (params?.limit !== undefined) query.set("limit", String(params.limit));
    if (params?.offset !== undefined)
      query.set("offset", String(params.offset));
    const qs = query.toString();
    return this.request(
      qs ? `/games?${qs}` : "/games",
      { method: "GET" },
      GamesListResponseSchema,
    );
  }

  analyzeGames(
    sourceGameIds: readonly string[],
  ): Promise<ApiResult<AnalyzeGamesResponse>> {
    return this.request(
      "/games/analyze",
      { method: "POST", body: { sourceGameIds } },
      AnalyzeGamesResponseSchema,
    );
  }

  getGameMeasures(gameId: string): Promise<ApiResult<GameMeasuresResponse>> {
    return this.request(
      `/games/${encodeURIComponent(gameId)}/measures`,
      { method: "GET" },
      GameMeasuresResponseSchema,
    );
  }

  getGameBaselines(): Promise<ApiResult<GameBaselinesResponse>> {
    return this.request(
      "/games/baselines",
      { method: "GET" },
      GameBaselinesResponseSchema,
    );
  }

  startImport(
    input: StartImportRequest,
  ): Promise<ApiResult<StartImportResponse>> {
    return this.request(
      "/imports",
      { method: "POST", body: input },
      StartImportResponseSchema,
    );
  }

  getActiveImport(): Promise<ApiResult<ActiveImportResponse>> {
    return this.request(
      "/imports/active",
      { method: "GET" },
      ActiveImportResponseSchema,
    );
  }

  getImportProgress(importId: string): Promise<ApiResult<ImportProgressView>> {
    return this.request(
      `/imports/${encodeURIComponent(importId)}`,
      { method: "GET" },
      ImportProgressViewSchema,
    );
  }

  cancelImport(importId: string): Promise<ApiResult<CancelImportResponse>> {
    return this.request(
      `/imports/${encodeURIComponent(importId)}/cancel`,
      { method: "POST" },
      CancelImportResponseSchema,
    );
  }

  listPersonal(): Promise<ApiResult<PersonalListResponse>> {
    return this.request(
      "/personal",
      { method: "GET" },
      PersonalListResponseSchema,
    );
  }

  listGoals(): Promise<ApiResult<GoalsListResponse>> {
    return this.request("/goals", { method: "GET" }, GoalsListResponseSchema);
  }

  createGoal(input: CreateGoalRequest): Promise<ApiResult<CreateGoalResponse>> {
    return this.request(
      "/goals",
      { method: "POST", body: input },
      CreateGoalResponseSchema,
    );
  }

  deleteGoal(goalId: string): Promise<ApiResult<DeleteGoalResponse>> {
    return this.request(
      `/goals/${encodeURIComponent(goalId)}`,
      { method: "DELETE" },
      DeleteGoalResponseSchema,
    );
  }

  putWeeklyTarget(
    input: WeeklyTargetRequest,
  ): Promise<ApiResult<WeeklyTargetResponse>> {
    return this.request(
      "/goals/weekly-target",
      { method: "PUT", body: input },
      WeeklyTargetResponseSchema,
    );
  }

  getProgressSummary(): Promise<ApiResult<ProgressSummaryResponse>> {
    return this.request(
      "/progress/summary",
      { method: "GET" },
      ProgressSummaryResponseSchema,
    );
  }

  getProgression(): Promise<ApiResult<ProgressionResponse>> {
    return this.request(
      "/progression",
      { method: "GET" },
      ProgressionResponseSchema,
    );
  }

  getBillingPlans(): Promise<ApiResult<BillingPlansResponse>> {
    return this.request(
      "/billing/plans",
      { method: "GET" },
      BillingPlansResponseSchema,
    );
  }

  getBillingEntitlement(): Promise<ApiResult<BillingEntitlement>> {
    return this.request(
      "/billing/entitlement",
      { method: "GET" },
      BillingEntitlementSchema,
    );
  }

  createBillingCheckout(
    input: CreateCheckoutRequest,
  ): Promise<ApiResult<CreateCheckoutResponse>> {
    return this.request(
      "/billing/checkout",
      { method: "POST", body: input },
      CreateCheckoutResponseSchema,
    );
  }

  createBillingPortal(): Promise<ApiResult<BillingPortalResponse>> {
    return this.request(
      "/billing/portal",
      { method: "POST" },
      BillingPortalResponseSchema,
    );
  }

  startExport(): Promise<ApiResult<AccountExportStartResponse>> {
    return this.request(
      "/account/export",
      { method: "POST" },
      AccountExportStartResponseSchema,
    );
  }

  getExport(exportId: string): Promise<ApiResult<AccountExportStatus>> {
    return this.request(
      `/account/export/${encodeURIComponent(exportId)}`,
      { method: "GET" },
      AccountExportStatusSchema,
    );
  }

  eraseAccount(confirmation: string): Promise<ApiResult<ErasureStartResponse>> {
    return this.request(
      "/account/erase",
      { method: "POST", body: { confirmation } },
      ErasureStartResponseSchema,
    );
  }

  eraseGuest(
    input: EraseGuestRequest,
  ): Promise<ApiResult<ErasureStartResponse>> {
    return this.request(
      "/account/guest/erase",
      { method: "POST", body: input },
      ErasureStartResponseSchema,
    );
  }
}

let sharedFixtureAdapter: FixtureApiAdapter | null = null;

export function isFixtureQuery(search?: string): boolean {
  const query =
    search ?? (typeof window !== "undefined" ? window.location.search : "");
  if (!query) return false;
  return new URLSearchParams(query).get("fixture") === "1";
}

function resolveFixtureScenario(search?: string): FixtureScenario | undefined {
  const query =
    search ?? (typeof window !== "undefined" ? window.location.search : "");
  if (!query) return undefined;
  const raw = new URLSearchParams(query).get("scenario");
  if (
    raw === "sound" ||
    raw === "flawed" ||
    raw === "give-up" ||
    raw === "recoverable-error" ||
    raw === "immediate"
  ) {
    return raw;
  }
  return undefined;
}

export function createApiPort(options?: { readonly search?: string }): ApiPort {
  const hasExplicitSearch = options?.search !== undefined;
  if (
    import.meta.env?.VITE_API_ADAPTER === "fixture" ||
    isFixtureQuery(options?.search) ||
    (!hasExplicitSearch && sharedFixtureAdapter !== null)
  ) {
    const scenario = resolveFixtureScenario(options?.search);
    if (!sharedFixtureAdapter) {
      sharedFixtureAdapter = new FixtureApiAdapter(
        scenario ? { scenario } : {},
      );
    } else if (scenario) {
      sharedFixtureAdapter.setScenario(scenario);
    }
    return sharedFixtureAdapter;
  }
  return new HttpApiAdapter();
}
