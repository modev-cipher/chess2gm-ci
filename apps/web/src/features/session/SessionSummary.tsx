import type { ConsistencySummary, SessionState } from "../../api/schemas";
import { AppBar } from "../../components/AppBar";
import { Figure } from "../../components/Figure";
import { LinkButton } from "../../components/Button";
import { Row, Rows } from "../../components/Row";
import { SectionHead } from "../../components/SectionHead";
import { WeekBars } from "../../components/WeekBars";
import { modeLabel, pluralize, formatShortWeek } from "../../lib/format";
import { buildAppHref } from "../../lib/router";
import type { SessionQueueState } from "../capture/localStore";
import { classifyFaultCode } from "../review/review.state";

function humanOutcome(outcome: string | undefined): string {
  switch (outcome) {
    case "INITIAL_SUCCESS":
    case "INITIAL_ASSISTED_SUCCESS":
      return "Attempt 1 sound";
    case "UNASSISTED_CORRECTION":
      return "Corrected without help";
    case "ASSISTED_CORRECTION":
      return "Repaired with help";
    case "GIVEN_UP":
      return "Solution shown";
    case "CLOSED_WITHOUT_CORRECTION":
      return "Closed for review";
    case "CLOSED_NOT_ASSESSED":
      return "Recorded";
    default:
      return "In progress";
  }
}

export function SessionSummary({
  session,
  search,
  queue,
  consistency,
  onSignOut,
}: {
  session: SessionState;
  search: string;
  queue: SessionQueueState | null;
  consistency: ConsistencySummary | null;
  onSignOut: () => Promise<void>;
}) {
  const entries = queue?.entries ?? [];
  const solvedFirst = entries.filter(
    (e) =>
      e.outcome === "INITIAL_SUCCESS" ||
      e.outcome === "INITIAL_ASSISTED_SUCCESS",
  ).length;
  const corrected = entries.filter(
    (e) =>
      e.outcome === "UNASSISTED_CORRECTION" ||
      e.outcome === "ASSISTED_CORRECTION",
  ).length;
  const elapsedMin = queue
    ? Math.max(1, Math.round((Date.now() - queue.startedAtMs) / 60000))
    : null;

  return (
    <div className="scr" data-screen="session-summary">
      <AppBar
        variant="app"
        current="today"
        session={session}
        search={search}
        consistency={consistency}
        onSignIn={() => {}}
        onSignOut={onSignOut}
      />

      <main className="t sum-main">
        <p className="date">Session summary</p>
        <div className="t-head">
          <h1>Session complete</h1>
          <p className="t-meta">
            {queue ? modeLabel(queue.mode) : "Practice"}
            {elapsedMin !== null
              ? ` · ${pluralize(elapsedMin, "min", "min")}`
              : ""}
            {entries.length > 0
              ? ` · ${pluralize(entries.length, "position", "positions")}`
              : ""}
          </p>
        </div>

        <section className="sum-stats" aria-label="Session outcomes">
          <div className="sum-stat">
            <Figure value={entries.length} unit="positions" />
            <p className="muted small">Completed</p>
          </div>
          <div className="sum-stat">
            <Figure value={solvedFirst} unit="Attempt 1" />
            <p className="muted small">Sound first try</p>
          </div>
          <div className="sum-stat">
            <Figure value={corrected} unit="corrected" />
            <p className="muted small">Repaired in review</p>
          </div>
        </section>

        {entries.length > 0 ? (
          <section className="sec">
            <SectionHead title="Positions in this session" />
            <Rows ruled>
              {entries.map((entry, idx) => (
                <Row
                  key={`${entry.positionId ?? entry.runId ?? "pos"}-${idx}`}
                  title={entry.label || `Position ${idx + 1}`}
                  sub={
                    entry.initialFault
                      ? `Attempt 1: ${classifyFaultCode(entry.initialFault as Parameters<typeof classifyFaultCode>[0])}`
                      : entry.source
                  }
                  trailing={
                    <span className="sum-outcome">
                      <span className="small">
                        {humanOutcome(entry.outcome)}
                      </span>
                      {entry.runId ? (
                        <LinkButton
                          size="sm"
                          href={buildAppHref(`/session/${entry.runId}`, search)}
                        >
                          Open
                        </LinkButton>
                      ) : null}
                    </span>
                  }
                />
              ))}
            </Rows>
          </section>
        ) : null}

        {consistency && consistency.enabled ? (
          <section className="sec">
            <SectionHead title="Consistency" />
            <div className="consist">
              <Figure
                value={consistency.currentStreakWeeks}
                unit={pluralize(
                  consistency.currentStreakWeeks,
                  "week",
                  "weeks",
                )}
              />
              <WeekBars
                weeks={consistency.recentWeeks.map((w) => ({
                  label: formatShortWeek(w.weekStart),
                  activeDays: w.activeDays,
                  targetDays: w.targetDays,
                  now: w.inProgress,
                }))}
                targetDays={consistency.currentTargetDays ?? 3}
              />
            </div>
          </section>
        ) : null}

        <div className="sum-actions">
          <LinkButton
            variant="primary"
            size="lg"
            href={buildAppHref("/today", search)}
          >
            Back to Today
          </LinkButton>
          <LinkButton size="lg" href={buildAppHref("/progress", search)}>
            View Progress
          </LinkButton>
        </div>
      </main>
    </div>
  );
}
