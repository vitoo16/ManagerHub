import './register-typescript.mjs';
import { writeFile } from 'node:fs/promises';
const { ATTRIBUTE_LABELS } = await import('../../packages/domain/src/player-import.ts');
const { FORMATIONS } = await import('../../packages/domain/src/squad-optimizer.ts');
const { SET_PIECE_ROUTINES } = await import('../../packages/domain/src/set-piece-planning.ts');
const { nativeSetPieceOracle } = await import('./set-piece-oracle.mjs');

const cases=[];
for(const [formation,slots] of Object.entries(FORMATIONS)) {
  for(let seed=0;seed<24;seed++) {
    const roster=slots.map((slot,i)=>({
      id:'012345abcdef:'+ (i%2?100+i:10+i),name:'Player '+i,position:slot.position,
      attributes:Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).flatMap((key,j)=>{
        if(seed===1 || (seed>2 && (seed+j*3+i*7)%17===0)) return [];
        return [[key,seed===0?10:seed===2?20:(seed*11+j*13+i*7)%20+1]];
      }))
    }));
    const solution={formation,complete:true,lineup:slots.map((slot,i)=>({
      slot,playerId:roster[i].id,name:roster[i].name,roleScore:80,coverage:1
    })),diagnostics:[],averageRoleScore:80,reason:null,model:'role-fit-heuristic-v1'};
    const players=roster.filter(p=>p.position!=='GK');
    for(const [routine,{roles}] of Object.entries(SET_PIECE_ROUTINES)) {
      for(const preferences of [{},{[roles[0].id]:players[0].id},{[roles[1].id]:players[3].id,[roles[2].id]:players[1].id}]) {
        cases.push({routine,preferences,players,expected:nativeSetPieceOracle(roster,solution,routine,preferences)});
      }
    }
  }
}
await writeFile(process.argv[2],JSON.stringify(cases));
