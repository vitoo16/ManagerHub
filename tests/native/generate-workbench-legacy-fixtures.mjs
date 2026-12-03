import './register-typescript.mjs';
import assert from 'node:assert/strict';
import {writeFile} from 'node:fs/promises';
import {join} from 'node:path';
const {buildSyntheticFm2013Save}=await import('../../packages/domain/src/fm2013-offline/synthetic.ts');
const {decodeFm2013Save,saveDatabaseToPlayerDataset,applyDraftOverlayToDatabase}=await import('../../packages/domain/src/fm2013-offline/index.ts');
const {optimizeSquad}=await import('../../packages/domain/src/squad-optimizer.ts');
const {bindFootballWorkbench,makeWorkbenchRecord,encodeFootballWorkbench}=await import('../../packages/domain/src/football-workbench-library.ts');
const {createWorkbenchArchive}=await import('../../packages/domain/src/football-workbench-archive.ts');

const dir=process.argv[2], cases=[];
const positions=[{GK:20},{DL:20},{DC:20},{DC:20},{DR:20},{DM:20,MC:20},{MC:20,DM:20,AMC:20},{MC:20,AMC:20},{AML:20},{ST:20},{AMR:20}];
const players=Array.from({length:44},(_,i)=>({
  uid:60000+(i*29)%44,firstName:'Cầu thủ',lastName:'José '+i,
  ...(i===3?{commonName:'Nguyễn "Ánh"'}:{}),birthDoy:i===0?60:100,birthYear:1992+i%3,
  nationRow:i%2,clubRow:i<22?0:1,...(i===2?{loanFromClubRow:1}:{}),
  ca:130,pa:150,rep:5000,wageGbp:i===1?-1:10000+i,
  marketValueGbp:100000,heightCm:180,weightKg:75,squadNumber:1+i%22,
  positions:positions[i%11],baseAttr:i%22<11?17:14
}));
const clubs=[9030,9031].map((uid,i)=>({uid,fullName:'CLB Việt '+i,shortName:'Việt '+i,nationRow:i,yearFounded:1900,
  balanceGbp:100000,transferBudgetGbp:100000,weeklyWageBudgetGbp:50000,reputation:5000}));
const now='2026-12-03T00:00:00.000Z';

for(const [file,spec] of [
  ['plain.fm',{compressed:false,gameDateYear:2016,gameDateDoy:60}],
  ['compressed.fm',{compressed:true,gameVersion:'13.3.3f359652'}],
  ['no-summary.fm',{compressed:true,omitSummary:true}]
]){
  const bytes=await buildSyntheticFm2013Save({...spec,players,clubs,family:'afe'});
  await writeFile(join(dir,file),bytes);
  const db=await decodeFm2013Save(bytes,{fileName:file});
  for(const club of clubs){
    const dataset=saveDatabaseToPlayerDataset(db,'realism',{clubUid:club.uid});
    for(const [active,formation] of [['A','4-3-3'],['B','4-2-3-1']]){
      const start=optimizeSquad(dataset.players,formation);
      assert(start.complete,formation);
      const plan={formation,lockedSlots:{[start.lineup[3].slot.id]:start.lineup[3].playerId,[start.lineup[0].slot.id]:start.lineup[0].playerId},
        excludedPlayerIds:dataset.players.filter(p=>!start.lineup.some(r=>r.playerId===p.id)).slice(0,2).reverse().map(p=>p.id)};
      const solution=optimizeSquad(dataset.players,formation,plan);
      const binding=await bindFootballWorkbench(dataset,plan,active,solution);
      const core={file,club:club.uid,plan,active,scope:binding.scope,revision:binding.revision};
      const expectedValues={
        training:17,contingency:{absentIds:[...binding.starterIds].slice(0,2),strategy:'reorganize'},
        leadership:{captainId:[...binding.leaderIds][0],viceId:[...binding.leaderIds][1]},
        continuity:{years:3,maxAge:34,maximumWeeklyWageGbp:null,minimumAverageFit:70},
        review:{opponent:'Harbor "City" · Đội bóng',matchDate:'2016-03-01',goalsFor:2,goalsAgainst:1,shotsFor:null,shotsAgainst:null,
          possession:null,intention:'',observation:'Ghi chú\nQuan sát',nextAdjustment:''}
      };
      const archives={};
      for(const [kind,value] of Object.entries(expectedValues)){
        const current=makeWorkbenchRecord(kind,binding,value,'current-'+kind,now);
        const stale={...current,id:'stale-'+kind,revision:'f'.repeat(64)};
        const raw=encodeFootballWorkbench([stale,current],kind,binding);
        archives[kind]={archive:await createWorkbenchArchive(raw,'browser',kind,binding),record:current};
      }
      cases.push({...core,archives});
      if(file==='plain.fm'&&club.uid===9030&&active==='A'){
        const uid=dataset.players[0].nativeId;
        const changes=[['attributes.leadership',8],['positions.ST',7],['weeklyWageGbp',24000],['contractExpiresAt','2018-06-01']];
        const overlay={players:{[uid]:{attributes:{leadership:8},positions:{ST:7},weeklyWageGbp:24000,contractExpiresAt:'2018-06-01'}},staff:{},clubs:{},stadiums:{}};
        const edited=saveDatabaseToPlayerDataset(applyDraftOverlayToDatabase(db,overlay),'editor',{clubUid:club.uid});
        const next=await bindFootballWorkbench(edited,plan,active,optimizeSquad(edited.players,formation,plan));
        assert.notEqual(next.revision,binding.revision);
        const record=makeWorkbenchRecord('training',next,19,'current-edited',now);
        cases.push({...core,revision:next.revision,changes:changes.map(([field,value])=>({kind:'player',uid,field,value})),
          archives:{training:{archive:await createWorkbenchArchive(encodeFootballWorkbench([record],'training',next),'browser','training',next),record}}});
      }
    }
  }
}
await writeFile(join(dir,'legacy.json'),JSON.stringify(cases));
