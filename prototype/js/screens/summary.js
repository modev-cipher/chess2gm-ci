import { POSITIONS } from '../fixtures/positions.js';
import { miniBoard, esc, fmtClock, settings, saveSettings, toast } from '../util.js';
import { FAULT_COPY } from './workbench.js';
import { sessionNote } from '../coach.js';
import { blankSheet, filedStack } from '../illustrations.js';
import { term } from '../glossary.js';
import { CONFIDENCE, PLAN_REVIEWS, nextReview, modeSuggestion, snoozeSuggestion, MODE_LABEL, STEP_WINDOW } from '../learning.js';

const OUT = { INITIAL_SUCCESS: 'Sound first time', UNASSISTED_CORRECTION: 'Fixed on your own', ASSISTED_CORRECTION: 'Resolved with help', GIVEN_UP: 'Solution shown', SKIPPED: 'Skipped' };
const MODE = { GUIDED: 'Guided', STANDARD: 'Standard', STRICT_OTB: 'Strict OTB' };
const TIER = { PINPOINT: 'Pinpoint', GEOMETRIC_HINT: 'Stronger hint', SOLUTION: 'Solution' };

// Sample results so the summary can be reviewed without playing all four positions.
const SAMPLE = {
  opera: { outcome: 'INITIAL_SUCCESS', mode: 'STANDARD', attempts: 1, attempt1Fault: 'NONE_SOUND', attempt1Sound: true, highestTier: null, elapsed: 512000, base1: 9, confidence: 'FAIRLY' },
  saavedra: { outcome: 'ASSISTED_CORRECTION', mode: 'STANDARD', attempts: 1, attempt1Fault: 'ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP', attempt1Sound: false, highestTier: 'PINPOINT', elapsed: 744000, base1: 7, confidence: 'SURE' },
  reti: { outcome: 'UNASSISTED_CORRECTION', mode: 'STANDARD', attempts: 2, attempt1Fault: 'ENDGAME_TEMPO_OR_BAHR_MISCOUNT', attempt1Sound: false, highestTier: null, elapsed: 601000, base1: 3 },
  lucena: { outcome: 'INITIAL_SUCCESS', mode: 'STANDARD', attempts: 1, attempt1Fault: 'NONE_SOUND', attempt1Sound: true, highestTier: null, elapsed: 388000, base1: 8, review: true },
};

const sourceName = (id) => esc(POSITIONS[id].source.split('(')[0].replace(/,\s*$/, ''));
function comingBack(ids, results) {
  return ids.filter((id) => results[id] && results[id].outcome !== 'SKIPPED').map((id) => {
    const nx = nextReview(!!results[id].attempt1Sound, PLAN_REVIEWS[id]);
    if (!nx) return '';
    const when = nx.done ? 'held on every review, so it leaves your list' : nx.gap === 1 ? `tomorrow${nx.reset ? ', and the gaps start again' : ''}` : `in ${nx.gap} days`;
    return `<li><b>${sourceName(id)}</b> — ${when}.</li>`;
  }).join('');
}

export function mountSummary(main, ctx) {
  const { session } = ctx;
  let stepped = null;
  const stepCard = (useSample) => {
    if (useSample) return '';
    if (stepped) return `<div class="step-up done" role="status"><p><b>${MODE_LABEL[stepped]} from your next session.</b> You can switch back on Today at any time.</p></div>`;
    const sg = modeSuggestion(settings.defaultMode, session.results);
    if (!sg) return '';
    return `<div class="step-up" role="note"><p><b>Ready for ${MODE_LABEL[sg.to]}?</b> ${sg.held} of your last ${sg.of} ${MODE_LABEL[sg.from]} first attempts held. ${sg.gain}</p>
      <div class="row"><button class="btn sm step-yes" data-to="${sg.to}">Use ${MODE_LABEL[sg.to]} next session</button><button class="linkbtn step-no">Not now</button></div></div>`;
  };
  const real = Object.keys(session.results).length > 0;
  const render = (useSample) => {
    const results = useSample ? SAMPLE : session.results;
    const ids = session.plan;
    if (!Object.keys(results).length) {
      main.className = 'page';
      main.innerHTML = `<div class="empty"><div class="spot">${blankSheet()}</div><div class="eyebrow">Session summary</div><h2>Nothing finished yet today</h2><p>Your summary appears here once you’ve worked through at least one position.</p><div class="row"><a class="plunger" href="#/today" style="text-decoration:none">Go to today’s session</a><button class="btn sample">Preview with sample results</button></div></div>`;
      return;
    }
    const vals = ids.map((id) => results[id]).filter(Boolean);
    const note = sessionNote(ids, results);
    const count = (o) => vals.filter((r) => r.outcome === o).length;
    const total = vals.reduce((t, r) => t + (r.elapsed ?? 0), 0);
    const pathDots = (r) => {
      if (!r || r.outcome === 'SKIPPED') return '';
      const d = [r.attempt1Sound ? 'ok' : 'f'];
      for (let i = 1; i < r.attempts; i++) d.push(i === r.attempts - 1 && r.outcome === 'UNASSISTED_CORRECTION' ? 'ok' : 'f');
      if (r.highestTier) d.push('h');
      if (r.outcome === 'ASSISTED_CORRECTION') d.push('ok');
      return `<span class="path-dots" aria-hidden="true">${d.map((x) => `<i class="${x}"></i>`).join('')}</span>`;
    };
    main.className = 'page summary';
    main.innerHTML = `
      <div class="sum-head">
        <div>${vals.length === ids.length ? `<div class="spot sm sum-spot">${filedStack()}</div>` : ''}<div class="eyebrow">Session summary · ${useSample ? 'sample results' : 'today'}</div><h1>${vals.length} of ${ids.length} positions finished</h1>
          <p class="lede">${fmtClock(total)} of calculation. First attempts are kept exactly as submitted, so they’re the honest measure; repairs are shown beside them, not instead of them.</p></div>
        <div class="sum-tally">
          <div class="tally"><b>${count('INITIAL_SUCCESS')}</b><span><span class="oc-mark INITIAL_SUCCESS"></span>Sound first time</span></div>
          <div class="tally"><b>${count('UNASSISTED_CORRECTION')}</b><span><span class="oc-mark UNASSISTED_CORRECTION"></span>Fixed on your own</span></div>
          <div class="tally"><b>${count('ASSISTED_CORRECTION') + count('GIVEN_UP')}</b><span><span class="oc-mark ASSISTED_CORRECTION"></span>Needed help</span></div>
        </div>
      </div>
      <table class="sum-table">
        <thead><tr><th>Position</th><th>Attempt 1</th><th>Path</th><th>Outcome</th><th>Time</th></tr></thead>
        <tbody>${ids.map((id, i) => {
          const p = POSITIONS[id]; const r = results[id];
          return `<tr>
            <td><div class="sum-pos">${miniBoard(p.fen, { orientation: p.fen.split(' ')[1] })}<div><b>${esc(p.source.split('(')[0].replace(/,\s*$/, ''))}</b><span>${i + 1} · ${r ? `${esc(p.context)} · ` : ''}${PLAN_REVIEWS[id] ? term('review', 'review') : term('firstexp', 'first exposure')}</span></div></div></td>
            <td>${r ? (r.attempt1Sound ? '<span>Sound</span>' : `<span>${esc(FAULT_COPY[r.attempt1Fault] ?? r.attempt1Fault ?? '—')}</span>`) : '<span class="muted">Not started</span>'}${r?.confidence ? `<small class="said">You said: ${CONFIDENCE[r.confidence]}</small>` : ''}</td>
            <td>${pathDots(r)}</td>
            <td>${r ? `<span class="row-state ${r.outcome}"><span class="oc-mark ${r.outcome}"></span>${OUT[r.outcome]}${r.highestTier ? ` · ${TIER[r.highestTier]}` : ''}</span>` : ''}</td>
            <td class="mono">${r?.elapsed ? fmtClock(r.elapsed) : ''}</td></tr>`;
        }).join('')}</tbody>
      </table>
      <div class="sum-next">
        <section><h2>Coming back</h2><ul>${comingBack(ids, results) || '<li>Nothing scheduled — every first attempt held.</li>'}<li class="muted">Reviews come back after 1, 3, 7 and 21 days, as fresh attempts. They never replace your first-exposure record.</li></ul></section>
        ${note ? `<section class="sum-coach" aria-labelledby="sc-h"><h2 id="sc-h">${term('coachnote')}</h2><p>${esc(note.text)}</p><details class="cn-facts-d"><summary>Based on ${note.facts.length} checked facts</summary><ul class="cn-facts">${note.facts.map((f) => `<li><span>${esc(f.text)}</span><small>${f.src}</small></li>`).join('')}</ul></details></section>` : ''}
      </div>
      ${stepCard(useSample)}
      <div class="today-cta"><a class="plunger ink" href="#/today" style="text-decoration:none">Back to Today</a><a class="btn" href="#/progress">See progress</a>${!useSample && !real ? '' : !useSample ? '<button class="btn quiet sample">Preview with sample results</button>' : '<button class="btn quiet real">Show my real results</button>'}</div>
      ${useSample ? '<p class="fixture-line">Sample results, not from your play.</p>' : ''}`;
  };
  render(false);
  main.addEventListener('click', (e) => {
    if (e.target.closest('.sample')) render(true);
    if (e.target.closest('.real')) render(false);
    const yes = e.target.closest('.step-yes');
    if (yes) { stepped = yes.dataset.to; saveSettings({ defaultMode: stepped }); render(false); }
    if (e.target.closest('.step-no')) { snoozeSuggestion(settings.defaultMode); render(false); toast(`Got it. The suggestion comes back only after ${STEP_WINDOW} more positions.`); }
  });
}
