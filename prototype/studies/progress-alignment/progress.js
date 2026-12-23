import "./shell.js";
import { I } from "../../js/ui/glyphs.js";
import { HISTORIES, MODES, SKILLS } from "./histories.js";

const byId = (id) => document.getElementById(id);
const scenario = byId("scenario");
const mode = byId("mode");
const source = byId("game-source");
const dialog = byId("action-dialog");
let actionTrigger;
let importRecovered = false;

const labels = {
  improved: "Improved",
  declined: "Declined",
  variation: "No reliable change yet",
  early: "Not enough data",
  mismatch: "Conditions differ",
};
const status = (kind) =>
  `<span class="result-status is-${kind}">${labels[kind]}</span>`;
const tally = ([value, total]) => `${value} of ${total}`;
const muted = (copy) => `<p class="result-note">${copy}</p>`;
const disclosure = (title, body) =>
  `<details class="evidence"><summary>${title}</summary><div class="evidence-body">${body}</div></details>`;
const action = (label, key) =>
  `<button class="btn guide-action" type="button" data-action="${key}">${label}${I.next}</button>`;

function showValue(value, observation, unit) {
  if (unit === "rate") return value + "%";
  if (unit === "score") return `${value}/${observation.total}`;
  return String(value);
}

function ratingDomain({ baseline, recent }) {
  return [
    Math.floor(Math.min(baseline.range[0], recent.range[0]) / 50) * 50,
    Math.ceil(Math.max(baseline.range[1], recent.range[1]) / 50) * 50,
  ];
}

function interval(row, scale) {
  const [low, high] = row.range;
  const [min, max] = scale;
  const position = (value) => ((value - min) / (max - min)) * 100;
  return `<span class="range-mark" aria-hidden="true" style="--range-start:${position(low)}%;--range-width:${position(high) - position(low)}%;--point:${position(row.value)}%"><i></i></span>`;
}

function comparison(result) {
  const { measure, status: kind, delta, baseline, recent, unit } = result;
  const observation = (heading, row) => {
    const [low, high] = row.range;
    const range = unit === "rate" ? `${low}–${high}%` : `${low}–${high}`;
    return `<div class="observation">
      <span class="obs-label">${heading}</span>
      <div class="obs-result"><strong>${showValue(row.value, row, unit)}</strong><span aria-label="Range ${range}">${range}</span></div>
      ${unit === "score" ? `<div class="benchmark-track">${interval(row, [0, row.total])}</div>` : ""}
      <span class="obs-context">${row.period} · ${row.sample}</span>
    </div>`;
  };
  return `<div class="measure">
    <div class="measure-heading"><h3>${measure}</h3><div>${status(kind)}${delta ? `<strong class="delta is-${kind}">${delta}</strong>` : ""}</div></div>
    <div class="observations">${observation("Baseline", baseline)}${observation("Recent", recent)}</div>
  </div>`;
}

function ratingComparison(rating) {
  const { measure, status: kind, delta, baseline, recent } = rating;
  const scale = ratingDomain(rating);
  const middle = Math.round((scale[0] + scale[1]) / 2);
  const row = (label, entry) => `<div class="plot-row">
    <div class="plot-label"><span>${label}</span>${label === "Baseline" ? `<strong>${entry.value}</strong>` : ""}</div>
    <div class="plot-track">${interval(entry, scale)}</div>
    <span class="plot-range" aria-label="Range ${entry.range.join(" to ")}">${entry.range.join("–")}</span>
  </div>`;
  return `<div class="rating-hero">
    <div class="rating-headline">
      <h3>${measure}</h3>
      <strong class="rating-value">${recent.value}</strong>
      <div class="rating-verdict">${status(kind)}${delta ? `<strong class="delta is-${kind}">${delta}</strong>` : ""}</div>
    </div>
    <figure class="rating-plot" aria-label="Baseline and recent rating with ranges">
      <div class="plot-rows">${row("Baseline", baseline)}${row("Recent", recent)}</div>
      <div class="plot-axis" aria-hidden="true"><span>${scale[0]}</span><span>${middle}</span><span>${scale[1]}</span></div>
    </figure>
  </div><div class="rating-periods">
    <div><span>Baseline</span><b>${baseline.period}</b><span>${baseline.sample}</span></div>
    <div><span>Recent</span><b>${recent.period}</b><span>${recent.sample}</span></div>
  </div>`;
}

function empty(message, kind = "early", control = "") {
  return `<div class="empty-result">${status(kind)}${muted(message)}${control}</div>`;
}

function games(history) {
  const current = history.games[source.value];
  const error = history.importError && !importRecovered;
  const recovery = error
    ? `<div class="issue"><strong>Game import paused</strong>${muted("Saved results through 15 Nov are still available.")}${action("Retry import", "import")}</div>`
    : history.importError
      ? '<p class="recover-note">Import retried. No additional games in this sample.</p>'
      : "";
  if (!current?.rating) {
    const link =
      '<a class="text-action" href="../../games.html">Go to Games</a>';
    return (
      recovery +
      empty(
        current?.note ??
          (Object.keys(history.games).length
            ? "No imported games for this time control."
            : "Import rated games to establish a game baseline."),
        "early",
        link,
      )
    );
  }
  const conversion =
    typeof current.conversion === "string"
      ? empty(current.conversion, "mismatch")
      : comparison(current.conversion);
  return (
    recovery +
    ratingComparison(current.rating) +
    disclosedGameEvidence(conversion, current.rating)
  );
}

function disclosedGameEvidence(conversion, rating) {
  const [min, max] = ratingDomain(rating);
  return disclosure(
    "Game evidence",
    conversion +
      `<p class="result-note">Lichess · sample handle study-player · fetched 16 Nov 2026. The rating chart spans ${min}–${max} points. The baseline period is fixed.</p>` +
      '<p class="result-note">Conversion uses games that reached a clearly winning position. The sample records both periods on the same engine configuration where a comparison is available. Opponents and openings vary across games.</p>',
  );
}

function benchmark(history) {
  const result = history.benchmark[mode.value];
  const { needsCalibration } = history;
  if (!result?.baseline) {
    const context =
      result?.reason ??
      (needsCalibration
        ? "An optional baseline opens after your calibration position."
        : "No benchmark result in this mode.");
    const kind = result?.incomparable ? "mismatch" : "early";
    const control = needsCalibration
      ? '<a class="text-action" href="../../start.html">Open calibration</a>'
      : result?.offerBaseline
        ? action("See benchmark baseline", "benchmark")
        : "";
    return empty(context, kind, control);
  }
  return (
    comparison(result) +
    disclosure(
      "Test conditions and skill coverage",
      `<p class="result-note">${MODES[mode.value]} · desktop · both forms had the same time limit. Matched forms contain different positions, each unseen on chess2gm. Earlier exposure elsewhere is possible. Test scores describe performance on these forms.</p>
    <ul class="line-list">${SKILLS.filter((skill) => skill !== "Calculation")
      .map(
        (skill) => `<li><span>${skill}</span><span>Not enough data</span></li>`,
      )
      .join("")}</ul>`,
    )
  );
}

function training(record) {
  if (!record)
    return empty(
      "Complete a practice position in this mode to see your first-attempt results.",
    );
  const score = (
    label,
    counts,
    detail,
  ) => `<div class="practice-stat"><h3>${label}</h3>
    <strong>${tally(counts)}</strong><span>${detail}</span>
    ${record.countsOnly ? "" : `<div class="practice-track" aria-hidden="true"><i style="--fill:${(counts[0] / counts[1]) * 100}%"></i></div>`}</div>`;
  return `<div class="practice-pair">
    ${score("Decision", record.decision, "Accepted")}
    ${score("Justification", record.justification, "Held")}
  </div><p class="result-note practice-period">First attempts on new positions · 5 Oct–15 Nov 2026</p>
  <p class="result-note pending-note">${record.pending} unfinished · ${record.assessmentPending} awaiting assessment · ${record.abandoned} abandoned</p>
  ${disclosure("Practice evidence", `<p class="result-note">${record.notAssessed} justifications not assessed. Assessed first attempts from abandoned runs are included. Unfinished runs and pending assessments are excluded.</p><a class="text-action" href="#details">See review evidence${I.next}</a>`)}`;
}

function nextStep(history, record) {
  const queue = record?.due
    ? `<div class="queue"><strong>${record.due} same-position ${record.due === 1 ? "review" : "reviews"} due</strong>${action("View review queue", "review")}</div>`
    : "";
  if (!record || !record.pattern) {
    const fresh = history.needsCalibration;
    return (
      `<h3>${fresh ? "Try a calibration position" : "Continue with Today’s practice"}</h3>
      <p>${fresh ? "Start with a position and try the calculation workbench as a guest." : "More completed positions will help identify what to practise next."}</p>
      <a class="btn guide-action" href="../../${fresh ? "start" : "today"}.html">${fresh ? "Open calibration" : "Open Today"}${I.next}</a>` +
      queue
    );
  }
  return (
    `<h3>Check forcing replies</h3>
    <p>Checking replies missed in <a class="pattern-link" href="#practice-pattern">${tally(record.pattern)} positions</a> · ${MODES[mode.value]}</p>
    ${action("See next practice", "practice")}` + queue
  );
}

function evidence(history, record) {
  const trainingEvidence = record
    ? [
        disclosure(
          "Retention, transfer and maintenance",
          `<ul class="line-list">
      ${[
        "Retention · same position",
        "Transfer · related unseen positions",
        "Maintenance · long-term reviews",
      ]
        .map((label, index) => {
          const counts = record.review[index];
          return `<li><span>${label}</span><strong>${counts[1] ? tally(counts) + " held" : "None yet"}</strong></li>`;
        })
        .join(
          "",
        )}</ul><p class="result-note">${MODES[mode.value]} · first attempt in each cohort. Transfer positions also count as first exposures. Retention includes a mix of review intervals. The cohorts describe different kinds of practice.</p>`,
        ),
        disclosure(
          "Self-check, recovery and confidence",
          `<ul class="line-list">
      <li><span>Flawed first submissions repaired before a verdict</span><strong>${tally(record.blind)}</strong></li>
      <li><span>Initially sound submissions revised to flawed</span><strong>${record.soundChanged}</strong></li>
      <li><span>Fixed without help after a flaw notice</span><strong>${tally(record.self)}</strong></li>
      <li><span>Fixed with help after a flaw notice</span><strong>${tally(record.helped)}</strong></li>
      <li><span>Solution shown after a flaw notice</span><strong>${record.shown}</strong></li>
      </ul><h3>Optional confidence answers</h3><ul class="line-list">${record.confidence.map(([label, held, n]) => `<li><span>${label}</span><strong>${held} of ${n} justifications held</strong></li>`).join("")}</ul>
      <p class="result-note">${MODES[mode.value]} · resolved first exposures. Repairs leave Attempt 1 intact.</p>`,
        ),
        disclosure(
          "Skill coverage and submitted lines",
          `<p>${record.depth}</p>
      <p class="result-note">Decision level: not enough evidence. Justification level: not enough evidence. Depth and candidate count describe the recorded lines.</p>
      <ul class="line-list">${SKILLS.map((skill, i) => `<li><span>${skill}</span><strong>${record.skillCounts[i]} assessed decisions</strong></li>`).join("")}</ul>
      <h3>Practice by period</h3><ul class="line-list">${record.trend
        .map((entry, i) => {
          const periods =
            record.trend.length === 3
              ? ["5–18 Oct", "19 Oct–1 Nov", "2–15 Nov"]
              : record.trend.length === 2
                ? ["5–25 Oct", "26 Oct–15 Nov"]
                : ["5 Oct–15 Nov"];
          return `<li><span>${periods[i]} · ${record.difficulty[i]}</span><strong>${tally(entry)} decisions accepted</strong></li>`;
        })
        .join(
          "",
        )}</ul><p class="result-note">The practice mix can change over time. These counts describe decisions on the positions served.</p>`,
        ),
      ].join("")
    : muted(
        "Review and practice evidence will appear as you finish positions.",
      );
  const pattern = record?.pattern
    ? `<p>${tally(record.pattern)} positions with an applicable, assessed defense in ${MODES[mode.value]} omitted a checking reply in Attempt 1.</p>
    <p class="result-note">First exposures · 5 Oct–15 Nov 2026 · sample audit configuration A. The observation describes submitted lines.</p>`
    : muted(
        "There’s too little comparable evidence to describe a recurring pattern in this mode.",
      );
  const activity = history.weeks.length
    ? `<p><strong>${history.streak} ${history.streak === 1 ? "week" : "weeks"} in a row</strong> · longest ${history.longest}</p>
    <div class="activity-weeks">${history.weeks
      .map(([days, target], i) => {
        const startDates =
          history.weeks.length === 1
            ? ["16 Nov"]
            : ["26 Oct", "2 Nov", "9 Nov", "16 Nov"];
        return `<div><span>${i === history.weeks.length - 1 ? "This week" : startDates[i]}</span><div class="week-track" aria-hidden="true"><i style="--fill:${Math.min(days / target, 1) * 100}%"></i></div><strong>${days} of ${target} days</strong></div>`;
      })
      .join("")}</div>`
    : muted("Training days appear after you finish a position.");
  const minutes = history.minutes
    ? disclosure(
        "Practice time by skill",
        `<p class="result-note">All modes · 5 Oct–15 Nov 2026 · minutes by recorded practice depth</p>
    <table class="time-table"><thead><tr><th scope="col">Skill</th><th scope="col">Fluency</th><th scope="col">Deep analysis</th></tr></thead>
    <tbody>${SKILLS.map((skill, i) => `<tr><th scope="row">${skill}</th><td>${history.minutes[i][0]}</td><td>${history.minutes[i][1]}</td></tr>`).join("")}</tbody></table>`,
      )
    : "";
  return `<div class="detail-grid"><div class="detail-column">
    <h3>Training evidence <span class="context">${MODES[mode.value]}</span></h3>${trainingEvidence}
    <section class="detail-block" id="practice-pattern" tabindex="-1"><h3>Recurring pattern</h3>${pattern}</section>
    </div><div class="detail-column">
    <section class="detail-block"><h3>Goal</h3>${
      history.goal
        ? '<p>Reach 1700 in Lichess Rapid</p><p class="result-note">Online rating goal · Lichess · fetched 16 Nov 2026. Current rating is in Real games.</p>'
        : muted("No goal set. Goals are optional.")
    }${'<a class="text-action" href="../../settings.html?tab=train">Training settings</a>'}</section>
    <section class="detail-block"><h3>Consistency <span class="context">All modes</span></h3>${activity}</section>
    ${minutes}
    </div></div>`;
}

function render() {
  const history = HISTORIES[scenario.value];
  const record = history.training[mode.value];
  byId("game-result").innerHTML = games(history);
  byId("benchmark-result").innerHTML = benchmark(history);
  byId("training-mode").textContent = MODES[mode.value];
  byId("training-result").innerHTML = training(record);
  byId("next-result").innerHTML = nextStep(history, record);
  byId("detail-result").innerHTML = evidence(history, record);
}

function update(event) {
  if (event.target === scenario) {
    importRecovered = false;
    source.value = "rapid";
    mode.value = "standard";
  }
  if (event.target === source) {
    byId("game-result").innerHTML = games(HISTORIES[scenario.value]);
  } else {
    render();
  }
  const detail =
    event.target === source
      ? source.selectedOptions[0].textContent + " game evidence"
      : event.target === mode
        ? MODES[mode.value] + " benchmark and training evidence"
        : HISTORIES[scenario.value].label + " sample history";
  byId("announcement").textContent = "Showing " + detail + ".";
}

for (const control of [scenario, mode, source])
  control.addEventListener("change", update);

document.addEventListener("click", (event) => {
  const button = event.target.closest("[data-action]");
  if (!button) return;
  const record = HISTORIES[scenario.value].training[mode.value];
  if (button.dataset.action === "import") {
    importRecovered = true;
    byId("game-result").innerHTML = games(HISTORIES[scenario.value]);
    const recovery = byId("game-result").querySelector(".recover-note");
    recovery.tabIndex = -1;
    recovery.focus();
    return;
  }
  const copy = {
    practice: [
      "Next practice",
      "Today’s selection can mix work on checking replies with due reviews and broad coverage. Individual positions stay unlabelled until they are resolved.",
      "Open Today’s design",
      "../../today.html",
    ],
    review: [
      "Review queue",
      `${record?.due ?? 0} same-position reviews are waiting in ${MODES[mode.value]}. Today can mix these with new positions.`,
      "Open Today’s design",
      "../../today.html",
    ],
    benchmark: [
      "Optional benchmark baseline",
      "Take a short test on held-out positions after calibration. A later matched form provides a comparison under the same conditions. This study previews the entry point.",
      "Back to Progress",
      null,
    ],
  }[button.dataset.action];
  if (!copy) return;
  const [title, detail, label, href] = copy;
  byId("action-body").innerHTML =
    `<h2 id="action-title">${title}</h2><p>${detail}</p>${
      href
        ? `<a class="btn guide-action" href="${href}">${label}${I.next}</a>`
        : `<form method="dialog"><button class="btn guide-action">${label}</button></form>`
    }`;
  actionTrigger = button;
  dialog.showModal();
});
dialog.addEventListener("close", () => actionTrigger?.focus());

for (const [control, values, key] of [
  [scenario, HISTORIES, "case"],
  [source, { rapid: true, blitz: true }, "source"],
  [mode, MODES, "mode"],
]) {
  const value = new URLSearchParams(location.search).get(key);
  if (value && Object.hasOwn(values, value)) control.value = value;
}
render();
