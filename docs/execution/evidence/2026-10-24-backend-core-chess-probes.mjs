// Observe the actual release WASM legal primitive; this is not a full audit engine.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
const directory=path.dirname(fileURLToPath(import.meta.url));
const root=path.resolve(directory,'../../..');
const generated=path.join(root,'packages/chess-domain/generated');
const {initSync,replayJson}=await import(pathToFileURL(path.join(generated,'chess_domain.js')));
const binary=fs.readFileSync(path.join(generated,'chess_domain_bg.wasm'));
initSync({module:binary});
const start='rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1';
const results=[];
function observe(id,rootFen,moves,check){
  let result;
  try {result=JSON.parse(replayJson(JSON.stringify({rootFen,moves})));}
  catch(error){result={error:String(error)};}
  check(result);
  const observation={id,rootFen,moves,firstIllegalPly:result.firstIllegalPly,
    terminal:result.terminal,lastLegalFen:result.lastLegalFen,error:result.error};
  results.push(observation);
  console.log(`${id}: ${JSON.stringify(observation)}`);
}
observe('CONTROL-STANDARD-CASTLING','4k3/8/8/8/8/8/8/4K2R w K - 0 1',['e1g1'],r=>{
  assert.equal(r.firstIllegalPly,null);assert.equal(r.pieces.f1,'wr');assert.equal(r.pieces.g1,'wk');
});
observe('CONTROL-STRICT-LEGAL-ANCESTOR',start,['g1f3','b8c6','g1h3','g8f6'],r=>{
  assert.equal(r.firstIllegalPly,3);assert.equal(r.legalFens.length,3);
});
observe('GAP-DEAD-POSITION','4k3/8/8/8/8/8/8/4K3 w - - 0 1',[],r=>assert.equal(r.terminal,'NONE'));
observe('GAP-FIVEFOLD-REPETITION',start,Array.from({length:4},()=>['g1f3','g8f6','f3g1','f6g8']).flat(),r=>{
  assert.equal(r.firstIllegalPly,null);assert.equal(r.terminal,'NONE');
});
observe('GAP-HALFMOVE-COUNTER','4k3/8/8/8/8/8/8/R3K3 w Q - 99 51',['a1a2','e8e7'],r=>{
  assert.equal(r.firstIllegalPly,null);assert.equal(r.lastLegalFen.split(' ')[4],'100');
});
observe('GAP-AUTOMATIC-DRAW-ROOT','4k3/8/8/8/8/8/8/R3K3 w Q - 150 76',[],r=>{
  assert.equal(r.error,'INVALID_ROOT');
});
const report={reviewDate:'2026-10-24',node:process.version,
  scope:'RELEASE_WASM_FOUNDATION_OBSERVATIONS_NOT_FULL_CHESS_AUDIT_ACCEPTANCE',
  wasmSha256:createHash('sha256').update(binary).digest('hex'),
  sourceSha256:createHash('sha256').update(fs.readFileSync(path.join(root,'packages/chess-domain/src/lib.rs'))).digest('hex'),results};
fs.writeFileSync(path.join(directory,'2026-10-24-backend-core-chess-probes.json'),JSON.stringify(report,null,2)+'\n');
