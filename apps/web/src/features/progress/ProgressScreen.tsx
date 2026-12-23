import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  GameMeasures,
  HomeView,
  ProgressSummaryResponse,
  ProgressionResponse,
  RealGameProgressArea,
} from "@chess2gm/contracts";
import { Link } from "../../app/RouterContext";
import {
  createApiPort,
  isFixtureQuery,
  type ApiPort,
} from "../../platform/api";
import {
  LocalStoragePreferences,
  PREFERENCE_KEYS,
  type PreferencesPort,
} from "../../platform/preferences";
import { MODE_LABELS } from "../capture/visual.policy";
import {
  GAME_PLATFORM_LABELS,
  TIME_CONTROL_LABELS,
  filterGamesList,
} from "../games/games.state";
import {
  DEPTH_LABELS,
  SKILL_LABELS,
  computeRollingConsistencyRatio,
} from "../home/home.state";
import {
  computeLongestStreakWeeks,
  formatAreaLabel,
  formatBoundedRate,
  formatFaultFamilyLabel,
  formatMeasureValue,
  formatPendingAbandonedLine,
  formatPeriodRange,
  formatPracticeSkillBand,
  formatShortDateLabel,
  formatTimeSpentMs,
  formatVerdictLabel,
  isProvisionalEstimate,
  summarizeGameMeasures,
  type GameDiagnosticsSummary,
} from "./progress.state";

export interface ProgressScreenProps {
  readonly api?: ApiPort;
  readonly preferences?: PreferencesPort;
}

const REASON_PROSE: Readonly<Record<string, string>> = {
  WITHIN_MEASUREMENT_ERROR: "Difference is within measurement uncertainty.",
  BELOW_MIN_SAMPLE: "More games or items are needed before comparing.",
  NO_BASELINE: "No baseline period recorded yet.",
  RECOMPUTING_CONFIG: "Engine configuration recomputation is in progress.",
  PRACTICE_ACTIVITY_ONLY: "Practice activity only.",
};

function formatReasonLabel(reason: string | null): string | null {
  if (!reason) return null;
  return REASON_PROSE[reason] ?? reason.toLowerCase().replace(/_/g, " ");
}

function formatEstimateRange(
  estimate: ProgressionResponse["modes"][number]["estimate"]["decision"],
): string {
  if (estimate.estimate === null) {
    return `${estimate.assessedSample} / ${estimate.minSample} assessed`;
  }
  const pct = Math.round(estimate.estimate * 100);
  if (estimate.intervalLow !== null && estimate.intervalHigh !== null) {
    return `${pct}% (95% range: ${Math.round(estimate.intervalLow * 100)}%–${Math.round(estimate.intervalHigh * 100)}%, n=${estimate.assessedSample})`;
  }
  return `${pct}% (n=${estimate.assessedSample})`;
}

export function ProgressScreen({ api, preferences }: ProgressScreenProps) {
  const apiPort = useMemo(() => api ?? createApiPort(), [api]);
  const prefsPort = useMemo(
    () => preferences ?? new LocalStoragePreferences(),
    [preferences],
  );

  const [summary, setSummary] = useState<ProgressSummaryResponse | null>(null);
  const [progression, setProgression] = useState<ProgressionResponse | null>(
    null,
  );
  const [home, setHome] = useState<HomeView | null>(null);
  const [gameDiagnostics, setGameDiagnostics] =
    useState<GameDiagnosticsSummary | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [hideStreaks] = useState<boolean>(
    () => prefsPort.get<boolean>(PREFERENCE_KEYS.hideStreaks) ?? false,
  );
  const [hideRatings] = useState<boolean>(
    () => prefsPort.get<boolean>(PREFERENCE_KEYS.hideRatings) ?? false,
  );

  const mountedRef = useRef(true);
  const loadSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const loadProgress = useCallback(async () => {
    const seq = ++loadSeqRef.current;
    setLoading(true);
    setLoadError(null);
    try {
      const sessionRes = await apiPort.ensureSession();
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!sessionRes.ok) {
        setLoadError(
          `Could not initialize workspace session (${sessionRes.error.code}).`,
        );
        return;
      }

      const [summaryRes, progRes, homeRes, gamesRes] = await Promise.all([
        apiPort.getProgressSummary(),
        apiPort.getProgression(),
        apiPort.getHome(),
        apiPort.listGames({ limit: 20 }),
      ]);
      if (!mountedRef.current || seq !== loadSeqRef.current) return;

      if (!summaryRes.ok) {
        setLoadError(
          `Could not load progress summary (${summaryRes.error.code}).`,
        );
        return;
      }
      if (!progRes.ok) {
        setLoadError(`Could not load progression (${progRes.error.code}).`);
        return;
      }

      setSummary(summaryRes.data);
      setProgression(progRes.data);
      setHome(homeRes.ok ? homeRes.data : null);

      if (gamesRes.ok) {
        const eligibleGames = filterGamesList(gamesRes.data.games, {
          excludeBulletAndAborts: true,
        });
        const readyGames = eligibleGames
          .filter((g) => g.measuresReady)
          .slice(0, 5);
        if (readyGames.length > 0) {
          const measureResponses = await Promise.all(
            readyGames.map((g) => apiPort.getGameMeasures(g.sourceGameId)),
          );
          if (!mountedRef.current || seq !== loadSeqRef.current) return;
          const measures: GameMeasures[] = [];
          for (const res of measureResponses) {
            if (res.ok && res.data.measures) {
              measures.push(res.data.measures);
            }
          }
          setGameDiagnostics(summarizeGameMeasures(measures));
        } else {
          setGameDiagnostics(summarizeGameMeasures([]));
        }
      }
    } finally {
      if (mountedRef.current && seq === loadSeqRef.current) {
        setLoading(false);
      }
    }
  }, [apiPort]);

  useEffect(() => {
    void loadProgress();
    return () => {
      loadSeqRef.current += 1;
    };
  }, [loadProgress]);

  const groupedRealGames = useMemo(() => {
    if (!summary) return [];
    const groups = new Map<
      string,
      {
        readonly key: string;
        readonly platform: string;
        readonly timeControlClass: string;
        items: RealGameProgressArea[];
      }
    >();
    for (const area of summary.realGames) {
      const key = `${area.platform}:${area.timeControlClass}`;
      const existing = groups.get(key);
      if (existing) {
        existing.items.push(area);
      } else {
        groups.set(key, {
          key,
          platform: area.platform,
          timeControlClass: area.timeControlClass,
          items: [area],
        });
      }
    }
    return Array.from(groups.values());
  }, [summary]);

  const consistency = progression?.consistency ?? home?.consistency ?? null;
  const rollingRatio = useMemo(
    () =>
      consistency
        ? computeRollingConsistencyRatio(consistency.recentWeeks)
        : { activeDays: 0, windowDays: 14, label: "0/14d" },
    [consistency],
  );
  const longestStreakWeeks = useMemo(
    () =>
      consistency
        ? Math.max(
            consistency.currentStreakWeeks,
            computeLongestStreakWeeks(consistency.recentWeeks),
          )
        : 0,
    [consistency],
  );

  const progressionByMode = useMemo(() => {
    const map = new Map<string, ProgressionResponse["modes"][number]>();
    if (!progression) return map;
    for (const entry of progression.modes) {
      map.set(entry.mode, entry);
    }
    return map;
  }, [progression]);

  const fixtureSuffix = isFixtureQuery() ? "?fixture=1" : "";

  return (
    <section
      className="page-section progress-page"
      aria-labelledby="progress-heading"
      data-testid="progress-screen"
    >
      <div className="page-header">
        <h1 id="progress-heading">Progress</h1>
        <p className="page-lead">
          Real games, held-out benchmark tests, and practice activity are
          reported in three separate sections and never combined into one score.
        </p>
      </div>

      {loading ? (
        <div className="placeholder-card" data-testid="progress-loading">
          <p>Loading progress report…</p>
        </div>
      ) : null}

      {!loading && loadError ? (
        <div className="home-error-card" data-testid="progress-load-error">
          <p>{loadError}</p>
          <button
            type="button"
            className="control-btn"
            onClick={() => void loadProgress()}
          >
            Retry
          </button>
        </div>
      ) : null}

      {!loading && summary && progression ? (
        <div className="progress-sections-stack">
          {/* Section 1: Real Games */}
          <section
            className="progress-section-card"
            aria-labelledby="progress-real-games-heading"
            data-testid="progress-real-games"
          >
            <div className="progress-section-header">
              <div>
                <span className="progress-kind-pill">
                  Real games · Demonstrated change
                </span>
                <h2 id="progress-real-games-heading">Real Games</h2>
              </div>
              <span className="progress-meta-tag tabular-nums">
                Reliable change: {summary.reliableChangeVersion}
              </span>
            </div>

            {groupedRealGames.length === 0 ? (
              <div className="progress-empty-state">
                <p>
                  No real-game baseline recorded yet. Link your Chess.com or
                  Lichess username on{" "}
                  <Link to={`/games${fixtureSuffix}`}>Games</Link> and analyze
                  recent rated games to form a baseline.
                </p>
              </div>
            ) : (
              <div className="progress-group-list">
                {groupedRealGames.map((group) => {
                  const platformLabel =
                    GAME_PLATFORM_LABELS[
                      group.platform as keyof typeof GAME_PLATFORM_LABELS
                    ] ?? group.platform;
                  const tcLabel =
                    TIME_CONTROL_LABELS[
                      group.timeControlClass as keyof typeof TIME_CONTROL_LABELS
                    ] ?? group.timeControlClass;

                  return (
                    <div key={group.key} className="progress-platform-group">
                      <h3 className="progress-group-title">
                        {platformLabel} · {tcLabel}
                      </h3>

                      <div className="progress-area-grid">
                        {group.items.map((area) => {
                          const verdictInfo = formatVerdictLabel(area.verdict);
                          const showDelta =
                            (area.verdict === "IMPROVED" ||
                              area.verdict === "DECLINED") &&
                            area.change !== null &&
                            !(hideRatings && area.valueKind === "RATING");

                          return (
                            <article
                              key={`${group.key}-${area.area}`}
                              className="progress-area-card"
                              data-testid={`progress-real-${area.platform}-${area.timeControlClass}-${area.area}`}
                            >
                              <div className="progress-area-top">
                                <strong>{formatAreaLabel(area.area)}</strong>
                                <span
                                  className="progress-verdict-chip"
                                  data-verdict={area.verdict}
                                  data-testid={`progress-verdict-${area.platform}-${area.timeControlClass}-${area.area}`}
                                >
                                  <span aria-hidden="true">
                                    {verdictInfo.icon}
                                  </span>{" "}
                                  <span>{verdictInfo.label}</span>
                                </span>
                              </div>

                              <p className="progress-period-line tabular-nums">
                                Baseline:{" "}
                                {formatPeriodRange(
                                  area.baselinePeriodStart,
                                  area.baselinePeriodEnd,
                                )}{" "}
                                · Config {area.configVersion}
                              </p>

                              {area.recomputingConfigVersion ? (
                                <p className="progress-recomputing-note">
                                  Recomputing baseline under updated engine
                                  configuration.
                                </p>
                              ) : null}

                              <div className="progress-compare-row tabular-nums">
                                <div>
                                  <span className="progress-sub-label">
                                    Baseline
                                  </span>
                                  <div>
                                    {formatMeasureValue(
                                      area.before,
                                      area.valueKind,
                                      hideRatings,
                                    )}
                                  </div>
                                </div>
                                <div>
                                  <span className="progress-sub-label">
                                    Recent window
                                  </span>
                                  <div>
                                    {formatMeasureValue(
                                      area.after,
                                      area.valueKind,
                                      hideRatings,
                                    )}
                                  </div>
                                </div>
                              </div>

                              {showDelta && area.change ? (
                                <p
                                  className="progress-delta-line tabular-nums"
                                  data-testid={`progress-delta-${area.platform}-${area.timeControlClass}-${area.area}`}
                                >
                                  {area.change.ratingPoints !== null
                                    ? `${area.change.ratingPoints > 0 ? "+" : ""}${Math.round(area.change.ratingPoints)} rating points`
                                    : null}
                                  {area.change.percentagePoints !== null
                                    ? `${area.change.percentagePoints > 0 ? "+" : ""}${area.change.percentagePoints.toFixed(1)} pp${area.change.relativePercent !== null ? ` (${area.change.relativePercent > 0 ? "+" : ""}${area.change.relativePercent.toFixed(1)}% relative)` : ""}`
                                    : null}
                                </p>
                              ) : (
                                <p className="progress-reason-line">
                                  {formatReasonLabel(area.reason) ??
                                    `Criteria: ${area.criteriaName}`}
                                </p>
                              )}
                            </article>
                          );
                        })}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}

            {gameDiagnostics && gameDiagnostics.analyzedGamesCount > 0 ? (
              <div
                className="progress-diagnostics-note tabular-nums"
                data-testid="progress-game-diagnostics"
              >
                <strong>
                  Analyzed game measures (n=
                  {gameDiagnostics.analyzedGamesCount} recent non-Bullet games):
                </strong>{" "}
                {gameDiagnostics.blundersPerGame !== null
                  ? `${gameDiagnostics.blundersPerGame} blunders/game`
                  : "Blunder rate pending"}
                {gameDiagnostics.avgRepertoireDepthMoves !== null
                  ? ` · Repertoire depth before departure: ${gameDiagnostics.avgRepertoireDepthMoves} moves`
                  : ""}
                {` · Low-clock errors: ${gameDiagnostics.lowClockErrorsTotal}. `}
                <span>
                  5-Game Leak Verification checks whether recurring faults
                  disappear across your next 5 analyzed games under the same
                  engine configuration.
                </span>
              </div>
            ) : null}
          </section>

          {/* Section 2: Benchmark Tests */}
          <section
            className="progress-section-card"
            aria-labelledby="progress-benchmarks-heading"
            data-testid="progress-benchmarks"
          >
            <div className="progress-section-header">
              <div>
                <span className="progress-kind-pill">
                  Benchmark tests · Held-out unseen positions
                </span>
                <h2 id="progress-benchmarks-heading">Benchmark Tests</h2>
              </div>
              {home &&
              !home.hasBenchmarkBaseline &&
              home.calibrationCompleted ? (
                <span
                  className="progress-kind-pill"
                  data-testid="progress-benchmark-upcoming"
                >
                  Benchmark runner upcoming
                </span>
              ) : null}
            </div>

            {summary.benchmarks.length === 0 ? (
              <div
                className="progress-empty-state"
                data-testid="progress-benchmarks-empty"
              >
                {home?.calibrationCompleted ? (
                  <p>
                    No benchmark baseline recorded yet. Calibration is complete;
                    held-out benchmark sessions will unlock here once the
                    benchmark runner UI slice ships.
                  </p>
                ) : (
                  <p>
                    Complete your short calibration session first to unlock an
                    optional held-out benchmark baseline.
                  </p>
                )}
              </div>
            ) : (
              <div className="progress-area-grid">
                {summary.benchmarks.map((bench, idx) => {
                  const verdictInfo = formatVerdictLabel(bench.verdict);
                  const showDelta =
                    (bench.verdict === "IMPROVED" ||
                      bench.verdict === "DECLINED") &&
                    bench.change !== null;
                  const condMode =
                    typeof bench.conditions?.mode === "string"
                      ? (MODE_LABELS[
                          bench.conditions.mode as keyof typeof MODE_LABELS
                        ] ?? bench.conditions.mode)
                      : null;

                  return (
                    <article
                      key={`${bench.area}-${idx}`}
                      className="progress-area-card"
                      data-testid={`progress-benchmark-${bench.area}`}
                    >
                      <div className="progress-area-top">
                        <strong>{formatAreaLabel(bench.area)}</strong>
                        <span
                          className="progress-verdict-chip"
                          data-verdict={bench.verdict}
                        >
                          <span aria-hidden="true">{verdictInfo.icon}</span>{" "}
                          <span>{verdictInfo.label}</span>
                        </span>
                      </div>

                      <p className="progress-period-line">
                        {bench.labels.join(" · ")}
                        {condMode ? ` · Mode: ${condMode}` : ""}
                      </p>

                      <div className="progress-compare-row tabular-nums">
                        <div>
                          <span className="progress-sub-label">
                            Baseline (
                            {formatShortDateLabel(bench.before?.periodStart)})
                          </span>
                          <div>
                            {formatMeasureValue(bench.before, "RATE", false)}
                          </div>
                        </div>
                        <div>
                          <span className="progress-sub-label">
                            Latest (
                            {formatShortDateLabel(bench.after?.periodStart)})
                          </span>
                          <div>
                            {formatMeasureValue(bench.after, "RATE", false)}
                          </div>
                        </div>
                      </div>

                      {showDelta && bench.change ? (
                        <p className="progress-delta-line tabular-nums">
                          {bench.change.percentagePoints !== null
                            ? `${bench.change.percentagePoints > 0 ? "+" : ""}${bench.change.percentagePoints.toFixed(1)} pp`
                            : null}
                        </p>
                      ) : (
                        <p className="progress-reason-line">
                          {formatReasonLabel(bench.reason) ??
                            `Criteria: ${bench.criteriaName}`}
                        </p>
                      )}
                    </article>
                  );
                })}
              </div>
            )}
          </section>

          {/* Section 3: Training (Practice) */}
          <section
            className="progress-section-card"
            aria-labelledby="progress-training-heading"
            data-testid="progress-training"
          >
            <div className="progress-section-header">
              <div>
                <span className="progress-kind-pill">
                  Practice · Activity and short-term results only
                </span>
                <h2 id="progress-training-heading">Training (Practice)</h2>
              </div>
              <span className="progress-meta-tag tabular-nums">
                Projection: {summary.projectionVersion}
              </span>
            </div>

            <p className="progress-practice-disclaimer">
              Practice activity and short-term performance only. Adaptive drill
              difficulty shifts with your history, so practice rates are kept
              apart from real-game and benchmark evidence.
            </p>

            <div className="progress-modes-list">
              {summary.training.map((modeSummary) => {
                const modeProg = progressionByMode.get(modeSummary.mode);
                const modeLabel = MODE_LABELS[modeSummary.mode];
                const decisionProvisional = modeProg
                  ? isProvisionalEstimate(modeProg.estimate.decision)
                  : true;
                const justificationProvisional = modeProg
                  ? isProvisionalEstimate(modeProg.estimate.justification)
                  : true;

                return (
                  <article
                    key={modeSummary.mode}
                    className="progress-mode-card"
                    data-testid={`progress-mode-${modeSummary.mode}`}
                  >
                    <div className="progress-area-top">
                      <div>
                        <h3>{modeLabel} · Practice</h3>
                        <span className="progress-sub-label">
                          {modeSummary.practiceLabel}
                        </span>
                      </div>
                    </div>

                    {modeProg ? (
                      <div className="progress-estimates-block">
                        {hideRatings ? (
                          <p
                            className="progress-reason-line"
                            data-testid={`progress-estimates-hidden-${modeSummary.mode}`}
                          >
                            Practice estimates hidden (Hide ratings preference
                            is on).
                          </p>
                        ) : (
                          <div className="progress-estimates-grid tabular-nums">
                            <div className="progress-estimate-item">
                              <div className="progress-estimate-head">
                                <span className="progress-sub-label">
                                  Decision estimate
                                </span>
                                {decisionProvisional ? (
                                  <span
                                    className="progress-provisional-badge"
                                    data-testid={`progress-provisional-${modeSummary.mode}-decision`}
                                  >
                                    Provisional
                                  </span>
                                ) : null}
                              </div>
                              <strong>
                                {formatEstimateRange(
                                  modeProg.estimate.decision,
                                )}
                              </strong>
                            </div>

                            <div className="progress-estimate-item">
                              <div className="progress-estimate-head">
                                <span className="progress-sub-label">
                                  Justification estimate
                                </span>
                                {justificationProvisional ? (
                                  <span
                                    className="progress-provisional-badge"
                                    data-testid={`progress-provisional-${modeSummary.mode}-justification`}
                                  >
                                    Provisional
                                  </span>
                                ) : null}
                              </div>
                              <strong>
                                {formatEstimateRange(
                                  modeProg.estimate.justification,
                                )}
                              </strong>
                            </div>
                          </div>
                        )}

                        {modeProg.estimate.perSkill.length > 0 ? (
                          <ul className="progress-skill-list tabular-nums">
                            {modeProg.estimate.perSkill.map((sk) => (
                              <li key={sk.skill} className="progress-skill-row">
                                <span>
                                  <strong>
                                    {SKILL_LABELS[sk.skill] ?? sk.skill}
                                  </strong>{" "}
                                  ({sk.fullCount} / {sk.assessedSample} full)
                                </span>
                                <span className="progress-sub-label">
                                  {formatPracticeSkillBand(sk.band)}
                                </span>
                              </li>
                            ))}
                          </ul>
                        ) : null}

                        {modeProg.resolutions.length > 0 ? (
                          <div className="progress-diagnostics-block">
                            <span className="progress-sub-label">
                              Initial sound rate by drill
                            </span>
                            <ul className="progress-skill-list tabular-nums">
                              {modeProg.resolutions.map((res) => (
                                <li
                                  key={res.drill}
                                  className="progress-skill-row"
                                  data-testid={`progress-rate-${modeSummary.mode}-${res.drill}`}
                                >
                                  <span>{formatAreaLabel(res.drill)}</span>
                                  <strong>
                                    {formatBoundedRate(res.initialSoundRate)}
                                  </strong>
                                </li>
                              ))}
                            </ul>
                          </div>
                        ) : null}

                        {modeProg.faultFamilies.length > 0 ? (
                          <div className="progress-diagnostics-block">
                            <span className="progress-sub-label">
                              Motif &amp; fault diagnostics
                            </span>
                            <ul className="progress-skill-list tabular-nums">
                              {modeProg.faultFamilies.map((ff) => (
                                <li
                                  key={`${ff.drill}-${ff.family}`}
                                  className="progress-skill-row"
                                >
                                  <span>
                                    {formatFaultFamilyLabel(ff.family)}
                                  </span>
                                  <strong>
                                    {formatBoundedRate(ff.faultRate)}
                                  </strong>
                                </li>
                              ))}
                            </ul>
                          </div>
                        ) : null}
                      </div>
                    ) : null}

                    <p
                      className="progress-pending-line tabular-nums"
                      data-testid={`progress-pending-abandoned-${modeSummary.mode}`}
                    >
                      {formatPendingAbandonedLine(
                        modeSummary.pendingRuns,
                        modeSummary.abandonedRuns,
                      )}
                    </p>
                  </article>
                );
              })}
            </div>

            {summary.timeSpent.length > 0 ? (
              <div className="progress-time-block">
                <h3>Time Spent (Practice)</h3>
                <table
                  className="progress-time-table tabular-nums"
                  data-testid="progress-time-spent"
                >
                  <thead>
                    <tr>
                      <th scope="col">Skill</th>
                      <th scope="col">Depth</th>
                      <th scope="col">Events</th>
                      <th scope="col">Time Spent</th>
                    </tr>
                  </thead>
                  <tbody>
                    {summary.timeSpent.map((row) => (
                      <tr key={`${row.skill}-${row.depth}`}>
                        <td>{SKILL_LABELS[row.skill] ?? row.skill}</td>
                        <td>{DEPTH_LABELS[row.depth] ?? row.depth}</td>
                        <td>{row.eventCount}</td>
                        <td>{formatTimeSpentMs(row.totalMs)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : null}
          </section>

          {/* Section 4: Consistency (kept strictly apart from Learning Progress) */}
          {!hideStreaks && consistency ? (
            <section
              className="progress-section-card"
              aria-labelledby="progress-consistency-heading"
              data-testid="progress-consistency"
            >
              <div className="progress-section-header">
                <div>
                  <span className="progress-kind-pill">
                    Consistency · Training cadence
                  </span>
                  <h2 id="progress-consistency-heading">Consistency</h2>
                </div>
                <span
                  className="home-count-pill tabular-nums"
                  data-testid="progress-consistency-ratio"
                >
                  {rollingRatio.label}
                </span>
              </div>

              <div className="home-consistency-summary tabular-nums">
                {consistency.enabled ? (
                  <>
                    <span>
                      Current streak:{" "}
                      <strong>{consistency.currentStreakWeeks} weeks</strong>
                    </span>
                    <span>
                      Longest streak:{" "}
                      <strong>{longestStreakWeeks} weeks</strong>
                    </span>
                    <span>
                      This week:{" "}
                      <strong>
                        {consistency.currentWeekActiveDays} /{" "}
                        {consistency.currentTargetDays ?? 0} days
                      </strong>
                    </span>
                  </>
                ) : (
                  <span data-testid="progress-consistency-paused">
                    Vacation freeze active — weekly streak paused without
                    penalty.
                  </span>
                )}
              </div>

              {consistency.recentWeeks.length > 0 ? (
                <ul
                  className="progress-week-bars"
                  aria-label="Weekly target history"
                >
                  {consistency.recentWeeks.map((wk) => {
                    const pct =
                      wk.targetDays > 0
                        ? Math.min(
                            100,
                            Math.round((wk.activeDays / wk.targetDays) * 100),
                          )
                        : 0;
                    const statusText = wk.met
                      ? "✓ Met"
                      : wk.inProgress
                        ? "In progress"
                        : "Missed";
                    return (
                      <li key={wk.weekStart} className="progress-week-bar-row">
                        <span className="home-week-date tabular-nums">
                          {wk.weekStart}
                        </span>
                        <div className="progress-bar-track" aria-hidden="true">
                          <div
                            className={`progress-bar-fill${wk.met ? " is-met" : ""}`}
                            style={{ width: `${pct}%` }}
                          />
                        </div>
                        <span className="tabular-nums progress-week-status">
                          {wk.activeDays}/{wk.targetDays}d · {statusText}
                        </span>
                      </li>
                    );
                  })}
                </ul>
              ) : null}
            </section>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}
