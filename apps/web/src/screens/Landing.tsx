import { useEffect, useState, type FormEvent } from "react";
import {
  ApiClientError,
  createGuest,
  fetchBillingPlans,
  startGameImport,
} from "../api/client";
import type { BillingPlan, SessionState } from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Board, type BoardArrow } from "../components/Board";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { CheckIcon, ClockIcon, LockIcon } from "../components/Icons";
import { Ledger, type LedgerRowData } from "../components/Ledger";
import { MiniBoard, Row, Rows } from "../components/Row";
import { SectionHead } from "../components/SectionHead";
import { formatPlanPrice } from "../lib/format";
import { buildAppHref, navigate } from "../lib/router";
import { type ThemeMode, useTheme } from "../lib/theme";

const HERO_FEN = "3r2k1/1p3ppp/8/8/3q4/1Q6/P4PPP/2R3K1 w - - 0 24";

const HERO_ARROWS: BoardArrow[] = [
  { from: "b3", to: "b7", kind: "you", delay: 300 },
  { from: "d4", to: "d1", kind: "coach", delay: 1100 },
];

const EXAMPLE_LEDGER: LedgerRowData[] = [
  {
    kind: "strip",
    title: "Real games",
    sub: "Lichess rapid",
    scale: [1440, 1720],
    then: { v: 1512, lo: 1486, hi: 1538 },
    now: { v: 1576, lo: 1555, hi: 1597 },
    goal: { v: 1700, tag: "Goal 1700" },
    verdict: {
      kind: "up",
      word: "Improved",
      note: "+64 points",
      tip: "The ranges no longer overlap. Example data from 84 baseline games and 96 since.",
    },
  },
  {
    kind: "strip",
    title: "Unseen tests",
    sub: "Calculation, 20 positions",
    scale: [0, 20],
    then: { v: 13, lo: 9, hi: 17 },
    now: { v: 15, lo: 11, hi: 18 },
    unit: "of 20",
    verdict: {
      kind: "flat",
      word: "No reliable change yet",
      note: "Ranges overlap",
      tip: "Positions you have never seen, in Standard.",
    },
  },
  {
    kind: "shares",
    title: "Practice",
    sub: "First attempts",
    shares: [
      { n: 31, of: 48, nm: "Decisions" },
      { n: 26, of: 43, nm: "Lines held" },
    ],
    verdict: {
      kind: "practice",
      word: "Practice",
      note: "Not proof of improvement",
      tip: "Positions get harder as you improve, so practice rates can fall while you get better.",
    },
  },
];

const EXAMPLE_MOMENTS = [
  { title: "Rapid, 21 Nov", sub: "Move 31, White", clock: "4:12" },
  { title: "Blitz, 19 Nov", sub: "Move 18, Black", clock: "1:55" },
  { title: "Rapid, 16 Nov", sub: "Move 44, White", clock: "0:48" },
] as const;

export function Landing({
  session,
  search,
  onSessionRefresh,
  onSignIn,
}: {
  session: SessionState;
  search: string;
  onSessionRefresh: () => Promise<void>;
  onSignIn: () => void;
}) {
  const [platform, setPlatform] = useState<"LICHESS" | "CHESS_COM">("LICHESS");
  const [username, setUsername] = useState("");
  const [plans, setPlans] = useState<BillingPlan[] | null>(null);
  const [busy, setBusy] = useState<"guest" | "signin" | "import" | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [finderError, setFinderError] = useState<string | null>(null);
  const [theme, setTheme] = useTheme();

  useEffect(() => {
    const controller = new AbortController();
    fetchBillingPlans(controller.signal)
      .then((list) => setPlans(list))
      .catch(() => setPlans(null));
    return () => controller.abort();
  }, []);

  const ensureGuestAndGoToday = async (mode: "guest" | "import") => {
    setBusy(mode);
    setNotice(null);
    setFinderError(null);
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
      const msg =
        err instanceof Error
          ? err.message
          : "Could not start a guest session right now.";
      setNotice(msg);
    } finally {
      setBusy(null);
    }
  };

  const handleSignIn = () => {
    onSignIn();
  };

  const handleFinderSubmit = async (event: FormEvent) => {
    event.preventDefault();
    const trimmed = username.trim();
    if (!trimmed) {
      await ensureGuestAndGoToday("import");
      return;
    }
    setBusy("import");
    setNotice(null);
    setFinderError(null);
    try {
      if (session.kind === "SIGNED_OUT") {
        await createGuest();
        await onSessionRefresh();
      }
      await startGameImport(platform, trimmed);
      navigate(buildAppHref("/today", search));
    } catch (err) {
      setFinderError(
        err instanceof Error
          ? err.message
          : "Could not queue game import right now.",
      );
    } finally {
      setBusy(null);
    }
  };

  const monthlyPro = plans?.find((p) => p.planKey === "pro_monthly") ?? null;
  const annualPro = plans?.find((p) => p.planKey === "pro_annual") ?? null;
  const primaryPro = monthlyPro ?? annualPro ?? plans?.[0] ?? null;

  return (
    <div className="scr lp">
      <AppBar
        variant="landing"
        session={session}
        search={search}
        showPricingNav={primaryPro !== null}
        onTryPosition={() => void ensureGuestAndGoToday("guest")}
        onSignIn={() => void handleSignIn()}
        busyAction={busy}
      />

      {notice ? (
        <div className="notice-bar" role="status">
          <p>{notice}</p>
          <Button size="sm" onClick={() => setNotice(null)}>
            Dismiss
          </Button>
        </div>
      ) : null}

      <main>
        <section className="hero">
          <div>
            <div
              className="notation"
              aria-label="24. Queen takes b7, a mistake. 24... Queen d1 check, a strong reply."
            >
              <div className="nl you">
                <span className="mv">
                  <span className="no">24.</span>Qxb7
                  <span className="gl">?</span>
                </span>
                <span className="why">you saw</span>
              </div>
              <div className="nl coach">
                <span className="mv">
                  <span className="no">24…</span>Qd1+!
                </span>
                <span className="why">you missed</span>
              </div>
            </div>
            <h1>Train the line you didn&apos;t see.</h1>
            <p className="lede">
              Puzzles check your move. chess2gm checks your lines.
            </p>
            <div className="cta">
              <Button
                variant="primary"
                size="lg"
                disabled={busy !== null}
                onClick={() => void ensureGuestAndGoToday("guest")}
              >
                Try a position
              </Button>
              <Button
                size="lg"
                disabled={busy !== null}
                onClick={() => void ensureGuestAndGoToday("import")}
              >
                Bring your games
              </Button>
            </div>
            <p className="fine">No account needed.</p>
          </div>
          <figure className="hero-board">
            <Board
              fen={HERO_FEN}
              arrows={HERO_ARROWS}
              label="White to move. Amber arrow: Qxb7 takes a pawn. Blue arrow: Black replies Qd1 check, mating after Rxd1 Rxd1."
            />
          </figure>
        </section>

        <section className="band" id="how-it-works">
          <div className="band-in">
            <h2>How a position works</h2>
            <ol className="steps">
              <li className="step">
                <div className="frag" aria-hidden="true">
                  <div className="toks">
                    <span className="tok you">24.Qxb7</span>
                    <span className="tok them">Rb8</span>
                    <span className="tok you">25.Qe4</span>
                  </div>
                </div>
                <h3>Calculate</h3>
                <p>The board never moves.</p>
              </li>
              <li className="step">
                <div className="frag" aria-hidden="true">
                  <span className="plunger">Commit 24.Qxb7</span>
                  <span className="lock">
                    <LockIcon />
                    Attempt 1
                  </span>
                </div>
                <h3>Commit</h3>
                <p>Attempt 1 is kept as it is.</p>
              </li>
              <li className="step">
                <div className="frag" aria-hidden="true">
                  <span className="coachline">
                    Something in your lines doesn&apos;t hold.
                  </span>
                </div>
                <h3>Find it yourself</h3>
                <p>No hints unless you ask.</p>
              </li>
              <li className="step">
                <div className="frag" aria-hidden="true">
                  <div className="toks">
                    <span className="tok you">24.Qxb7</span>
                    <span className="tok coach">24…Qd1+</span>
                    <span className="tok coach">Rxd1#</span>
                  </div>
                </div>
                <h3>Read the receipt</h3>
                <p>Your lines beside the ones that mattered.</p>
              </li>
            </ol>
          </div>
        </section>

        <section className="band">
          <div className="band-in proof">
            <div>
              <h2>Honest progress</h2>
              <p className="sub">
                Real games, unseen tests and practice. Never blended into one
                score.
              </p>
            </div>
            <div aria-label="Example progress ledger">
              <span className="example-tag">Example progress</span>
              <Ledger rows={EXAMPLE_LEDGER} />
            </div>
          </div>
        </section>

        <section className="band" id="games">
          <div className="band-in games">
            <div>
              <h2>Start from your own games</h2>
              <form
                className="finder"
                onSubmit={(e) => void handleFinderSubmit(e)}
              >
                <div className="seg" role="group" aria-label="Platform">
                  <button
                    type="button"
                    aria-pressed={platform === "LICHESS"}
                    onClick={() => setPlatform("LICHESS")}
                  >
                    Lichess
                  </button>
                  <button
                    type="button"
                    aria-pressed={platform === "CHESS_COM"}
                    onClick={() => setPlatform("CHESS_COM")}
                  >
                    Chess.com
                  </button>
                </div>
                <div className="field">
                  <input
                    aria-label="Username"
                    placeholder="Your username"
                    autoComplete="off"
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                  />
                  <Button type="submit" disabled={busy !== null}>
                    Find moments
                  </Button>
                </div>
                {finderError ? (
                  <p className="small" role="alert">
                    {finderError}
                  </p>
                ) : (
                  <p className="small muted">Public games only. No password.</p>
                )}
              </form>
            </div>
            <div className="moments" aria-label="Example result">
              <span className="example-tag">Example moments</span>
              <SectionHead title="3 moments in your last 50 games" />
              <Rows>
                {EXAMPLE_MOMENTS.map((item) => (
                  <Row
                    key={`${item.title}-${item.sub}`}
                    visual={<MiniBoard />}
                    title={item.title}
                    sub={item.sub}
                    trailing={
                      <Chip>
                        <ClockIcon />
                        {item.clock} left
                      </Chip>
                    }
                  />
                ))}
              </Rows>
            </div>
          </div>
        </section>

        {primaryPro ? (
          <section className="band" id="pricing">
            <div className="band-in">
              <h2>Free to train. Pro to go further.</h2>
              <div className="plans">
                <div className="plan">
                  <h3>Free</h3>
                  <p className="price">
                    {formatPlanPrice(0, primaryPro.currency)}
                  </p>
                  <ul>
                    {[
                      "Checking and receipts",
                      "Progress",
                      "Your recent games",
                      "Export and erase your data",
                    ].map((item) => (
                      <li key={item}>
                        <CheckIcon />
                        <span>{item}</span>
                      </li>
                    ))}
                  </ul>
                  <Button
                    disabled={busy !== null}
                    onClick={() => void ensureGuestAndGoToday("guest")}
                  >
                    Try a position
                  </Button>
                </div>
                <div className="plan pro">
                  <h3>Pro</h3>
                  <p className="price">
                    {formatPlanPrice(
                      primaryPro.amountCents,
                      primaryPro.currency,
                    )}
                    <small>
                      {primaryPro.cadence === "ANNUAL" ? "a year" : "a month"}
                    </small>
                  </p>
                  <ul>
                    {[
                      "Adaptive session plans",
                      "Unseen tests",
                      "Play-outs and opening recall",
                      "All your games, analysed",
                    ].map((item) => (
                      <li key={item}>
                        <CheckIcon />
                        <span>{item}</span>
                      </li>
                    ))}
                  </ul>
                  <Button
                    variant="primary"
                    disabled={busy !== null}
                    onClick={() => void handleSignIn()}
                  >
                    Start Pro
                  </Button>
                  {annualPro && primaryPro.planKey !== annualPro.planKey ? (
                    <p className="tiny">
                      Or{" "}
                      {formatPlanPrice(
                        annualPro.amountCents,
                        annualPro.currency,
                      )}{" "}
                      billed annually.
                    </p>
                  ) : null}
                </div>
              </div>
            </div>
          </section>
        ) : null}
      </main>

      <footer>
        <span>chess2gm by Torkiv</span>
        <div className="foot-end">
          <div className="seg" role="group" aria-label="Theme">
            {(
              [
                ["system", "System"],
                ["evening", "Evening"],
                ["day", "Day"],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                aria-pressed={theme === id}
                onClick={() => setTheme(id as ThemeMode)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      </footer>
    </div>
  );
}
