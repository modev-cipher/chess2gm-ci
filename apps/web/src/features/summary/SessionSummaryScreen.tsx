import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { OutcomeLevel, PracticeSessionSummary } from "@chess2gm/contracts";
import { Button, LinkButton } from "../../components/Button";
import { Panel, SheetLayout } from "../../components/Layout";
import { List, ListRow } from "../../components/ListRow";
import { PageHead } from "../../components/PageParts";
import { createApiPort, type ApiPort } from "../../platform/api";
import { MODE_LABELS } from "../capture/visual.policy";
import {
  LEVEL_LABELS,
  OUTCOME_LABELS,
  SESSION_KIND_LABELS,
  classifyOutcomeTone,
  formatIsoTimestamp,
} from "../archive/archiveHelpers";

export interface SessionSummaryScreenProps {
  readonly sessionId: string;
  readonly api?: ApiPort;
}

const SUMMARY_UNAVAILABLE =
  "Check your connection, then try again. Your attempts are saved.";

function levelWords(level: OutcomeLevel | null | undefined): string {
  return (level ? LEVEL_LABELS[level] : "Not assessed").toLowerCase();
}

export function SessionSummaryScreen({
  sessionId,
  api,
}: SessionSummaryScreenProps) {
  const apiPort = useMemo(() => api ?? createApiPort(), [api]);
  const [summary, setSummary] = useState<PracticeSessionSummary | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const mountedRef = useRef(true);
  const loadSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const loadSummary = useCallback(async () => {
    const seq = ++loadSeqRef.current;
    setLoading(true);
    setError(null);
    setSummary(null);
    try {
      const sessionRes = await apiPort.ensureSession();
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!sessionRes.ok) {
        setError(SUMMARY_UNAVAILABLE);
        return;
      }
      const res = await apiPort.getPracticeSessionSummary(sessionId);
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!res.ok) {
        setError(SUMMARY_UNAVAILABLE);
        return;
      }
      setSummary(res.data);
    } finally {
      if (mountedRef.current && seq === loadSeqRef.current) {
        setLoading(false);
      }
    }
  }, [apiPort, sessionId]);

  useEffect(() => {
    void loadSummary();
    return () => {
      loadSeqRef.current += 1;
    };
  }, [loadSummary]);

  return (
    <section
      aria-labelledby="summary-heading"
      data-testid="session-summary-screen"
    >
      <PageHead
        id="summary-heading"
        title="Session summary"
        tool={
          <LinkButton href="/archive" size="sm" variant="quiet">
            Past receipts
          </LinkButton>
        }
      />

      {error ? (
        <div className="co-notice" role="status" data-testid="summary-error">
          <p>This summary did not load. {error}</p>
          <Button size="sm" onClick={() => void loadSummary()}>
            Try again
          </Button>
        </div>
      ) : null}

      {loading ? (
        <p role="status" aria-busy="true" data-testid="summary-loading">
          <span className="sr-only">Loading session summary…</span>
        </p>
      ) : null}

      {!loading && summary ? (
        <SheetLayout
          lead="main"
          side={
            <Panel id="sum-about" title="This session">
              <dl className="sum-facts">
                <dt>Session</dt>
                <dd>{SESSION_KIND_LABELS[summary.kind]}</dd>
                <dt>Mode</dt>
                <dd>{MODE_LABELS[summary.mode]}</dd>
                <dt>Started</dt>
                <dd>{formatIsoTimestamp(summary.startedAt)}</dd>
                <dt>Ended</dt>
                <dd>
                  {summary.endedAt
                    ? formatIsoTimestamp(summary.endedAt)
                    : "In progress"}
                </dd>
              </dl>
            </Panel>
          }
        >
          {summary.runs.length === 0 ? (
            <Panel
              id="sum-none"
              testId="summary-empty"
              title="No positions were started in this session"
            >
              <p className="pn-note">
                Start a session from Today, or pick a single drill.
              </p>
              <div className="co-panel-actions">
                <LinkButton href="/today" variant="primary">
                  Try a position
                </LinkButton>
                <LinkButton href="/drills">Browse drills</LinkButton>
              </div>
            </Panel>
          ) : (
            <Panel id="sum-runs" title="Position by position">
              <List testId="summary-runs-list">
                {summary.runs.map((run) => {
                  const resolved = run.state === "RESOLVED";
                  const outcome = resolved ? run.resolutionOutcome : null;
                  return (
                    <ListRow
                      key={`${run.ordinal}-${run.runId}`}
                      testId={
                        resolved
                          ? `summary-open-receipt-${run.runId}`
                          : `summary-run-unfinished-${run.runId}`
                      }
                      lead={
                        <span
                          className="tile is-num"
                          data-tone={
                            outcome ? classifyOutcomeTone(outcome) : undefined
                          }
                        >
                          {run.ordinal}
                        </span>
                      }
                      title={
                        outcome
                          ? OUTCOME_LABELS[outcome]
                          : resolved
                            ? "Finished"
                            : "Unfinished"
                      }
                      sub={
                        resolved
                          ? `Decision: ${levelWords(run.decisionLevel)}. Justification: ${levelWords(run.justificationLevel)}.`
                          : undefined
                      }
                      hint={resolved ? "open" : undefined}
                      href={
                        resolved
                          ? `/session/${encodeURIComponent(run.runId)}`
                          : undefined
                      }
                    />
                  );
                })}
              </List>
            </Panel>
          )}
        </SheetLayout>
      ) : null}
    </section>
  );
}
