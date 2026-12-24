/* Documentation-only verification. No application, engine or cloud calls. */
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const { Chess } = require('chess.js');
const S = require('../.verification-build/contracts.js');
const Six = require('../.verification-build/six-skill.js');
const root = path.resolve(__dirname, '../..');
const docs = path.join(root, 'docs');
const readJson = p => JSON.parse(fs.readFileSync(p, 'utf8'));
const hash = value => crypto.createHash('sha256').update(typeof value === 'string' || Buffer.isBuffer(value) ? value : JSON.stringify(value)).digest('hex');
const copy = value => structuredClone(value);

function tree(moves = ['e2e4'], mode = 'STRICT_OTB', lifecycle = 'SUBMITTED', rootFen = new Chess().fen()) {
  const chess = new Chess(rootFen);
  const nodes = { root: {nodeId:'root', parentId:null, ply:0, mode, move:null, declaredEval:null, strictlyLegal:true,
    strictFen:rootFen, firstCorruptionPly:null, corruption:null, children:[], enteredAtMs:0, input:'ROOT'} };
  let corruptedAt = null;
  moves.forEach((move, i) => {
    const id = `n${i+1}`, parentId = i ? `n${i}` : 'root';
    if (corruptedAt === null) {
      try { chess.move({from:move.slice(0,2), to:move.slice(2,4), ...(move[4] ? {promotion:move[4]} : {})}); }
      catch { corruptedAt=i+1; }
    }
    nodes[parentId].children.push(id);
    nodes[id]={nodeId:id,parentId,ply:i+1,mode,move,declaredEval:null,strictlyLegal:corruptedAt===null,
      strictFen:corruptedAt===null?chess.fen():null,firstCorruptionPly:corruptedAt,
      corruption:corruptedAt===null?null:(corruptedAt===i+1?'GHOST_ORIGIN':'INHERITED'),children:[],enteredAtMs:(i+1)*1000,input:'DRAG'};
  });
  return {schemaVersion:'1.0.0',treeId:'tree-1',runId:'run-1',positionId:'position-1',mode,lifecycle,rootFen,drill:'MIXED',
    priorFens:[],nodes,candidateIds:moves.length?['n1']:[],committedNodeId:moves.length?'n1':null,question:null,elapsedMs:10000};
}
function submission(t, index) {
  return {schemaVersion:'1.0.0',submissionId:`submission-${index}`,runId:t.runId,mode:t.mode,attemptIndex:index,
    initialSubmissionId:'submission-1',previousSubmissionId:index===1?null:`submission-${index-1}`,
    idempotencyKey:`commit-${index}`,snapshotSha256:hash(t),submittedAtMs:index*10000,tree:t};
}
function audit(s, fault) {
  return {auditId:`audit-${s.attemptIndex}`,submissionId:s.submissionId,inputSha256:s.snapshotSha256,mode:s.mode,
    evaluatorVersion:'INJECTED_PROTOCOL_FIXTURE',status:'COMPLETE',primaryFault:fault,breakdownNodeId:fault==='NONE_SOUND'?null:'n3',
    rules:[],grade:{rubricId:'synthetic',rubricVersion:'1',maxBasePoints:3,basePoints:fault==='NONE_SOUND'?3:0,bonusPoints:0,coveredBranches:0,totalBranches:0},
    objectiveScore:null,humanPolicy:null};
}
function episode(help = false) {
  const first=submission(tree(['g1f3','b8c6','g1h3']),1);
  const final=submission(tree(['g1f3','b8c6','f3d4']),2);
  const assistance=help?[{eventId:'help-1',runId:'run-1',submissionId:'submission-1',mode:'STRICT_OTB',tier:'PINPOINT',deliveredAtMs:15000}]:[];
  return {runId:'run-1',mode:'STRICT_OTB',submissions:[first,final],audits:[audit(first,'RETAINED_IMAGE_FAULT'),audit(final,'NONE_SOUND')],assistance,
    resolution:{runId:'run-1',mode:'STRICT_OTB',initialSubmissionId:'submission-1',finalSubmissionId:'submission-2',
      initialAuditId:'audit-1',finalAuditId:'audit-2',outcome:help?'ASSISTED_CORRECTION':'UNASSISTED_CORRECTION',resolvedAtMs:30000,assistanceEventIds:assistance.map(h=>h.eventId)}};
}
function integrity(e) {
  return S.RunEvidenceSchema.safeParse(e).success && e.submissions.every(s=>hash(s.tree)===s.snapshotSha256);
}

function play(board, move) {
  return board.move({ from: move.slice(0, 2), to: move.slice(2, 4), promotion: move[4] });
}
function replay(rootFen, moves) {
  const board = new Chess(rootFen);
  moves.forEach((move) => play(board, move));
  return board;
}
function pathFor(snapshot, node) {
  const moves = [];
  while (node.parentId !== null) {
    moves.push(node.move);
    node = snapshot.nodes[node.parentId];
  }
  return moves.reverse();
}
function appendExemplarMove(snapshot, parentId, move) {
  const parent = snapshot.nodes[parentId];
  const id = `extra-${Object.keys(snapshot.nodes).length}`;
  const strictFen = replay(snapshot.rootFen, [...pathFor(snapshot, parent), move]).fen();
  snapshot.nodes[id] = {
    ...parent, nodeId:id, parentId, ply:parent.ply+1, move, strictFen,
    input:'DRAG', children:[], enteredAtMs:parent.enteredAtMs+1,
  };
  parent.children.push(id);
  if (parentId === 'root') {
    snapshot.candidateIds.push(id);
    snapshot.committedNodeId ??= id;
  }
  return id;
}
function truthPaths(truth) {
  switch (truth.kind) {
    case 'PREPARED_SOLUTION': return [[truth.move, ...(truth.keyReply ? [truth.keyReply] : [])]];
    case 'ACCEPT_SET': return truth.members.map(({ move }) => [move]);
    case 'SOUND_MOVES': return truth.members.map(({ move }) => [move]);
    case 'PREPARED_LINE': {
      const paths = [];
      const prefix = [];
      for (const step of truth.steps) {
        for (const mv of [...step.accepted, ...step.tempting]) paths.push([...prefix, mv]);
        prefix.push(step.accepted[0]);
        if (step.reply) prefix.push(step.reply);
      }
      return paths;
    }
    case 'TABLEBASE': return truth.moves.map((move) => [move]);
    case 'REPERTOIRE': return [[truth.move]];
    case 'KEYED_ANSWER': return truth.answer.type === 'PAWN_MOVE' ? [[truth.answer.move]] : [];
    case 'RUBRIC': return [
      ...truth.rubric.items.flatMap((item) => [
        ...item.alternatives,
        ...(item.requiredDefenses ?? []).flatMap((defense) => defense.alternatives),
      ]),
      ...(truth.rubric.bonusItems ?? []).flatMap((item) => item.alternatives),
    ].map((path) => path.moves);
    default: throw new Error(`Unhandled exemplar truth source ${truth.kind}`);
  }
}

function verifySixSkills() {
  let invalidVariants = 0;
  const reject = (schema, value, message) => {
    assert(!schema.safeParse(value).success, message);
    invalidVariants++;
  };
  const exemplars = readJson(path.join(docs, 'specification', 'six-skill-exemplars.json'));
  assert.equal(exemplars.length, 12);
  assert.equal(new Set(exemplars.map(({ id }) => id)).size, 12);
  const bySkill = new Map();
  const trainingKeys = new Set();
  const benchmarkKeys = new Set();
  for (const fixture of exemplars) {
    const checked = Six.ExerciseAttemptSchema.safeParse(fixture);
    assert(checked.success, `${fixture.id} ${checked.error?.message ?? ''}`);
    const { exercise, snapshot, truth } = fixture;
    bySkill.set(exercise.skill, (bySkill.get(exercise.skill) ?? 0) + 1);
    const position = replay(snapshot.history.startFen, snapshot.history.moves);
    assert.equal(position.fen(), snapshot.rootFen, fixture.id);
    assert.equal(exercise.positionKey, position.fen().split(' ').slice(0, 4).join(' '), fixture.id);
    (exercise.pool === 'BENCHMARK' ? benchmarkKeys : trainingKeys).add(exercise.positionKey);
    for (const node of Object.values(snapshot.nodes)) {
      assert.equal(replay(snapshot.rootFen, pathFor(snapshot, node)).fen(), node.strictFen, fixture.id);
    }
    for (const moves of truthPaths(truth)) replay(snapshot.rootFen, moves);
  }
  assert.equal(bySkill.size, 6);
  assert([...bySkill.values()].every((count) => count === 2));
  assert([...benchmarkKeys].every((key) => !trainingKeys.has(key)));
  const exemplar = (number) => copy(exemplars[number - 1]);
  const strategy = exemplar(8);
  const lucena = exemplar(9);
  for (const fixture of [strategy, lucena]) {
    assert.equal(fixture.exercise.drill, 'PLAY_OUT');
    assert.equal(fixture.snapshot.response.kind, 'MOVE_SEQUENCE');
  }
  assert.notEqual(strategy.exercise.prompt.question, lucena.exercise.prompt.question);
  const draw = exemplar(10);
  assert(replay(draw.snapshot.rootFen, pathFor(draw.snapshot, draw.snapshot.nodes.n1)).isStalemate());

  const fork = exemplar(1);
  assert.equal(fork.outcome.justification, 'FULL');
  delete fork.snapshot.nodes.n2;
  fork.snapshot.nodes.n1.children = [];
  fork.outcome.justification = 'NOT_YET';
  fork.outcome.faultFamilies.find(({ family }) => family === 'JUSTIFICATION').status = 'PRESENT';
  assert(Six.ExerciseAttemptSchema.safeParse(fork).success, 'A solo move remains a valid short answer');
  const old = exemplar(1).snapshot;
  old.schemaVersion = '2.0.0';
  reject(Six.SnapshotSchema, old, 'New fields on legacy snapshots');
  delete old.response;
  delete old.reasonChoiceId;
  delete old.freeTextReason;
  assert(Six.SnapshotSchema.safeParse(old).success, 'The legacy shape is still readable');

  const invalid = [
    [1, 'Three nodes exceed move-and-reply', ({ snapshot }) => appendExemplarMove(snapshot, 'n2', 'c7a8')],
    [2, 'Two nodes exceed one ply', ({ snapshot }) => appendExemplarMove(snapshot, 'n1', 'd7d6')],
    [3, 'Per-node mode is part of capture', ({ snapshot }) => { snapshot.nodes.n1.mode = 'GUIDED'; }],
    [4, 'Unknown outcome cannot certify fault absence', ({ outcome }) => { outcome.faultFamilies[0].status = 'ABSENT'; }],
    [5, 'Reason identifiers are unique', ({ exercise }) => { exercise.prompt.reasons.push(exercise.prompt.reasons[0]); }],
    [6, 'Closed answers keep only their root', ({ snapshot }) => appendExemplarMove(snapshot, 'root', 'd1d5')],
    [7, 'Key names an available reason', ({ truth }) => { truth.members[0].reasonId = 'outside-prompt'; }],
    [8, 'Move sequences cannot branch', ({ snapshot }) => {
      const nodeId = appendExemplarMove(snapshot, 'root', 'a2a3');
      snapshot.response.marks.push({ nodeId, by: 'PLAYER', mark: null });
    }],
    [9, 'A mark must name a retained move', ({ snapshot }) => { snapshot.response.marks[0].nodeId = 'missing'; }],
    [10, 'An outcome has no score sum', ({ outcome }) => { outcome.total = 2; }],
    [11, 'The outcome retains its truth source', ({ outcome }) => { outcome.truthSourceType = 'TABLEBASE'; }],
    [12, 'Fault families cannot be counted twice', ({ outcome }) => { outcome.faultFamilies.push(outcome.faultFamilies[0]); }],
    [1, 'The prompt cannot contain the key', ({ exercise }) => { exercise.prompt.solutionMove = 'd5c7'; }],
    [6, 'Plan prompts require options', ({ exercise }) => { exercise.prompt.closedAnswer.type = 'PLAN'; }],
    [6, 'A key uses the same answer type as the prompt', ({ truth }) => { truth.answer = {type:'SQUARE',square:'d1'}; }],
    [6, 'Free text keeps its bound', ({ snapshot }) => { snapshot.freeTextReason = 'x'.repeat(501); }],
    [8, 'Benchmark review stays deferred', ({ runContext }) => { runContext.effectiveReviewPolicy = 'IMMEDIATE'; }],
    [8, 'Play Out requires an objective in the prompt', ({ exercise }) => { exercise.prompt.question = null; }],
    [9, 'The opponent cannot submit a player mark', ({ snapshot }) => { snapshot.response.marks[1].mark = 'KEPT'; }],
  ];
  for (const [number, message, mutate] of invalid) {
    const fixture = exemplar(number);
    mutate(fixture);
    reject(Six.ExerciseAttemptSchema, fixture, message);
  }
  fork.outcome.justification = 'FULL';
  reject(Six.ExerciseAttemptSchema, fork, 'A solo move cannot verify the key reply');

  const plan = exemplar(6);
  plan.exercise.prompt.closedAnswer = {
    type: 'PLAN', options: [{id:'keep-tension',text:'Keep the tension.'},{id:'take-space',text:'Take more space.'}],
  };
  plan.snapshot.response.answer = {type:'PLAN',optionId:'keep-tension'};
  plan.truth.answer = {type:'PLAN',optionId:'keep-tension'};
  assert(Six.ExerciseAttemptSchema.safeParse(plan).success);
  plan.snapshot.response.answer.optionId = 'other-item';
  reject(Six.ExerciseAttemptSchema, plan, 'Plan option must come from the same prompt');
  plan.snapshot.response.answer.optionId = 'keep-tension';
  plan.truth.answer.optionId = 'other-item';
  reject(Six.ExerciseAttemptSchema, plan, 'Keyed plan option must come from the same prompt');

  const reply = { ply: 1, fen: strategy.snapshot.nodes.n2.strictFen, reply: 'b8d7', ended: false };
  assert(Six.PlayOutAssessmentReplySchema.safeParse(reply).success);
  reject(Six.PlayOutAssessmentReplySchema, {...reply, mark:'KEPT'}, 'Assessment reply with a mark');
  assert(Six.PlayOutPracticeReplySchema.safeParse({...reply, mark:'KEPT'}).success);
  const start = {
    runId: lucena.snapshot.runId, mode: lucena.snapshot.mode, drill: lucena.exercise.drill,
    runContext: lucena.runContext,
    position: { positionId: lucena.exercise.positionId, rootFen: lucena.snapshot.rootFen, history: lucena.snapshot.history },
    exercise: { interaction:lucena.exercise.interaction, answerKind:lucena.exercise.answerKind, prompt:lucena.exercise.prompt },
  };
  assert(Six.RunStartViewSchema.safeParse(start).success);
  reject(Six.RunStartViewSchema, {...start, exercise:{...start.exercise, truth:lucena.truth}}, 'Run start with a key');

  const resolution = {
    runId: start.runId, mode: start.mode, initialSubmissionId:'submission', finalSubmissionId:'submission',
    initialAuditId:'audit', resolvedAtMs:100, assistanceEventIds:[],
  };
  const closed = {...resolution, outcome:'CLOSED_WITHOUT_CORRECTION', verification:{kind:'REVIEW_POLICY',auditId:'audit'}};
  const unassessed = {...resolution, initialAuditId:null, outcome:'CLOSED_NOT_ASSESSED', verification:{kind:'REVIEW_POLICY',auditId:null}};
  const abandoned = {...resolution, outcome:'ABANDONED', verification:{kind:'EXPIRY'}};
  for (const outcome of [closed, unassessed, abandoned]) {
    assert(Six.ResolutionV21Schema.safeParse(outcome).success);
  }
  reject(Six.ResolutionV21Schema, {...closed, assistanceEventIds:['help']}, 'One-shot closure after help');
  reject(Six.ResolutionV21Schema, {...closed, verification:{kind:'REVIEW_POLICY',auditId:null}}, 'Flawed closure missing its audit');
  reject(Six.ResolutionV21Schema, {...abandoned, initialSubmissionId:null}, 'Expiry without an attempt');

  return { status: 'PASS', exemplars: exemplars.length, invalidVariants };
}

const checkM6 = verifySixSkills();

const fixtures=readJson(path.join(docs,'specification','acceptance-fixtures.json'));
assert.equal(fixtures.length,25);
const results=[];
for (const f of fixtures) {
  if (f.kind==='CHESS') {
    const board=new Chess(f.rootFen);
    let firstIllegal=null;
    for (let i=0;i<f.moves.length;i++) {
      const m=f.moves[i];
      try { board.move({from:m.slice(0,2),to:m.slice(2,4),...(m[4]?{promotion:m[4]}:{})}); }
      catch {firstIllegal=i+1;break;}
    }
    assert.equal(firstIllegal,f.expected.firstIllegalPly, f.id);
    if (f.expected.checkmate!==undefined) assert.equal(board.isCheckmate(),f.expected.checkmate,f.id);
    if (f.expected.stalemate!==undefined) assert.equal(board.isStalemate(),f.expected.stalemate,f.id);
    if (f.expected.pieceAt) for (const [square,piece] of Object.entries(f.expected.pieceAt)) {
      const got=board.get(square); assert.equal(got?got.color+got.type:null,piece,f.id);
    }
  } else {
    switch(f.case) {
      case 'mate-score':
        assert(S.ScoreSchema.safeParse({kind:'MATE',distancePlies:3,winningColor:'b'}).success);
        assert(!S.ScoreSchema.safeParse({kind:'MATE',cp:9900,perspective:'ROOT_SIDE'}).success); break;
      case 'empty-draft': assert(S.VariationTreeSchema.safeParse(tree([],'STANDARD','DRAFT')).success); break;
      case 'missing-commit': {const t=tree();t.committedNodeId=null;assert(!S.SubmittedVariationTreeDAGSchema.safeParse(t).success);break;}
      case 'cycle': {const t=tree();t.nodes.n1.children=['root'];assert(!S.VariationTreeSchema.safeParse(t).success);break;}
      case 'dangling-child': {const t=tree();t.nodes.n1.children=['absent'];assert(!S.VariationTreeSchema.safeParse(t).success);break;}
      case 'mixed-modes': {const t=tree();t.nodes.n1.mode='GUIDED';assert(!S.VariationTreeSchema.safeParse(t).success);break;}
      case 'assisted-illegal':
        for(const mode of ['GUIDED','STANDARD']) assert(!S.VariationTreeSchema.safeParse(tree(['g1f3','b8c6','g1h3'],mode)).success);
        assert(S.VariationTreeSchema.safeParse(tree(['g1f3','b8c6','g1h3'])).success); break;
      case 'nonspoiling-selfcheck': {
        const v={stage:'SELF_CHECK',runId:'run-1',mode:'STANDARD',attemptIndex:1,prompt:'RECHECK_YOUR_ANALYSIS',actions:['EDIT','REQUEST_HELP']};
        assert(S.SelfCheckViewSchema.safeParse(v).success);
        for(const extra of [{breakdownNodeId:'n3'},{humanPolicy:[{move:'e2e4',probability:0.8}]},{checkpointCorrect:false},{grade:{basePoints:0}}])
          assert(!S.SelfCheckViewSchema.safeParse({...v,...extra}).success);
        const checkpoint={checkpointId:'cp1',runId:'run-1',nodeId:'n1',mode:'STANDARD',declaredAtMs:1000,movedPieces:[],removedSquares:[],pawnFilesChanged:[],phase:'ANALYSIS',assessed:true,passed:false,verificationVisibleToLearner:false};
        assert(S.CheckpointSchema.safeParse(checkpoint).success);
        assert(!S.CheckpointSchema.safeParse({...checkpoint,verificationVisibleToLearner:true}).success);
        assert(S.CheckpointSchema.safeParse({...checkpoint,mode:'GUIDED',verificationVisibleToLearner:true}).success);
        assert.equal(S.AssistancePolicy.GUIDED.verifyCheckpoint,true);
        assert.equal(S.AssistancePolicy.STANDARD.verifyCheckpoint,false);
        assert.equal(S.AssistancePolicy.STRICT_OTB.verifyCheckpoint,false);break;
      }
      case 'strict-silent-commit':
        assert.equal(S.AssistancePolicy.STRICT_OTB.preCommitReminder,false);
        assert.equal(S.AssistancePolicy.GUIDED.preCommitReminder,true);
        assert.equal(S.AssistancePolicy.STANDARD.preCommitReminder,true);
        assert.equal(S.AssistancePolicy.GUIDED.visualAssistance,'LEARNING_AIDS');
        assert.equal(S.AssistancePolicy.STANDARD.visualAssistance,'TRANSIENT_TRACE');
        assert.equal(S.AssistancePolicy.STRICT_OTB.visualAssistance,'REGISTRATION_ONLY');
        assert(S.SubmittedVariationTreeDAGSchema.safeParse({...tree(),elapsedMs:1000}).success);break;
      case 'strict-explicit-origin':
        assert(!S.MoveIntentSchema.safeParse({mode:'STRICT_OTB',style:'DESTINATION_ONLY',origin:null,destination:'f3',promotion:null}).success);
        assert(S.MoveIntentSchema.safeParse({mode:'STRICT_OTB',style:'ORIGIN_DESTINATION',origin:'g1',destination:'f3',promotion:null}).success);break;
      case 'baseline-integrity': {
        const e=episode();assert(integrity(e));const old=copy(e.submissions[0]);
        e.submissions[0].tree.nodes.n3.move='f3d4';assert(!integrity(e));
        assert.equal(old.tree.nodes.n3.move,'g1h3');break;
      }
      case 'unassisted-correction': {
        const e=episode();assert(integrity(e));
        assert.equal(e.audits.find(a=>a.submissionId===e.resolution.initialSubmissionId).primaryFault,'RETAINED_IMAGE_FAULT');
        assert.equal(e.audits.find(a=>a.submissionId===e.resolution.finalSubmissionId).primaryFault,'NONE_SOUND');
        assert.equal(e.resolution.outcome,'UNASSISTED_CORRECTION');
        assert(S.CognitiveTelemetrySnapshotSchema.safeParse({profileId:'p',mode:'STRICT_OTB',ruleVersion:'v1',assessedFirstAttempts:1,initiallyFlawed:1,unassistedCorrections:1,assistedCorrections:0,unresolved:0}).success);break;
      }
      case 'assisted-correction': {
        const e=episode(true);assert(integrity(e));e.resolution.outcome='UNASSISTED_CORRECTION';assert(!integrity(e));break;
      }
      case 'worker-identity-and-grade': {
        assert(!S.WorkerResultSchema.safeParse({jobId:'old',submissionId:'s',inputSha256:'x',evaluatorVersion:'v',status:'COMPLETE',terminal:null,score:null,error:null}).success);
        assert(!S.GradeSchema.safeParse({rubricId:'r',rubricVersion:'1',maxBasePoints:1,basePoints:4,bonusPoints:0,coveredBranches:2,totalBranches:1}).success);
        assert(!S.ReceiptViewSchema.safeParse({stage:'RECEIPT',runId:'run-1',mode:'STRICT_OTB',resolution:null,initialAudit:episode().audits[0],finalAudit:episode().audits[1],summary:'x'}).success);break;
      }
      default:throw new Error('Unimplemented fixture: '+f.case);
    }
  }
  results.push({id:f.id,purpose:f.purpose,status:'PASS'});
}

// Example payloads are real, complete JSON validated by the normative schemas.
const examples=readJson(path.join(docs,'specification','examples.json'));
for(const e of examples) {
  const schema=S[e.schema]; assert(schema,`Unknown schema ${e.schema}`);
  assert.equal(schema.safeParse(e.payload).success,e.valid,e.id);
}

const skipBooks =
  process.argv.includes('--skip-books') ||
  process.env.CHESS2GM_VERIFY_DOCS_SKIP_BOOKS === '1';

const manifest=readJson(path.join(docs,'specification','documents.json'));
let links=0;
for(const rel of manifest) {
  const file=path.join(root,rel); assert(fs.existsSync(file),`Missing document ${rel}`);
  const text=fs.readFileSync(file,'utf8');
  assert(text.trim(),`Empty document ${rel}`);
  assert(!/\[cite:\s*[\d, ]+\]/.test(text),`Unresolved citation in ${rel}`);
  // Ignore fenced source examples and external URLs. Check actual Markdown file links.
  const prose=text.replace(/^(`{3,}|~{3,})[^\n]*\n[\s\S]*?^\1\s*$/gm,'');
  for(const m of prose.matchAll(/\]\((?:<([^>]+)>|([^\s)]+))\)/g)) {
    const target=m[1]||m[2]; if(/^(?:https?:|mailto:|#)/.test(target)) continue;
    const local=decodeURIComponent(target.split('#')[0]);if(!local)continue;
    assert(!path.isAbsolute(local),`Nonportable absolute document link in ${rel}: ${target}`);
    const resolved=path.resolve(path.dirname(file),local);
    const relFromRoot=path.relative(root,resolved).split(path.sep).join('/');
    if(skipBooks && (relFromRoot==='books' || relFromRoot.startsWith('books/'))) continue;
    assert(fs.existsSync(resolved),`Broken link in ${rel}: ${target}`);links++;
  }
}
const inventory=readJson(path.join(docs,'references','inventory.json'));
let verifiedReferenceHashes=0;
let skippedBookHashes=0;
for(const item of inventory.files) {
  if(skipBooks && item.path.startsWith('books/')) {
    skippedBookHashes++;
    continue;
  }
  assert.equal(hash(fs.readFileSync(path.join(root,item.path))),item.sha256,`Reference changed: ${item.path}`);
  verifiedReferenceHashes++;
}
for(let i=1;i<=24;i++)assert(fs.existsSync(path.join(docs,'execution','tasks',`T-${String(i).padStart(3,'0')}.md`)));
const trace=fs.readFileSync(path.join(docs,'REQUIREMENTS_TRACEABILITY.md'),'utf8');
const requirementIds=[...trace.matchAll(/^\| (REQ-[A-Z0-9-]+-\d+) \|/gm)].map(m=>m[1]);
const requirements=fs.readFileSync(path.join(docs,'PRODUCT_REQUIREMENTS.md'),'utf8');
const declaredRequirementIds=[...requirements.matchAll(/^\| (REQ-[A-Z0-9-]+-\d+) \|/gm)].map(m=>m[1]);
assert(requirementIds.length>0,'Requirement traceability must not be empty');
assert.equal(new Set(requirementIds).size,requirementIds.length,'Duplicate traceability requirement');
assert.equal(new Set(declaredRequirementIds).size,declaredRequirementIds.length,'Duplicate product requirement');
assert.deepEqual([...requirementIds].sort(),[...declaredRequirementIds].sort(),'Product requirements and traceability must cover the same IDs');
for(const row of trace.split('\n').filter(row=>row.startsWith('| REQ-')))
  for(const m of row.matchAll(/T-\d{3}/g)) assert(fs.existsSync(path.join(docs,'execution','tasks',m[0]+'.md')),`Missing task ${m[0]}`);

const report={checkedOn:new Date().toISOString().slice(0,10),toolchain:{node:process.version,typescript:require('typescript/package.json').version,zod:require('zod/package.json').version,chess:require('../node_modules/chess.js/package.json').version},
  scope:'DOCUMENTATION_CONTRACT_AND_SYNTHETIC_FIXTURES_ONLY',documents:manifest.length,relativeLinks:links,referenceHashes:verifiedReferenceHashes,
  fixtures:results,examples:examples.length,checkM6,requirements:requirementIds.length,applicationImplementationStarted:fs.existsSync(path.join(root,"package.json")),applicationChecksRunByThisCommand:false,engineChecksRunByThisCommand:false,deviceChecksRunByThisCommand:false};
if(!skipBooks) {
  fs.writeFileSync(path.join(docs,'verification','results.json'),JSON.stringify(report,null,2)+'\n');
}
console.log(`PASS: ${manifest.length} documents, ${links} relative links, ${verifiedReferenceHashes} preserved reference hashes${skippedBookHashes ? ` (${skippedBookHashes} books/ hashes skipped)` : ''}, ${results.length} fixtures, ${examples.length} complete schema examples.`);
console.log(`PASS: Check M6 validated ${checkM6.exemplars} legal exemplar payloads and rejected ${checkM6.invalidVariants} boundary variants.`);
console.log('This command checks documentation/specifications only; application, engine/model and device evidence is tracked separately.');
