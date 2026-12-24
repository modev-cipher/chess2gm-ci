import { useState } from "react";
import { ApiClientError, createGuest } from "../api/client";
import type { SessionState } from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { HomeBoardPicker } from "../features/settings/HomeBoardPicker";
import { Button } from "../components/Button";
import { ModeTiles } from "../components/Controls";
import {
  InteractiveBoard,
  type BoardTraceCue,
  type GuidedArrow,
} from "../components/InteractiveBoard";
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
import {
  type AssistanceMode,
  type FixturePreset,
  buildAppHref,
  navigate,
} from "../lib/router";

const DEMO_FEN =
  "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3";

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
    <div className="scr sb-page">
      <AppBar
        variant="app"
        session={session}
        search={search}
        onSignIn={onSignIn}
        onSignOut={() => void onSignOut()}
      />

      <main className="sb-main">
        <div className="start-grid">
          <div className="start-copy">
            <h1>Calculate with the pieces standing still.</h1>
            <p className="lede">
              Record the lines you see. The board stays put until you commit.
            </p>

            <div className="start-mode">
              <h2>Where do you usually play?</h2>
              <HomeBoardPicker label="Where do you usually play?" />
            </div>

            <div className="start-mode">
              <h2>How much help do you want?</h2>
              <ModeTiles value={selectedMode} onChange={handleModePick} />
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
            <p className="small muted">No account needed.</p>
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
              <span className="start-moves">
                {steps.length > 0
                  ? steps.map((s) => s.san).join(" ")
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
