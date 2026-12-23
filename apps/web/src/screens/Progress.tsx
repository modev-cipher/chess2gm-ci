import {
  useEffect,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
  type RefObject,
} from "react";
import {
  ApiClientError,
  createGuest,
  fetchProgressBundle,
} from "../api/client";
import type { ConsistencySummary, SessionState } from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Button } from "../components/Button";
import { ErrorState } from "../components/ErrorState";
import { HintButton } from "../components/HintButton";
import { Info } from "../components/Info";
import { CheckIcon, PlayIcon } from "../components/Icons";
import { StartButton, ViewSwitch } from "../components/Controls";
import { ASSISTANCE_MODES, modeLabel, pluralize } from "../lib/format";
import { Panel, SheetLayout, TableLayout } from "../components/Layout";
import { PageHead } from "../components/PageParts";
import { TableBoard } from "../components/TableBoard";
import type {
  ProgressHero as ProgressHeroView,
  ProgressViewModel,
  TrainingView,
} from "../dev/fixtures";
import {
  loadWorkbenchPrefs,
  useWorkbenchPrefs,
} from "../features/capture/localStore";
import { ProgressHero } from "../features/progress/Hero";
import { Meter, percent } from "../features/progress/Meter";
import { buildProgressViewModel } from "../lib/progressMap";
import {
  buildAppHref,
  navigate,
  type AssistanceMode,
  type FixturePreset,
} from "../lib/router";

function handleSpaClick(event: MouseEvent<HTMLAnchorElement>, href: string) {
  if (
    event.defaultPrevented ||
    event.metaKey ||
    event.ctrlKey ||
    event.shiftKey ||
    event.altKey ||
    event.button !== 0
  ) {
    return;
  }
  if (href.startsWith("/")) {
    event.preventDefault();
    navigate(href);
  }
}

function HeroSection({
  hero,
  search,
  hideRatings,
}: {
  hero: ProgressHeroView;
  search: string;
  hideRatings: boolean;
}) {
  if (hero.kind === "rating" && hideRatings) {
    const trainSettingsHref = buildAppHref("/settings?tab=train", search);
    return (
      <section
        className="pn hr"
        aria-labelledby="pf-hero-h"
        data-testid="ratings-hidden-card"
      >
        <p className="hr-src">{hero.source}</p>
        <h2 className="pf-rating hr-n" id="pf-hero-h">
          <span>Ratings hidden</span>
        </h2>
        <p className="hr-meta">
          You chose to train without seeing rating figures. Your results are
          still being recorded.
        </p>
        <p className="hr-more">
          <span>Trend: {hero.word}</span>
          <a
            className="b sm"
            href={trainSettingsHref}
            onClick={(e) => handleSpaClick(e, trainSettingsHref)}
          >
            Show ratings in Settings
          </a>
        </p>
      </section>
    );
  }

  if (hero.kind === "forming") {
    const gamesHref = hero.realGames.action
      ? buildAppHref(hero.realGames.action.href, search)
      : null;
    return (
      <section className="pn hr" aria-labelledby="pf-hero-h">
        <p className="hr-src">
          First attempts in {hero.modeLabel}, your default mode
        </p>
        <h2 className="pf-rating hr-n" id="pf-hero-h">
          <b>{hero.n}</b>
          <span className="of">
            {hero.n >= hero.of ? "first attempts" : `of ${hero.of}`}
          </span>
          <HintButton className="hr-pill" tip={hero.tip}>
            <span>
              {hero.n >= hero.of ? "Baseline set" : "Baseline forming"}
            </span>
          </HintButton>
        </h2>
        <p className="hr-meta">
          {hero.n >= hero.of
            ? "Practice changes are now measured against this baseline."
            : `After ${hero.of}, every change is measured against this baseline.`}
        </p>
        {hero.n >= hero.of ? null : (
          <progress className="pf-form" value={hero.n} max={hero.of}>
            {hero.n} of {hero.of}
          </progress>
        )}
        <p className="hr-more">
          <span>{hero.realGames.label}</span>
          {hero.realGames.action && gamesHref ? (
            <a
              className="b sm"
              href={gamesHref}
              onClick={(e) => handleSpaClick(e, gamesHref)}
            >
              {hero.realGames.action.label}
            </a>
          ) : null}
        </p>
      </section>
    );
  }

  if (hero.kind === "rate") {
    return (
      <ProgressHero
        source={hero.source}
        was={hero.wasPct}
        now={hero.nowPct}
        goal={null}
        step={10}
        suffix="%"
        unit="points"
        sample={{ ...hero.sample, of: "move" }}
        status={hero.status}
        word={hero.word}
        tip={hero.tip}
        period={hero.periodLabel}
      />
    );
  }

  return (
    <ProgressHero
      source={hero.source}
      was={hero.was}
      now={hero.now}
      goal={hero.goal}
      step={50}
      unit="points"
      range={hero.nowRange}
      sample={{ ...hero.sample, of: "game" }}
      status={hero.status}
      word={hero.word}
      tip={hero.tip}
      period={hero.periodLabel}
    />
  );
}

function NextCard({
  next,
  search,
}: {
  next: ProgressViewModel["next"];
  search: string;
}) {
  const actionHref = buildAppHref(next.href, search);
  return (
    <Panel
      id="pf-next-h"
      title={next.title}
      aside="Train next"
      foot={
        <a
          className="c-start"
          href={actionHref}
          onClick={(e) => handleSpaClick(e, actionHref)}
        >
          <PlayIcon />
          {next.actionLabel}
        </a>
      }
    >
      {next.miss ? (
        <p className="pn-note">
          Missed in {next.miss.n} of {pluralize(next.miss.of, "line", "lines")}.
        </p>
      ) : next.sub ? (
        <p className="pn-note">{next.sub}</p>
      ) : null}
      {next.also ? <p className="pn-note">{next.also}</p> : null}
    </Panel>
  );
}

function TreeSvg({ lines, className }: { lines: number[]; className: string }) {
  const n = lines.length;
  const maxDepth = Math.max(6, ...lines);
  const height = 10 + maxDepth * 9;
  const xs = n === 1 ? [17] : lines.map((_, i) => 6 + (i * 22) / (n - 1));
  return (
    <svg className={className} viewBox={`0 0 34 ${height}`} aria-hidden="true">
      <circle cx="17" cy="5" r="2.4" stroke="none" />
      {lines.map((d, i) => {
        const baseX = xs[i] ?? 17;
        const pts: Array<[number, number]> = [[17, 5]];
        for (let p = 1; p <= d; p += 1) {
          const x = baseX + (p === 1 ? 0 : p % 2 === 0 ? 2.2 : -2.2);
          pts.push([x, 5 + p * 9]);
        }
        const path = pts
          .map(([x, y], k) => `${k ? "L" : "M"}${x.toFixed(1)} ${y}`)
          .join(" ");
        return (
          <g key={i}>
            <path
              d={path}
              fill="none"
              strokeWidth="1.3"
              strokeLinejoin="round"
            />
            {pts.slice(1).map(([px, py], j) => (
              <circle
                key={j}
                cx={px.toFixed(1)}
                cy={py}
                r="1.7"
                stroke="none"
              />
            ))}
          </g>
        );
      })}
    </svg>
  );
}

function UnlockLink({ action }: { action: { label: string; href: string } }) {
  return (
    <a
      className="b sm"
      href={action.href}
      onClick={(e) => handleSpaClick(e, action.href)}
    >
      {action.label}
    </a>
  );
}

interface UnlockItem {
  title: string;
  note: string;
  action?: { label: string; href: string };
}

function TrainingSection({
  training,
  activeMode,
  onModeChange,
  mounted,
}: {
  training: TrainingView;
  activeMode: AssistanceMode;
  onModeChange: (mode: AssistanceMode) => void;
  mounted: boolean;
}) {
  const { tests, practice, trees, misses, stick, skills } = training;

  const skillMeters = [...(skills ?? [])]
    .map((item) => ({
      title: item.label,
      value: { n: item.fullCount, of: item.assessedSample },
      band: item.band,
      early: item.provisional,
    }))
    .sort(
      (a, b) =>
        Number(a.early) - Number(b.early) ||
        percent(b.value) - percent(a.value),
    );

  const seen = [...(misses ?? [])]
    .map((item) => ({
      title: item.title,
      value: { n: item.of - item.n, of: item.of },
    }))
    .sort((a, b) => percent(b.value) - percent(a.value));
  const weakest = seen
    .filter((item) => item.value.of >= 5 && item.value.n < item.value.of)
    .at(-1);

  const answers: ReactNode[] = [];
  if (tests.kind === "baseline") {
    answers.push(
      <Meter
        key="tests"
        title="Unseen test"
        value={tests.was}
        note="Your baseline. A retest will show what changed."
        drawn={mounted}
      />,
    );
  } else if (tests.kind === "compare") {
    answers.push(
      <Meter
        key="tests"
        title="Unseen test"
        value={tests.now}
        tone={
          tests.word === "Improved"
            ? "good"
            : tests.word === "Lower"
              ? "work"
              : "steady"
        }
        word={
          tests.word === "Improved" || tests.word === "Lower"
            ? tests.word
            : undefined
        }
        note={`${tests.was.n} of ${tests.was.of} last time.${
          tests.word === "No reliable change yet"
            ? " Too close to call it a change yet."
            : ""
        }`}
        drawn={mounted}
      />,
    );
  }
  if (practice.kind === "rates") {
    answers.push(
      <Meter
        key="decisions"
        title="Practice, the right move"
        value={practice.decisions}
        drawn={mounted}
      />,
    );
    if (practice.lines) {
      answers.push(
        <Meter
          key="lines"
          title="Practice, the whole line"
          value={practice.lines}
          drawn={mounted}
        />,
      );
    }
  }
  for (const item of stick ?? []) {
    answers.push(
      <Meter
        key={item.title}
        title={`Reviews, ${item.title.toLowerCase()}`}
        value={{ n: item.n, of: item.of }}
        drawn={mounted}
      />,
    );
  }

  const halves: ReactNode[] = [];
  if (skillMeters.length > 0) {
    halves.push(
      <section className="pn pf-cell" key="skills">
        <h3>Your skills</h3>
        <ul className="mts">
          {skillMeters.map((item) => (
            <Meter
              key={item.title}
              title={item.title}
              value={item.value}
              early={item.early}
              tone={
                item.band === "STRONGER"
                  ? "good"
                  : item.band === "WEAKER"
                    ? "work"
                    : "steady"
              }
              word={
                item.band === "STRONGER"
                  ? "Stronger"
                  : item.band === "WEAKER"
                    ? "Weaker"
                    : undefined
              }
              drawn={mounted}
            />
          ))}
        </ul>
      </section>,
    );
  }
  if (seen.length > 0) {
    halves.push(
      <section className="pn pf-cell" key="seen">
        <h3>What your lines catch</h3>
        <ul className="mts">
          {seen.map((item) => (
            <Meter
              key={item.title}
              title={item.title}
              value={item.value}
              tone={item === weakest ? "work" : "steady"}
              word={item === weakest ? "Lowest" : undefined}
              drawn={mounted}
            />
          ))}
        </ul>
      </section>,
    );
  }
  if (answers.length > 0) {
    halves.push(
      <section className="pn pf-cell is-wide" key="answers">
        <h3>
          How often you are right
          {practice.kind === "rates" ? <Info text={practice.tip} /> : null}
        </h3>
        <ul className="mts">{answers}</ul>
      </section>,
    );
  }

  const calcPanel = trees ? (
    <section className="pn pf-cell pf-calc">
      <h3>How you calculate</h3>
      <p className="pf-calc-sub">
        The shape of your first attempts, before any hints. Longer is not better
        by itself.
      </p>
      <div className="pf-trees">
        <figure>
          <div className="row">
            {trees.was.map((lines, idx) => (
              <TreeSvg key={idx} lines={lines} className="tree-was" />
            ))}
          </div>
          <figcaption>
            <b>{trees.now ? "First ten" : `First ${trees.was.length}`}</b>
            {trees.depth[0]} moves deep, {trees.cand[0]} first{" "}
            {trees.cand[0] === 1 ? "move" : "moves"}
          </figcaption>
        </figure>
        {trees.now ? (
          <figure className="recent">
            <div className="row">
              {trees.now.map((lines, idx) => (
                <TreeSvg key={idx} lines={lines} className="tree-now" />
              ))}
            </div>
            <figcaption>
              <b>Last ten</b>
              {trees.depth[1]} moves deep, {trees.cand[1]} first{" "}
              {trees.cand[1] === 1 ? "move" : "moves"}
            </figcaption>
          </figure>
        ) : (
          <figure>
            <p className="pf-empty m-0">
              {(() => {
                const remaining = Math.max(1, 20 - trees.was.length);
                return `Your last ten appear after ${remaining} more ${
                  remaining === 1 ? "position" : "positions"
                }.`;
              })()}
            </p>
          </figure>
        )}
      </div>
    </section>
  ) : null;

  return (
    <section className="pf-train" aria-labelledby="pf-train-h">
      <div className="pf-train-head">
        <h2 id="pf-train-h">Training</h2>
        <ViewSwitch
          value={activeMode}
          onChange={onModeChange}
          label="Mode for training figures"
          options={ASSISTANCE_MODES.map((mode) => ({
            value: mode,
            label: modeLabel(mode),
          }))}
        />
      </div>
      <div className="pf-cells" data-part>
        {halves}
        {calcPanel}
      </div>
    </section>
  );
}

/** What this page cannot show yet, and what would fill it. */
function UnlocksPanel({
  training,
  heroKind,
  session,
  search,
}: {
  training: TrainingView;
  heroKind: ProgressHeroView["kind"];
  session: SessionState;
  search: string;
}) {
  const { tests, practice, trees, misses, stick } = training;
  const unlockItems: UnlockItem[] = [];
  if (tests.kind === "none") {
    const testReady =
      practice.kind === "rates" || heroKind === "rating" || heroKind === "rate";
    if (testReady) {
      const isProAccount = session.kind === "ACCOUNT" && session.tier === "PRO";
      if (isProAccount) {
        unlockItems.push({
          title: "Unseen tests",
          note: "Ready to take",
          action: {
            label: "Take test",
            href: `${buildAppHref("/drills", search)}#unseen-tests`,
          },
        });
      } else {
        unlockItems.push({
          title: "Unseen tests",
          note: "Ready to take with Pro",
          action: {
            label: "See Pro",
            href: buildAppHref("/plan", search),
          },
        });
      }
    } else {
      unlockItems.push({
        title: "Unseen tests",
        note: "After your baseline",
      });
    }
  }
  if (!trees) {
    unlockItems.push({
      title: "How you calculate",
      note: "Once your lines are measured",
    });
  }
  if (!misses) {
    unlockItems.push({
      title: "What your lines catch",
      note: "Once your first lines are checked",
    });
  }
  if (!stick) {
    unlockItems.push({
      title: "Reviews",
      note: "Reviews start a few days after you finish a position",
    });
  }

  if (unlockItems.length === 0) return null;
  return (
    <Panel id="pf-unlocks-h" title="Still to come">
      <ul className="pf-unlocks">
        {unlockItems.map((item) => (
          <li key={item.title}>
            <span>
              <b>{item.title}</b>
              <small>{item.note}</small>
            </span>
            {item.action ? <UnlockLink action={item.action} /> : null}
          </li>
        ))}
      </ul>
    </Panel>
  );
}

function ConsistencySection({
  consistency,
}: {
  consistency: ProgressViewModel["consistency"];
}) {
  if (!consistency.enabled) {
    return (
      <div className="pf-cons">
        <Panel id="pf-cons-h" title="Consistency">
          <p className="pn-note">Weekly streak is paused.</p>
        </Panel>
      </div>
    );
  }

  return (
    <div className="pf-cons">
      <Panel
        id="pf-cons-h"
        title={
          consistency.streakWeeks > 0
            ? `${pluralize(consistency.streakWeeks, "week", "weeks")} in a row`
            : "This week"
        }
        aside={
          consistency.currentDays >= consistency.targetDays ? (
            <span className="pf-done">
              <CheckIcon /> This week done
            </span>
          ) : (
            `${consistency.currentDays} of ${pluralize(consistency.targetDays, "day", "days")}`
          )
        }
      >
        <div className="pf-weeks">
          {consistency.weeks.map((week, idx) => (
            <div
              key={idx}
              className={`pf-week${week.beforeStart ? " pre" : ""}${
                !week.beforeStart && week.activeDays >= week.targetDays
                  ? " met"
                  : ""
              }${week.now ? " now" : ""}`}
              role={week.beforeStart ? undefined : "img"}
              aria-hidden={week.beforeStart || undefined}
              aria-label={
                week.beforeStart
                  ? undefined
                  : `${week.label}: ${week.activeDays} of ${week.targetDays} days`
              }
            >
              {Array.from({ length: 7 }, (_, k) => (
                <i
                  key={k}
                  className={
                    !week.beforeStart && k < week.activeDays ? "on" : undefined
                  }
                />
              ))}
            </div>
          ))}
        </div>
        <p className="pf-weeks-ends" aria-hidden="true">
          <span>{consistency.weeks[0]?.label}</span>
          <span>{consistency.weeks.at(-1)?.label}</span>
        </p>
      </Panel>
    </div>
  );
}

function HowProgressDialog({
  dialogRef,
  onClose,
}: {
  dialogRef: RefObject<HTMLDialogElement | null>;
  onClose: () => void;
}) {
  return (
    <dialog
      ref={dialogRef}
      className="pf-drawer"
      aria-labelledby="pf-drawer-h"
      onClick={(e) => {
        if (e.target === dialogRef.current) {
          dialogRef.current?.close();
        }
      }}
      onClose={onClose}
    >
      <div className="pf-drawer-head">
        <h2 id="pf-drawer-h">How progress is measured</h2>
        <button
          className="pf-close"
          type="button"
          aria-label="Close"
          onClick={() => dialogRef.current?.close()}
        >
          &times;
        </button>
      </div>
      <dl className="pf-how">
        <dt>Real games</dt>
        <dd>
          Your rated games against your own baseline period. A change counts
          only once the likely ranges stop overlapping.
        </dd>
        <dt>Unseen tests</dt>
        <dd>20 positions you have never seen and never train on.</dd>
        <dt>Practice</dt>
        <dd>
          First attempts on new positions. Positions get harder as you improve,
          so practice is never proof of improvement. Open and abandoned sessions
          aren't counted.
        </dd>
        <dt>What your lines catch</dt>
        <dd>
          From checked first attempts, counted only where that kind of miss
          could happen.
        </dd>
        <dt>Stronger and weaker</dt>
        <dd>
          Each skill beside your own overall result, allowing for how hard the
          positions were. Never beside other players.
        </dd>
        <dt>How you calculate</dt>
        <dd>
          The typical shape of your submitted lines. Longer isn't better by
          itself.
        </dd>
        <dt>Reviews</dt>
        <dd>
          Reviews: the same positions again, and related ones you haven&apos;t
          seen. Counted apart from first attempts.
        </dd>
        <dt>Consistency</dt>
        <dd>Days you trained. It never raises or lowers a learning measure.</dd>
        <dt>Small samples</dt>
        <dd>
          A percentage from a few positions can swing widely, so each one shows
          its count, and fewer than five show no percentage. Hover a change for
          its likely range.
        </dd>
      </dl>
    </dialog>
  );
}

export function Progress({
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
  const prefs = useWorkbenchPrefs();
  const [model, setModel] = useState<ProgressViewModel | null>(null);
  const [consistency, setConsistency] = useState<ConsistencySummary | null>(
    null,
  );
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [reloadTick, setReloadTick] = useState(0);
  const [trainingMode, setTrainingMode] = useState<AssistanceMode | null>(null);
  const [mounted, setMounted] = useState(false);
  const dialogRef = useRef<HTMLDialogElement>(null);
  const howBtnRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!model) return;
    if (
      loadWorkbenchPrefs().motionPref === "off" ||
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      setMounted(true);
      return;
    }
    setMounted(false);
    let raf2 = 0;
    const raf1 = requestAnimationFrame(() => {
      raf2 = requestAnimationFrame(() => setMounted(true));
    });
    return () => {
      cancelAnimationFrame(raf1);
      cancelAnimationFrame(raf2);
    };
  }, [model]);

  useEffect(() => {
    let active = true;
    const controller = new AbortController();

    async function load() {
      setLoading(true);
      setError(null);
      setTrainingMode(null);
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../dev/fixtures");
        if (!active) return;
        setModel(fx.getFixtureProgress(fixturePreset));
        setConsistency(
          fixturePreset === "guest" ? null : fx.FIXTURE_CONSISTENCY,
        );
        setLoading(false);
        return;
      }

      if (session.kind === "SIGNED_OUT") {
        setModel(null);
        setConsistency(null);
        setLoading(false);
        return;
      }

      try {
        const { summary, progression } = await fetchProgressBundle(
          controller.signal,
        );
        if (!active) return;
        setModel(
          buildProgressViewModel(
            summary,
            progression,
            loadWorkbenchPrefs().defaultMode,
          ),
        );
        setConsistency(progression.consistency);
      } catch (err) {
        if (!active || controller.signal.aborted) return;
        setError(
          err instanceof ApiClientError
            ? err.message
            : "Could not load Progress right now.",
        );
      } finally {
        if (active) setLoading(false);
      }
    }

    void load();
    return () => {
      active = false;
      controller.abort();
    };
  }, [session, fixturePreset, reloadTick]);

  const handleSignIn = () => {
    onSignIn();
  };

  const handleStartGuest = async () => {
    setBusy("guest");
    setNotice(null);
    try {
      await createGuest();
      await onSessionRefresh();
    } catch (err) {
      setNotice(
        err instanceof Error
          ? err.message
          : "Could not start a guest session right now.",
      );
    } finally {
      setBusy(null);
    }
  };

  const activeMode = trainingMode ?? model?.defaultMode ?? "STANDARD";

  return (
    <div className="scr sb-page co-page">
      <AppBar
        variant="app"
        current="progress"
        session={session}
        search={search}
        consistency={consistency}
        onSignIn={() => void handleSignIn()}
        onSignOut={onSignOut}
        busyAction={busy}
      />

      <main className="sb-main">
        {notice ? (
          <div className="co-notice" role="status">
            <p>{notice}</p>
            <Button size="sm" variant="quiet" onClick={() => setNotice(null)}>
              Dismiss
            </Button>
          </div>
        ) : null}
        {loading ? (
          <p role="status" aria-busy="true">
            <span className="sr-only">Loading progress…</span>
          </p>
        ) : error ? (
          <ErrorState
            title="Could not load Progress"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : session.kind === "SIGNED_OUT" && !fixturePreset ? (
          <>
            <PageHead title="Progress" />
            <TableLayout
              board={
                <TableBoard
                  position={null}
                  label="The pieces, ready to start"
                />
              }
            >
              <Panel
                id="pf-out"
                title="Your progress starts with one position"
                foot={
                  <>
                    <StartButton
                      disabled={busy !== null}
                      onClick={() => void handleStartGuest()}
                    >
                      Try a position
                    </StartButton>
                    <Button
                      disabled={busy !== null}
                      onClick={() => void handleSignIn()}
                    >
                      Sign in
                    </Button>
                  </>
                }
              >
                <p className="pn-note">
                  Real games, unseen tests and practice are measured apart, and
                  never blended into one score.
                </p>
              </Panel>
            </TableLayout>
          </>
        ) : model ? (
          <div className="pf">
            <PageHead
              title="Progress"
              sub={model.subtitle}
              tool={
                <button
                  ref={howBtnRef}
                  className="b sm quiet"
                  type="button"
                  onClick={() => dialogRef.current?.showModal()}
                >
                  How it’s measured
                </button>
              }
            />

            <SheetLayout
              lead="main"
              side={
                <>
                  <NextCard next={model.next} search={search} />
                  {prefs.hideStreaks ? null : (
                    <ConsistencySection consistency={model.consistency} />
                  )}
                  <UnlocksPanel
                    training={model.training[activeMode]}
                    heroKind={model.hero.kind}
                    session={session}
                    search={search}
                  />
                </>
              }
            >
              <HeroSection
                hero={model.hero}
                search={search}
                hideRatings={prefs.hideRatings}
              />
              <TrainingSection
                training={model.training[activeMode]}
                activeMode={activeMode}
                onModeChange={setTrainingMode}
                mounted={mounted}
              />
            </SheetLayout>

            <HowProgressDialog
              dialogRef={dialogRef}
              onClose={() => howBtnRef.current?.focus()}
            />
          </div>
        ) : null}
      </main>
    </div>
  );
}
