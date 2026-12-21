import { useState } from "react";
import { ApiClientError, createGuest } from "../api/client";
import type { SessionState } from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Button } from "../components/Button";
import {
  InteractiveBoard,
  type BoardTraceCue,
  type GuidedArrow,
} from "../components/InteractiveBoard";
import { Wordmark } from "../components/Wordmark";
import {
  applyBoardAndMotionPrefs,
  loadWorkbenchPrefs,
  saveWorkbenchPrefs,
} from "../features/capture/localStore";
import {
  fenTurn,
  formatMoveSan,
  legalDestsFrom,
  tryMove,
} from "../lib/domainClient";
import { modeLabel } from "../lib/format";
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";

const DEMO_FEN =
  "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3";

const MODES: readonly AssistanceMode[] = ["GUIDED", "STANDARD", "STRICT_OTB"];

interface DemoStep {
  uci: string;
  san: string;
  from: string;
  to: string;
  fen: string;
}

export function Start({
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
  const [selectedMode, setSelectedMode] = useState<AssistanceMode>(
    () => loadWorkbenchPrefs().defaultMode,
  );
  const [selectedOrigin, setSelectedOrigin] = useState<string | null>(null);
  const [guidedDests, setGuidedDests] = useState<string[]>([]);
  const [steps, setSteps] = useState<DemoStep[]>([]);
  const [trace, setTrace] = useState<BoardTraceCue | null>(null);
  const [traceCounter, setTraceCounter] = useState(0);
  const [hint, setHint] = useState<string>(
    "Tap or drag Nf3 to g5. The board stays still while your line is recorded.",
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const currentFen = steps.length > 0 ? steps[steps.length - 1]!.fen : DEMO_FEN;

  const handleModePick = (mode: AssistanceMode) => {
    setSelectedMode(mode);
    setSelectedOrigin(null);
    setGuidedDests([]);
    const prefs = loadWorkbenchPrefs();
    const next = { ...prefs, defaultMode: mode };
    saveWorkbenchPrefs(next);
    applyBoardAndMotionPrefs(next);
  };

  const handleSelectOrigin = async (sq: string | null) => {
    setSelectedOrigin(sq);
    if (!sq || selectedMode !== "GUIDED") {
      setGuidedDests([]);
      return;
    }
    try {
      const dests = await legalDestsFrom(currentFen, sq);
      setGuidedDests(dests.map((d) => d.uci.slice(2, 4)));
    } catch {
      setGuidedDests([]);
    }
  };

  const handleMoveAttempt = async ({
    from,
    to,
  }: {
    from: string;
    to: string;
    input: "DRAG" | "ORIGIN_TARGET_TAP";
  }) => {
    if (selectedMode === "STRICT_OTB") {
      const nextPly = steps.length + 1;
      const nextSide =
        ((fenTurn(DEMO_FEN) === "w" ? 0 : 1) + nextPly) % 2 === 0
          ? "White"
          : "Black";
      setSteps((prev) => [
        ...prev,
        { uci: `${from}${to}`, san: "•••", from, to, fen: currentFen },
      ]);
      setSelectedOrigin(null);
      setGuidedDests([]);
      setHint(
        `Recorded ply ${nextPly} (masked in Strict OTB). Pieces stay still; ${nextSide} to move next.`,
      );
      return;
    }
    const result = await tryMove(currentFen, from, to);
    if (result.kind !== "legal") {
      setHint("Not possible in the position you are picturing.");
      return;
    }
    const san = await formatMoveSan(currentFen, result.uci);
    setSteps((prev) => [
      ...prev,
      { uci: result.uci, san, from, to, fen: result.fen },
    ]);
    setSelectedOrigin(null);
    setGuidedDests([]);
    const nextKey = traceCounter + 1;
    setTraceCounter(nextKey);
    setTrace({ from, to, key: nextKey });
    setHint(
      `Recorded ${san}. Pieces stay still on the board; ${fenTurn(result.fen) === "w" ? "White" : "Black"} to move next.`,
    );
  };

  const handleStartToday = async () => {
    setBusy(true);
    setError(null);
    if (import.meta.env.DEV && fixturePreset) {
      navigate(buildAppHref("/today", search));
      setBusy(false);
      return;
    }
    try {
      if (session.kind === "SIGNED_OUT") {
        await createGuest();
        await onSessionRefresh();
      }
      navigate(buildAppHref("/today", search));
    } catch (err) {
      if (err instanceof ApiClientError && err.code === "SESSION_ACTIVE") {
        await onSessionRefresh();
        navigate(buildAppHref("/today", search));
        return;
      }
      setError(
        err instanceof Error
          ? err.message
          : "Could not open a guest session right now.",
      );
    } finally {
      setBusy(false);
    }
  };

  const arrows: GuidedArrow[] =
    selectedMode === "STRICT_OTB"
      ? []
      : steps.map((s, idx) => ({
          from: s.from,
          to: s.to,
          kind: idx === steps.length - 1 ? "you" : "alt",
          badge: String(idx + 1),
        }));

  return (
    <div className="scr">
      <AppBar
        variant="app"
        session={session}
        search={search}
        onSignIn={onSignIn}
        onSignOut={() => void onSignOut()}
      />

      <main className="t start-wrap">
        <div className="start-grid">
          <div className="start-copy">
            <Wordmark href={buildAppHref("/", search)} />
            <h1>
              Calculate with the pieces <em>standing still.</em>
            </h1>
            <p className="lede">
              chess2gm trains what happens in your head before you move:
              candidates, the opponent&apos;s best replies, and knowing when a
              line is finished.
            </p>
            <ol className="start-steps">
              <li>
                <strong>Record the lines you see.</strong> The board never
                changes while you think.
              </li>
              <li>
                <strong>Commit your choice.</strong> Your first attempt stays
                intact.
              </li>
              <li>
                <strong>Self-check first.</strong> Hints and the full receipt
                come after you decide.
              </li>
            </ol>

            <div className="start-mode">
              <span className="small muted">Default assistance mode</span>
              <div className="seg" role="group" aria-label="Assistance mode">
                {MODES.map((m) => (
                  <button
                    key={m}
                    type="button"
                    aria-pressed={selectedMode === m}
                    onClick={() => handleModePick(m)}
                  >
                    {modeLabel(m)}
                  </button>
                ))}
              </div>
            </div>

            {error ? (
              <p className="sheet-alert err" role="alert">
                {error}
              </p>
            ) : null}

            <div className="row-actions">
              <Button
                variant="primary"
                size="lg"
                disabled={busy}
                onClick={() => void handleStartToday()}
              >
                {busy ? "Starting…" : "Continue to Today"}
              </Button>
              {session.kind !== "ACCOUNT" ? (
                <Button variant="quiet" onClick={onSignIn}>
                  I have an account
                </Button>
              ) : null}
            </div>
            <p className="small muted">
              No account needed to try positions. Everything starts in your
              chosen mode.
            </p>
          </div>

          <div className="start-demo">
            <p className="start-hint" aria-live="polite">
              {hint}
            </p>
            <InteractiveBoard
              fen={DEMO_FEN}
              legalBaseFen={currentFen}
              mode={selectedMode}
              interactive
              selectedOrigin={selectedOrigin}
              trace={trace}
              guidedArrows={arrows}
              guidedDests={guidedDests}
              onOriginSelect={(sq) => void handleSelectOrigin(sq)}
              onMoveAttempt={(attempt) => void handleMoveAttempt(attempt)}
              label="Interactive still-board example"
            />
            <div className="start-line">
              <span className="mono">
                {steps.length > 0
                  ? steps.map((s) => s.san).join(" · ")
                  : "Your line appears here"}
              </span>
              {steps.length > 0 ? (
                <Button
                  size="sm"
                  variant="quiet"
                  onClick={() => {
                    setSteps([]);
                    setSelectedOrigin(null);
                    setGuidedDests([]);
                    setTrace(null);
                    setHint(
                      "Demo reset. Try recording a move without moving the pieces.",
                    );
                  }}
                >
                  Reset demo
                </Button>
              ) : null}
            </div>
          </div>
        </div>
      </main>
    </div>
  );
}
