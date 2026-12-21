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
import { PlayIcon } from "../components/Icons";
import { ModeSeg, PageHead } from "../components/PageParts";
import type {
  Fraction,
  ProgressHero,
  ProgressViewModel,
  Status,
  TrainingView,
} from "../dev/fixtures";
import {
  loadWorkbenchPrefs,
  useWorkbenchPrefs,
} from "../features/capture/localStore";
import { buildProgressViewModel } from "../lib/progressMap";
import {
  buildAppHref,
  navigate,
  type AssistanceMode,
  type FixturePreset,
} from "../lib/router";

function pct(n: number, of: number): number {
  if (of <= 0) return 0;
  return Math.round((n / of) * 100);
}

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

function StatusArrow({ status }: { status: Status | "forming" }) {
  if (status === "up") {
    return (
      <svg viewBox="0 0 10 10" aria-hidden="true">
        <path d="M5 1.5 9 8.5H1z" fill="currentColor" />
      </svg>
    );
  }
  if (status === "down") {
    return (
      <svg viewBox="0 0 10 10" aria-hidden="true">
        <path d="M5 8.5 9 1.5H1z" fill="currentColor" />
      </svg>
    );
  }
  if (status === "forming") {
    return (
      <svg viewBox="0 0 10 10" aria-hidden="true">
        <circle
          cx="5"
          cy="5"
          r="3.3"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeDasharray="2 1.6"
        />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 10 10" aria-hidden="true">
      <path
        d="M1.5 3.5h7M1.5 6.5h7"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
    </svg>
  );
}

function Bar({
  n,
  of,
  kind,
  mounted,
}: {
  n: number;
  of: number;
  kind: "base" | "miss" | "neutral";
  mounted: boolean;
}) {
  const pctVal = pct(n, of);
  const widthPct = of > 0 ? Math.max(0, Math.min(100, (n / of) * 100)) : 0;
  return (
    <div
      className={`pf-bar ${kind}`}
      role="img"
      aria-label={`${pctVal}%, ${n} of ${of}`}
    >
      <i style={{ width: `${mounted ? widthPct : 0}%` }} />
    </div>
  );
}

function positionStyle(pos: number): {
  className?: string;
  style: { left?: string; right?: number };
} {
  if (pos <= 0) return { style: { left: "0%" } };
  if (pos >= 90) return { style: { right: 0 } };
  return { className: "c", style: { left: `${pos}%` } };
}

function GoalBar({
  was,
  now,
  lo,
  hi,
  goal,
  status,
  nowRange,
  unitSuffix = "",
  tip,
  ariaLabel,
  mounted,
}: {
  was: number;
  now: number;
  lo: number;
  hi: number;
  goal: number | null;
  status: Status;
  nowRange: [number, number] | null;
  unitSuffix?: string;
  tip: string;
  ariaLabel: string;
  mounted: boolean;
}) {
  const span = hi - lo;
  const at = (v: number) =>
    span <= 0 ? 0 : Math.max(0, Math.min(100, ((v - lo) / span) * 100));

  const base = at(was);
  const nowPos = at(now);
  const fillL = Math.min(base, nowPos);
  const fillW = Math.abs(nowPos - base);
  const fillCls = status === "up" ? "up" : status === "down" ? "down" : "flat";

  const rdL = nowRange ? at(nowRange[0]) : null;
  const rdR = nowRange ? at(nowRange[1]) : null;
  const rdW = rdL !== null && rdR !== null ? Math.max(0, rdR - rdL) : null;

  const showGoal = goal !== null && goal > lo;
  const baseText = `${was}${unitSuffix} baseline`;
  const nowText = `${now}${unitSuffix} now`;
  const goalText = showGoal ? `${goal} goal` : null;

  const collideBaseNow = Math.abs(nowPos - base) < 18;
  const collideNowGoal = showGoal && 100 - nowPos < 18;
  const collideAll = collideBaseNow && collideNowGoal;

  const basePosProps = positionStyle(base);
  const nowPosProps = positionStyle(nowPos);
  const mergedBaseNowProps = positionStyle(Math.min(base, nowPos));

  return (
    <HintButton className="pf-goalbar" tip={tip} aria-label={ariaLabel}>
      <span className="pf-track">
        <i
          className={`pf-fill ${fillCls}`}
          style={{ left: `${fillL}%`, width: `${mounted ? fillW : 0}%` }}
        />
        <i className="pf-base" style={{ left: `${base}%` }} />
        {rdL !== null && rdW !== null ? (
          <i className="pf-rd" style={{ left: `${rdL}%`, width: `${rdW}%` }} />
        ) : null}
        <i className="pf-now" style={{ left: `${nowPos}%` }} />
      </span>
      <span className="pf-ends" aria-hidden="true">
        {collideAll && goalText ? (
          <span className="goal">
            {baseText} · <b>{nowText}</b> · {goalText}
          </span>
        ) : collideBaseNow ? (
          <>
            <span {...mergedBaseNowProps}>
              {baseText} · <b>{nowText}</b>
            </span>
            {goalText ? <span className="goal">{goalText}</span> : null}
          </>
        ) : collideNowGoal && goalText ? (
          <>
            <span {...basePosProps}>{baseText}</span>
            <span className="goal">
              <b>{nowText}</b> · {goalText}
            </span>
          </>
        ) : (
          <>
            <span {...basePosProps}>{baseText}</span>
            <span {...nowPosProps}>
              <b>{nowText}</b>
            </span>
            {goalText ? <span className="goal">{goalText}</span> : null}
          </>
        )}
      </span>
    </HintButton>
  );
}

function HeroSection({
  hero,
  mounted,
  search,
  hideRatings,
}: {
  hero: ProgressHero;
  mounted: boolean;
  search: string;
  hideRatings: boolean;
}) {
  if (hero.kind === "rating" && hideRatings) {
    const trainSettingsHref = buildAppHref("/settings?tab=train", search);
    return (
      <section
        className="pf-hero"
        aria-labelledby="pf-hero-h"
        data-testid="ratings-hidden-card"
      >
        <p className="pf-src">{hero.source}</p>
        <h2 className="pf-rating" id="pf-hero-h">
          <span>Ratings hidden</span>
        </h2>
        <p className="pf-meta">
          Tilt-free study is on — rating figures and deltas are hidden while you
          focus on calculation quality.
        </p>
        <p className="pf-games">
          <span>Trend: {hero.word}</span>
          <a
            className="pf-btn sm"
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
      <section className="pf-hero" aria-labelledby="pf-hero-h">
        <p className="pf-src">
          First attempts in {hero.modeLabel}, your default mode
        </p>
        <h2 className="pf-rating" id="pf-hero-h">
          <b>{hero.n}</b>
          <span className="of">
            {hero.n >= hero.of ? "first attempts" : `of ${hero.of}`}
          </span>
          <HintButton className="pf-pill forming" tip={hero.tip}>
            <StatusArrow status={hero.n >= hero.of ? "flat" : "forming"} />
            <span>
              {hero.n >= hero.of ? "Baseline set" : "Baseline forming"}
            </span>
          </HintButton>
        </h2>
        <p className="pf-meta">
          {hero.n >= hero.of
            ? "Practice changes are now measured against this baseline."
            : `After ${hero.of}, every change is measured against this baseline.`}
        </p>
        {hero.n >= hero.of ? null : (
          <div className="pf-formbar">
            <Bar n={hero.n} of={hero.of} kind="neutral" mounted={mounted} />
          </div>
        )}
        <p className="pf-games">
          <span>{hero.realGames.label}</span>
          {hero.realGames.action && gamesHref ? (
            <a
              className="pf-btn sm"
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
    const delta = hero.nowPct - hero.wasPct;
    const sign = delta < 0 ? "−" : "+";
    const tip = `${hero.nowPct}% now, ${hero.wasPct}% baseline. ${hero.sample.before} moves before, ${hero.sample.after} since.`;
    return (
      <section className="pf-hero" aria-labelledby="pf-hero-h">
        <p className="pf-src">{hero.source}</p>
        <h2 className="pf-rating" id="pf-hero-h">
          <b>{hero.nowPct}%</b>
          <HintButton className={`pf-pill ${hero.status}`} tip={hero.tip}>
            <StatusArrow status={hero.status} />
            <span>{`${sign}${Math.abs(delta)} pts · ${hero.word}`}</span>
          </HintButton>
        </h2>
        <p className="pf-meta">
          From {hero.wasPct}%{hero.periodLabel ? ` in ${hero.periodLabel}` : ""}{" "}
          · {hero.sample.before} moves before, {hero.sample.after} since
        </p>
        <GoalBar
          was={hero.wasPct}
          now={hero.nowPct}
          lo={0}
          hi={100}
          goal={null}
          status={hero.status}
          nowRange={null}
          unitSuffix="%"
          tip={tip}
          ariaLabel={tip}
          mounted={mounted}
        />
      </section>
    );
  }

  const sign = hero.delta < 0 ? "−" : "+";
  const lo = Math.min(
    hero.was,
    hero.now,
    hero.nowRange?.[0] ?? hero.now,
    hero.wasRange?.[0] ?? hero.was,
  );
  const maxData = Math.max(
    hero.was,
    hero.now,
    hero.nowRange?.[1] ?? hero.now,
    hero.wasRange?.[1] ?? hero.was,
  );
  const hi =
    hero.goal !== null && hero.goal > lo
      ? Math.max(hero.goal, maxData)
      : maxData;

  const rangeParts: string[] = [];
  if (hero.nowRange) {
    rangeParts.push(`Now likely ${hero.nowRange[0]} to ${hero.nowRange[1]}.`);
  }
  if (hero.wasRange) {
    rangeParts.push(
      `Baseline likely ${hero.wasRange[0]} to ${hero.wasRange[1]}.`,
    );
  }
  const barTip =
    rangeParts.length > 0
      ? rangeParts.join(" ")
      : `${hero.now} now, ${hero.was} baseline.`;
  const barAriaLabel = `${hero.now} now, ${hero.was} baseline${
    hero.goal !== null ? `, goal ${hero.goal}` : ""
  }. ${barTip}`;

  return (
    <section className="pf-hero" aria-labelledby="pf-hero-h">
      <p className="pf-src">{hero.source}</p>
      <h2 className="pf-rating" id="pf-hero-h">
        <b>{hero.now}</b>
        <HintButton className={`pf-pill ${hero.status}`} tip={hero.tip}>
          <StatusArrow status={hero.status} />
          <span>{`${sign}${Math.abs(hero.delta)} · ${hero.word}`}</span>
        </HintButton>
      </h2>
      <p className="pf-meta">
        From {hero.was}
        {hero.periodLabel ? ` in ${hero.periodLabel}` : ""}
        {hero.goal !== null
          ? hero.now >= hero.goal
            ? ` · Goal ${hero.goal} reached`
            : ` · ${hero.goal - hero.now} to ${hero.goal} goal`
          : ""}
      </p>
      <GoalBar
        was={hero.was}
        now={hero.now}
        lo={lo}
        hi={hi}
        goal={hero.goal}
        status={hero.status}
        nowRange={hero.nowRange}
        tip={barTip}
        ariaLabel={barAriaLabel}
        mounted={mounted}
      />
    </section>
  );
}

function NextCard({
  next,
  mounted,
  search,
}: {
  next: ProgressViewModel["next"];
  mounted: boolean;
  search: string;
}) {
  const actionHref = buildAppHref(next.href, search);
  return (
    <aside className="pf-next" aria-labelledby="pf-next-h">
      <p className="lbl">Next</p>
      <h3 id="pf-next-h">{next.title}</h3>
      {next.miss ? (
        <div className="pf-next-miss">
          <Bar
            n={next.miss.n}
            of={next.miss.of}
            kind="miss"
            mounted={mounted}
          />
          <span>
            <b>{pct(next.miss.n, next.miss.of)}% missed</b> · {next.miss.n}/
            {next.miss.of}
          </span>
        </div>
      ) : next.sub ? (
        <p>{next.sub}</p>
      ) : null}
      <a
        className="pf-btn pri"
        href={actionHref}
        onClick={(e) => handleSpaClick(e, actionHref)}
      >
        <span className="sb-i" aria-hidden="true">
          <PlayIcon />
        </span>
        {next.actionLabel}
      </a>
      {next.also ? <span className="also">{next.also}</span> : null}
    </aside>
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

function MetricRows({
  items,
  kind,
  suffix,
  mounted,
}: {
  items: Array<{ title: string } & Fraction>;
  kind: "miss" | "base";
  suffix: string;
  mounted: boolean;
}) {
  return (
    <ul className="pf-rows">
      {items.map((item) => (
        <li key={item.title}>
          <span className="pf-row-t">{item.title}</span>
          <span className="pf-row-v">
            <b>
              {pct(item.n, item.of)}%{suffix}
            </b>{" "}
            · {item.n}/{item.of}
          </span>
          <Bar n={item.n} of={item.of} kind={kind} mounted={mounted} />
        </li>
      ))}
    </ul>
  );
}

function testPillStatus(word: string): Status {
  if (word === "Improved") return "up";
  if (word === "Lower") return "down";
  return "flat";
}

function UnlockLink({ action }: { action: { label: string; href: string } }) {
  return (
    <a
      className="pf-unlock-go"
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
  bar?: Fraction;
  action?: { label: string; href: string };
}

function TrainingSection({
  training,
  heroKind,
  session,
  search,
  activeMode,
  onModeChange,
  mounted,
}: {
  training: TrainingView;
  heroKind: ProgressHero["kind"];
  session: SessionState;
  search: string;
  activeMode: AssistanceMode;
  onModeChange: (mode: AssistanceMode) => void;
  mounted: boolean;
}) {
  const { tests, practice, trees, misses, stick } = training;
  const testStatus =
    tests.kind === "compare" ? testPillStatus(tests.word) : "flat";

  const halves: ReactNode[] = [];
  if (tests.kind === "baseline") {
    halves.push(
      <div className="pf-cell" key="tests">
        <h3>Unseen tests</h3>
        <div className="pf-headline">
          <p className="pf-big">{pct(tests.was.n, tests.was.of)}%</p>
          <span className="pf-pill flat">No retest yet</span>
        </div>
        <p className="pf-sub2">
          {tests.was.n} of {tests.was.of}
        </p>
      </div>,
    );
  } else if (tests.kind === "compare") {
    halves.push(
      <div className="pf-cell" key="tests">
        <h3>Unseen tests</h3>
        <div className="pf-headline">
          <p className="pf-big">{pct(tests.now.n, tests.now.of)}%</p>
          <HintButton className={`pf-pill ${testStatus}`} tip={tests.tip}>
            <StatusArrow status={testStatus} />
            <span>{tests.word}</span>
          </HintButton>
        </div>
        <p className="pf-sub2">
          <b>
            {tests.now.n} of {tests.now.of}
          </b>{" "}
          · was {pct(tests.was.n, tests.was.of)}% · {tests.was.n}/{tests.was.of}
        </p>
      </div>,
    );
  }

  if (practice.kind === "rates") {
    halves.push(
      <div className="pf-cell" key="practice">
        <h3>
          Practice
          <HintButton className="pf-pill note" tip={practice.tip}>
            Not a test
          </HintButton>
        </h3>
        <div className="pf-pair">
          <div>
            <p className="pf-big">
              {pct(practice.decisions.n, practice.decisions.of)}%
            </p>
            <p className="pf-sub2">
              <b>Decisions</b> · {practice.decisions.n} of{" "}
              {practice.decisions.of}
            </p>
            <Bar
              n={practice.decisions.n}
              of={practice.decisions.of}
              kind="base"
              mounted={mounted}
            />
          </div>
          {practice.lines ? (
            <div>
              <p className="pf-big">
                {pct(practice.lines.n, practice.lines.of)}%
              </p>
              <p className="pf-sub2">
                <b>Lines held</b> · {practice.lines.n} of {practice.lines.of}
              </p>
              <Bar
                n={practice.lines.n}
                of={practice.lines.of}
                kind="base"
                mounted={mounted}
              />
            </div>
          ) : null}
        </div>
      </div>,
    );
  }

  if (misses) {
    halves.push(
      <div className="pf-cell" key="misses">
        <h3>What your lines miss</h3>
        <MetricRows
          items={misses}
          kind="miss"
          suffix=" missed"
          mounted={mounted}
        />
      </div>,
    );
  }

  if (stick) {
    halves.push(
      <div className="pf-cell" key="stick">
        <h3>Does it stick</h3>
        <MetricRows
          items={stick}
          kind="base"
          suffix=" held"
          mounted={mounted}
        />
      </div>,
    );
  }

  if (training.skills && training.skills.length > 0) {
    const bandWord = (band: string, provisional: boolean): string => {
      if (provisional || band === "NOT_ENOUGH_EVIDENCE") return "Provisional";
      if (band === "STRONGER") return "Stronger";
      if (band === "WEAKER") return "Weaker";
      return "Similar";
    };
    const hasProvisional = training.skills.some(
      (item) => item.provisional || item.band === "NOT_ENOUGH_EVIDENCE",
    );
    halves.push(
      <div className="pf-cell" key="skills">
        <h3>Six-skill profile</h3>
        <ul className="pf-rows">
          {training.skills.map((item) => {
            const isProv =
              item.provisional || item.band === "NOT_ENOUGH_EVIDENCE";
            return (
              <li key={item.skill}>
                <span className="pf-row-t">{item.label}</span>
                <span className="pf-row-v">
                  <b className={isProv ? "pf-skill-provisional" : undefined}>
                    {bandWord(item.band, item.provisional)}
                  </b>{" "}
                  · {item.fullCount}/{item.assessedSample}
                </span>
                <Bar
                  n={item.fullCount}
                  of={Math.max(1, item.assessedSample)}
                  kind={
                    isProv
                      ? "neutral"
                      : item.band === "WEAKER"
                        ? "miss"
                        : "base"
                  }
                  mounted={mounted}
                />
              </li>
            );
          })}
        </ul>
        {hasProvisional ? (
          <p className="pf-skill-note">
            Provisional bands reflect early samples and settle as more first
            attempts are checked.
          </p>
        ) : null}
      </div>,
    );
  }

  const calcPanel = trees ? (
    <div className="pf-panel" key="calc">
      <div className="pf-cell pf-calc">
        <h3>How you calculate</h3>
        <p className="pf-calc-sub">
          Shape of your Attempt 1 trees: depth and first-move breadth before
          hints.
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
              {trees.depth[0]} moves deep · {trees.cand[0]} first{" "}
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
                {trees.depth[1]} moves deep · {trees.cand[1]} first{" "}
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
      </div>
    </div>
  ) : null;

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
      title: "What your lines miss",
      note: "Once your first lines are checked",
    });
  }
  if (!stick) {
    unlockItems.push({
      title: "Does it stick",
      note: "Reviews start a few days after you finish a position",
    });
  }

  const oddHalves = halves.length % 2 === 1;
  const unlocksCell =
    unlockItems.length > 0 ? (
      <div className="pf-cell" key="unlocks">
        <h3>Still to come</h3>
        <ul className={`pf-unlocks${oddHalves ? " narrow" : ""}`}>
          {unlockItems.map((item) => (
            <li key={item.title} className={item.action ? "ready" : undefined}>
              <span className="pf-row-t">{item.title}</span>
              <span className="pf-unlock-note">{item.note}</span>
              {item.bar ? (
                <>
                  <Bar
                    n={item.bar.n}
                    of={item.bar.of}
                    kind="neutral"
                    mounted={mounted}
                  />
                  <span className="pf-unlock-n">
                    {item.bar.n}/{item.bar.of}
                  </span>
                </>
              ) : item.action ? (
                <UnlockLink action={item.action} />
              ) : (
                <span className="pf-unlock-n" />
              )}
            </li>
          ))}
        </ul>
      </div>
    ) : null;

  const pairedHalves =
    unlocksCell && oddHalves ? [...halves, unlocksCell] : halves;
  const panels: ReactNode[] = [];
  for (let i = 0; i < pairedHalves.length; i += 2) {
    const first = pairedHalves[i];
    const second = pairedHalves[i + 1];
    panels.push(
      <div key={`row-${i}`} className={`pf-panel${second ? " two" : ""}`}>
        {first}
        {second ?? null}
      </div>,
    );
  }
  if (calcPanel) {
    panels.splice(Math.min(1, panels.length), 0, calcPanel);
  }
  if (unlocksCell && !oddHalves) {
    panels.push(
      <div className="pf-panel" key="unlocks-panel">
        {unlocksCell}
      </div>,
    );
  }

  return (
    <section className="pf-train" aria-labelledby="pf-train-h">
      <div className="pf-train-head">
        <h2 id="pf-train-h">Training</h2>
        <ModeSeg
          value={activeMode}
          onChange={onModeChange}
          label="Mode for training figures"
        />
      </div>
      {panels}
    </section>
  );
}

function ConsistencySection({
  consistency,
}: {
  consistency: ProgressViewModel["consistency"];
}) {
  if (!consistency.enabled) {
    return (
      <section className="pf-cons" aria-labelledby="pf-cons-h">
        <div className="pf-cons-lead">
          <h3 id="pf-cons-h">Consistency</h3>
          <p className="pf-cons-paused">Weekly streak is paused.</p>
        </div>
      </section>
    );
  }

  const thisWeek = `This week: ${consistency.currentDays} of ${consistency.targetDays} days`;
  const lead =
    consistency.streakWeeks > 0
      ? `${consistency.streakWeeks} ${
          consistency.streakWeeks === 1 ? "week" : "weeks"
        } in a row`
      : thisWeek;
  const small =
    consistency.streakWeeks > 0
      ? thisWeek
      : `Target ${consistency.targetDays} days a week`;

  return (
    <section className="pf-cons" aria-labelledby="pf-cons-h">
      <div className="pf-cons-lead">
        <h3 id="pf-cons-h">Consistency</h3>
        <p>
          {lead}
          <small>{small}</small>
        </p>
      </div>
      <div className="pf-weeks">
        {consistency.weeks.map((week, idx) =>
          week.beforeStart ? (
            <div key={idx} className="pf-week pre" aria-hidden="true">
              <div className="pf-days">
                {Array.from({ length: 7 }, (_, k) => (
                  <i key={k} />
                ))}
              </div>
              <span />
            </div>
          ) : (
            <div
              key={idx}
              className={`pf-week${
                week.activeDays >= week.targetDays ? " met" : ""
              }${week.now ? " now" : ""}`}
            >
              <div
                className="pf-days"
                role="img"
                aria-label={`${week.label}: ${week.activeDays} of ${week.targetDays} days`}
              >
                {Array.from({ length: 7 }, (_, k) => (
                  <i
                    key={k}
                    className={k < week.activeDays ? "on" : undefined}
                  />
                ))}
              </div>
              <span>{week.label}</span>
            </div>
          ),
        )}
      </div>
    </section>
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
        <dt>What your lines miss</dt>
        <dd>
          From checked first attempts, counted only where that kind of miss
          could happen.
        </dd>
        <dt>How you calculate</dt>
        <dd>
          The typical shape of your submitted lines. Longer isn't better by
          itself.
        </dd>
        <dt>Does it stick</dt>
        <dd>
          Reviews: the same positions again, and related ones you haven&apos;t
          seen. Counted apart from first attempts.
        </dd>
        <dt>Consistency</dt>
        <dd>Days you trained. It never raises or lowers a learning measure.</dd>
        <dt>Small samples</dt>
        <dd>
          A percentage from a few positions can swing widely, so each one shows
          its count. Hover a status for its likely range.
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
          <section className="co-card" role="status" aria-busy="true">
            <span className="sr-only">Loading progress…</span>
            <div className="co-skel" aria-hidden="true">
              <i />
              <i />
              <i />
            </div>
          </section>
        ) : error ? (
          <ErrorState
            title="Could not load Progress"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : session.kind === "SIGNED_OUT" && !fixturePreset ? (
          <>
            <PageHead
              title="Progress"
              sub="Real games, unseen tests, and practice kept separate."
            />
            <section className="co-card ui-card co-empty-ramp">
              <p className="co-empty-k">Evidence ledger</p>
              <h2 className="co-empty-t">Build your calculation baseline</h2>
              <p className="co-empty-body">
                Start a blind calculation on this device to form your baseline,
                or link a Lichess or Chess.com handle to measure real-game
                progress without blending scores.
              </p>
              <div className="co-panel-actions">
                <Button
                  variant="primary"
                  disabled={busy !== null}
                  onClick={() => void handleStartGuest()}
                >
                  Start a blind calculation
                </Button>
                <Button
                  size="sm"
                  disabled={busy !== null}
                  onClick={() => void handleSignIn()}
                >
                  Sign in
                </Button>
              </div>
            </section>
          </>
        ) : model ? (
          <div className="pf">
            <PageHead
              title="Progress"
              sub={model.subtitle}
              tool={
                <button
                  ref={howBtnRef}
                  className="pf-link"
                  type="button"
                  onClick={() => dialogRef.current?.showModal()}
                >
                  How progress is measured
                </button>
              }
            />

            <div className="pf-top">
              <HeroSection
                hero={model.hero}
                mounted={mounted}
                search={search}
                hideRatings={prefs.hideRatings}
              />
              <NextCard next={model.next} mounted={mounted} search={search} />
            </div>

            <TrainingSection
              training={model.training[activeMode]}
              heroKind={model.hero.kind}
              session={session}
              search={search}
              activeMode={activeMode}
              onModeChange={setTrainingMode}
              mounted={mounted}
            />

            {prefs.hideStreaks ? null : (
              <ConsistencySection consistency={model.consistency} />
            )}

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
