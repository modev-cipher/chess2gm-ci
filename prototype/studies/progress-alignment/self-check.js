import "./shell.js";

const params = new URLSearchParams(location.search);
const scenario = ["rook", "recovery"].includes(params.get("case"))
  ? params.get("case")
  : "queen";
const mode = params.get("mode") === "strict" ? "Strict OTB" : "Standard";
const storageKey = `chess2gm-ux-study-blind-${scenario}-${mode}`;
const first = scenario === "rook" ? "rook" : "queen";
const notebook = document.getElementById("notebook");
const lines = {
  queen: { label: "Line A", last: "6. c8=Q", coordinates: "c7–c8=Q" },
  rook: { label: "Line B", last: "6. c8=R", coordinates: "c7–c8=R" },
};
const fresh = {
  stage: "prepare",
  submissions: [],
  draft: first,
  retried: false,
};
const stages = [
  "prepare",
  "blind",
  "revise",
  "recheck",
  "error",
  "self",
  "pinpoint",
  "receipt",
];
let state = fresh;
try {
  if (performance.getEntriesByType("navigation")[0]?.type === "reload") {
    const saved = JSON.parse(sessionStorage.getItem(storageKey) ?? "null");
    if (
      saved &&
      stages.includes(saved.stage) &&
      Object.hasOwn(lines, saved.draft) &&
      Array.isArray(saved.submissions) &&
      saved.submissions.every(
        (submission) =>
          submission &&
          Object.hasOwn(lines, submission.line) &&
          ["first", "blind", "self"].includes(submission.phase),
      )
    )
      state = saved;
  }
} catch {}

const placement = { b6: "wK", c6: "wP", d5: "bR", a1: "bK" };
const files = "abcdefgh";
const board = document.getElementById("board");
board.innerHTML = Array.from({ length: 64 }, (_, square) => {
  const file = square % 8;
  const rank = 8 - Math.floor(square / 8);
  const piece = placement[files[file] + rank];
  return `<div class="check-square ${(file + rank) % 2 ? "light-square" : "dark-square"}" aria-hidden="true">
    ${file === 0 ? `<span class="rank">${rank}</span>` : ""}
    ${rank === 1 ? `<span class="file">${files[file]}</span>` : ""}
    ${piece ? `<img src="../../assets/pieces/hall/${piece}.svg" alt="">` : ""}</div>`;
}).join("");

const button = (label, action, primary = false) =>
  `<button type="button" class="btn ${primary ? "guide-action" : ""}" data-check="${action}">${label}</button>`;
const latestLine = (run) => run.submissions.at(-1)?.line ?? first;
const line = (key) =>
  `${lines[key].label} · ${mode === "Strict OTB" ? lines[key].coordinates : lines[key].last}`;

function revisionLabel() {
  if (state.draft !== latestLine(state))
    return `Submit Attempt ${state.submissions.length + 1}`;
  return state.stage === "revise" ? "Keep my analysis" : "Return to self-check";
}

function currentView() {
  const latest = latestLine(state);
  switch (state.stage) {
    case "prepare":
      return [
        "Your analysis",
        "<p>Two lines are already captured for this walkthrough. Submit your current choice to try the handoff.</p>",
        button("Submit Attempt 1", "submit", true),
        line(first),
      ];
    case "blind":
      return [
        "Review your analysis",
        "<p>Take another look at the lines you submitted. You can keep them or make a revision.</p>",
        button("Keep my analysis", "confirm", true) +
          button("Revise my analysis", "revise"),
        line(first),
      ];
    case "revise":
    case "recheck":
      return [
        "Revise your analysis",
        `<p>Choose between your captured lines. Attempt 1 stays as submitted.</p><fieldset class="line-options"><legend>Your captured lines</legend>
      ${Object.keys(lines)
        .map(
          (key) =>
            `<label><input type="radio" name="line" value="${key}" ${state.draft === key ? "checked" : ""}>${line(key)}</label>`,
        )
        .join("")}</fieldset>`,
        button(revisionLabel(), "revision", true) + button("Back", "return"),
        line(latest),
      ];
    case "error":
      return [
        "The check was interrupted",
        "<p>Your submitted analysis is saved. Retry the check to continue with the same submission.</p>",
        button("Retry check", "retry", true),
        line(latest),
      ];
    case "self":
      return [
        "Recheck your analysis",
        "<p>Something in your analysis needs another look. Review the replies you considered and how each line ends.</p>",
        button("Revise my analysis", "review-lines", true) +
          button("Ask where to look", "help"),
        line(latest),
      ];
    case "pinpoint":
      return [
        "Look at the promotion",
        "<p>Look at the position after your final move. Can Black play a forcing reply?</p>",
        `<a class="btn guide-action" href="../../session.html?p=1${mode === "Strict OTB" ? "&amp;mode=STRICT_OTB" : ""}">Open the workbench example</a>`,
        line(latest),
      ];
    case "receipt":
      return [
        "Analysis receipt",
        `<p>${
          {
            first: "Your first submission held.",
            blind: "Your revision held before you received a verdict.",
            self: "You repaired the line during self-check without a hint.",
          }[state.submissions.at(-1).phase]
        }</p>
        <dl class="receipt-pair"><div><dt>Decision</dt><dd>1. c7 accepted</dd></div><div><dt>Justification</dt><dd>The rook promotion keeps the win</dd></div></dl>
        <p>The queen promotion lets Black play 6…Rc4+. Taking the rook is stalemate. Promoting to a rook instead preserves the winning line.</p>`,
        button("Restart walkthrough", "restart"),
        line(latest),
      ];
  }
}

function render(moveFocus = false) {
  const [title, copy, actions, choice] = currentView();
  notebook.innerHTML = `<div class="check-meta"><span class="context">${mode}</span>
    <span class="result-note">${state.stage === "prepare" ? "Before submission" : `Attempt ${state.submissions.length} saved`}</span></div>
    <h2 tabindex="-1" id="stage-title">${title}</h2>${copy}
    <div class="check-evidence"><span>${state.stage === "prepare" ? "Current line" : "Submitted line"}</span><strong>${choice}</strong>
    ${state.submissions
      .slice(0, -1)
      .map(
        (attempt, i) =>
          `<span>Attempt ${i + 1}</span><strong>${line(attempt.line)} · kept</strong>`,
      )
      .join("")}</div>
    <div class="check-actions">${actions}</div>`;
  if (moveFocus) document.getElementById("stage-title").focus();
}

function save(next) {
  state = next;
  try {
    sessionStorage.setItem(storageKey, JSON.stringify(state));
  } catch {}
}

function complete(next) {
  if (scenario === "recovery" && !next.retried) {
    save({ ...next, stage: "error" });
    return;
  }
  save({
    ...next,
    stage: latestLine(next) === "rook" ? "receipt" : "self",
  });
}

notebook.addEventListener("change", (event) => {
  if (event.target.name !== "line") return;
  save({ ...state, draft: event.target.value });
  notebook.querySelector('[data-check="revision"]').textContent =
    revisionLabel();
});

notebook.addEventListener("click", (event) => {
  const action = event.target.closest("[data-check]")?.dataset.check;
  switch (action) {
    case "submit":
      save({
        ...state,
        stage: "blind",
        submissions: [{ line: first, phase: "first" }],
      });
      break;
    case "revise":
      save({ ...state, stage: "revise", draft: first });
      break;
    case "review-lines":
      save({ ...state, stage: "recheck", draft: latestLine(state) });
      break;
    case "return":
      save({ ...state, stage: state.stage === "revise" ? "blind" : "self" });
      break;
    case "confirm":
      complete(state);
      break;
    case "revision": {
      const phase = state.stage === "revise" ? "blind" : "self";
      if (state.draft === latestLine(state) && phase === "self") {
        save({ ...state, stage: "self" });
      } else {
        complete({
          ...state,
          submissions:
            state.draft === latestLine(state)
              ? state.submissions
              : [...state.submissions, { line: state.draft, phase }],
        });
      }
      break;
    }
    case "retry":
      complete({ ...state, retried: true });
      break;
    case "help":
      save({ ...state, stage: "pinpoint" });
      break;
    case "restart":
      save(fresh);
      break;
    default:
      return;
  }
  render(true);
});

render();
