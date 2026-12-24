import { POSITIONS } from '../fixtures/positions.js';
import { settings, saveSettings, toast } from '../util.js';
import { modeSuggestion, snoozeSuggestion, MODE_LABEL, STEP_WINDOW } from '../learning.js';
import { mountDemo } from './today-demo.js';
import { dialog, closeDialog } from './workbench.js';

const MODE_INFO = {
  GUIDED: 'Moves checked, destinations shown, checkpoints verified as you go.',
  STANDARD: 'Moves checked, brief traces only. Anchors are checked after you submit.',
  STRICT_OTB: 'Name origin and destination like over the board. Nothing checked until you submit.',
};

/** Mode choice beside a film of that mode. `drill` narrows the modes a drill allows; `onChange` lets the page redraw. */
export function openStartDialog({ session, startSession, from = 0, drill = null, onChange = () => {} }) {
  const locked = !drill && (session.status === 'active' || Object.keys(session.results).length > 0);
  const blocked = new Set(drill?.blockedModes ?? []);
  let mode = blocked.has(settings.defaultMode) ? Object.keys(MODE_INFO).find((k) => !blocked.has(k)) : settings.defaultMode;
  let stepped = null;
  const go = drill ? `Start ${drill.title}` : locked ? `Resume · position ${from + 1} of ${session.plan.length}` : 'Start session';
  const mins = session.plan.reduce((t, id) => t + POSITIONS[id].estMinutes, 0);

  const stepCard = () => {
    if (locked || drill) return '';
    if (stepped) return `<div class="step-up done" role="status"><p><b>${MODE_LABEL[stepped]} for this session.</b> You can switch back any time; each mode keeps its own results.</p></div>`;
    const sg = modeSuggestion(mode, session.results);
    if (!sg) return '';
    return `<div class="step-up" role="note"><p><b>Ready for ${MODE_LABEL[sg.to]}?</b> ${sg.held} of your last ${sg.of} ${MODE_LABEL[sg.from]} first attempts held. ${sg.gain}</p>
      <div class="row"><button class="btn sm step-yes" data-to="${sg.to}">Use ${MODE_LABEL[sg.to]}</button><button class="linkbtn step-no">Not now</button></div></div>`;
  };
  const side = () => `
    <div class="eyebrow">${drill ? drill.title : locked ? `Position ${from + 1} of ${session.plan.length}` : `${session.plan.length} positions · about ${mins} min`}</div>
    <h2 id="pre-h">${locked ? 'Back to your session' : 'How much help do you want?'}</h2>
    <div class="ml-list" role="radiogroup" aria-labelledby="pre-h">${Object.entries(MODE_INFO).map(([k, d]) => `
      <label class="ml"><input type="radio" name="pm" value="${k}" ${mode === k ? 'checked' : ''} ${locked || blocked.has(k) ? 'disabled' : ''}><b>${MODE_LABEL[k]}</b><span>${blocked.has(k) ? drill.blockedWhy : d}</span></label>`).join('')}</div>
    ${stepCard()}
    <p class="pre-note">${locked ? 'The mode stays fixed until this session ends, so its results compare like with like.' : drill?.note ?? 'Results are kept separately per mode. The film shows a demo position, never one from your session.'}</p>`;

  let demo = null;
  dialog(`<div class="pre">
      <div class="pre-film"></div>
      <div class="pre-side">${side()}</div>
      <div class="pre-actions"><button class="btn quiet pre-no" type="button">Not yet</button><button class="plunger pre-go" type="button">${go}</button></div>
    </div>`, [], (d) => {
    d.setAttribute('aria-labelledby', 'pre-h');
    demo = mountDemo(d.querySelector('.pre-film'), { mode });
    const sideEl = d.querySelector('.pre-side');
    const pick = (m) => { mode = m; saveSettings({ defaultMode: m }); demo.show(m); sideEl.innerHTML = side(); sideEl.querySelector('input:checked')?.focus(); onChange(); };
    d.addEventListener('change', (e) => { if (e.target.name === 'pm') { stepped = null; pick(e.target.value); } });
    d.addEventListener('click', (e) => {
      const yes = e.target.closest('.step-yes');
      if (yes) { stepped = yes.dataset.to; pick(stepped); }
      if (e.target.closest('.step-no')) { snoozeSuggestion(mode); sideEl.innerHTML = side(); toast(`Got it. The suggestion comes back only after ${STEP_WINDOW} more positions.`); }
      if (e.target.closest('.pre-no')) closeDialog();
      if (e.target.closest('.pre-go')) { saveSettings({ defaultMode: mode }); closeDialog(); startSession(from); }
    });
    d.querySelector('.pre-go').focus();
  }, 'pre-dlg', () => demo?.stop());
}
