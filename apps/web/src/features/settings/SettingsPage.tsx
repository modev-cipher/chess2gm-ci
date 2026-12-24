import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  BillingEntitlement,
  BillingPlanItem,
  ConsistencySummaryView,
  GoalKind,
  GoalView,
  SessionIdentityView,
} from "@chess2gm/contracts";
import { createApiPort, type ApiPort } from "../../platform/api";
import {
  LocalStoragePreferences,
  PREFERENCE_KEYS,
  applyStudyTheme,
  resolveStudyTheme,
  type PreferencesPort,
  type StudyTheme,
} from "../../platform/preferences";
import {
  DAILY_REVIEW_CAP_OPTIONS,
  clearCachedHomePlan,
  resolveDailyReviewCap,
} from "../home/home.state";
import { createClientId } from "../session/session.state";

export interface SettingsPageProps {
  readonly preferences?: PreferencesPort;
  readonly api?: ApiPort;
}

const WEEKLY_TARGET_OPTIONS = [1, 2, 3, 4, 5, 6, 7] as const;

function formatPrice(amountCents: number, currency: string): string {
  const dollars = (amountCents / 100).toFixed(2);
  return currency === "USD" ? `$${dollars}` : `${dollars} ${currency}`;
}

function formatShortDate(iso: string): string {
  const parsed = Date.parse(iso);
  if (Number.isNaN(parsed)) return iso;
  return new Date(parsed).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

function triggerJsonDownload(filename: string, payload: unknown): boolean {
  if (typeof document === "undefined" || typeof URL === "undefined") {
    return false;
  }
  const blob = new Blob([JSON.stringify(payload, null, 2)], {
    type: "application/json",
  });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.style.display = "none";
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  return true;
}

function describeGoalDetail(
  goal: GoalView,
  hideRatings: boolean,
): { readonly title: string; readonly meta: string } {
  const d = goal.detail;
  if (goal.kind === "ONLINE_RATING") {
    const platform =
      typeof d.platform === "string" ? d.platform.replace("_", ".") : "Online";
    const tc = typeof d.timeControl === "string" ? d.timeControl : "Rapid";
    const target =
      typeof d.targetRating === "number" ? d.targetRating : undefined;
    const latest = goal.latestOnlineRating;
    const targetText =
      target !== undefined
        ? hideRatings
          ? " · Target hidden"
          : ` · Target ${target}`
        : "";
    const latestText = latest
      ? hideRatings
        ? `Latest rating hidden (fetched ${formatShortDate(latest.playedAt)})`
        : `Latest ${latest.rating} (${latest.timeControl}, fetched ${formatShortDate(latest.playedAt)})`
      : "No online rating snapshot fetched yet";
    return {
      title: `Online rating — ${platform} ${tc}${targetText}`,
      meta: latestText,
    };
  }
  if (goal.kind === "FIDE_SELF_REPORTED") {
    const fideTitle = typeof d.title === "string" ? d.title : null;
    const fideRating = typeof d.rating === "number" ? d.rating : null;
    const parts: string[] = [];
    if (fideTitle) parts.push(fideTitle);
    if (fideRating !== null) {
      parts.push(hideRatings ? "rating hidden" : String(fideRating));
    }
    return {
      title: `FIDE (self-reported): ${parts.join(" · ") || "Reported"}`,
      meta: "Self-reported rating/title; not fetched or verified externally.",
    };
  }
  const note =
    typeof d.note === "string" && d.note.trim().length > 0
      ? d.note.trim()
      : "Personal training cadence";
  const days =
    typeof d.targetDays === "number" ? `${d.targetDays} days/week` : null;
  return {
    title: `Personal goal — ${note}`,
    meta: days ? `Target cadence: ${days}` : "Personal training objective",
  };
}

export function SettingsPage({ preferences, api }: SettingsPageProps) {
  const port = useMemo(
    () => preferences ?? new LocalStoragePreferences(),
    [preferences],
  );
  const apiPort = useMemo(() => api ?? createApiPort(), [api]);

  const [soundEnabled, setSoundEnabled] = useState<boolean>(
    () => port.get<boolean>(PREFERENCE_KEYS.soundEnabled) ?? false,
  );
  const [hapticsEnabled, setHapticsEnabled] = useState<boolean>(
    () => port.get<boolean>(PREFERENCE_KEYS.hapticsEnabled) ?? true,
  );
  const [theme, setTheme] = useState<StudyTheme>(() =>
    resolveStudyTheme(port.get<string>(PREFERENCE_KEYS.theme)),
  );
  const [hideStreaks, setHideStreaks] = useState<boolean>(
    () => port.get<boolean>(PREFERENCE_KEYS.hideStreaks) ?? false,
  );
  const [hideRatings, setHideRatings] = useState<boolean>(
    () => port.get<boolean>(PREFERENCE_KEYS.hideRatings) ?? false,
  );
  const [dailyCap, setDailyCap] = useState<number>(() =>
    resolveDailyReviewCap(port.get<number>(PREFERENCE_KEYS.dailyReviewCap)),
  );
  const [persistent, setPersistent] = useState<boolean>(() =>
    port.isPersistent(),
  );

  const [sessionIdentity, setSessionIdentity] =
    useState<SessionIdentityView | null>(null);
  const [consistency, setConsistency] = useState<ConsistencySummaryView | null>(
    null,
  );
  const [weeklyTarget, setWeeklyTarget] = useState<number>(4);
  const [vacationFreeze, setVacationFreeze] = useState<boolean>(false);
  const [cadenceNotice, setCadenceNotice] = useState<string | null>(null);

  const [goals, setGoals] = useState<readonly GoalView[]>([]);
  const [goalKind, setGoalKind] = useState<GoalKind>("ONLINE_RATING");
  const [goalPlatform, setGoalPlatform] = useState<"CHESS_COM" | "LICHESS">(
    "CHESS_COM",
  );
  const [goalTimeControl, setGoalTimeControl] = useState<
    "RAPID" | "BLITZ" | "CLASSICAL"
  >("RAPID");
  const [goalTargetRating, setGoalTargetRating] = useState<string>("1950");
  const [goalFideRating, setGoalFideRating] = useState<string>("");
  const [goalFideTitle, setGoalFideTitle] = useState<string>("");
  const [goalNote, setGoalNote] = useState<string>("");
  const [goalWeighting, setGoalWeighting] = useState<boolean>(true);
  const [goalBusy, setGoalBusy] = useState<boolean>(false);
  const [goalStatus, setGoalStatus] = useState<string | null>(null);

  const [exportBusy, setExportBusy] = useState<boolean>(false);
  const [exportStatus, setExportStatus] = useState<string | null>(null);

  const [plans, setPlans] = useState<readonly BillingPlanItem[]>([]);
  const [entitlement, setEntitlement] = useState<BillingEntitlement | null>(
    null,
  );
  const [selectedPlanKey, setSelectedPlanKey] = useState<
    "pro_monthly" | "pro_annual"
  >("pro_monthly");
  const [billingBusy, setBillingBusy] = useState<boolean>(false);
  const [billingUrl, setBillingUrl] = useState<{
    readonly label: string;
    readonly url: string;
  } | null>(null);
  const [billingStatus, setBillingStatus] = useState<string | null>(null);

  const mountedRef = useRef(true);
  const loadSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const loadAccountAndSettings = useCallback(async () => {
    const seq = ++loadSeqRef.current;
    const sessRes = await apiPort.ensureSession();
    if (!mountedRef.current || seq !== loadSeqRef.current) return;
    if (sessRes.ok) {
      setSessionIdentity(sessRes.data);
    }

    const [goalsRes, plansRes, entRes] = await Promise.all([
      apiPort.listGoals(),
      apiPort.getBillingPlans(),
      apiPort.getBillingEntitlement(),
    ]);
    if (!mountedRef.current || seq !== loadSeqRef.current) return;

    if (goalsRes.ok) {
      setGoals(goalsRes.data.goals);
      setConsistency(goalsRes.data.consistency);
      setVacationFreeze(!goalsRes.data.consistency.enabled);
      if (goalsRes.data.consistency.currentTargetDays !== null) {
        setWeeklyTarget(goalsRes.data.consistency.currentTargetDays);
      }
    }
    if (plansRes.ok) {
      setPlans(plansRes.data.plans);
    }
    if (entRes.ok) {
      setEntitlement(entRes.data);
    }
  }, [apiPort]);

  useEffect(() => {
    void loadAccountAndSettings();
    return () => {
      loadSeqRef.current += 1;
    };
  }, [loadAccountAndSettings]);

  const toggleSound = () => {
    const next = !soundEnabled;
    port.set(PREFERENCE_KEYS.soundEnabled, next);
    setSoundEnabled(next);
    setPersistent(port.isPersistent());
  };

  const toggleHaptics = () => {
    const next = !hapticsEnabled;
    port.set(PREFERENCE_KEYS.hapticsEnabled, next);
    setHapticsEnabled(next);
    setPersistent(port.isPersistent());
  };

  const toggleTheme = () => {
    const next: StudyTheme = theme === "light" ? "dark" : "light";
    port.set(PREFERENCE_KEYS.theme, next);
    applyStudyTheme(next);
    setTheme(next);
    setPersistent(port.isPersistent());
  };

  const toggleHideStreaks = () => {
    const next = !hideStreaks;
    port.set(PREFERENCE_KEYS.hideStreaks, next);
    setHideStreaks(next);
    setPersistent(port.isPersistent());
  };

  const toggleHideRatings = () => {
    const next = !hideRatings;
    port.set(PREFERENCE_KEYS.hideRatings, next);
    setHideRatings(next);
    setPersistent(port.isPersistent());
  };

  const selectDailyCap = (cap: number) => {
    port.set(PREFERENCE_KEYS.dailyReviewCap, cap);
    setDailyCap(cap);
    setPersistent(port.isPersistent());
  };

  const cadenceSeqRef = useRef(0);

  const updateWeeklyCadence = async (days: number, freeze: boolean) => {
    const seq = ++cadenceSeqRef.current;
    setWeeklyTarget(days);
    setVacationFreeze(freeze);
    setCadenceNotice(null);
    const res = await apiPort.putWeeklyTarget({
      targetDays: days,
      ...(consistency?.timezone ? { timezone: consistency.timezone } : {}),
      enabled: !freeze,
    });
    if (!mountedRef.current || seq !== cadenceSeqRef.current) return;
    if (!res.ok) {
      setCadenceNotice(`Could not save weekly target (${res.error.code}).`);
      return;
    }
    setConsistency(res.data.consistency);
    setVacationFreeze(!res.data.consistency.enabled);
    if (res.data.consistency.currentTargetDays !== null) {
      setWeeklyTarget(res.data.consistency.currentTargetDays);
    }
    setCadenceNotice(
      res.data.consistency.enabled
        ? `Weekly target saved (${days} days/week).`
        : "Vacation freeze active; weekly streak paused without breaking.",
    );
  };

  const handleCreateGoal = async () => {
    setGoalBusy(true);
    setGoalStatus(null);
    try {
      let detail: Record<string, unknown>;
      if (goalKind === "ONLINE_RATING") {
        const parsedTarget = Number.parseInt(goalTargetRating, 10);
        detail = {
          platform: goalPlatform,
          timeControl: goalTimeControl,
          ...(Number.isInteger(parsedTarget) && parsedTarget > 0
            ? { targetRating: parsedTarget }
            : {}),
        };
      } else if (goalKind === "FIDE_SELF_REPORTED") {
        const parsedRating = Number.parseInt(goalFideRating, 10);
        const trimmedTitle = goalFideTitle.trim();
        if (
          !(Number.isInteger(parsedRating) && parsedRating > 0) &&
          trimmedTitle.length === 0
        ) {
          setGoalStatus(
            "Enter a self-reported FIDE rating or title before adding.",
          );
          return;
        }
        detail = {
          selfReported: true,
          ...(Number.isInteger(parsedRating) && parsedRating > 0
            ? { rating: parsedRating }
            : {}),
          ...(trimmedTitle.length > 0 ? { title: trimmedTitle } : {}),
        };
      } else {
        detail = {
          note: goalNote.trim() || "Consistent calculation study",
          targetDays: weeklyTarget,
        };
      }

      const res = await apiPort.createGoal({
        kind: goalKind,
        detail,
        weightingEnabled: goalWeighting,
      });
      if (!mountedRef.current) return;
      if (!res.ok) {
        setGoalStatus(`Could not save goal (${res.error.code}).`);
        return;
      }
      const listRes = await apiPort.listGoals();
      if (!mountedRef.current) return;
      if (listRes.ok) {
        setGoals(listRes.data.goals);
      }
      clearCachedHomePlan();
      setGoalFideRating("");
      setGoalFideTitle("");
      setGoalNote("");
      setGoalStatus("Goal saved.");
    } finally {
      if (mountedRef.current) {
        setGoalBusy(false);
      }
    }
  };

  const handleDeleteGoal = async (goalId: string) => {
    setGoalBusy(true);
    setGoalStatus(null);
    try {
      const res = await apiPort.deleteGoal(goalId);
      if (!mountedRef.current) return;
      if (!res.ok) {
        setGoalStatus(`Could not remove goal (${res.error.code}).`);
        return;
      }
      setGoals((prev) =>
        prev.map((g) =>
          g.goalId === goalId ? { ...g, endedAt: new Date().toISOString() } : g,
        ),
      );
      clearCachedHomePlan();
      setGoalStatus("Goal ended.");
    } finally {
      if (mountedRef.current) {
        setGoalBusy(false);
      }
    }
  };

  const handleExportData = async () => {
    setExportBusy(true);
    setExportStatus(null);
    try {
      const startRes = await apiPort.startExport();
      if (!mountedRef.current) return;
      if (!startRes.ok) {
        setExportStatus(`Could not start export (${startRes.error.code}).`);
        return;
      }
      const fetchRes = await apiPort.getExport(startRes.data.exportId);
      if (!mountedRef.current) return;
      if (!fetchRes.ok) {
        setExportStatus(`Could not download export (${fetchRes.error.code}).`);
        return;
      }
      const payload = fetchRes.data.archive ?? fetchRes.data;
      const downloaded = triggerJsonDownload(
        `chess2gm-export-${startRes.data.exportId}.json`,
        payload,
      );
      setExportStatus(
        downloaded
          ? `Export ${startRes.data.exportId} downloaded (JSON).`
          : `Export ${startRes.data.exportId} prepared.`,
      );
    } finally {
      if (mountedRef.current) {
        setExportBusy(false);
      }
    }
  };

  const handleStartCheckout = async () => {
    setBillingBusy(true);
    setBillingStatus(null);
    setBillingUrl(null);
    try {
      const successUrl =
        typeof window !== "undefined"
          ? `${window.location.origin}/settings`
          : undefined;
      const res = await apiPort.createBillingCheckout({
        planKey: selectedPlanKey,
        idempotencyKey: createClientId("cmd-checkout"),
        ...(successUrl !== undefined ? { successUrl } : {}),
      });
      if (!mountedRef.current) return;
      if (!res.ok) {
        if (res.error.code === "ACCOUNT_REQUIRED") {
          setBillingStatus(
            "Sign in with an email magic-link account first to subscribe via Polar.",
          );
        } else {
          setBillingStatus(`Could not start checkout (${res.error.code}).`);
        }
        return;
      }
      if (res.data.checkoutUrl) {
        setBillingUrl({
          label: "Open Polar checkout",
          url: res.data.checkoutUrl,
        });
        if (typeof window !== "undefined") {
          window.open(res.data.checkoutUrl, "_blank", "noopener,noreferrer");
        }
      }
      setBillingStatus(`Checkout ${res.data.checkoutId} ready.`);
    } finally {
      if (mountedRef.current) {
        setBillingBusy(false);
      }
    }
  };

  const handleOpenPortal = async () => {
    setBillingBusy(true);
    setBillingStatus(null);
    setBillingUrl(null);
    try {
      const res = await apiPort.createBillingPortal();
      if (!mountedRef.current) return;
      if (!res.ok) {
        if (res.error.code === "ACCOUNT_REQUIRED") {
          setBillingStatus(
            "Sign in with an email magic-link account to open the Polar customer portal.",
          );
        } else {
          setBillingStatus(
            `Could not open subscription portal (${res.error.code}).`,
          );
        }
        return;
      }
      setBillingUrl({
        label: "Open Polar customer portal",
        url: res.data.portalUrl,
      });
      if (typeof window !== "undefined") {
        window.open(res.data.portalUrl, "_blank", "noopener,noreferrer");
      }
      setBillingStatus("Customer portal link ready.");
    } finally {
      if (mountedRef.current) {
        setBillingBusy(false);
      }
    }
  };

  const activeGoals = goals.filter((g) => g.endedAt === null);

  return (
    <section
      className="page-section settings-page"
      aria-labelledby="settings-heading"
    >
      <div className="page-header">
        <h1 id="settings-heading">Settings</h1>
        <p className="page-lead">
          Appearance, focus, training cadence, goals, data ownership, and
          subscription management. Feedback cues carry no information about move
          correctness.
        </p>
      </div>

      {!persistent ? (
        <div className="settings-notice" role="status">
          Browser storage is unavailable. Preference changes apply for this
          session only and are not saved.
        </div>
      ) : null}

      <div className="settings-card">
        <h2 className="settings-section-title">Appearance &amp; focus</h2>

        <div className="settings-row">
          <div className="settings-row-copy">
            <span className="settings-row-label" id="theme-toggle-label">
              Study theme
            </span>
            <span className="settings-row-hint">
              Choose Dark Study (default slate) or Light Study paper surfaces.
            </span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={theme === "light"}
            aria-labelledby="theme-toggle-label"
            className="settings-switch"
            data-testid="setting-theme"
            data-theme-value={theme}
            onClick={toggleTheme}
          >
            <span className="settings-switch-thumb" aria-hidden="true" />
            <span className="settings-switch-text">
              {theme === "light" ? "Light study" : "Dark study"}
            </span>
          </button>
        </div>

        <div className="settings-row">
          <div className="settings-row-copy">
            <span className="settings-row-label" id="hide-streaks-label">
              Hide streaks
            </span>
            <span className="settings-row-hint">
              Hides the weekly cadence and streak card on Today.
            </span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={hideStreaks}
            aria-labelledby="hide-streaks-label"
            className="settings-switch"
            data-testid="setting-hide-streaks"
            onClick={toggleHideStreaks}
          >
            <span className="settings-switch-thumb" aria-hidden="true" />
            <span className="settings-switch-text">
              {hideStreaks ? "On" : "Off"}
            </span>
          </button>
        </div>

        <div className="settings-row">
          <div className="settings-row-copy">
            <span className="settings-row-label" id="hide-ratings-label">
              Hide ratings
            </span>
            <span className="settings-row-hint">
              Masks online and self-reported rating numbers across workspace
              screens.
            </span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={hideRatings}
            aria-labelledby="hide-ratings-label"
            className="settings-switch"
            data-testid="setting-hide-ratings"
            onClick={toggleHideRatings}
          >
            <span className="settings-switch-thumb" aria-hidden="true" />
            <span className="settings-switch-text">
              {hideRatings ? "On" : "Off"}
            </span>
          </button>
        </div>
      </div>

      <div className="settings-card">
        <h2 className="settings-section-title">Sound &amp; haptics</h2>

        <div className="settings-row">
          <div className="settings-row-copy">
            <span className="settings-row-label" id="sound-toggle-label">
              Move sound
            </span>
            <span className="settings-row-hint">
              Plays one neutral click for every entered move in every mode.
            </span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={soundEnabled}
            aria-labelledby="sound-toggle-label"
            className="settings-switch"
            data-testid="setting-sound"
            onClick={toggleSound}
          >
            <span className="settings-switch-thumb" aria-hidden="true" />
            <span className="settings-switch-text">
              {soundEnabled ? "On" : "Off"}
            </span>
          </button>
        </div>

        <div className="settings-row">
          <div className="settings-row-copy">
            <span className="settings-row-label" id="haptics-toggle-label">
              Haptic feedback
            </span>
            <span className="settings-row-hint">
              Uses a subtle vibration when supported and reduced motion is off.
            </span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={hapticsEnabled}
            aria-labelledby="haptics-toggle-label"
            className="settings-switch"
            data-testid="setting-haptics"
            onClick={toggleHaptics}
          >
            <span className="settings-switch-thumb" aria-hidden="true" />
            <span className="settings-switch-text">
              {hapticsEnabled ? "On" : "Off"}
            </span>
          </button>
        </div>
      </div>

      <div className="settings-card">
        <h2 className="settings-section-title">
          Training cadence &amp; SRS safeguards
        </h2>

        <div className="settings-row settings-row-stack">
          <div className="settings-row-copy">
            <span className="settings-row-label" id="weekly-target-label">
              Weekly goal (days per week)
            </span>
            <span className="settings-row-hint">
              Default is 4 days/week. Adjusted independently from skill mastery.
            </span>
          </div>
          <div
            className="control-row"
            role="group"
            aria-labelledby="weekly-target-label"
            data-testid="setting-weekly-target"
          >
            {WEEKLY_TARGET_OPTIONS.map((days) => (
              <button
                key={days}
                type="button"
                className="control-btn tabular-nums"
                aria-pressed={weeklyTarget === days}
                data-testid={`setting-weekly-target-${days}`}
                onClick={() => void updateWeeklyCadence(days, false)}
              >
                {days}
              </button>
            ))}
          </div>
        </div>

        <div className="settings-row">
          <div className="settings-row-copy">
            <span className="settings-row-label" id="vacation-freeze-label">
              Vacation / pause freeze
            </span>
            <span className="settings-row-hint">
              Pauses your weekly streak without breaking it while away.
            </span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={vacationFreeze}
            aria-labelledby="vacation-freeze-label"
            className="settings-switch"
            data-testid="setting-vacation-freeze"
            onClick={() =>
              void updateWeeklyCadence(weeklyTarget, !vacationFreeze)
            }
          >
            <span className="settings-switch-thumb" aria-hidden="true" />
            <span className="settings-switch-text">
              {vacationFreeze ? "Paused" : "Active"}
            </span>
          </button>
        </div>

        <div className="settings-row settings-row-stack">
          <div className="settings-row-copy">
            <span className="settings-row-label" id="daily-cap-label">
              Daily review cap
            </span>
            <span className="settings-row-hint">
              Limits daily Quick Review items; extra due items wait safely in
              reserve without snowballing.
            </span>
          </div>
          <div
            className="control-row"
            role="group"
            aria-labelledby="daily-cap-label"
            data-testid="setting-daily-cap"
          >
            {DAILY_REVIEW_CAP_OPTIONS.map((cap) => (
              <button
                key={cap}
                type="button"
                className="control-btn tabular-nums"
                aria-pressed={dailyCap === cap}
                data-testid={`setting-daily-cap-${cap}`}
                onClick={() => selectDailyCap(cap)}
              >
                {cap}
              </button>
            ))}
          </div>
        </div>

        {cadenceNotice ? (
          <div className="settings-feedback" role="status">
            {cadenceNotice}
          </div>
        ) : null}
      </div>

      <div className="settings-card" data-testid="settings-goals">
        <h2 className="settings-section-title">Goals</h2>
        <p className="settings-row-hint">
          Optional goals can weight daily session selection. Online ratings show
          their snapshot fetch date; FIDE entries are labelled self-reported.
        </p>

        {activeGoals.length > 0 ? (
          <ul className="settings-goals-list" aria-label="Active goals">
            {activeGoals.map((goal) => {
              const info = describeGoalDetail(goal, hideRatings);
              return (
                <li key={goal.goalId} className="settings-goal-item">
                  <div className="settings-goal-copy">
                    <strong>{info.title}</strong>
                    <span className="settings-row-hint tabular-nums">
                      {info.meta} · Weighting:{" "}
                      {goal.weightingEnabled ? "On" : "Off"}
                    </span>
                  </div>
                  <button
                    type="button"
                    className="control-btn"
                    disabled={goalBusy}
                    data-testid={`setting-goal-delete-${goal.goalId}`}
                    onClick={() => void handleDeleteGoal(goal.goalId)}
                  >
                    End goal
                  </button>
                </li>
              );
            })}
          </ul>
        ) : (
          <p className="settings-empty-note">No active goals configured.</p>
        )}

        <div className="settings-goal-form">
          <div className="settings-field-row">
            <label htmlFor="goal-kind-select" className="settings-field-label">
              Goal type
            </label>
            <select
              id="goal-kind-select"
              className="settings-input"
              value={goalKind}
              onChange={(e) => setGoalKind(e.target.value as GoalKind)}
              data-testid="setting-goal-kind"
            >
              <option value="ONLINE_RATING">Online rating</option>
              <option value="FIDE_SELF_REPORTED">
                FIDE rating / title (self-reported)
              </option>
              <option value="TRAINING_DAYS">Personal training goal</option>
            </select>
          </div>

          {goalKind === "ONLINE_RATING" ? (
            <div className="settings-field-grid">
              <div className="settings-field-row">
                <label
                  htmlFor="goal-platform-select"
                  className="settings-field-label"
                >
                  Platform
                </label>
                <select
                  id="goal-platform-select"
                  className="settings-input"
                  value={goalPlatform}
                  onChange={(e) =>
                    setGoalPlatform(e.target.value as "CHESS_COM" | "LICHESS")
                  }
                >
                  <option value="CHESS_COM">Chess.com</option>
                  <option value="LICHESS">Lichess</option>
                </select>
              </div>
              <div className="settings-field-row">
                <label
                  htmlFor="goal-tc-select"
                  className="settings-field-label"
                >
                  Time control
                </label>
                <select
                  id="goal-tc-select"
                  className="settings-input"
                  value={goalTimeControl}
                  onChange={(e) =>
                    setGoalTimeControl(
                      e.target.value as "RAPID" | "BLITZ" | "CLASSICAL",
                    )
                  }
                >
                  <option value="RAPID">Rapid</option>
                  <option value="BLITZ">Blitz</option>
                  <option value="CLASSICAL">Classical</option>
                </select>
              </div>
              <div className="settings-field-row">
                <label
                  htmlFor="goal-target-rating"
                  className="settings-field-label"
                >
                  Target rating (optional)
                </label>
                <input
                  id="goal-target-rating"
                  type="number"
                  min={400}
                  max={3500}
                  className="settings-input tabular-nums"
                  value={goalTargetRating}
                  onChange={(e) => setGoalTargetRating(e.target.value)}
                />
              </div>
            </div>
          ) : null}

          {goalKind === "FIDE_SELF_REPORTED" ? (
            <div className="settings-field-grid">
              <div className="settings-field-row">
                <label
                  htmlFor="goal-fide-rating"
                  className="settings-field-label"
                >
                  Self-reported FIDE rating
                </label>
                <input
                  id="goal-fide-rating"
                  type="number"
                  min={1000}
                  max={3000}
                  placeholder="e.g. 1900"
                  className="settings-input tabular-nums"
                  value={goalFideRating}
                  onChange={(e) => setGoalFideRating(e.target.value)}
                />
              </div>
              <div className="settings-field-row">
                <label
                  htmlFor="goal-fide-title"
                  className="settings-field-label"
                >
                  Self-reported FIDE title
                </label>
                <input
                  id="goal-fide-title"
                  type="text"
                  maxLength={12}
                  placeholder="e.g. CM, FM"
                  className="settings-input"
                  value={goalFideTitle}
                  onChange={(e) => setGoalFideTitle(e.target.value)}
                />
              </div>
            </div>
          ) : null}

          {goalKind === "TRAINING_DAYS" ? (
            <div className="settings-field-row">
              <label htmlFor="goal-note-input" className="settings-field-label">
                Personal training goal
              </label>
              <input
                id="goal-note-input"
                type="text"
                maxLength={120}
                placeholder="e.g. Deepen endgame calculation"
                className="settings-input"
                value={goalNote}
                onChange={(e) => setGoalNote(e.target.value)}
              />
            </div>
          ) : null}

          <div className="settings-row">
            <div className="settings-row-copy">
              <span className="settings-row-label" id="goal-weighting-label">
                Goal weighting in Today&apos;s plan
              </span>
              <span className="settings-row-hint">
                When enabled, Today&apos;s session plan weights skills toward
                this goal and states Goal weighting as a reason.
              </span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={goalWeighting}
              aria-labelledby="goal-weighting-label"
              className="settings-switch"
              data-testid="setting-goal-weighting"
              onClick={() => setGoalWeighting((prev) => !prev)}
            >
              <span className="settings-switch-thumb" aria-hidden="true" />
              <span className="settings-switch-text">
                {goalWeighting ? "On" : "Off"}
              </span>
            </button>
          </div>

          <div className="settings-actions-row">
            <button
              type="button"
              className="control-btn"
              disabled={goalBusy}
              data-testid="setting-goal-add"
              onClick={() => void handleCreateGoal()}
            >
              {goalBusy ? "Saving…" : "Add goal"}
            </button>
          </div>
        </div>

        {goalStatus ? (
          <div className="settings-feedback" role="status">
            {goalStatus}
          </div>
        ) : null}
      </div>

      <div className="settings-card">
        <h2 className="settings-section-title">Data ownership &amp; account</h2>

        {sessionIdentity?.kind === "GUEST" ? (
          <div
            className="settings-static-note"
            data-testid="setting-guest-notice"
          >
            <strong>Guest device storage:</strong> Your current history is
            stored under a device-bound guest credential. Clearing browser site
            data or switching devices will not carry it over until you claim
            your history with an account.
          </div>
        ) : null}

        <div className="settings-static-note">
          <strong>Account recovery:</strong> Account sign-in and recovery use
          passwordless email magic-link verification, independent of third-party
          OAuth providers.
        </div>

        <div className="settings-row">
          <div className="settings-row-copy">
            <span className="settings-row-label">Export your records</span>
            <span className="settings-row-hint">
              Download your calculation trees, annotations, sessions, goals, and
              resolved archive in one JSON file.
            </span>
          </div>
          <button
            type="button"
            className="control-btn"
            disabled={exportBusy}
            data-testid="setting-export-data"
            onClick={() => void handleExportData()}
          >
            {exportBusy ? "Exporting…" : "1-Click Export My Data (JSON)"}
          </button>
        </div>

        {exportStatus ? (
          <div className="settings-feedback" role="status">
            {exportStatus}
          </div>
        ) : null}
      </div>

      <div className="settings-card" data-testid="settings-billing">
        <h2 className="settings-section-title">Subscription (Polar)</h2>

        {entitlement ? (
          <div className="settings-billing-summary tabular-nums">
            <div className="settings-billing-tier">
              <span>Current plan:</span>
              <strong>{entitlement.tier}</strong>
              {entitlement.subscriptionStatus ? (
                <span className="settings-billing-badge">
                  {entitlement.subscriptionStatus}
                </span>
              ) : null}
            </div>
            <p className="settings-row-hint">
              Daily audits: {entitlement.features.dailyAuditsUsed} /{" "}
              {entitlement.features.dailyAuditLimit} · Daily imports:{" "}
              {entitlement.features.dailyImportsUsed} /{" "}
              {entitlement.features.dailyImportsLimit}
              {entitlement.currentPeriodEnd
                ? ` · Period ends ${formatShortDate(entitlement.currentPeriodEnd)}`
                : ""}
              {entitlement.cancelAtPeriodEnd ? " (cancels at period end)" : ""}
            </p>
          </div>
        ) : (
          <p className="settings-row-hint">
            Single-SKU Pro plan processed via Polar web checkout.
          </p>
        )}

        {plans.length > 0 ? (
          <div
            className="control-row"
            role="group"
            aria-label="Subscription cadence"
          >
            {plans.map((planItem) => {
              const key =
                planItem.planKey === "pro_annual"
                  ? "pro_annual"
                  : "pro_monthly";
              return (
                <button
                  key={planItem.planKey}
                  type="button"
                  className="control-btn tabular-nums"
                  aria-pressed={selectedPlanKey === key}
                  onClick={() => setSelectedPlanKey(key)}
                >
                  {planItem.tier} {planItem.cadence.toLowerCase()} ·{" "}
                  {formatPrice(planItem.amountCents, planItem.currency)}
                </button>
              );
            })}
          </div>
        ) : null}

        <div className="settings-actions-row">
          <button
            type="button"
            className="commit-submit-btn"
            disabled={billingBusy}
            data-testid="setting-billing-checkout"
            onClick={() => void handleStartCheckout()}
          >
            {billingBusy ? "Opening…" : "Subscribe via Web Checkout"}
          </button>
          <button
            type="button"
            className="control-btn"
            disabled={billingBusy}
            data-testid="setting-billing-portal"
            onClick={() => void handleOpenPortal()}
          >
            1-Click Manage / Cancel Subscription
          </button>
        </div>

        <p className="settings-row-hint">
          Manage billing details or cancel anytime directly through the Polar
          customer portal—never email-only.
        </p>

        {billingUrl ? (
          <div className="settings-feedback" role="status">
            <a
              href={billingUrl.url}
              target="_blank"
              rel="noopener noreferrer"
              className="settings-external-link"
            >
              {billingUrl.label} ↗
            </a>
          </div>
        ) : null}

        {billingStatus && !billingUrl ? (
          <div className="settings-feedback" role="status">
            {billingStatus}
          </div>
        ) : null}
      </div>
    </section>
  );
}
