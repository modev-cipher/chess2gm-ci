import { useState } from "react";
import type { ConsistencySummary, SessionState } from "../../api/schemas";
import { AppBar } from "../../components/AppBar";
import { Horizon } from "../../components/Horizon";
import { LinkButton } from "../../components/Button";
import { Panel, TableLayout } from "../../components/Layout";
import {
  PageHead,
  PositionList,
  type SlotView,
} from "../../components/PageParts";
import { TableBoard } from "../../components/TableBoard";
import { WeekBars } from "../../components/WeekBars";
import { modeLabel, pluralize, formatShortWeek } from "../../lib/format";
import { buildAppHref, navigate } from "../../lib/router";
import { isFirstTry, outcomeWords } from "../archive/archiveHelpers";
import { loadRunStart, type SessionQueueState } from "../capture/localStore";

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
  const solvedFirst = entries.filter((e) => isFirstTry(e.outcome)).length;
  const corrected = entries.filter(
    (e) =>
      e.outcome === "UNASSISTED_CORRECTION" ||
      e.outcome === "ASSISTED_CORRECTION",
  ).length;
  const elapsedMin = queue
    ? Math.max(1, Math.round((Date.now() - queue.startedAtMs) / 60000))
    : null;

  const summaryParts = [
    queue ? modeLabel(queue.mode) : "Practice",
    ...(elapsedMin !== null ? [`${elapsedMin} min`] : []),
    ...(entries.length > 0
      ? [pluralize(entries.length, "position", "positions")]
      : []),
  ];
  const slots: SlotView[] = entries.map((entry) => {
    const { runId } = entry;
    return {
      kind: null,
      finished: Boolean(entry.outcome),
      fen: runId ? (loadRunStart(runId)?.position.rootFen ?? null) : null,
      caption: outcomeWords(entry.outcome) ?? "Not finished",
      won: entry.outcome === "INITIAL_SUCCESS",
      onOpen: runId
        ? () =>
            navigate(
              buildAppHref(`/session/${encodeURIComponent(runId)}`, search),
            )
        : undefined,
    };
  });
  const [peekFen, setPeekFen] = useState<string | null>(
    () => slots.find((slot) => slot.finished && slot.fen)?.fen ?? null,
  );

  return (
    <div className="scr sb-page co-page" data-screen="session-summary">
      <AppBar
        variant="app"
        current="today"
        session={session}
        search={search}
        consistency={consistency}
        onSignIn={() => {}}
        onSignOut={onSignOut}
      />

      <main className="sb-main sum-done">
        <Horizon />
        <PageHead title="Session complete" sub={summaryParts.join(", ")} />
        <TableLayout
          board={
            <TableBoard
              position={peekFen ? { fen: peekFen } : null}
              onPhone="hidden"
              label={
                peekFen
                  ? "A position from this session"
                  : "The pieces, ready to start"
              }
            />
          }
        >
          <Panel
            id="sum-h"
            title={
              entries.length > 0
                ? `${solvedFirst} of ${entries.length} on the first try`
                : "Nothing left in this session"
            }
            aside={corrected > 0 ? `${corrected} more repaired` : null}
            foot={
              <div className="sum-go">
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
            }
          >
            {entries.length > 0 ? (
              <PositionList
                slots={slots}
                nextIndex={-1}
                limit={slots.length}
                label="Positions in this session"
                onPeek={(slot) => {
                  if (slot.finished && slot.fen) setPeekFen(slot.fen);
                }}
              />
            ) : null}
          </Panel>

          {consistency?.enabled ? (
            <Panel
              id="sum-weeks"
              title={pluralize(
                consistency.currentStreakWeeks,
                "week in a row",
                "weeks in a row",
              )}
            >
              <WeekBars
                weeks={consistency.recentWeeks.map((w) => ({
                  label: formatShortWeek(w.weekStart),
                  activeDays: w.activeDays,
                  targetDays: w.targetDays,
                  now: w.inProgress,
                }))}
                targetDays={consistency.currentTargetDays ?? 3}
              />
            </Panel>
          ) : null}
        </TableLayout>
      </main>
    </div>
  );
}
