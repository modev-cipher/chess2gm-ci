import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import {
  ApiClientError,
  claimGuestHistory,
  createAccountExport,
  createBillingPortal,
  createGoal,
  deleteGoal,
  eraseAccount,
  eraseGuestData,
  fetchAccountExport,
  fetchGoals,
  fetchPracticeLevel,
  makeCommandKey,
  revokeAllSessions,
  savePracticeLevel,
  updateWeeklyTarget,
} from "../api/client";
import type {
  ConsistencySummary,
  ExportJobView,
  GoalView,
  PracticeLevel,
  SessionState,
} from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { HomeBoardPicker } from "../features/settings/HomeBoardPicker";
import { Board } from "../components/Board";
import {
  Choice,
  ModeTiles,
  PipPicker,
  Switch,
  PLATFORM_OPTIONS,
} from "../components/Controls";
import { Button } from "../components/Button";
import { ErrorState } from "../components/ErrorState";
import { ERASURE_PHRASE } from "../components/SignInSheet";
import {
  clearPrincipalLocalState,
  loadWorkbenchPrefs,
  resetWorkbenchPrefs,
  saveWorkbenchPrefs,
  useWorkbenchPrefs,
  type BoardCoordsMode,
  type BoardSurfaceType,
  type BoardSwatch,
  type MotionPref,
  type MoveInputPref,
  type NotationStyle,
  type PieceSet,
  type WorkbenchPrefs,
} from "../features/capture/localStore";
import {
  CoordsArt,
  ModeArt,
  MoveInputArt,
  SettingsIcon,
} from "../features/settings/SettingsArt";
import { DAILY_REVIEW_CAP_OPTIONS } from "../features/study/studyPrefs";
import { modeLabel } from "../lib/format";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";
import { useMoreCue } from "../lib/useMoreCue";
import { swapOnPress } from "../lib/transition";
import { type ThemeMode, useTheme } from "../lib/theme";

type SettingsTab = "board" | "move" | "train" | "comfort" | "account";

const TABS: ReadonlyArray<{ id: SettingsTab; label: string; sub?: string }> = [
  {
    id: "board",
    label: "Board & pieces",
  },
  {
    id: "move",
    label: "Moving pieces",
    sub: "Pieces stay put while you calculate. This is how you enter a move.",
  },
  {
    id: "train",
    label: "Training",
  },
  {
    id: "comfort",
    label: "Comfort",
  },
  {
    id: "account",
    label: "Account",
  },
];

const BOARD_TYPES: ReadonlyArray<[BoardSurfaceType, string]> = [
  ["flat", "Flat"],
  ["wood", "Wood"],
  ["ebony", "Dark wood"],
];

const BOARD_COLOURS: ReadonlyArray<[BoardSwatch, string]> = [
  ["walnut", "Walnut"],
  ["tan", "Tan"],
  ["leaf", "Leaf green"],
  ["vinyl", "Club vinyl"],
  ["green", "Forest"],
  ["slate", "Slate"],
  ["diagram", "Diagram"],
];

const PIECE_SETS: ReadonlyArray<[PieceSet, string, string]> = [
  ["hall", "Hall", "Fine Staunton lines"],
  ["club", "Club", "Chunky, soft shading"],
  ["book", "Book", "Printed diagram style"],
];

const STRIP_PIECES = ["wK", "bQ", "wN", "bB", "wR", "bP"] as const;

const SESSION_LENGTHS = [15, 25, 45] as const;

const PRACTICE_LEVELS = [
  { value: "EASY", label: "Easy" },
  { value: "MEDIUM", label: "Medium" },
  { value: "HARD", label: "Hard" },
] as const;

const PREVIEW_FEN = "3r2k1/1p3ppp/8/8/3q4/1Q6/P4PPP/2R3K1 w - - 0 24";

function parseTab(search: string): SettingsTab {
  const raw = new URLSearchParams(search).get("tab");
  if (
    raw === "board" ||
    raw === "move" ||
    raw === "train" ||
    raw === "comfort" ||
    raw === "account"
  ) {
    return raw;
  }
  return "board";
}

function browserTimezone(): string {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
  } catch {
    return "UTC";
  }
}

const titleCase = (raw: unknown): string =>
  typeof raw === "string" && raw.length > 0
    ? raw.charAt(0) + raw.slice(1).toLowerCase().replace(/_/g, " ")
    : "";

function goalTitle(g: GoalView): string {
  const target = g.detail.targetRating;
  const days = g.detail.targetDays;
  if (g.kind === "ONLINE_RATING" && typeof target === "number") {
    const where = [
      titleCase(g.detail.platform),
      titleCase(g.detail.timeControl).toLowerCase(),
    ]
      .filter(Boolean)
      .join(" ");
    return `${where || "Online"} rating ${target}`;
  }
  if (typeof target === "number") return `${titleCase(g.kind)} ${target}`;
  if (typeof days === "number") return `${days} training days a week`;
  return g.label ?? titleCase(g.kind);
}

function goalSource(g: GoalView): string {
  if (g.latestOnlineRating) {
    return `Latest ${titleCase(g.latestOnlineRating.platform)} rating ${g.latestOnlineRating.rating}`;
  }
  if (g.kind === "ONLINE_RATING") return "No rating fetched yet";
  return g.label ?? "Self-reported";
}

function exportStatus(
  state: string,
  expiresAt: string | null | undefined,
): string {
  const until = expiresAt
    ? new Date(expiresAt).toLocaleString(undefined, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      })
    : null;
  switch (state) {
    case "READY":
      return until ? `Ready to download until ${until}` : "Ready to download";
    case "DOWNLOADED":
      return "Downloaded";
    case "EXPIRED":
      return "Expired. Create a new export.";
    default:
      return "Preparing your export";
  }
}

function SettingsRow({
  title,
  sub,
  icon,
  children,
}: {
  title: string;
  sub?: string | undefined;
  icon?: ReactNode | undefined;
  children: ReactNode;
}) {
  return (
    <div className="set-row">
      {icon}
      <div className="set-txt">
        <b>{title}</b>
        {sub ? <small>{sub}</small> : null}
      </div>
      <div className="set-ctl">{children}</div>
    </div>
  );
}

export function Settings({
  session,
  search,
  fixturePreset,
  onSessionRefresh,
  onSignIn,
  onSignOut,
}: {
  session: SessionState;
  search: string;
  fixturePreset: FixturePreset | null;
  onSessionRefresh: () => Promise<void>;
  onSignIn: () => void;
  onSignOut: () => Promise<void>;
}) {
  const activeTab = parseTab(search);
  const prefs = useWorkbenchPrefs();
  const [theme, setTheme] = useTheme();
  const tabRefs = useRef<
    Partial<Record<SettingsTab, HTMLButtonElement | null>>
  >({});
  const navRef = useRef<HTMLDivElement>(null);
  useMoreCue(navRef);

  const [goals, setGoals] = useState<GoalView[]>([]);
  const [consistency, setConsistency] = useState<ConsistencySummary | null>(
    null,
  );
  const [goalsLoading, setGoalsLoading] = useState(true);
  const [goalsError, setGoalsError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [addingGoal, setAddingGoal] = useState(false);
  const [goalKind, setGoalKind] = useState<
    "ONLINE_RATING" | "FIDE_SELF_REPORTED" | "TRAINING_DAYS"
  >("ONLINE_RATING");
  const [goalPlatform, setGoalPlatform] = useState<"LICHESS" | "CHESS_COM">(
    "LICHESS",
  );
  const [goalTc, setGoalTc] = useState("RAPID");
  const [goalTarget, setGoalTarget] = useState("1800");
  const [goalCurrent, setGoalCurrent] = useState("");
  const [goalDays, setGoalDays] = useState("4");
  const [goalWeighting, setGoalWeighting] = useState(true);
  const [busyGoal, setBusyGoal] = useState(false);
  const [busyWeekly, setBusyWeekly] = useState(false);
  const [vacationNote, setVacationNote] = useState<string | null>(null);

  const [exportJob, setExportJob] = useState<ExportJobView | null>(null);
  const [busyExport, setBusyExport] = useState(false);
  const [busyPortal, setBusyPortal] = useState(false);
  const [portalUrl, setPortalUrl] = useState<string | null>(null);
  const [storageUnavailable] = useState<boolean>(() => {
    if (typeof window === "undefined") return false;
    try {
      const k = "__c2gm_storage_probe__";
      window.localStorage.setItem(k, "1");
      window.localStorage.removeItem(k);
      return false;
    } catch {
      return true;
    }
  });
  const [practiceLevel, setPracticeLevel] = useState<PracticeLevel | undefined>(
    fixturePreset ? "MEDIUM" : undefined,
  );
  const [busyLevel, setBusyLevel] = useState(false);
  const [busyRevoke, setBusyRevoke] = useState(false);
  const [eraseTarget, setEraseTarget] = useState<
    "ACCOUNT" | "GUEST" | "PARKED" | null
  >(null);
  const [erasePhrase, setErasePhrase] = useState("");
  const [busyErase, setBusyErase] = useState(false);
  const [busyParked, setBusyParked] = useState(false);

  const updatePref = <K extends keyof WorkbenchPrefs>(
    key: K,
    value: WorkbenchPrefs[K],
  ) => {
    saveWorkbenchPrefs({ ...loadWorkbenchPrefs(), [key]: value });
  };

  const selectTab = (tab: SettingsTab) => {
    navigate(buildAppHref(`/settings?tab=${tab}`, search), { replace: true });
  };

  const handleTabKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    index: number,
  ) => {
    const len = TABS.length;
    let nextIdx: number | null = null;
    if (event.key === "ArrowDown" || event.key === "ArrowRight") {
      nextIdx = (index + 1) % len;
    } else if (event.key === "ArrowUp" || event.key === "ArrowLeft") {
      nextIdx = (index - 1 + len) % len;
    } else if (event.key === "Home") {
      nextIdx = 0;
    } else if (event.key === "End") {
      nextIdx = len - 1;
    }
    const nextTab = nextIdx === null ? undefined : TABS[nextIdx];
    if (!nextTab) return;
    event.preventDefault();
    selectTab(nextTab.id);
    tabRefs.current[nextTab.id]?.focus();
  };

  const loadGoals = useCallback(
    async (signal?: AbortSignal) => {
      setGoalsLoading(true);
      setGoalsError(null);
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../dev/fixtures");
        if (signal?.aborted) return;
        const data = fx.getFixtureSettingsData(fixturePreset);
        setGoals(data.goals);
        setConsistency(data.consistency);
        setGoalsLoading(false);
        return;
      }
      if (session.kind === "SIGNED_OUT") {
        setGoals([]);
        setConsistency(null);
        setGoalsLoading(false);
        return;
      }
      try {
        const res = await fetchGoals(signal);
        if (signal?.aborted) return;
        setGoals(res.goals);
        setConsistency(res.consistency);
      } catch (err) {
        if (signal?.aborted) return;
        setGoalsError(
          err instanceof ApiClientError
            ? err.message
            : "Could not load goals and weekly target.",
        );
      } finally {
        if (!signal?.aborted) setGoalsLoading(false);
      }
    },
    [session.kind, fixturePreset],
  );

  useEffect(() => {
    const controller = new AbortController();
    void loadGoals(controller.signal);
    return () => controller.abort();
  }, [loadGoals]);

  useEffect(() => {
    if (
      activeTab !== "train" ||
      session.kind === "SIGNED_OUT" ||
      (import.meta.env.DEV && fixturePreset)
    ) {
      return;
    }
    const controller = new AbortController();
    fetchPracticeLevel(controller.signal)
      .then((saved) => {
        if (!controller.signal.aborted) setPracticeLevel(saved.level);
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setNotice("Could not load your puzzle level.");
        }
      });
    return () => controller.abort();
  }, [activeTab, session.kind, fixturePreset]);

  const handlePracticeLevel = async (level: PracticeLevel) => {
    if (level === practiceLevel) return;
    if (import.meta.env.DEV && fixturePreset) {
      setPracticeLevel(level);
      return;
    }
    setNotice(null);
    setBusyLevel(true);
    try {
      const saved = await savePracticeLevel({
        commandKey: makeCommandKey("practice-level"),
        level,
      });
      setPracticeLevel(saved.level);
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not save your puzzle level.",
      );
    } finally {
      setBusyLevel(false);
    }
  };

  const handleWeeklyTarget = async (days: number | null) => {
    setVacationNote(null);
    if (import.meta.env.DEV && fixturePreset) {
      setConsistency((prev) => ({
        enabled: days !== null,
        currentTargetDays: days ?? prev?.currentTargetDays ?? 3,
        currentWeekActiveDays: prev?.currentWeekActiveDays ?? 0,
        currentStreakWeeks: prev?.currentStreakWeeks ?? 0,
        timezone: prev?.timezone ?? browserTimezone(),
        recentWeeks: prev?.recentWeeks ?? [],
      }));
      setNotice(
        days === null
          ? "Weekly goal paused for this week."
          : `Weekly target updated to ${days} ${days === 1 ? "day" : "days"}.`,
      );
      return;
    }
    if (session.kind === "SIGNED_OUT") {
      setVacationNote("Sign in to save weekly goal changes across devices.");
      return;
    }
    setNotice(null);
    setBusyWeekly(true);
    try {
      const targetDays =
        days ?? Math.min(7, Math.max(1, consistency?.currentTargetDays ?? 3));
      const res = await updateWeeklyTarget({
        targetDays,
        timezone: browserTimezone(),
        enabled: days !== null,
      });
      setConsistency(res.consistency);
      setNotice(
        days === null
          ? "Weekly goal paused — your streak won’t break while away."
          : `Weekly target updated to ${days} ${days === 1 ? "day" : "days"}.`,
      );
    } catch (err) {
      const msg =
        err instanceof ApiClientError
          ? err.message
          : "Could not save weekly target.";
      setVacationNote(msg);
      setNotice(msg);
    } finally {
      setBusyWeekly(false);
    }
  };

  const handleVacationPause = async () => {
    const isCurrentlyPaused = Boolean(consistency && !consistency.enabled);
    if (isCurrentlyPaused) {
      const resumeDays = Math.min(
        7,
        Math.max(1, consistency?.currentTargetDays ?? 3),
      );
      await handleWeeklyTarget(resumeDays);
    } else {
      await handleWeeklyTarget(null);
    }
  };

  const handleAddGoal = async (event: FormEvent) => {
    event.preventDefault();
    if (session.kind === "SIGNED_OUT") {
      onSignIn();
      return;
    }
    setNotice(null);
    setBusyGoal(true);
    try {
      let detail: Record<string, unknown>;
      if (goalKind === "ONLINE_RATING") {
        const targetRating = Number(goalTarget);
        if (!Number.isFinite(targetRating) || targetRating < 300) {
          setNotice("Enter a valid target rating (at least 300).");
          setBusyGoal(false);
          return;
        }
        detail = {
          platform: goalPlatform,
          timeControl: goalTc,
          targetRating: Math.round(targetRating),
        };
      } else if (goalKind === "FIDE_SELF_REPORTED") {
        const targetRating = Number(goalTarget);
        const currentRating = goalCurrent.trim() ? Number(goalCurrent) : null;
        if (!Number.isFinite(targetRating) || targetRating < 800) {
          setNotice("Enter a valid FIDE target rating.");
          setBusyGoal(false);
          return;
        }
        detail = {
          ...(currentRating && Number.isFinite(currentRating)
            ? { currentRating: Math.round(currentRating) }
            : {}),
          targetRating: Math.round(targetRating),
        };
      } else {
        const days = Math.min(
          7,
          Math.max(1, Math.round(Number(goalDays) || 3)),
        );
        detail = { targetDays: days };
      }

      await createGoal({
        kind: goalKind,
        detail,
        weightingEnabled: goalWeighting,
      });
      await loadGoals();
      setNotice("Goal saved.");
    } catch (err) {
      setNotice(
        err instanceof ApiClientError ? err.message : "Could not save goal.",
      );
    } finally {
      setBusyGoal(false);
    }
  };

  const handleDeleteGoal = async (goalId: string) => {
    setNotice(null);
    try {
      await deleteGoal(goalId);
      setGoals((prev) =>
        prev.map((g) =>
          g.goalId === goalId ? { ...g, endedAt: new Date().toISOString() } : g,
        ),
      );
      setNotice("Goal removed.");
    } catch (err) {
      setNotice(
        err instanceof ApiClientError ? err.message : "Could not remove goal.",
      );
    }
  };

  const handleRevokeAll = async () => {
    setBusyRevoke(true);
    setNotice(null);
    try {
      const res = await revokeAllSessions();
      setNotice(
        `Signed out of other sessions (${res.revokedSessions} revoked).`,
      );
      await onSessionRefresh();
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not revoke sessions right now.",
      );
    } finally {
      setBusyRevoke(false);
    }
  };

  const handleOpenBillingPortal = async () => {
    if (session.kind !== "ACCOUNT") {
      navigate(buildAppHref("/plan", search));
      return;
    }
    setBusyPortal(true);
    setNotice(null);
    try {
      const res = await createBillingPortal();
      let safe = false;
      try {
        const parsed = new URL(res.portalUrl);
        safe = parsed.protocol === "https:";
      } catch {
        safe = false;
      }
      if (!safe) {
        setNotice("Billing portal returned an unsafe redirect URL.");
        return;
      }
      setPortalUrl(res.portalUrl);
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not open billing portal right now.",
      );
    } finally {
      setBusyPortal(false);
    }
  };

  const handleCreateExport = async () => {
    setBusyExport(true);
    setNotice(null);
    if (import.meta.env.DEV && fixturePreset) {
      setExportJob({
        exportId: "fx-export-1",
        state: "READY",
        expiresAt: "2026-11-27T12:00:00Z",
        manifest: { itemCount: 4 },
      });
      setBusyExport(false);
      return;
    }
    try {
      const job = await createAccountExport();
      setExportJob(job);
      setNotice("Export archive prepared. You can download it once.");
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not create export archive.",
      );
    } finally {
      setBusyExport(false);
    }
  };

  const handleDownloadExport = async () => {
    if (!exportJob) return;
    setBusyExport(true);
    setNotice(null);
    try {
      const downloaded =
        import.meta.env.DEV && fixturePreset
          ? {
              ...exportJob,
              state: "DOWNLOADED",
              downloadedAt: new Date().toISOString(),
              archive: { exported: true, exportId: exportJob.exportId },
            }
          : await fetchAccountExport(exportJob.exportId);
      setExportJob(downloaded);
      const payload = downloaded.archive ?? downloaded;
      const blob = new Blob([JSON.stringify(payload, null, 2)], {
        type: "application/json",
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `chess2gm-export-${exportJob.exportId}.json`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      setNotice("Export downloaded.");
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not download the export archive.",
      );
    } finally {
      setBusyExport(false);
    }
  };

  const handleErase = async (event: FormEvent) => {
    event.preventDefault();
    if (!eraseTarget) return;
    if (erasePhrase.trim() !== ERASURE_PHRASE) {
      setNotice(`Type "${ERASURE_PHRASE}" to confirm erasure.`);
      return;
    }
    setBusyErase(true);
    setNotice(null);
    try {
      if (eraseTarget === "ACCOUNT") {
        await eraseAccount(erasePhrase.trim());
      } else {
        await eraseGuestData(erasePhrase.trim());
      }
      clearPrincipalLocalState(null, {
        eraseLinkedHandles: true,
        broadcast: true,
      });
      const target = eraseTarget;
      setEraseTarget(null);
      setErasePhrase("");
      await onSessionRefresh();
      if (target === "PARKED") {
        setNotice("Guest history deleted.");
      } else {
        navigate("/", { replace: true });
      }
    } catch (err) {
      setNotice(
        err instanceof ApiClientError ? err.message : "Could not erase data.",
      );
    } finally {
      setBusyErase(false);
    }
  };

  const handleAttachParked = async () => {
    setBusyParked(true);
    setNotice(null);
    try {
      await claimGuestHistory();
      await onSessionRefresh();
      setNotice("Guest history attached to your account.");
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not attach the guest history.",
      );
    } finally {
      setBusyParked(false);
    }
  };

  const handleRestoreDefaults = () => {
    resetWorkbenchPrefs();
    setTheme("system");
  };

  const activeTabMeta = TABS.find((t) => t.id === activeTab) ?? TABS[0]!;
  const activeGoals = goals.filter((g) => g.endedAt === null);

  const boardTypeLabel =
    BOARD_TYPES.find(([id]) => id === prefs.boardType)?.[1] ?? "Wood";
  const boardColourLabel =
    BOARD_COLOURS.find(([id]) => id === prefs.boardTheme)?.[1] ?? "Walnut";
  const pieceSetLabel =
    PIECE_SETS.find(([id]) => id === prefs.pieceSet)?.[1] ?? "Hall";
  const boardCaption =
    prefs.boardType === "flat"
      ? `Flat ${boardColourLabel.toLowerCase()}`
      : boardTypeLabel;

  return (
    <div className="scr sb-page st">
      <AppBar
        variant="app"
        current="settings"
        session={session}
        search={search}
        consistency={consistency}
        onSignIn={onSignIn}
        onSignOut={() => void onSignOut()}
      />

      {storageUnavailable ? (
        <div className="notice-bar" role="status">
          <p>
            Browser storage is unavailable. Preferences will apply for this
            session only.
          </p>
        </div>
      ) : null}

      {notice ? (
        <div className="notice-bar" role="status">
          <p>{notice}</p>
        </div>
      ) : null}

      <main className="sb-main">
        <header className="st-top">
          <h1>Settings</h1>
        </header>

        <div className="set-grid">
          <div
            ref={navRef}
            className="set-nav"
            role="tablist"
            aria-label="Settings"
            aria-orientation="vertical"
          >
            {TABS.map((tab, index) => (
              <button
                key={tab.id}
                ref={(el) => {
                  tabRefs.current[tab.id] = el;
                }}
                type="button"
                role="tab"
                id={`tab-${tab.id}`}
                aria-controls="panel"
                aria-selected={activeTab === tab.id}
                tabIndex={activeTab === tab.id ? 0 : -1}
                onClick={(e) => swapOnPress(e, () => selectTab(tab.id))}
                onKeyDown={(e) => handleTabKeyDown(e, index)}
              >
                {tab.label}
              </button>
            ))}
          </div>

          <section
            className="set-panel"
            data-part
            id="panel"
            role="tabpanel"
            aria-labelledby={`tab-${activeTabMeta.id}`}
            data-tab={activeTabMeta.id}
          >
            <header className="set-head">
              <h2>{activeTabMeta.label}</h2>
              {activeTabMeta.sub ? <p>{activeTabMeta.sub}</p> : null}
            </header>

            {activeTab === "board" ? (
              <div className="set-split">
                <div>
                  <SettingsRow title="Where do you usually play?">
                    <HomeBoardPicker label="Where do you usually play?" />
                  </SettingsRow>

                  <SettingsRow title="Board">
                    <div className="vts" role="group" aria-label="Board">
                      {BOARD_TYPES.map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className="vt bt"
                          aria-pressed={prefs.boardType === id}
                          onClick={() => updatePref("boardType", id)}
                        >
                          <span
                            className="bt-b"
                            data-board-type={id}
                            data-board={prefs.boardTheme}
                            aria-hidden="true"
                          >
                            <Board fen={PREVIEW_FEN} label="" />
                          </span>
                          <span className="vt-l">{label}</span>
                        </button>
                      ))}
                    </div>
                  </SettingsRow>

                  <SettingsRow
                    title="Flat colors"
                    sub={
                      prefs.boardType === "flat"
                        ? undefined
                        : "Picking one switches to the flat board."
                    }
                  >
                    <div
                      className="sw-row"
                      role="group"
                      aria-label="Flat colors"
                    >
                      {BOARD_COLOURS.map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className="sw"
                          data-board-type="flat"
                          data-board={id}
                          aria-pressed={
                            prefs.boardType === "flat" &&
                            prefs.boardTheme === id
                          }
                          onClick={() => {
                            saveWorkbenchPrefs({
                              ...loadWorkbenchPrefs(),
                              boardTheme: id,
                              boardType: "flat",
                            });
                          }}
                        >
                          <i />
                          <i />
                          {label}
                        </button>
                      ))}
                    </div>
                  </SettingsRow>

                  <SettingsRow title="Pieces">
                    <div
                      className="vts ps-row"
                      role="group"
                      aria-label="Pieces"
                    >
                      {PIECE_SETS.map(([id, label, desc]) => (
                        <button
                          key={id}
                          type="button"
                          className="vt ps"
                          aria-pressed={prefs.pieceSet === id}
                          onClick={() => updatePref("pieceSet", id)}
                        >
                          <span className="ps-strip" aria-hidden="true">
                            {STRIP_PIECES.map((piece) => (
                              <i key={piece}>
                                <img
                                  src={`/pieces/${id}/${piece}.svg`}
                                  alt=""
                                />
                              </i>
                            ))}
                          </span>
                          <span className="vt-l">
                            {label}
                            <small>{desc}</small>
                          </span>
                        </button>
                      ))}
                    </div>
                  </SettingsRow>

                  <SettingsRow title="Coordinates">
                    <div className="vts" role="group" aria-label="Coordinates">
                      {(
                        [
                          ["frame", "On the frame"],
                          ["inside", "Inside"],
                          ["none", "Off"],
                        ] as ReadonlyArray<[BoardCoordsMode, string]>
                      ).map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className="vt"
                          aria-pressed={prefs.coordsMode === id}
                          onClick={() => updatePref("coordsMode", id)}
                        >
                          <CoordsArt mode={id} boardType={prefs.boardType} />
                          <span className="vt-l">{label}</span>
                        </button>
                      ))}
                    </div>
                  </SettingsRow>

                  <SettingsRow title="Notation">
                    <div className="vts" role="group" aria-label="Notation">
                      {(
                        [
                          ["figurine", "Figurines"],
                          ["letters", "Letters"],
                        ] as ReadonlyArray<[NotationStyle, string]>
                      ).map(([id, label]) => (
                        <button
                          key={id}
                          type="button"
                          className="vt"
                          aria-pressed={prefs.notationStyle === id}
                          onClick={() => updatePref("notationStyle", id)}
                        >
                          {id === "figurine" ? (
                            <span className="nt mono" aria-hidden="true">
                              2.
                              <img
                                src={`/pieces/${prefs.pieceSet}/wN.svg`}
                                alt=""
                              />
                              f3
                            </span>
                          ) : (
                            <span className="nt mono" aria-hidden="true">
                              2.Nf3
                            </span>
                          )}
                          <span className="vt-l">{label}</span>
                        </button>
                      ))}
                    </div>
                  </SettingsRow>
                </div>

                <aside className="set-prev" aria-label="Preview">
                  <figure className="sp">
                    <Board fen={PREVIEW_FEN} label="Board preview" />
                    <figcaption>
                      {prefs.notationStyle === "figurine" ? (
                        <>
                          24.
                          <img
                            className="sp-fig"
                            src={`/pieces/${prefs.pieceSet}/wQ.svg`}
                            alt="queen"
                          />
                          f3
                        </>
                      ) : (
                        "24.Qf3"
                      )}
                      , {boardCaption.toLowerCase()}, {pieceSetLabel} pieces
                    </figcaption>
                  </figure>
                </aside>
              </div>
            ) : null}

            {activeTab === "move" ? (
              <div>
                <SettingsRow
                  title="Move input"
                  sub="Strict OTB always asks for both squares."
                >
                  <div className="vts" role="group" aria-label="Move input">
                    {(
                      [
                        ["both", "Drag or tap"],
                        ["click", "Tap squares"],
                        ["drag", "Drag pieces"],
                      ] as ReadonlyArray<[MoveInputPref, string]>
                    ).map(([id, label]) => (
                      <button
                        key={id}
                        type="button"
                        className="vt"
                        aria-pressed={prefs.moveInput === id}
                        onClick={() => updatePref("moveInput", id)}
                      >
                        <MoveInputArt mode={id} />
                        <span className="vt-l">{label}</span>
                      </button>
                    ))}
                  </div>
                </SettingsRow>

                <SettingsRow
                  icon={<SettingsIcon name="tap" />}
                  title="Tap an empty square"
                  sub="If only one piece can go there, that move is recorded. Not in Strict OTB."
                >
                  <Switch
                    label="Tap an empty square"
                    checked={prefs.destFirst}
                    onChange={(next) => updatePref("destFirst", next)}
                  />
                </SettingsRow>
              </div>
            ) : null}

            {activeTab === "train" ? (
              <div>
                <SettingsRow title="Default mode">
                  <ModeTiles
                    value={prefs.defaultMode}
                    onChange={(next) => updatePref("defaultMode", next)}
                  />
                </SettingsRow>

                <SettingsRow
                  title="Puzzle level"
                  sub={
                    session.kind === "SIGNED_OUT" && !fixturePreset
                      ? "Sign in to choose a level."
                      : "Some easier and harder ones are always mixed in."
                  }
                >
                  <Choice
                    label="Puzzle level"
                    value={practiceLevel}
                    onChange={(next) => void handlePracticeLevel(next)}
                    options={PRACTICE_LEVELS}
                    disabled={busyLevel || !practiceLevel}
                  />
                </SettingsRow>

                <SettingsRow title="Session length">
                  <Choice
                    label="Session length"
                    value={prefs.sessionMinutes}
                    onChange={(next) => updatePref("sessionMinutes", next)}
                    options={SESSION_LENGTHS.map((minutes) => ({
                      value: minutes,
                      label: `${minutes} min`,
                    }))}
                  />
                </SettingsRow>

                <SettingsRow
                  title="Daily review cap"
                  sub="The rest wait for another day."
                >
                  <Choice
                    label="Daily review cap"
                    value={prefs.dailyReviewCap}
                    onChange={(next) => updatePref("dailyReviewCap", next)}
                    options={DAILY_REVIEW_CAP_OPTIONS.map((opt) => ({
                      value: opt.value,
                      label: opt.label,
                      testId: `setting-daily-cap-${opt.id}`,
                    }))}
                  />
                </SettingsRow>

                <SettingsRow
                  title="Weekly goal"
                  sub="Any finished position counts as a day."
                >
                  <PipPicker
                    label="Weekly target"
                    max={7}
                    value={
                      consistency?.enabled
                        ? (consistency.currentTargetDays ?? 3)
                        : 0
                    }
                    onChange={(days) => void handleWeeklyTarget(days)}
                    unit={(n) =>
                      n === 1 ? "1 day a week" : `${n} days a week`
                    }
                    disabled={busyWeekly || goalsLoading}
                    testIdPrefix="setting-weekly-target"
                  />
                </SettingsRow>

                <SettingsRow
                  title="Pause the weekly goal"
                  sub={
                    session.kind === "SIGNED_OUT" && !fixturePreset
                      ? "Sign in to use a weekly goal."
                      : consistency && !consistency.enabled
                        ? "Paused while you’re away."
                        : "For holidays and rest weeks."
                  }
                >
                  <div className="set-switch-stack">
                    <Switch
                      label="Pause the weekly goal"
                      checked={Boolean(consistency && !consistency.enabled)}
                      onChange={() => void handleVacationPause()}
                      data-testid="setting-vacation-pause"
                      disabled={
                        busyWeekly ||
                        goalsLoading ||
                        (session.kind === "SIGNED_OUT" && !fixturePreset)
                      }
                    />
                    {vacationNote ? (
                      <p className="set-inline-note" role="status">
                        {vacationNote}
                      </p>
                    ) : null}
                  </div>
                </SettingsRow>

                <SettingsRow title="Hide streaks">
                  <Switch
                    label="Hide streaks and weekly dots"
                    checked={prefs.hideStreaks}
                    onChange={(next) => updatePref("hideStreaks", next)}
                    data-testid="setting-hide-streaks"
                  />
                </SettingsRow>

                <SettingsRow title="Hide ratings">
                  <Switch
                    label="Hide rating numbers"
                    checked={prefs.hideRatings}
                    onChange={(next) => updatePref("hideRatings", next)}
                    data-testid="setting-hide-ratings"
                  />
                </SettingsRow>

                <SettingsRow
                  title="Goals"
                  sub="Shown on Progress. Not a promise."
                >
                  <div className="set-goal">
                    {goalsError ? (
                      <ErrorState
                        title="Could not load goals"
                        message={goalsError}
                        onRetry={() => void loadGoals()}
                      />
                    ) : session.kind === "SIGNED_OUT" ? (
                      <p className="set-goal-s">
                        Start as a guest or sign in to save goals.
                      </p>
                    ) : (
                      <>
                        {activeGoals.length > 0 ? (
                          <ul className="set-goal-list">
                            {activeGoals.map((g) => (
                              <li key={g.goalId} className="set-goal-item">
                                <div>
                                  <b>{goalTitle(g)}</b>
                                  <small>{goalSource(g)}</small>
                                </div>
                                <Button
                                  size="sm"
                                  variant="quiet"
                                  onClick={() =>
                                    void handleDeleteGoal(g.goalId)
                                  }
                                >
                                  Remove
                                </Button>
                              </li>
                            ))}
                          </ul>
                        ) : null}

                        {addingGoal ? (
                          <form
                            className="set-goal-form"
                            onSubmit={(e) => void handleAddGoal(e)}
                          >
                            <Choice
                              label="Goal type"
                              value={goalKind}
                              onChange={setGoalKind}
                              options={[
                                {
                                  value: "ONLINE_RATING",
                                  label: "Online rating",
                                },
                                {
                                  value: "FIDE_SELF_REPORTED",
                                  label: "FIDE rating",
                                },
                                {
                                  value: "TRAINING_DAYS",
                                  label: "Training days",
                                },
                              ]}
                            />

                            {goalKind === "ONLINE_RATING" ? (
                              <>
                                <Choice
                                  label="Platform"
                                  value={goalPlatform}
                                  onChange={setGoalPlatform}
                                  options={PLATFORM_OPTIONS}
                                />
                                <Choice
                                  label="Time control"
                                  value={goalTc}
                                  onChange={setGoalTc}
                                  options={[
                                    { value: "RAPID", label: "Rapid" },
                                    { value: "BLITZ", label: "Blitz" },
                                    { value: "CLASSICAL", label: "Classical" },
                                  ]}
                                />
                                <label className="set-num">
                                  <span>Target rating</span>
                                  <input
                                    type="number"
                                    inputMode="numeric"
                                    min={300}
                                    max={3600}
                                    value={goalTarget}
                                    onChange={(e) =>
                                      setGoalTarget(e.target.value)
                                    }
                                  />
                                </label>
                              </>
                            ) : null}

                            {goalKind === "FIDE_SELF_REPORTED" ? (
                              <div className="set-num-row">
                                <label className="set-num">
                                  <span>Your FIDE rating now</span>
                                  <input
                                    type="number"
                                    inputMode="numeric"
                                    min={800}
                                    max={2900}
                                    placeholder="Optional"
                                    value={goalCurrent}
                                    onChange={(e) =>
                                      setGoalCurrent(e.target.value)
                                    }
                                  />
                                </label>
                                <label className="set-num">
                                  <span>Target rating</span>
                                  <input
                                    type="number"
                                    inputMode="numeric"
                                    min={800}
                                    max={2900}
                                    value={goalTarget}
                                    onChange={(e) =>
                                      setGoalTarget(e.target.value)
                                    }
                                  />
                                </label>
                              </div>
                            ) : null}

                            {goalKind === "TRAINING_DAYS" ? (
                              <label className="set-num">
                                <span>Days per week</span>
                                <input
                                  type="number"
                                  inputMode="numeric"
                                  min={1}
                                  max={7}
                                  value={goalDays}
                                  onChange={(e) => setGoalDays(e.target.value)}
                                />
                              </label>
                            ) : null}

                            <div className="set-goal-weight">
                              <span className="set-goal-weight-lbl">
                                Let this goal shape daily positions
                              </span>
                              <Switch
                                label="Let this goal shape daily positions"
                                checked={goalWeighting}
                                onChange={(next) => setGoalWeighting(next)}
                              />
                            </div>

                            <div className="row-actions">
                              <Button
                                type="submit"
                                variant="primary"
                                disabled={busyGoal}
                              >
                                {busyGoal ? "Saving goal…" : "Add goal"}
                              </Button>
                            </div>
                          </form>
                        ) : (
                          <Button size="sm" onClick={() => setAddingGoal(true)}>
                            Add a goal
                          </Button>
                        )}
                      </>
                    )}
                  </div>
                </SettingsRow>
              </div>
            ) : null}

            {activeTab === "comfort" ? (
              <div>
                <SettingsRow title="Theme">
                  <div className="vts" role="group" aria-label="Theme">
                    {(
                      [
                        ["system", "System", "th-system"],
                        ["dark", "Dark", "th-dark"],
                        ["light", "Light", "th-light"],
                      ] as ReadonlyArray<[ThemeMode, string, string]>
                    ).map(([id, label, cls]) => (
                      <button
                        key={id}
                        type="button"
                        className="vt"
                        data-testid={`setting-theme-${id}`}
                        aria-pressed={theme === id}
                        onClick={() => setTheme(id)}
                      >
                        <span className={`th ${cls}`} aria-hidden="true">
                          <i />
                          <i />
                          <i />
                        </span>
                        <span className="vt-l">{label}</span>
                      </button>
                    ))}
                  </div>
                </SettingsRow>

                <SettingsRow
                  icon={<SettingsIcon name="motion" />}
                  title="Motion"
                  sub="System follows your device."
                >
                  <Choice
                    label="Motion"
                    value={prefs.motionPref}
                    onChange={(next) => updatePref("motionPref", next)}
                    options={[
                      { value: "system", label: "System" },
                      { value: "off", label: "Off" },
                    ]}
                  />
                </SettingsRow>

                <SettingsRow
                  icon={<SettingsIcon name="eye" />}
                  title="Eye breaks"
                  sub="Every 20 minutes, between positions."
                >
                  <Switch
                    label="Eye breaks"
                    checked={prefs.eyeBreaks}
                    onChange={(next) => updatePref("eyeBreaks", next)}
                  />
                </SettingsRow>

                {prefs.eyeBreaks ? (
                  <div className="eb" aria-hidden="true">
                    <div className="eb-in">
                      <span className="eb-w eb-w-2">
                        <i />
                        <i />
                        <small className="mono">20 min</small>
                      </span>
                      <span className="eb-b">look away for 20 s</span>
                      <span className="eb-w eb-w-1">
                        <i />
                      </span>
                    </div>
                  </div>
                ) : null}

                <SettingsRow
                  icon={<SettingsIcon name="clock" />}
                  title="Thinking clock"
                >
                  <Switch
                    label="Thinking clock"
                    checked={prefs.showClock}
                    onChange={(next) => updatePref("showClock", next)}
                  />
                </SettingsRow>

                <SettingsRow
                  icon={<SettingsIcon name="sound" />}
                  title="Sounds"
                  sub="A soft tick for each move. Never right or wrong."
                >
                  <Switch
                    label="Sounds"
                    checked={prefs.soundEnabled}
                    onChange={(next) => updatePref("soundEnabled", next)}
                    data-testid="setting-sound"
                  />
                </SettingsRow>

                <SettingsRow
                  icon={<SettingsIcon name="haptic" />}
                  title="Haptics"
                  sub="Mobile app only."
                >
                  <Switch
                    label="Haptics"
                    checked={prefs.hapticsEnabled}
                    onChange={(next) => updatePref("hapticsEnabled", next)}
                    data-testid="setting-haptics"
                  />
                </SettingsRow>

                <div className="set-reset">
                  <Button size="sm" onClick={handleRestoreDefaults}>
                    Restore defaults
                  </Button>
                </div>
              </div>
            ) : null}

            {activeTab === "account" ? (
              <div>
                {session.kind === "SIGNED_OUT" ? (
                  <div className="state-box">
                    <h3>You are signed out</h3>
                    <p>
                      Sign in to manage account sessions, exports, or erasure.
                    </p>
                    <Button variant="primary" onClick={onSignIn}>
                      Sign in
                    </Button>
                  </div>
                ) : (
                  <div>
                    <SettingsRow
                      title="Session"
                      sub={
                        session.kind === "ACCOUNT"
                          ? `Signed in, ${session.tier === "PRO" ? "Pro" : "Free"} plan`
                          : "Guest device session (local browser cookie only)"
                      }
                    >
                      {session.kind === "ACCOUNT" ? (
                        <Button onClick={() => void onSignOut()}>
                          Sign out
                        </Button>
                      ) : (
                        <Button variant="primary" onClick={onSignIn}>
                          Sign in / Create account
                        </Button>
                      )}
                    </SettingsRow>

                    {session.kind === "ACCOUNT" && session.guestSetAside ? (
                      <SettingsRow
                        title="Guest history kept apart"
                        sub="On this browser only. Comes back when you sign out."
                      >
                        <div className="row-actions">
                          <Button
                            disabled={busyParked}
                            onClick={() => void handleAttachParked()}
                          >
                            {busyParked ? "Attaching…" : "Attach to account"}
                          </Button>
                          <Button
                            variant="quiet"
                            disabled={busyParked}
                            onClick={() =>
                              setEraseTarget((t) =>
                                t === "PARKED" ? null : "PARKED",
                              )
                            }
                          >
                            {eraseTarget === "PARKED" ? "Cancel" : "Delete…"}
                          </Button>
                        </div>
                      </SettingsRow>
                    ) : null}

                    {session.kind === "ACCOUNT" ? (
                      <SettingsRow
                        title="Sign out everywhere"
                        sub="Revokes all active sessions across devices"
                      >
                        <Button
                          disabled={busyRevoke}
                          onClick={() => void handleRevokeAll()}
                        >
                          {busyRevoke ? "Revoking…" : "Sign out everywhere"}
                        </Button>
                      </SettingsRow>
                    ) : null}

                    <SettingsRow
                      title="Export data"
                      sub={
                        exportJob
                          ? exportStatus(exportJob.state, exportJob.expiresAt)
                          : "Creates a one-time JSON archive of your runs, audits, games, repertoire, and settings"
                      }
                    >
                      <div className="row-actions">
                        <Button
                          data-testid="setting-export-data"
                          disabled={busyExport}
                          onClick={() => void handleCreateExport()}
                        >
                          {busyExport ? "Working…" : "Create export"}
                        </Button>
                        {exportJob ? (
                          <Button
                            variant="primary"
                            disabled={busyExport || exportJob.state !== "READY"}
                            onClick={() => void handleDownloadExport()}
                          >
                            {exportJob.state === "DOWNLOADED"
                              ? "Downloaded"
                              : "Download archive"}
                          </Button>
                        ) : null}
                      </div>
                    </SettingsRow>

                    <SettingsRow
                      title="Subscription & billing"
                      sub="Manage your plan, view invoices, or cancel directly via Polar."
                    >
                      <div className="row-actions">
                        <Button
                          variant="quiet"
                          data-testid="setting-billing-portal"
                          disabled={busyPortal}
                          onClick={() => void handleOpenBillingPortal()}
                        >
                          {busyPortal
                            ? "Opening portal…"
                            : "Manage plan & billing"}
                        </Button>
                        {portalUrl ? (
                          <a
                            href={portalUrl}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="sb-link"
                          >
                            Open Polar customer portal
                          </a>
                        ) : null}
                      </div>
                    </SettingsRow>

                    <SettingsRow
                      title={
                        session.kind === "ACCOUNT"
                          ? "Erase account and all data"
                          : "Erase guest data"
                      }
                      sub="Permanently deletes runs, audits, imported games, baselines, repertoire, kept items, and exports. Cannot be undone."
                    >
                      <Button
                        variant="quiet"
                        onClick={() => {
                          const own =
                            session.kind === "ACCOUNT" ? "ACCOUNT" : "GUEST";
                          setEraseTarget((t) => (t === own ? null : own));
                        }}
                      >
                        {eraseTarget === "ACCOUNT" || eraseTarget === "GUEST"
                          ? "Cancel"
                          : "Erase data…"}
                      </Button>
                    </SettingsRow>
                  </div>
                )}

                {eraseTarget && session.kind !== "SIGNED_OUT" ? (
                  <form
                    className="state-box"
                    onSubmit={(e) => void handleErase(e)}
                    role="region"
                    aria-label="Confirm permanent erasure"
                  >
                    <h3>
                      {eraseTarget === "ACCOUNT"
                        ? "Erase your account?"
                        : eraseTarget === "PARKED"
                          ? "Delete the guest history kept apart?"
                          : "Erase guest data?"}
                    </h3>
                    <p>
                      {eraseTarget === "PARKED"
                        ? "Deletes the guest runs, submissions, audits and kept positions on this browser. Your account is not touched. This cannot be undone."
                        : "This permanently deletes your training runs, submissions, audits, imported games, game baselines, repertoire moves, goals, kept positions, and exports. This cannot be undone."}
                    </p>
                    <div className="fld fld-erase">
                      <label htmlFor="erase-confirm-input">
                        Type <span className="mono">{ERASURE_PHRASE}</span> to
                        proceed
                      </label>
                      <input
                        id="erase-confirm-input"
                        type="text"
                        value={erasePhrase}
                        placeholder={ERASURE_PHRASE}
                        onChange={(e) => setErasePhrase(e.target.value)}
                        disabled={busyErase}
                      />
                    </div>
                    <div className="row-actions">
                      <Button
                        type="submit"
                        variant="primary"
                        disabled={
                          busyErase || erasePhrase.trim() !== ERASURE_PHRASE
                        }
                      >
                        {busyErase ? "Erasing…" : "Permanently erase"}
                      </Button>
                      <Button
                        variant="quiet"
                        onClick={() => {
                          setEraseTarget(null);
                          setErasePhrase("");
                        }}
                      >
                        Keep my data
                      </Button>
                    </div>
                  </form>
                ) : null}
              </div>
            ) : null}
          </section>
        </div>

        <footer className="st-foot">
          <a
            href={buildAppHref("/about", search)}
            className="st-about-link"
            onClick={(event) => {
              if (
                event.metaKey ||
                event.ctrlKey ||
                event.shiftKey ||
                event.altKey ||
                event.button !== 0
              ) {
                return;
              }
              event.preventDefault();
              navigate(buildAppHref("/about", search));
            }}
          >
            Open-source notices &amp; about
          </a>
        </footer>
      </main>
    </div>
  );
}
