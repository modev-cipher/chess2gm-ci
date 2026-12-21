/* Readiness-review observations against the unchanged normative contracts.
 * Run docs verification first, then this file from any working directory.
 * These assertions reproduce current gaps; passing is NOT a readiness verdict.
 */
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../../..');
const S = require(path.join(root, 'docs/.verification-build/contracts.js'));
const examples = JSON.parse(fs.readFileSync(path.join(root, 'docs/specification/examples.json'), 'utf8'));
const copy = value => structuredClone(value);
const digest = value => crypto.createHash('sha256').update(JSON.stringify(value)).digest('hex');
const tree = () => copy(examples.find(e => e.id === 'EX-02').payload);
function submission(index = 1) {
  const t = tree();
  return {schemaVersion:'1.0.0', submissionId:`s${index}`, runId:t.runId, mode:t.mode,
    attemptIndex:index, initialSubmissionId:'s1', previousSubmissionId:index === 1 ? null : `s${index-1}`,
    idempotencyKey:`commit${index}`, snapshotSha256:digest(t), submittedAtMs:index*1000, tree:t};
}
function audit(s, id = 'a1', fault = 'NONE_SOUND') {
  return {auditId:id, submissionId:s.submissionId, inputSha256:s.snapshotSha256, mode:s.mode,
    evaluatorVersion:'INJECTED_REVIEW_FIXTURE', status:'COMPLETE', primaryFault:fault,
    breakdownNodeId:fault === 'NONE_SOUND' ? null : 'n1', rules:[], grade:null,
    objectiveScore:null, humanPolicy:null};
}
function run() {
  const s = submission();
  return {runId:s.runId, mode:s.mode, submissions:[s], audits:[audit(s)], assistance:[],
    resolution:{runId:s.runId, mode:s.mode, initialSubmissionId:'s1', finalSubmissionId:'s1',
      initialAuditId:'a1', finalAuditId:'a1', outcome:'INITIAL_SUCCESS', resolvedAtMs:3000,
      assistanceEventIds:[]}};
}
const results = [];
function observe(id, description, fn, expected) {
  const actual = fn();
  assert.deepEqual(actual, expected, id);
  results.push({id, description, actual, assertion:'CURRENT_BEHAVIOR_REPRODUCED'});
}
observe('CONTROL-1', 'Complete submitted tree and initial-success evidence are accepted', () =>
  [S.SubmittedVariationTreeDAGSchema.safeParse(tree()).success, S.RunEvidenceSchema.safeParse(run()).success], [true,true]);
observe('CONTROL-2', 'Self-check rejects added breakdown, grade and human-policy fields', () => {
  const v = {stage:'SELF_CHECK',runId:'r',mode:'STANDARD',attemptIndex:1,prompt:'RECHECK_YOUR_ANALYSIS',actions:['EDIT']};
  return [S.SelfCheckViewSchema.safeParse(v).success, ...[{breakdownNodeId:'n1'},{grade:0},{humanPolicy:[]}]
    .map(extra => S.SelfCheckViewSchema.safeParse({...v,...extra}).success)];
}, [true,false,false,false]);
observe('GAP-1', 'Assisted evaluation-bar sound first attempt has no valid success outcome', () => {
  const e = run();
  e.submissions[0].tree.drill='ASSISTED_EVAL_BAR';
  e.submissions[0].snapshotSha256=digest(e.submissions[0].tree);
  e.audits[0].inputSha256=e.submissions[0].snapshotSha256;
  e.assistance=[{eventId:'h1',runId:e.runId,submissionId:'s1',mode:e.mode,tier:'EVAL_BAR',deliveredAtMs:500}];
  e.resolution.assistanceEventIds=['h1'];
  return Object.fromEntries(['INITIAL_SUCCESS','UNASSISTED_CORRECTION','ASSISTED_CORRECTION'].map(outcome => {
    e.resolution.outcome=outcome;
    return [outcome,S.RunEvidenceSchema.safeParse(e).success];
  }));
}, {INITIAL_SUCCESS:false,UNASSISTED_CORRECTION:false,ASSISTED_CORRECTION:false});
observe('GAP-2', 'Sparring success with retained flawed submission/audit is rejected; no challenge evidence record exists', () => {
  const e = run();
  e.audits[0].primaryFault='MISSED_OPPONENT_DEFENSIVE_RESOURCE';
  e.audits[0].breakdownNodeId='n1';
  e.assistance=[{eventId:'h1',runId:e.runId,submissionId:'s1',mode:e.mode,tier:'PINPOINT',deliveredAtMs:2000}];
  e.resolution.outcome='ASSISTED_CORRECTION';
  e.resolution.assistanceEventIds=['h1'];
  return S.RunEvidenceSchema.safeParse(e).success;
}, false);
observe('GAP-3', 'A later re-audit can be selected as the initial-success baseline despite a retained flawed first audit', () => {
  const e = run();
  e.audits[0].primaryFault='MISSED_OPPONENT_DEFENSIVE_RESOURCE';
  e.audits[0].breakdownNodeId='n1';
  e.audits.push(audit(e.submissions[0], 'a2'));
  e.resolution.initialAuditId='a2';
  e.resolution.finalAuditId='a2';
  return S.RunEvidenceSchema.safeParse(e).success;
}, true);
observe('GAP-4', 'Conflicting audits with the same audit ID are accepted by aggregate validation', () => {
  const e = run();
  e.resolution=null;
  e.audits.push(audit(e.submissions[0], 'a1', 'MISSED_OPPONENT_DEFENSIVE_RESOURCE'));
  return S.RunEvidenceSchema.safeParse(e).success;
}, true);
observe('GAP-5', 'TERMINAL worker result with no terminal classification is accepted', () =>
  S.WorkerResultSchema.safeParse({jobId:'j',submissionId:'s1',inputSha256:'a'.repeat(64),evaluatorVersion:'v',
    status:'TERMINAL',terminal:null,score:null,error:null}).success, true);
observe('GAP-6', 'A question can reference the root as its supporting continuation', () => {
  const t = tree(); t.drill='QUESTION'; t.question={option:'YES',justificationNodeId:'root'};
  return S.SubmittedVariationTreeDAGSchema.safeParse(t).success;
}, true);
observe('GAP-7', 'Normalized-game contract cannot preserve specified time-control, result and variant metadata', () => {
  const g={gameId:'g',platform:'LICHESS',rootFen:tree().rootFen,moves:[],playerColor:'w',
    playerRating:null,opponentRating:null,clocksSeconds:null,sourceUrl:null};
  return [S.NormalizedGameSchema.safeParse(g).success,
    S.NormalizedGameSchema.safeParse({...g,timeControl:'600+5',variant:'STANDARD',result:'1-0'}).success];
}, [true,false]);
observe('GAP-8', 'Integer timing accepts values outside the exact JavaScript integer range', () => {
  const t=tree(); t.elapsedMs=Number.MAX_SAFE_INTEGER+1;
  return S.SubmittedVariationTreeDAGSchema.safeParse(t).success;
}, true);
observe('GAP-9', 'Document-verifier JSON hashing changes with object insertion order', () => {
  const t=tree();
  const reordered=Object.fromEntries(Object.entries(t).reverse());
  return {sameValues:JSON.stringify(Object.keys(t).sort())===JSON.stringify(Object.keys(reordered).sort()),
    sameDigest:digest(t)===digest(reordered)};
}, {sameValues:true,sameDigest:false});
observe('GAP-10', 'Human-policy entries can be duplicated and exceed total probability one', () => {
  const a=audit(submission());
  a.humanPolicy=[{move:'e2e4',probability:0.9},{move:'e2e4',probability:0.9}];
  return S.AuditSchema.safeParse(a).success;
}, true);
observe('GAP-11', 'Attempt evidence can reuse a transport idempotency key across different learner attempts', () => {
  const e=run(); e.resolution=null;
  const s2=submission(2); s2.idempotencyKey=e.submissions[0].idempotencyKey;
  e.submissions.push(s2); e.audits.push(audit(s2,'a2'));
  return S.RunEvidenceSchema.safeParse(e).success;
}, true);
observe('GAP-12', 'Audit schema cannot record the documented supersedes link for analytic reprocessing', () =>
  S.AuditSchema.safeParse({...audit(submission()),supersedesAuditId:'a0'}).success, false);
const sourceFiles=['docs/specification/contracts.ts','docs/specification/examples.json','docs/verification/verify.cjs'];
const report={reviewDate:'2026-10-24',scope:'NORMATIVE_SCHEMA_OBSERVATIONS_NOT_RUNTIME_SECURITY_OR_ENGINE_PROOF',
  node:process.version, sourceHashes:Object.fromEntries(sourceFiles.map(file => [file,
    crypto.createHash('sha256').update(fs.readFileSync(path.join(root,file))).digest('hex')])),results};
fs.writeFileSync(path.join(__dirname,'2026-10-24-backend-core-contract-probes.json'),JSON.stringify(report,null,2)+'\n');
console.log(`${results.length} review observations reproduced; these include known contract gaps, not feature acceptance.`);
for (const r of results) console.log(`${r.id}: ${JSON.stringify(r.actual)} — ${r.description}`);
