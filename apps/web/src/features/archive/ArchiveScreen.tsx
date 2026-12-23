import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ArchiveEntryView } from "@chess2gm/contracts";
import { Link } from "../../app/RouterContext";
import { createApiPort, type ApiPort } from "../../platform/api";
import { MODE_LABELS } from "../capture/visual.policy";
import {
  DRILL_LABELS,
  OUTCOME_LABELS,
  classifyOutcomeTone,
  formatIsoTimestamp,
} from "./archiveHelpers";

export interface ArchiveScreenProps {
  readonly api?: ApiPort;
}

export function ArchiveScreen({ api }: ArchiveScreenProps) {
  const apiPort = useMemo(() => api ?? createApiPort(), [api]);
  const [items, setItems] = useState<readonly ArchiveEntryView[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const mountedRef = useRef(true);
  const loadSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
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
        setError(
          `Could not initialize workspace session (${sessionRes.error.code}).`,
        );
        return;
      }
      const res = await apiPort.listArchive({ limit: 20 });
      if (!mountedRef.current || seq !== loadSeqRef.current) return;
      if (!res.ok) {
        setError(`Could not load archive (${res.error.code}).`);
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
        setError(`Could not load more archive runs (${res.error.code}).`);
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

  return (
    <section
      className="ar-page"
      aria-labelledby="archive-heading"
      data-testid="archive-screen"
    >
      <header className="co-head ui-head">
        <div>
          <h1 id="archive-heading" className="co-h1 ui-h1">
            Archive
          </h1>
          <p className="co-sub">
            Resolved calculation runs in reverse chronological order. Open any
            entry to review its saved analysis receipt.
          </p>
        </div>
        <div className="co-tool co-panel-actions">
          <Link to="/today" className="ui-btn ui-btn-sm">
            Back to Today
          </Link>
        </div>
      </header>

      {error ? (
        <div
          className="co-notice ar-err"
          role="status"
          data-testid="archive-error"
        >
          <p>{error}</p>
          <button
            type="button"
            className="ui-btn ui-btn-sm"
            onClick={() => void loadInitial()}
          >
            Try again
          </button>
        </div>
      ) : null}

      {loading ? (
        <div
          className="co-card ui-card"
          role="status"
          aria-busy="true"
          data-testid="archive-loading"
        >
          <p className="co-line">Loading resolved runs…</p>
          <div className="co-skel mt-12" aria-hidden="true">
            <i />
            <i />
            <i />
          </div>
        </div>
      ) : null}

      {!loading && !error && items.length === 0 ? (
        <div
          className="co-card ui-card co-empty-ramp"
          data-testid="archive-empty"
        >
          <p className="co-empty-k">Analysis receipts</p>
          <h2 className="co-empty-t">No resolved runs archived yet</h2>
          <p className="co-empty-body">
            Finish a blind calculation position and its Attempt 1 record,
            divergence comparison, and best-line replay will be stored here
            permanently.
          </p>
          <div className="co-panel-actions">
            <Link to="/today" className="ui-btn ui-btn-pri">
              Start a blind calculation
            </Link>
            <Link to="/drills" className="ui-btn ui-btn-sm">
              Browse Focus Drills
            </Link>
            <Link to="/games" className="ui-btn ui-btn-sm ui-btn-quiet">
              Link Lichess or Chess.com
            </Link>
          </div>
        </div>
      ) : null}

      {!loading && items.length > 0 ? (
        <div className="co-card ui-card ar-list-card">
          <ul className="ar-list" data-testid="archive-list">
            {items.map((entry) => (
              <li
                key={entry.runId}
                className="ar-item"
                data-testid={`archive-entry-${entry.runId}`}
              >
                <Link
                  to={`/session/${encodeURIComponent(entry.runId)}`}
                  className="ar-row"
                >
                  <div className="ar-row-main">
                    <strong className="ar-drill">
                      {DRILL_LABELS[entry.drill]}
                    </strong>
                    <div className="ar-meta">
                      <span className="ar-date">
                        {formatIsoTimestamp(entry.resolvedAt)}
                      </span>
                      <span className="ar-mode">{MODE_LABELS[entry.mode]}</span>
                    </div>
                  </div>
                  <div className="ar-row-aside">
                    <span
                      className="ar-outcome"
                      data-tone={classifyOutcomeTone(entry.outcome)}
                      data-outcome={entry.outcome}
                    >
                      {OUTCOME_LABELS[entry.outcome]}
                    </span>
                    <span className="ar-open" aria-hidden="true">
                      Open receipt →
                    </span>
                  </div>
                </Link>
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      {!loading && nextCursor !== null ? (
        <div className="ar-pager">
          <button
            type="button"
            className="ui-btn"
            disabled={loadingMore}
            data-testid="archive-load-more"
            onClick={() => void handleLoadMore()}
          >
            {loadingMore ? "Loading…" : "Load more"}
          </button>
        </div>
      ) : null}
    </section>
  );
}
