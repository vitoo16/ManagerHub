import './register-typescript.mjs';
import { writeFile } from 'node:fs/promises';
const { ATTRIBUTE_LABELS } = await import('../../packages/domain/src/player-import.ts');
const { optimizeSquad, FORMATIONS, declaredPositions, eligibleSlotCandidates } = await import('../../packages/domain/src/squad-optimizer.ts');
const {compareSquadScenarios}=await import('../../packages/domain/src/squad-scenarios.ts');
const positions = ['GK','D (RLC)','WB (RL)','DM','M (C)','AM (RLC)','ST (C)','LB/RB','CM, DM','ST, AM (L)','SW','', 'AM','M ( RL )','D (LC); M(C)'];
const attributes = Object.keys(ATTRIBUTE_LABELS);
const cases = [];
for (let seed = 0; seed < 60; seed++) {
  const size = seed % 6 === 0 ? 10 : 23 + seed % 29;
  const players = Array.from({length:size}, (_, i) => ({
    id: '0123456789ab:'+ (i+1), name: 'Player '+ (i+1),
    position: positions[(i + seed) % positions.length],
    attributes: Object.fromEntries(attributes.flatMap((key,j) =>
      seed % 7 === 0 ? [[key, 15]] :
      (j*3+i*11+seed) % 17 < (seed%4)*2 ? [] : [[key, (j*17+i*13+seed*5)%22]]))
  }));
  for (const formation of Object.keys(FORMATIONS)) {
    const baseline = optimizeSquad(players,formation);
    const plans = [
      {formation,lockedSlots:{},excludedPlayerIds:[]},
      {formation,lockedSlots:{},excludedPlayerIds:players.filter((_,i)=>i%9===0).map(p=>p.id)},
      {formation,lockedSlots:baseline.complete?{[baseline.lineup[2].slot.id]:baseline.lineup[2].playerId}:{gk:players[0].id},excludedPlayerIds:[]},
      {formation,lockedSlots:{gk:players[0].id},excludedPlayerIds:[players[0].id]},
      {formation,lockedSlots:{st:'0123456789ab:999999'},excludedPlayerIds:[]},
      {formation,lockedSlots:{stale:players[0].id},excludedPlayerIds:[]}
    ];
    if (baseline.complete) plans.push({formation,lockedSlots:{gk:baseline.lineup[0].playerId,st:baseline.lineup[0].playerId},excludedPlayerIds:[]});
    const candidates = FORMATIONS[formation].map(slot=>({slot:slot.id,records:eligibleSlotCandidates(players,slot,'',60)}));
    cases.push({players,plans:plans.map(plan=>{const solution=optimizeSquad(players,formation,plan);return {plan,solution,comparison:compareSquadScenarios(baseline,solution)};}),candidates,
      positions:players.map(p=>[...declaredPositions(p.position)].sort())});
  }
}
await writeFile(process.argv[2],JSON.stringify(cases));
