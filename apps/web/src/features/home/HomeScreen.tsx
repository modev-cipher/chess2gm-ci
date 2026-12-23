import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  PlanViewSchema,
  type EvidenceMode,
  type HomeView,
  type PlanView,
  type PracticeSessionKind,
} from "@chess2gm/contracts";
import { Link, useRouter } from "../../app/RouterContext";
import { createApiPort, type ApiPort } from "../../platform/api";
import {
  LocalStoragePreferences,
  PREFERENCE_KEYS,
  type PreferencesPort,
} from "../../platform/preferences";
import { ASSISTANCE_MODES, MODE_LABELS } from "../capture/visual.policy";
import { registerPendingRunStart } from "../session/SessionScreen";
import { createClientId } from "../session/session.state";
import {
  BENCHMARK_OFFER_DECLINED_KEY,
  DEPTH_LABELS,
  DEPTH_ORDER,
  HOME_PLAN_CACHE_PREFIX,
  SKILL_LABELS,
  SKILL_ORDER,
  applyDailyReviewCap,
  buildPlanReasonEntries,
  computeRollingConsistencyRatio,
  formatReviewScheduleKind,
  resolveDailyReviewCap,
  shouldShowBenchmarkOffer,
} from "./home.state";

export interface HomeScreenProps {
  readonly api?: ApiPort;
  readonly preferences?: PreferencesPort;
}

const SESSION_KIND_LABELS: Readonly<Record<PracticeSessionKind, string>> = {
  DAILY: "Deep workbench session",
  CALIBRATION: "Calibration session",
  AD_HOC_GROUP: "Focused practice session",
};

const WEEKLY_DAY_OPTIONS = [1, 2, 3, 4, 5, 6, 7] as const;
const PLAN_CACHE_TTL_MS = 5 * 60 * 1000;

function readCachedPlan(principalId: string | null): PlanView | null {
  if (!principalId || typeof sessionStorage === "undefined") return null;
  try {
    const raw = sessionStorage.getItem(
      `${HOME_PLAN_CACHE_PREFIX}${principalId}`,
    );
    if (!raw) return null;
    const envelope = JSON.parse(raw) as { savedAt?: number; plan?: unknown };
    if (
      typeof envelope.savedAt === "number" &&
      Date.now() - envelope.savedAt > PLAN_CACHE_TTL_MS
    ) {
      sessionStorage.removeItem(`${HOME_PLAN_CACHE_PREFIX}${principalId}`);
      return null;
    }
    const candidate = envelope.plan !== undefined ? envelope.plan : envelope;
    const parsed = PlanViewSchema.safeParse(candidate);
    return parsed.success ? parsed.data : null;
  } catch {
    return null;
  }
}

function writeCachedPlan(
  principalId: string | null,
  plan: PlanView | null,
): void {
  if (!principalId || typeof sessionStorage === "undefined") return;
  try {
    const key = `${HOME_PLAN_CACHE_PREFIX}${principalId}`;
    if (!plan) {
      sessionStorage.removeItem(key);
    } else {
      sessionStorage.setItem(
        key,
        JSON.stringify({ savedAt: Date.now(), plan }),
      );
    }
  } catch {
    // Ignore storage quota or private-mode failures.
  }
}

export function HomeScreen({ api, preferences }: HomeScreenProps) {
  const { navigate } = useRouter();
  const apiPort = useMemo(() => api ?? createApiPort(), [api]);
  const prefsPort = useMemo(
    () => preferences ?? new LocalStoragePreferences(),
    [preferences],
  );

  const [home, setHome] = useState<HomeView | null>(null);
  const [plan, setPlan] = useState<PlanView | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [planNote, setPlanNote] = useState<string | null>(null);
  const [actionBusy, setActionBusy] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const [selectedMode, setSelectedMode] = useState<EvidenceMode>(
    () => ASSISTANCE_MODES[1] ?? ASSISTANCE_MODES[0]!,
  );
  const [overrideSkills, setOverrideSkills] = useState<string[]>([]);
  const [overrideDepths, setOverrideDepths] = useState<string[]>([]);
  const [archivedItemIds, setArchivedItemIds] = useState<Set<string>>(
    () => new Set(),
  );
  const [keptItemIds, setKeptItemIds] = useState<Set<string>>(() => new Set());
  const principalIdRef = useRef<string | null>(null);

  const [hideStreaks] = useState<boolean>(
    () => prefsPort.get<boolean>(PREFERENCE_KEYS.hideStreaks) ?? false,
  );
  const [dailyCap] = useState<number>(() =>
    resolveDailyReviewCap(
      prefsPort.get<number>(PREFERENCE_KEYS.dailyReviewCap),
    ),
  );
  const [benchmarkDeclined, setBenchmarkDeclined] = useState<boolean>(
    () => prefsPort.get<boolean>(BENCHMARK_OFFER_DECLINED_KEY) ?? false,
  );

  const mountedRef = useRef(true);
  const loadSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const loadHomeData = useCallback(async () => {
    const seq = ++loadSeqRef.current;
    setLoading(true);
    setLoadError(null);
    setPlanNote(null);
    try {
      const sessionRes = await apiPort.ensureSession();
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!sessionRes.ok) {
        setLoadError(
          `Could not initialize workspace session (${sessionRes.error.code}).`,
        );
        return;
      }
      const currentPrincipalId = sessionRes.data.principalId ?? null;
      principalIdRef.current = currentPrincipalId;

      const [homeRes, keptRes, entRes] = await Promise.all([
        apiPort.getHome(),
        apiPort.listKeptItems(),
        apiPort.getBillingEntitlement(),
      ]);
      if (!mountedRef.current || seq !== loadSeqRef.current) return;

      if (!homeRes.ok) {
        setLoadError(`Could not load Today overview (${homeRes.error.code}).`);
        return;
      }
      setHome(homeRes.data);
      if (keptRes.ok) {
        setKeptItemIds(
          new Set(keptRes.data.keptPositions.map((item) => item.itemId)),
        );
      } else {
        setKeptItemIds(new Set());
      }

      if (!entRes.ok) {
        setPlan(null);
        setPlanNote(
          `Could not verify subscription tier (${entRes.error.code}). Adaptive session planning is temporarily unavailable.`,
        );
        return;
      }

      const isPro = entRes.data.tier === "PRO";
      if (!isPro) {
        setPlan(null);
        setPlanNote(
          "Adaptive session planning requires Pro. You can still start focused drills and personal reviews below.",
        );
        return;
      }

      const cachedPlan = readCachedPlan(currentPrincipalId);
      if (cachedPlan) {
        setPlan(cachedPlan);
        return;
      }

      const planRes = await apiPort.createPlan({
        commandKey: createClientId("cmd-home-plan"),
        minutes: 25,
      });
      if (!mountedRef.current || seq !== loadSeqRef.current) return;

      if (planRes.ok) {
        setPlan(planRes.data);
        writeCachedPlan(currentPrincipalId, planRes.data);
      } else if (planRes.error.status === 402) {
        setPlan(null);
        setPlanNote(
          "Adaptive session planning requires Pro. You can still start focused drills and reviews below.",
        );
      } else {
        setPlan(null);
        setPlanNote(
          `Session allocation plan is unavailable (${planRes.error.code}).`,
        );
      }
    } finally {
      if (mountedRef.current && seq === loadSeqRef.current) {
        setLoading(false);
      }
    }
  }, [apiPort]);

  useEffect(() => {
    void loadHomeData();
    return () => {
      loadSeqRef.current += 1;
    };
  }, [loadHomeData]);

  const handleResumeSession = async () => {
    if (!home?.resumableSession) return;
    const resumable = home.resumableSession;
    setActionBusy("resume");
    setActionError(null);
    try {
      if (resumable.planId === null) {
        // Ad-hoc session (e.g., Quick Review): open an existing unresolved slot if present,
        // otherwise advance with an explicit positionId + drill.
        const sessRes = await apiPort.getPracticeSession(resumable.sessionId);
        if (!mountedRef.current) return;
        if (sessRes.ok) {
          const openSlot = sessRes.data.slots.find(
            (slot) => slot.runId !== null && !slot.resolved && !slot.skipped,
          );
          if (openSlot?.runId) {
            navigate(
              `/session/${encodeURIComponent(openSlot.runId)}?mode=${encodeURIComponent(sessRes.data.mode)}`,
            );
            return;
          }
        }
        const personalRes = await apiPort.listPersonal();
        if (!mountedRef.current) return;
        const nextPersonal = personalRes.ok
          ? (personalRes.data.items.find((item) => !item.attempted) ??
            personalRes.data.items[0])
          : undefined;
        if (!nextPersonal) {
          setActionError(
            "No open position remains in this Quick Review session. End the session to view your summary.",
          );
          return;
        }
        const nextRes = await apiPort.nextPracticeSessionRun(
          resumable.sessionId,
          {
            commandKey: createClientId("cmd-resume-adhoc"),
            positionId: nextPersonal.positionId,
            ...(nextPersonal.exerciseVersionId
              ? { exerciseVersionId: nextPersonal.exerciseVersionId }
              : {}),
            drill: "MIXED",
            purpose: "REVIEW",
          },
        );
        if (!mountedRef.current) return;
        if (!nextRes.ok) {
          setActionError(`Could not resume session (${nextRes.error.code}).`);
          return;
        }
        registerPendingRunStart(nextRes.data);
        navigate(
          `/session/${encodeURIComponent(nextRes.data.runId)}?mode=${encodeURIComponent(nextRes.data.mode)}`,
        );
        return;
      }

      if (resumable.nextSlotOrdinal === null) {
        await handleEndResumableSession();
        return;
      }

      const nextRes = await apiPort.nextPracticeSessionRun(
        resumable.sessionId,
        { commandKey: createClientId("cmd-resume-run") },
      );
      if (!mountedRef.current) return;
      if (!nextRes.ok) {
        setActionError(`Could not resume session (${nextRes.error.code}).`);
        return;
      }
      registerPendingRunStart(nextRes.data);
      navigate(
        `/session/${encodeURIComponent(nextRes.data.runId)}?mode=${encodeURIComponent(nextRes.data.mode)}`,
      );
    } finally {
      if (mountedRef.current) {
        setActionBusy(null);
      }
    }
  };

  const handleEndResumableSession = async () => {
    if (!home?.resumableSession) return;
    const sessionId = home.resumableSession.sessionId;
    setActionBusy("end-session");
    setActionError(null);
    try {
      const res = await apiPort.endPracticeSession(
        sessionId,
        createClientId("cmd-end-session"),
      );
      if (!mountedRef.current) return;
      if (!res.ok) {
        setActionError(`Could not end session (${res.error.code}).`);
        return;
      }
      navigate(`/sessions/${encodeURIComponent(sessionId)}/summary`);
    } finally {
      if (mountedRef.current) {
        setActionBusy(null);
      }
    }
  };

  const handleArchiveDueItem = async (itemId: string) => {
    setActionBusy(`archive-${itemId}`);
    setActionError(null);
    try {
      const res = await apiPort.removeKeptItem(itemId);
      if (!mountedRef.current) return;
      if (!res.ok) {
        setActionError(`Could not archive item (${res.error.code}).`);
        return;
      }
      setArchivedItemIds((prev) => {
        const next = new Set(prev);
        next.add(itemId);
        return next;
      });
      setKeptItemIds((prev) => {
        const next = new Set(prev);
        next.delete(itemId);
        return next;
      });
      setHome((prev) => {
        if (!prev) return prev;
        const removedItem = prev.dueReviews.items.find(
          (i) => i.itemId === itemId,
        );
        const remaining = prev.dueReviews.items.filter(
          (i) => i.itemId !== itemId,
        );
        return {
          ...prev,
          dueReviews: {
            total: Math.max(0, prev.dueReviews.total - 1),
            retention:
              removedItem?.kind === "RETENTION"
                ? Math.max(0, prev.dueReviews.retention - 1)
                : prev.dueReviews.retention,
            transfer:
              removedItem?.kind === "TRANSFER"
                ? Math.max(0, prev.dueReviews.transfer - 1)
                : prev.dueReviews.transfer,
            maintenance:
              removedItem?.kind === "MAINTENANCE"
                ? Math.max(0, prev.dueReviews.maintenance - 1)
                : prev.dueReviews.maintenance,
            items: remaining,
          },
        };
      });
    } finally {
      if (mountedRef.current) {
        setActionBusy(null);
      }
    }
  };

  const handleStartQuickReview = async () => {
    setActionBusy("quick");
    setActionError(null);
    try {
      const dueSlot = plan?.slots.find((s) => s.source === "DUE_REVIEW");
      const personalRes = await apiPort.listPersonal();
      if (!mountedRef.current) return;

      const personalItems = personalRes.ok ? personalRes.data.items : [];
      const matchedPersonal = dueSlot
        ? personalItems.find(
            (item) => item.exerciseVersionId === dueSlot.exerciseVersionId,
          )
        : undefined;
      const personalTarget =
        matchedPersonal ??
        personalItems.find((item) => !item.attempted) ??
        personalItems[0];

      const canUsePlanDueSlot =
        !personalTarget && plan !== null && dueSlot !== undefined;

      if (!personalTarget && !canUsePlanDueSlot) {
        setActionError(
          "No due reviews or personal mistake positions are queued yet. Import and analyze games on the Games page to build your Quick Review queue.",
        );
        return;
      }

      const sessRes = await apiPort.createPracticeSession(
        personalTarget
          ? {
              commandKey: createClientId("cmd-quick-sess"),
              kind: "AD_HOC_GROUP",
              mode: selectedMode,
            }
          : {
              commandKey: createClientId("cmd-quick-sess"),
              kind: "DAILY",
              mode: selectedMode,
              planId: plan!.planId,
            },
      );
      if (!mountedRef.current) return;
      if (!sessRes.ok) {
        setActionError(`Could not start Quick Review (${sessRes.error.code}).`);
        return;
      }

      const nextRes = await apiPort.nextPracticeSessionRun(
        sessRes.data.sessionId,
        personalTarget
          ? {
              commandKey: createClientId("cmd-quick-run"),
              positionId: personalTarget.positionId,
              exerciseVersionId: personalTarget.exerciseVersionId,
              drill: "MIXED",
              purpose: "REVIEW",
            }
          : {
              commandKey: createClientId("cmd-quick-run"),
            },
      );
      if (!mountedRef.current) return;
      if (!nextRes.ok) {
        void apiPort.endPracticeSession(
          sessRes.data.sessionId,
          createClientId("cmd-cleanup-quick-sess"),
        );
        setActionError(
          `Could not open Quick Review position (${nextRes.error.code}).`,
        );
        return;
      }
      writeCachedPlan(principalIdRef.current, null);
      registerPendingRunStart(nextRes.data);
      navigate(
        `/session/${encodeURIComponent(nextRes.data.runId)}?mode=${encodeURIComponent(nextRes.data.mode)}`,
      );
    } finally {
      if (mountedRef.current) {
        setActionBusy(null);
      }
    }
  };

  const handleStartDeepWorkbench = async () => {
    setActionBusy("deep");
    setActionError(null);
    try {
      let activePlan = plan;
      if (!activePlan) {
        const planRes = await apiPort.createPlan({
          commandKey: createClientId("cmd-deep-plan"),
          minutes: 25,
        });
        if (!mountedRef.current) return;
        if (planRes.ok) {
          activePlan = planRes.data;
          setPlan(planRes.data);
        } else if (planRes.error.status === 402) {
          setActionError(
            "Adaptive Deep Workbench sessions require Pro. You can review personal positions from Games or use Quick Review.",
          );
          return;
        } else {
          setActionError(
            `Could not prepare session plan (${planRes.error.code}).`,
          );
          return;
        }
      }

      const sessRes = await apiPort.createPracticeSession({
        commandKey: createClientId("cmd-deep-sess"),
        kind: "DAILY",
        mode: selectedMode,
        planId: activePlan.planId,
      });
      if (!mountedRef.current) return;
      if (!sessRes.ok) {
        setActionError(
          `Could not start Deep Workbench (${sessRes.error.code}).`,
        );
        return;
      }

      const nextRes = await apiPort.nextPracticeSessionRun(
        sessRes.data.sessionId,
        { commandKey: createClientId("cmd-deep-run") },
      );
      if (!mountedRef.current) return;
      if (!nextRes.ok) {
        void apiPort.endPracticeSession(
          sessRes.data.sessionId,
          createClientId("cmd-cleanup-deep-sess"),
        );
        setActionError(
          `Could not launch Deep Workbench run (${nextRes.error.code}).`,
        );
        return;
      }
      writeCachedPlan(principalIdRef.current, null);
      registerPendingRunStart(nextRes.data);
      navigate(
        `/session/${encodeURIComponent(nextRes.data.runId)}?mode=${encodeURIComponent(nextRes.data.mode)}`,
      );
    } finally {
      if (mountedRef.current) {
        setActionBusy(null);
      }
    }
  };

  const handleApplyPlanOverride = async () => {
    if (!plan) return;
    if (overrideSkills.length === 0 && overrideDepths.length === 0) {
      setActionError("Select at least one skill or depth to override.");
      return;
    }
    setActionBusy("override");
    setActionError(null);
    try {
      const res = await apiPort.overridePlan(plan.planId, {
        commandKey: createClientId("cmd-override-plan"),
        ...(overrideSkills.length > 0 ? { skills: overrideSkills } : {}),
        ...(overrideDepths.length > 0 ? { depths: overrideDepths } : {}),
      });
      if (!mountedRef.current) return;
      if (!res.ok) {
        setActionError(`Could not override plan (${res.error.code}).`);
        return;
      }
      setPlan(res.data);
      writeCachedPlan(principalIdRef.current, res.data);
    } finally {
      if (mountedRef.current) {
        setActionBusy(null);
      }
    }
  };

  const handleResetPlan = async () => {
    setActionBusy("reset-plan");
    setActionError(null);
    setOverrideSkills([]);
    setOverrideDepths([]);
    try {
      const res = await apiPort.createPlan({
        commandKey: createClientId("cmd-reset-plan"),
        minutes: 25,
      });
      if (!mountedRef.current) return;
      if (!res.ok) {
        setActionError(`Could not reset plan (${res.error.code}).`);
        return;
      }
      setPlan(res.data);
      writeCachedPlan(principalIdRef.current, res.data);
    } finally {
      if (mountedRef.current) {
        setActionBusy(null);
      }
    }
  };

  const handleUpdateWeeklyTarget = async (
    targetDays: number,
    enabled: boolean,
  ) => {
    if (!home) return;
    setActionBusy("weekly-target");
    setActionError(null);
    try {
      const res = await apiPort.putWeeklyTarget({
        targetDays,
        timezone: home.consistency.timezone,
        enabled,
      });
      if (!mountedRef.current) return;
      if (!res.ok) {
        setActionError(`Could not update weekly target (${res.error.code}).`);
        return;
      }
      setHome((prev) =>
        prev ? { ...prev, consistency: res.data.consistency } : prev,
      );
    } finally {
      if (mountedRef.current) {
        setActionBusy(null);
      }
    }
  };

  const handleDeclineBenchmark = () => {
    prefsPort.set(BENCHMARK_OFFER_DECLINED_KEY, true);
    setBenchmarkDeclined(true);
  };

  const visibleDueItems = useMemo(() => {
    if (!home) return [];
    return home.dueReviews.items.filter(
      (item) => item.itemId === null || !archivedItemIds.has(item.itemId),
    );
  }, [archivedItemIds, home]);

  const cappedDue = useMemo(
    () => applyDailyReviewCap(visibleDueItems, dailyCap),
    [visibleDueItems, dailyCap],
  );

  const dueCountTotal = home ? home.dueReviews.total : 0;
  const activeDueCount = Math.min(dueCountTotal, dailyCap);
  const overflowReserveCount = Math.max(
    cappedDue.overflowCount,
    Math.max(0, dueCountTotal - activeDueCount),
  );

  const rollingConsistency = useMemo(
    () =>
      home
        ? computeRollingConsistencyRatio(home.consistency.recentWeeks)
        : { activeDays: 0, windowDays: 14, label: "0/14d" },
    [home],
  );

  const planReasonSummary = useMemo(
    () => (plan ? buildPlanReasonEntries(plan) : null),
    [plan],
  );

  const deepTotalSlots = home?.resumableSession
    ? home.resumableSession.totalSlots
    : Math.min(4, Math.max(3, plan?.slots.length ?? 4));
  const deepCompletedSlots = home?.resumableSession
    ? home.resumableSession.completedSlots
    : 0;

  const showBenchmarkOffer = shouldShowBenchmarkOffer(home, benchmarkDeclined);
  const currentTargetDays = home?.consistency.currentTargetDays ?? 4;

  return (
    <section
      className="page-section home-page"
      aria-labelledby="home-heading"
      data-testid="home-screen"
    >
      <div className="page-header home-header">
        <div>
          <h1 id="home-heading">Today</h1>
          <p className="page-lead">
            Choose a bounded calculation workbench or clear today&apos;s capped
            review queue.
          </p>
        </div>

        <div
          className="home-mode-picker"
          role="group"
          aria-label="Practice assistance mode"
        >
          {ASSISTANCE_MODES.map((mode) => (
            <button
              key={mode}
              type="button"
              className="control-btn"
              aria-pressed={selectedMode === mode}
              data-testid={`home-mode-${mode}`}
              onClick={() => setSelectedMode(mode)}
            >
              {MODE_LABELS[mode]}
            </button>
          ))}
        </div>
      </div>

      {actionError ? (
        <div
          className="session-inline-error"
          role="status"
          data-testid="home-action-error"
        >
          {actionError}
        </div>
      ) : null}

      {loading ? (
        <div className="placeholder-card" data-testid="home-loading">
          <p>Loading today&apos;s training plan and review queue…</p>
        </div>
      ) : null}

      {!loading && loadError ? (
        <div className="home-error-card" data-testid="home-load-error">
          <p>{loadError}</p>
          <button
            type="button"
            className="control-btn"
            onClick={() => void loadHomeData()}
          >
            Retry
          </button>
        </div>
      ) : null}

      {!loading && home ? (
        <>
          {home.resumableSession ? (
            <section
              className="home-banner-card"
              aria-label="Resumable practice session"
              data-testid="home-resumable-session"
            >
              <div className="home-banner-copy">
                <span className="home-eyebrow">Unfinished session</span>
                <h2>{SESSION_KIND_LABELS[home.resumableSession.kind]}</h2>
                <p className="home-meta-line">
                  Progress:{" "}
                  <strong
                    className="tabular-nums"
                    data-testid="home-resumable-progress"
                  >
                    {home.resumableSession.completedSlots} /{" "}
                    {home.resumableSession.totalSlots}
                  </strong>{" "}
                  slots completed
                </p>
              </div>
              <div className="home-banner-actions">
                {home.resumableSession.planId === null ||
                home.resumableSession.nextSlotOrdinal !== null ? (
                  <>
                    <button
                      type="button"
                      className="commit-submit-btn"
                      disabled={actionBusy !== null}
                      data-testid="home-resume-btn"
                      onClick={() => void handleResumeSession()}
                    >
                      {actionBusy === "resume" ? "Opening…" : "Resume"}
                    </button>
                    <button
                      type="button"
                      className="control-btn"
                      disabled={actionBusy !== null}
                      data-testid="home-end-session-btn"
                      onClick={() => void handleEndResumableSession()}
                    >
                      {actionBusy === "end-session"
                        ? "Closing…"
                        : "End Session"}
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    className="commit-submit-btn"
                    disabled={actionBusy !== null}
                    data-testid="home-end-session-btn"
                    onClick={() => void handleEndResumableSession()}
                  >
                    {actionBusy === "end-session"
                      ? "Closing…"
                      : "End & View Summary"}
                  </button>
                )}
              </div>
            </section>
          ) : null}

          <div className="home-front-door-grid">
            <article
              className="home-card"
              aria-labelledby="quick-review-heading"
              data-testid="home-quick-review"
            >
              <div className="home-card-header">
                <div>
                  <span className="home-eyebrow">8–12 min</span>
                  <h2 id="quick-review-heading">Quick Review</h2>
                </div>
                <span
                  className="home-count-pill tabular-nums"
                  data-testid="home-quick-due-count"
                >
                  {activeDueCount} due
                </span>
              </div>

              <p className="home-card-desc">
                Bounded spaced mistake-queue retries capped at {dailyCap} items
                per day.
              </p>

              <div className="home-stats-row tabular-nums">
                <span>Retention: {home.dueReviews.retention}</span>
                <span>Transfer: {home.dueReviews.transfer}</span>
                <span>Maintenance: {home.dueReviews.maintenance}</span>
              </div>

              {overflowReserveCount > 0 ? (
                <p
                  className="home-reserve-notice tabular-nums"
                  data-testid="home-quick-overflow"
                >
                  +{overflowReserveCount} in reserve — held safely beyond
                  today&apos;s {dailyCap}-item cap.
                </p>
              ) : null}

              {cappedDue.activeDue.length > 0 ? (
                <ul className="home-due-list" aria-label="Due review items">
                  {cappedDue.activeDue.slice(0, 6).map((item, idx) => (
                    <li
                      key={item.itemId ?? `due-${idx}`}
                      className="home-due-row"
                    >
                      <span className="home-due-label">
                        {formatReviewScheduleKind(item.kind)}
                        {item.itemId ? ` · ${item.itemId}` : ""}
                      </span>
                      {item.itemId && keptItemIds.has(item.itemId) ? (
                        <button
                          type="button"
                          className="control-btn home-inline-archive-btn"
                          disabled={actionBusy !== null}
                          data-testid={`home-archive-item-${item.itemId}`}
                          onClick={() =>
                            void handleArchiveDueItem(item.itemId!)
                          }
                        >
                          Mastered / Archive
                        </button>
                      ) : null}
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="home-empty-note">
                  No spaced review items due right now.
                </p>
              )}

              <div className="home-card-footer">
                <button
                  type="button"
                  className="control-btn"
                  disabled={actionBusy !== null}
                  data-testid="home-start-quick-btn"
                  onClick={() => void handleStartQuickReview()}
                >
                  {actionBusy === "quick"
                    ? "Starting…"
                    : `Start Quick Review (${MODE_LABELS[selectedMode]})`}
                </button>
              </div>
            </article>

            <article
              className="home-card"
              aria-labelledby="deep-workbench-heading"
              data-testid="home-deep-workbench"
            >
              <div className="home-card-header">
                <div>
                  <span className="home-eyebrow">20–30 min</span>
                  <h2 id="deep-workbench-heading">Deep Workbench</h2>
                </div>
                <span
                  className="home-count-pill tabular-nums"
                  data-testid="home-deep-progress"
                >
                  {deepCompletedSlots} / {deepTotalSlots}
                </span>
              </div>

              <p className="home-card-desc">
                Bounded 3–4 fixed-root calculation audits with full candidate
                trees, blind self-check, and post-resolution receipts.
              </p>

              <div className="home-stats-row tabular-nums">
                <span>Mode: {MODE_LABELS[selectedMode]}</span>
                <span>Pending audits: {home.pendingRuns}</span>
              </div>

              <div className="home-card-footer">
                <button
                  type="button"
                  className="commit-submit-btn"
                  disabled={actionBusy !== null}
                  data-testid="home-start-deep-btn"
                  onClick={() => void handleStartDeepWorkbench()}
                >
                  {actionBusy === "deep"
                    ? "Starting…"
                    : `Start Deep Workbench (${MODE_LABELS[selectedMode]})`}
                </button>
              </div>
            </article>
          </div>

          <section
            className="home-card"
            aria-labelledby="plan-reasons-heading"
            data-testid="home-plan-reasons"
          >
            <div className="home-card-header">
              <div>
                <h2 id="plan-reasons-heading">Session plan &amp; reasons</h2>
                <p className="home-card-desc">
                  Allocation rationale derived from your recorded evidence and
                  active goals. Upcoming position themes stay hidden until
                  resolution.
                </p>
              </div>
              {plan ? (
                <span className="home-count-pill tabular-nums">
                  {plan.slots.length} slots · {plan.minutes} min
                </span>
              ) : null}
            </div>

            {planNote ? <p className="home-empty-note">{planNote}</p> : null}

            {plan && planReasonSummary ? (
              <>
                {planReasonSummary.overrideSummary ? (
                  <p
                    className="home-override-banner"
                    data-testid="home-plan-override-summary"
                  >
                    {planReasonSummary.overrideSummary}
                  </p>
                ) : null}

                {home.goals.filter((g) => g.endedAt === null).length === 0 ? (
                  <p className="home-empty-note">
                    No active training goals are weighting selection; allocation
                    uses baseline shares and recent practice evidence.
                  </p>
                ) : null}

                <div className="home-reasons-columns">
                  <div>
                    <h3 className="home-subhead">Skill shares</h3>
                    <ul className="home-reason-list">
                      {planReasonSummary.skillEntries.map((entry) => (
                        <li key={entry.key} className="home-reason-item">
                          <strong className="tabular-nums">
                            {entry.label} ({entry.sharePct}%)
                          </strong>
                          <span>{entry.prose}</span>
                        </li>
                      ))}
                    </ul>
                  </div>

                  <div>
                    <h3 className="home-subhead">Depth shares</h3>
                    <ul className="home-reason-list">
                      {planReasonSummary.depthEntries.map((entry) => (
                        <li key={entry.key} className="home-reason-item">
                          <strong className="tabular-nums">
                            {entry.label} ({entry.sharePct}%)
                          </strong>
                          <span>{entry.prose}</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>

                <div className="home-override-controls">
                  <fieldset className="control-group">
                    <legend>Override skills</legend>
                    <div className="control-row">
                      {SKILL_ORDER.map((skill) => {
                        const active = overrideSkills.includes(skill);
                        return (
                          <button
                            key={skill}
                            type="button"
                            className="control-btn"
                            aria-pressed={active}
                            data-testid={`home-override-skill-${skill}`}
                            onClick={() =>
                              setOverrideSkills((prev) =>
                                prev.includes(skill)
                                  ? prev.filter((s) => s !== skill)
                                  : [...prev, skill],
                              )
                            }
                          >
                            {SKILL_LABELS[skill] ?? skill}
                          </button>
                        );
                      })}
                    </div>
                  </fieldset>

                  <fieldset className="control-group">
                    <legend>Override depths</legend>
                    <div className="control-row">
                      {DEPTH_ORDER.map((depth) => {
                        const active = overrideDepths.includes(depth);
                        return (
                          <button
                            key={depth}
                            type="button"
                            className="control-btn"
                            aria-pressed={active}
                            data-testid={`home-override-depth-${depth}`}
                            onClick={() =>
                              setOverrideDepths((prev) =>
                                prev.includes(depth)
                                  ? prev.filter((d) => d !== depth)
                                  : [...prev, depth],
                              )
                            }
                          >
                            {DEPTH_LABELS[depth] ?? depth}
                          </button>
                        );
                      })}
                    </div>
                  </fieldset>

                  <div className="home-card-footer">
                    <button
                      type="button"
                      className="control-btn"
                      disabled={
                        actionBusy !== null ||
                        (overrideSkills.length === 0 &&
                          overrideDepths.length === 0)
                      }
                      data-testid="home-plan-override-btn"
                      onClick={() => void handleApplyPlanOverride()}
                    >
                      {actionBusy === "override"
                        ? "Applying…"
                        : "Apply Focus Override"}
                    </button>
                    {plan.parentPlanId !== null ? (
                      <button
                        type="button"
                        className="control-btn"
                        disabled={actionBusy !== null}
                        data-testid="home-plan-reset-btn"
                        onClick={() => void handleResetPlan()}
                      >
                        Reset to Recommended
                      </button>
                    ) : null}
                  </div>
                </div>
              </>
            ) : null}
          </section>

          {!hideStreaks ? (
            <section
              className="home-card"
              aria-labelledby="consistency-heading"
              data-testid="home-consistency"
            >
              <div className="home-card-header">
                <div>
                  <h2 id="consistency-heading">Practice cadence</h2>
                  <p className="home-card-desc">
                    Training regularity tracked apart from chess evaluation and
                    mastery.
                  </p>
                </div>
                <span
                  className="home-count-pill tabular-nums"
                  data-testid="home-consistency-ratio"
                >
                  {rollingConsistency.label}
                </span>
              </div>

              <div className="home-consistency-summary tabular-nums">
                {home.consistency.enabled ? (
                  <>
                    <span>
                      Weekly goal:{" "}
                      <strong>
                        {home.consistency.currentWeekActiveDays} /{" "}
                        {currentTargetDays} days
                      </strong>
                    </span>
                    <span>
                      Completed weeks:{" "}
                      <strong>{home.consistency.currentStreakWeeks}</strong>
                    </span>
                  </>
                ) : (
                  <span data-testid="home-consistency-paused">
                    Paused / Vacation Freeze — weekly streak preserved without
                    penalty.
                  </span>
                )}
              </div>

              {home.consistency.recentWeeks.length > 0 ? (
                <ul
                  className="home-week-slots"
                  aria-label="Recent weekly practice slots"
                >
                  {home.consistency.recentWeeks.slice(0, 6).map((wk) => (
                    <li
                      key={wk.weekStart}
                      className={`home-week-slot${wk.met ? " is-met" : ""}`}
                    >
                      <span className="home-week-date tabular-nums">
                        {wk.weekStart}
                      </span>
                      <strong className="tabular-nums">
                        {wk.activeDays}/{wk.targetDays}d
                      </strong>
                    </li>
                  ))}
                </ul>
              ) : null}

              <div className="home-consistency-controls">
                <div
                  className="control-row"
                  role="group"
                  aria-label="Weekly goal days"
                >
                  {WEEKLY_DAY_OPTIONS.map((days) => (
                    <button
                      key={days}
                      type="button"
                      className="control-btn"
                      disabled={actionBusy !== null}
                      aria-pressed={
                        home.consistency.enabled && currentTargetDays === days
                      }
                      onClick={() => void handleUpdateWeeklyTarget(days, true)}
                    >
                      {days}d
                    </button>
                  ))}
                </div>

                <button
                  type="button"
                  className="control-btn"
                  disabled={actionBusy !== null}
                  aria-pressed={!home.consistency.enabled}
                  data-testid="home-consistency-freeze-btn"
                  onClick={() =>
                    void handleUpdateWeeklyTarget(
                      currentTargetDays,
                      !home.consistency.enabled,
                    )
                  }
                >
                  {home.consistency.enabled
                    ? "Pause / Vacation Freeze"
                    : "Resume Weekly Goal"}
                </button>
              </div>
            </section>
          ) : null}

          {showBenchmarkOffer ? (
            <section
              className="home-card home-offer-card"
              aria-labelledby="benchmark-offer-heading"
              data-testid="home-benchmark-offer"
            >
              <div className="home-card-header">
                <div>
                  <span className="home-eyebrow">Optional baseline</span>
                  <h2 id="benchmark-offer-heading">
                    Establish a benchmark baseline
                  </h2>
                </div>
              </div>
              <p className="home-card-desc">
                Calibration is complete. Held-out unseen-position benchmark runs
                will appear here once the benchmark runner UI ships; you can
                track completed baselines on Progress or dismiss this notice for
                now.
              </p>
              <div className="home-card-footer">
                <span
                  className="home-empty-note"
                  data-testid="home-benchmark-upcoming"
                >
                  Benchmark runner coming in next UI slice.
                </span>
                <button
                  type="button"
                  className="control-btn"
                  data-testid="home-benchmark-decline"
                  onClick={handleDeclineBenchmark}
                >
                  Decline
                </button>
              </div>
            </section>
          ) : null}
        </>
      ) : null}
    </section>
  );
}
