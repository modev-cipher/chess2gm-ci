import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  ArchiveEntryView,
  ReceiptView,
  ResolutionOutcome,
} from "@chess2gm/contracts";
import { createApiPort, type ApiPort } from "../../platform/api";
import { Button, LinkButton } from "../../components/Button";
import { ViewSwitch, type ViewOption } from "../../components/Controls";
import { CheckIcon, EyeIcon, RepeatIcon } from "../../components/Icons";
import { Panel, TableLayout } from "../../components/Layout";
import { List, ListRow } from "../../components/ListRow";
import { PageHead } from "../../components/PageParts";
import type { Position } from "../../components/Scene";
import { TableBoard } from "../../components/TableBoard";
import { MODE_LABELS } from "../capture/visual.policy";
import {
  DRILL_LABELS,
  OUTCOME_LABELS,
  classifyOutcomeTone,
  dayLabel,
  isInView,
  type ArchiveView,
} from "./archiveHelpers";

export interface ArchiveScreenProps {
  readonly api?: ApiPort;
}

const ARCHIVE_UNAVAILABLE =
  "Your receipts did not load. Check your connection, then try again.";

const VIEWS: readonly ViewOption<ArchiveView>[] = [
  { value: "all", label: "All" },
  { value: "first", label: "First try" },
  { value: "corrected", label: "Corrected" },
  { value: "shown", label: "Shown" },
];

/** A pointer crossing the list should not ask for every receipt it passes. */
const PEEK_MS = 110;

function outcomeIcon(outcome: ResolutionOutcome) {
  switch (classifyOutcomeTone(outcome)) {
    case "up":
      return <CheckIcon />;
    case "coach":
      return <RepeatIcon />;
    default:
      return <EyeIcon />;
  }
}

function receiptPosition(receipt: ReceiptView): Position {
  const yours = receipt.playerLines[0]?.[0];
  const best = receipt.bestLine?.[0];
  const arrow = (uci: string, kind: "you" | "coach") => ({
    from: uci.slice(0, 2),
    to: uci.slice(2, 4),
    kind,
    delay: 440,
  });
  return {
    fen: receipt.rootFen,
    arrows: [
      ...(best && best !== yours ? [arrow(best, "coach")] : []),
      ...(yours ? [arrow(yours, "you")] : []),
    ],
  };
}

const hasArrow = (position: Position, kind: "you" | "coach") =>
  position.arrows?.some((arrow) => arrow.kind === kind) ?? false;

export function ArchiveScreen({ api }: ArchiveScreenProps) {
  const apiPort = useMemo(() => api ?? createApiPort(), [api]);
  const [items, setItems] = useState<readonly ArchiveEntryView[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [view, setView] = useState<ArchiveView>("all");
  const [peeked, setPeeked] = useState<string | null>(null);
  const [boards, setBoards] = useState<Record<string, Position | null>>({});
  const peekTimer = useRef(0);

  const mountedRef = useRef(true);
  const loadSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      window.clearTimeout(peekTimer.current);
    };
  }, []);

  const loadInitial = useCallback(async () => {
    const seq = ++loadSeqRef.current;
    setLoading(true);
    setError(null);
    try {
      const sessionRes = await apiPort.ensureSession();
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!sessionRes.ok) {
        setError(ARCHIVE_UNAVAILABLE);
        return;
      }
      const res = await apiPort.listArchive({ limit: 20 });
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!res.ok) {
        setError(ARCHIVE_UNAVAILABLE);
        return;
      }
      setItems(res.data.items);
      setNextCursor(res.data.nextCursor);
    } finally {
      if (mountedRef.current && seq === loadSeqRef.current) {
        setLoading(false);
      }
    }
  }, [apiPort]);

  useEffect(() => {
    void loadInitial();
    return () => {
      loadSeqRef.current += 1;
    };
  }, [loadInitial]);

  const handleLoadMore = async () => {
    if (!nextCursor || loadingMore) return;
    const seq = loadSeqRef.current;
    setLoadingMore(true);
    setError(null);
    try {
      const res = await apiPort.listArchive({ cursor: nextCursor, limit: 20 });
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!res.ok) {
        setError("The next receipts did not load. Try again.");
        return;
      }
      setItems((prev) => {
        const seen = new Set(prev.map((entry) => entry.runId));
        const appended = res.data.items.filter(
          (entry) => !seen.has(entry.runId),
        );
        return [...prev, ...appended];
      });
      setNextCursor(res.data.nextCursor);
    } finally {
      if (mountedRef.current && seq === loadSeqRef.current) {
        setLoadingMore(false);
      }
    }
  };

  const shown = items.filter((entry) => isInView(entry.outcome, view));

  const peek = useCallback((runId: string) => {
    window.clearTimeout(peekTimer.current);
    peekTimer.current = window.setTimeout(() => setPeeked(runId), PEEK_MS);
  }, []);
  const first = shown[0]?.runId ?? null;
  const wanted =
    peeked !== null && shown.some((entry) => entry.runId === peeked)
      ? peeked
      : first;

  useEffect(() => {
    if (wanted === null || boards[wanted] !== undefined) return;
    let live = true;
    void apiPort.getReceipt(wanted).then((res) => {
      if (!live) return;
      setBoards((prev) => ({
        ...prev,
        [wanted]: res.ok ? receiptPosition(res.data) : null,
      }));
    });
    return () => {
      live = false;
    };
  }, [apiPort, boards, wanted]);

  const board = wanted === null ? null : (boards[wanted] ?? null);

  return (
    <section aria-labelledby="archive-heading" data-testid="archive-screen">
      <PageHead
        id="archive-heading"
        title="Archive"
        views={
          items.length > 0 ? (
            <ViewSwitch
              label="Show"
              value={view}
              onChange={setView}
              options={VIEWS}
            />
          ) : null
        }
      />

      {error ? (
        <div className="co-notice" role="status" data-testid="archive-error">
          <p>{error}</p>
          <Button size="sm" onClick={() => void loadInitial()}>
            Try again
          </Button>
        </div>
      ) : null}

      {loading ? (
        <p role="status" aria-busy="true" data-testid="archive-loading">
          <span className="sr-only">Loading your receipts…</span>
        </p>
      ) : (
        <TableLayout
          board={
            <TableBoard
              position={board}
              onPhone="hidden"
              label={
                board
                  ? "The position of the receipt you are looking at"
                  : "The pieces, ready to start"
              }
              caption={
                board ? (
                  <>
                    {hasArrow(board, "you") ? (
                      <>
                        <i className="ar-key" data-kind="you" />
                        Your first move
                      </>
                    ) : null}
                    {hasArrow(board, "coach") ? (
                      <>
                        <i className="ar-key" data-kind="coach" />
                        The checked move
                      </>
                    ) : null}
                  </>
                ) : null
              }
            />
          }
        >
          {items.length === 0 ? (
            error ? null : (
              <Panel
                id="ar-empty"
                testId="archive-empty"
                title="Your receipts will collect here"
              >
                <p className="pn-note">
                  Every position you finish, with your first attempt as you left
                  it.
                </p>
                <div className="co-panel-actions">
                  <LinkButton href="/today" variant="primary">
                    Try a position
                  </LinkButton>
                  <LinkButton href="/drills">Browse drills</LinkButton>
                </div>
              </Panel>
            )
          ) : (
            <Panel
              id="ar-list-h"
              title="Finished positions"
              foot={
                nextCursor !== null ? (
                  <Button
                    disabled={loadingMore}
                    data-testid="archive-load-more"
                    onClick={() => void handleLoadMore()}
                  >
                    {loadingMore ? "Loading…" : "Load more"}
                  </Button>
                ) : null
              }
            >
              {shown.length === 0 ? (
                <p className="pn-note">None of the positions loaded so far.</p>
              ) : null}
              <div className="ar-list">
                <List testId="archive-list">
                  {shown.map((entry) => (
                    <ListRow
                      key={entry.runId}
                      testId={`archive-entry-${entry.runId}`}
                      picked={entry.runId === wanted}
                      lead={
                        <span
                          className="tile"
                          data-tone={classifyOutcomeTone(entry.outcome)}
                          data-outcome={entry.outcome}
                        >
                          {outcomeIcon(entry.outcome)}
                        </span>
                      }
                      title={OUTCOME_LABELS[entry.outcome]}
                      sub={
                        <>
                          <span className="ar-day">
                            {dayLabel(entry.resolvedAt)},{" "}
                          </span>
                          {DRILL_LABELS[entry.drill]}, {MODE_LABELS[entry.mode]}
                        </>
                      }
                      value={dayLabel(entry.resolvedAt)}
                      hint="open"
                      href={`/session/${encodeURIComponent(entry.runId)}`}
                      onPeek={() => peek(entry.runId)}
                    />
                  ))}
                </List>
              </div>
            </Panel>
          )}
        </TableLayout>
      )}
    </section>
  );
}
