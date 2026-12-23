import { useEffect, useState } from "react";
import {
  ApiClientError,
  createGuest,
  fetchBillingPlans,
  startGameImport,
} from "../api/client";
import type { BillingPlan, SessionState } from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Button } from "../components/Button";
import { ImportField, ThemeChoice } from "../components/Controls";
import { CheckIcon, LockIcon } from "../components/Icons";
import { SideTile } from "../components/GameRow";
import { List, ListRow } from "../components/ListRow";
import { LitHeading } from "../components/LitHeading";
import { Scene, type Position } from "../components/Scene";
import { formatPlanPrice } from "../lib/format";
import { buildAppHref, navigate } from "../lib/router";
import { ProgressHero } from "../features/progress/Hero";
import { Meter } from "../features/progress/Meter";
import { HomeBoardPicker } from "../features/settings/HomeBoardPicker";
import { HorizonStage, useHorizonDemo } from "./LandingHorizon";

const BEFORE = "3r2k1/1p3ppp/8/8/3q4/1Q6/P4PPP/2R3K1 w - - 0 24";
const AFTER = "3r2k1/1Q3ppp/8/8/3q4/8/P4PPP/2R3K1 b - - 0 24";
const YOUR_MOVE = { from: "b3", to: "b7", kind: "you" } as const;

/** One position through all four steps, so the pictures tell what the words say. */
const STEPS = [
  {
    title: "Calculate",
    line: "Write your lines from the position. The pieces stay where they are.",
    picture: { position: { fen: BEFORE, arrows: [YOUR_MOVE] }, from: "a8" },
  },
  {
    title: "Commit",
    line: "Your first attempt is kept exactly as you left it.",
    picture: { position: { fen: BEFORE, arrows: [YOUR_MOVE] }, from: "a8" },
    sealed: true,
  },
  {
    title: "Find it yourself",
    line: "You look again before anything points to the mistake.",
    picture: { position: { fen: AFTER }, from: "c6" },
  },
  {
    title: "Read the receipt",
    line: "Your line beside the one that mattered, move by move.",
    picture: {
      position: {
        fen: AFTER,
        arrows: [{ from: "d4", to: "d1", kind: "coach" }],
      },
      from: "c6",
    },
  },
] as const satisfies ReadonlyArray<{
  title: string;
  line: string;
  picture: { position: Position; from: string };
  sealed?: boolean;
}>;

const EXAMPLE_MOMENTS = [
  { side: "w", title: "Rapid, move 31", sub: "21 Nov", clock: "4:12" },
  { side: "b", title: "Blitz, move 18", sub: "19 Nov", clock: "1:55" },
  { side: "w", title: "Rapid, move 44", sub: "16 Nov", clock: "0:48" },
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
  const demo = useHorizonDemo();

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

  const handleFinderSubmit = async () => {
    const trimmed = username.trim();
    if (!trimmed) return;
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
          <div className="hero-in">
            <div className="hero-copy">
              <h1>Train the line you didn’t see.</h1>
              <p className="lede">
                Every player has a horizon: the move where calculation stops.
                chess2gm finds yours, then trains the moves just past it.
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
          </div>
          <HorizonStage step={demo.step} onChoose={demo.choose} />
        </section>

        <section className="band" id="how-it-works">
          <div className="band-in">
            <LitHeading>
              Puzzles check your move. chess2gm checks your lines.
            </LitHeading>
            <ol className="steps">
              {STEPS.map((step, i) => (
                <li key={step.title} className="step">
                  <span className="step-pic">
                    <Scene {...step.picture} size={6} />
                    {"sealed" in step ? (
                      <span className="step-lock">
                        <LockIcon />
                      </span>
                    ) : null}
                  </span>
                  <h3>
                    <span aria-hidden="true">{i + 1}</span> {step.title}
                  </h3>
                  <p>{step.line}</p>
                </li>
              ))}
            </ol>
          </div>
        </section>

        <section className="band" id="board">
          <div className="band-in">
            <LitHeading>Sit down at your own board</LitHeading>
            <p className="sub">
              Pick the one you already read without thinking. It changes
              everywhere, including the board above.
            </p>
            <HomeBoardPicker label="Your board" />
          </div>
        </section>

        <section className="band">
          <div className="band-in proof">
            <div>
              <LitHeading>Honest progress</LitHeading>
              <p className="sub">
                Real games, unseen tests and practice. Never blended into one
                score.
              </p>
            </div>
            <div className="lp-ex" role="group" aria-label="Example progress">
              <span className="example-tag">Example progress</span>
              <ProgressHero
                example
                source="Lichess rapid rating"
                was={1512}
                now={1576}
                goal={1700}
                step={50}
                unit="points"
                range={[1555, 1597]}
                sample={{ before: 84, after: 96, of: "game" }}
                status="up"
                word="Improving"
                tip="A change counts once the likely ranges stop overlapping. Example figures."
                period="autumn"
              />
              <div className="pn lp-meters">
                <ul className="mts">
                  <Meter
                    title="Tactics"
                    value={{ n: 13, of: 16 }}
                    tone="good"
                    word="Stronger"
                    drawn
                  />
                  <Meter
                    title="Defense"
                    value={{ n: 4, of: 11 }}
                    tone="work"
                    word="Weaker"
                    drawn
                  />
                  <Meter
                    title="Unseen test"
                    value={{ n: 15, of: 20 }}
                    note="13 of 20 last time. Too close to call it a change yet."
                    drawn
                  />
                </ul>
              </div>
            </div>
          </div>
        </section>

        <section className="band" id="games">
          <div className="band-in games">
            <div>
              <LitHeading>Start from your own games</LitHeading>
              <div className="finder">
                <ImportField
                  platform={platform}
                  onPlatform={setPlatform}
                  handle={username}
                  onHandle={setUsername}
                  busy={busy !== null}
                  submitLabel="Find moments"
                  busyLabel="Opening…"
                  onSubmit={() => void handleFinderSubmit()}
                >
                  {finderError ? (
                    <p className="c-err" role="alert">
                      {finderError}
                    </p>
                  ) : (
                    <p className="small muted">
                      Public games only. No password.
                    </p>
                  )}
                </ImportField>
              </div>
            </div>
            <div className="pn" role="group" aria-label="Example result">
              <header className="pn-h">
                <h3>3 moments in your last 50 games</h3>
                <span className="example-tag">Example</span>
              </header>
              <div className="pn-b">
                <List>
                  {EXAMPLE_MOMENTS.map((item) => (
                    <ListRow
                      key={item.title}
                      lead={<SideTile side={item.side} />}
                      title={item.title}
                      sub={item.sub}
                      value={`${item.clock} left`}
                    />
                  ))}
                </List>
              </div>
            </div>
          </div>
        </section>

        {primaryPro ? (
          <section className="band" id="pricing">
            <div className="band-in">
              <LitHeading>Free to train. Pro to go further.</LitHeading>
              <div className="plans seam">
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
                      "All your games, analyzed",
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
          <ThemeChoice />
        </div>
      </footer>
    </div>
  );
}
