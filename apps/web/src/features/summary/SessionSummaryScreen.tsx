import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { PracticeSessionSummary } from "@chess2gm/contracts";
import { Link } from "../../app/RouterContext";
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
        setError(
          `Could not initialize workspace session (${sessionRes.error.code}).`,
        );
        return;
      }
      const res = await apiPort.getPracticeSessionSummary(sessionId);
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!res.ok) {
        setError(`Could not load session summary (${res.error.code}).`);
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
      className="sum-page"
      aria-labelledby="summary-heading"
      data-testid="session-summary-screen"
    >
      <header className="co-head ui-head">
        <div>
          <h1 id="summary-heading" className="co-h1 ui-h1">
            Session Summary
          </h1>
          <p className="co-sub">
            Per-position record for session{" "}
            <code className="ar-code">{sessionId}</code>.
          </p>
        </div>
        <div className="co-tool co-panel-actions">
          <Link to="/archive" className="ui-btn ui-btn-sm ui-btn-quiet">
            Past receipts
          </Link>
          <Link to="/" className="ui-btn ui-btn-pri ui-btn-sm">
            Return to Today
          </Link>
        </div>
      </header>

      {error ? (
        <div
          className="co-card ui-card co-empty-ramp"
          role="status"
          data-testid="summary-error"
        >
          <p className="co-empty-k">Session record</p>
          <h2 className="co-empty-t">Session summary unavailable</h2>
          <p className="co-empty-body">{error}</p>
          <div className="co-panel-actions">
            <button
              type="button"
              className="ui-btn ui-btn-sm"
              onClick={() => void loadSummary()}
            >
              Try again
            </button>
            <Link to="/archive" className="ui-btn ui-btn-sm ui-btn-quiet">
              Open Archive
            </Link>
          </div>
        </div>
      ) : null}

      {loading ? (
        <div
          className="co-card ui-card"
          role="status"
          aria-busy="true"
          data-testid="summary-loading"
        >
          <p className="co-line">Loading session summary…</p>
          <div className="co-skel mt-12" aria-hidden="true">
            <i />
            <i />
            <i />
          </div>
        </div>
      ) : null}

      {!loading && summary ? (
        <>
          <dl className="co-card ui-card sum-meta-grid">
            <div className="sum-meta-item">
              <dt>Session</dt>
              <dd>{SESSION_KIND_LABELS[summary.kind]}</dd>
            </div>
            <div className="sum-meta-item">
              <dt>Mode</dt>
              <dd>{MODE_LABELS[summary.mode]}</dd>
            </div>
            <div className="sum-meta-item">
              <dt>Started</dt>
              <dd className="sum-mono">
                {formatIsoTimestamp(summary.startedAt)}
              </dd>
            </div>
            <div className="sum-meta-item">
              <dt>Ended</dt>
              <dd className="sum-mono">
                {summary.endedAt
                  ? formatIsoTimestamp(summary.endedAt)
                  : "In progress"}
              </dd>
            </div>
          </dl>

          {summary.runs.length === 0 ? (
            <div
              className="co-card ui-card co-empty-ramp"
              data-testid="summary-empty"
            >
              <p className="co-empty-k">Session record</p>
              <h2 className="co-empty-t">
                No positions were started in this session
              </h2>
              <p className="co-empty-body">
                Start a fresh calculation block from Today or jump into a Focus
                Drill to record your first attempt.
              </p>
              <div className="co-panel-actions">
                <Link to="/today" className="ui-btn ui-btn-pri">
                  Start a blind calculation
                </Link>
                <Link to="/drills" className="ui-btn ui-btn-sm">
                  Browse Focus Drills
                </Link>
              </div>
            </div>
          ) : (
            <ul className="sum-runs" data-testid="summary-runs-list">
              {summary.runs.map((run) => {
                if (run.state !== "RESOLVED") {
                  return (
                    <li
                      key={`${run.ordinal}-${run.runId}`}
                      className="co-card ui-card sum-run-card"
                      data-testid={`summary-slot-${run.ordinal}`}
                    >
                      <div className="sum-run-head">
                        <strong className="sum-pos">
                          Position {run.ordinal}
                        </strong>
                        <span
                          className="ar-outcome"
                          data-tone="neutral"
                          data-testid={`summary-run-unfinished-${run.runId}`}
                        >
                          Unfinished
                        </span>
                      </div>
                      <p className="co-line">Unfinished</p>
                    </li>
                  );
                }

                return (
                  <li
                    key={`${run.ordinal}-${run.runId}`}
                    className="co-card ui-card sum-run-card"
                    data-testid={`summary-slot-${run.ordinal}`}
                  >
                    <div className="sum-run-head">
                      <strong className="sum-pos">
                        Position {run.ordinal}
                      </strong>
                      {run.resolutionOutcome ? (
                        <span
                          className="ar-outcome"
                          data-tone={classifyOutcomeTone(run.resolutionOutcome)}
                          data-outcome={run.resolutionOutcome}
                        >
                          {OUTCOME_LABELS[run.resolutionOutcome]}
                        </span>
                      ) : null}
                    </div>

                    <div className="sum-levels">
                      <span>
                        Decision{" "}
                        <strong>
                          {run.decisionLevel
                            ? LEVEL_LABELS[run.decisionLevel]
                            : "Not assessed"}
                        </strong>
                      </span>
                      <span>
                        Justification{" "}
                        <strong>
                          {run.justificationLevel
                            ? LEVEL_LABELS[run.justificationLevel]
                            : "Not assessed"}
                        </strong>
                      </span>
                    </div>

                    <div className="sum-run-actions">
                      <Link
                        to={`/session/${encodeURIComponent(run.runId)}`}
                        className="ui-btn ui-btn-sm"
                        data-testid={`summary-open-receipt-${run.runId}`}
                      >
                        Open receipt &amp; replay best line
                      </Link>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </>
      ) : null}
    </section>
  );
}
