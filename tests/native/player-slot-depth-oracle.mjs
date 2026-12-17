import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { ATTRIBUTE_LABELS, parsePlayerExport } = await import('../../packages/domain/src/player-import.ts');
const { makeSavedPlayerExport } = await import('../../packages/domain/src/player-library.ts');
const { portablePlayerRecordFromValue, encodePlayerArchive } = await import('../../packages/domain/src/player-archive.ts');
const { compareScoutCandidatesForSlot } = await import('../../packages/domain/src/scout-slot-need.ts');

const [action, root] = process.argv.slice(2);
const time = '2026-12-05T08:00:00.000Z';
const labels = Object.values(ATTRIBUTE_LABELS);
const positions = ['GK','LB','CB','CB','RB','CM/DM','CM/DM','CM','LW','RW','ST','AM (C)','ST','CM/DM'];
const pool = (prefix, club, count, skill=12) => positions.slice(0,count).map((position,i)=>[prefix+i,position,club,skill]);
const rows = [
  ...pool('home','Hải Phòng',14), ...pool('exact','Exact',11), ...pool('gap','Gap',10), ...pool('sparseclub','Sparse',11,null),
  ...pool('versa','Versa',14).map(([name,position,club,skill],i)=>[name,position,club,i===10?20:i===12?19:i===11?8:skill]),
  ['strong','ST','Away',19], ['weak','ST','Away',1], ['equal','ST','Away',19],
  ['sparse','ST','Away',null], ['unknown','ST','',18], ['nopos','','Away',20],
  ['wrong','GK','Away',20], ['versatile','ST/AM','Away',18], ['dm','CM/DM','Away',20]
];
const csv = ['Name,Position,Club,'+labels.join(','), ...rows.map(([name,position,club,skill]) =>
  [name,position,club,...labels.map((_,i)=>skill===null?(i===0?18:'-'):skill)].join(','))].join('\n');
const dataset = parsePlayerExport(csv,'depth.csv',time);
const id = name => dataset.players.find(p=>p.name===name)?.id;
const shortlist = ['strong','weak','equal','sparse','unknown','nopos','wrong','versatile','dm','home0'].map(id);
const cases = [
  ['Hải Phòng','4-3-3','st','strong',shortlist],
  ['Hải Phòng','4-3-3','st','weak',shortlist],
  ['Hải Phòng','4-3-3','st','sparse',shortlist],
  ['Hải Phòng','4-3-3','st','unknown',shortlist],
  ['Hải Phòng','4-3-3','st','home0',shortlist],
  ['Hải Phòng','4-3-3','st',null,shortlist],
  ['Exact','4-3-3','st','strong',shortlist],
  ['Gap','4-3-3','st','strong',shortlist],
  ['Sparse','4-3-3','st','strong',shortlist],
  ['Hải Phòng','4-2-3-1','st','strong',shortlist],
  ['Hải Phòng','4-3-3','lcm','dm',shortlist],
  ['Hải Phòng','4-3-3','gk','wrong',shortlist],
  ['hải phòng','4-3-3','st','strong',shortlist],
  ['Hải Phòng','4-3-3','st',null,[]],
  ['Versa','4-2-3-1','st','versatile',shortlist],
  ['Hải Phòng','4-3-3','st','strong',[...shortlist,...dataset.players.filter(p=>!shortlist.includes(p.id)).slice(0,40).map(p=>p.id)]],
].map(([club,formation,slot,trial,ids])=>({club,formation,slot,trial:trial===null?null:id(trial),ids}));
const expected = cases.map(c=>compareScoutCandidatesForSlot(dataset.players,c.club,c.formation,c.slot,c.ids,c.trial??undefined));
if(action==='generate') {
  assert(dataset.players.length===rows.length);
  assert(expected[0].baseline.complete && expected[0].internalDepth.withoutIncumbent.complete && expected[0].candidateDepthTrial.withCandidate.complete);
  assert(expected[0].candidates.find(r=>r.candidateId===id('strong')).differenceFromIncumbent>0);
  assert(expected[0].candidates.find(r=>r.candidateId===id('weak')).differenceFromIncumbent<0);
  assert(expected[0].candidates.find(r=>r.candidateId===id('sparse')).status==='insufficient-attributes');
  assert(expected[0].candidates.find(r=>r.candidateId===id('nopos')).position===null);
  assert(expected[2].candidateDepthTrial===null);
  assert(expected[6].baseline.complete && !expected[6].internalDepth.withoutIncumbent.complete && expected[6].candidateDepthTrial.withCandidate.complete);
  assert(expected[6].candidateDepthTrial.averageRoleFitDelta===null && expected[6].candidateDepthTrial.changedSlots===null);
  assert(!expected[7].baseline.complete && expected[7].incumbent===null && expected[7].candidateDepthTrial===null);
  assert(expected[12].baseline===null && expected[12].candidates.every(r=>r.status==='club-not-found'));
  assert(expected[13].candidates.length===0 && expected[13].internalDepth);
  assert(expected[9].baseline.complete && expected[9].candidateDepthTrial.withCandidate.complete);
  assert(expected[14].candidateDepthTrial.candidateAssignment.slot.id==='am');
  assert(expected[14].candidateDepthTrial.averageRoleFitDelta>0);
  assert(expected[14].candidates.find(r=>r.candidateId===id('versatile')).differenceFromIncumbent<0);
  assert.equal(expected[15].candidates.length,50);
  await writeFile(join(root,'roster.json'),encodePlayerArchive(await portablePlayerRecordFromValue(makeSavedPlayerExport(dataset,'depth',time))));
  await writeFile(join(root,'cases.json'),JSON.stringify(cases));
} else if(action==='verify') {
  const actual=JSON.parse(await readFile(join(root,'actual.json'),'utf8'));
  assert.equal(actual.length,expected.length);
  const normalize = value=>JSON.parse(JSON.stringify(value,(key,v)=>key==='coverage'&&typeof v==='number'?Math.round(v*1e12)/1e12:v));
  for(const [i,need] of actual.entries()) {
    assert.deepEqual(normalize(need),normalize(expected[i]),JSON.stringify(cases[i]));
    for(const solution of [need.baseline,need.internalDepth?.withoutIncumbent,need.candidateDepthTrial?.withCandidate]) {
      if(!solution)continue;
      assert.equal(solution.lineup.length,solution.complete?11:0);
      assert.equal(solution.diagnostics.length,11);
      assert.equal(new Set(solution.lineup.map(a=>a.playerId)).size,solution.lineup.length);
    }
    if(need.incumbent && need.internalDepth) {
      assert(!need.internalDepth.withoutIncumbent.lineup.some(a=>a.playerId===need.incumbent.playerId));
      if(need.candidateDepthTrial)assert(!need.candidateDepthTrial.withCandidate.lineup.some(a=>a.playerId===need.incumbent.playerId));
    }
  }
  console.log(`${cases.length} actual imported shortlist slot / depth outputs match TypeScript, including incomplete, sparse, missing and invalid-membership cases.`);
} else throw new Error('Unknown slot-depth oracle action');
