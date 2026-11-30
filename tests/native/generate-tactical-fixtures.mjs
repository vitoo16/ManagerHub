import './register-typescript.mjs';
import { writeFile } from 'node:fs/promises';
const { FORMATIONS } = await import('../../packages/domain/src/squad-optimizer.ts');
const { defaultTacticalScenario } = await import('../../packages/domain/src/tactical-state.ts');
const { nativeTacticalOracle } = await import('./tactical-oracle.mjs');

const cases=[];
for(const formation of Object.keys(FORMATIONS)) {
  const slots=FORMATIONS[formation];
  const solution={formation,complete:true,lineup:slots.map((slot,i)=>({slot,playerId:String(i),name:'Player '+i,roleScore:80,coverage:1})),diagnostics:[],averageRoleScore:80,reason:null,model:'role-fit-heuristic-v1'};
  const defaults=defaultTacticalScenario(formation);
  const mids=slots.filter(s=>s.position==='CM'||s.position==='DM'||s.position==='AM');
  const maximal={
    ...defaults,instructions:{...defaults.instructions,pressing:'low',defensiveLine:'high'},
    placements:{possession:{lb:{x:2,y:5},rb:{x:18,y:5},lw:{x:2,y:4},rw:{x:18,y:4},...Object.fromEntries(mids.map(s=>[s.id,{x:10,y:7}]))},
      defending:{rcb:{x:19,y:15},lcb:{x:1,y:15}}}
  };
  const cover={...maximal,placements:{...maximal.placements,possession:{...maximal.placements.possession,[mids[0].id]:{x:10,y:14}}}};
  const scenarios=[defaults,maximal,cover];
  for(let seed=0;seed<120;seed++){
    const position=(i,j)=>({x:1+(seed*7+i*3+j*11)%19,y:1+(seed*13+i*11+j*7)%19});
    scenarios.push({...defaults,placements:Object.fromEntries(['possession','defending'].map((phase,j)=>[phase,Object.fromEntries(slots.filter((_,i)=>(i+seed+j)%3!==0).map((slot,i)=>[slot.id,position(i,j)]))])),
      instructions:{...defaults.instructions,defensiveLine:seed%2?'high':'balanced',pressing:seed%3?'low':'high'}});
  }
  for(const scenario of scenarios)for(const complete of [true,false]){
    const lineup=complete?solution:null;
    cases.push({scenario,complete,report:nativeTacticalOracle(scenario,lineup)});
  }
}
await writeFile(process.argv[2],JSON.stringify(cases));
