import './register-typescript.mjs';
import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { summarizeManualMatchReviews } = await import('../../packages/domain/src/match-review.ts');
const root=process.argv[2];
const baseline={opponent:'Harbor City',matchDate:'2013-03-07',goalsFor:2,goalsAgainst:1,
  shotsFor:null,shotsAgainst:null,possession:null,intention:'',observation:'Manual',nextAdjustment:''};
const variants=[
  [], [baseline], [baseline,{...baseline,opponent:'ＨＡＲＢＯＲ\u00a0City'}],
  [baseline,{...baseline,opponent:'HARBOR   CITY',goalsFor:3},{...baseline,matchDate:'2013-03-08',goalsFor:0,goalsAgainst:0},
    {...baseline,matchDate:'2013-03-10',goalsFor:0,goalsAgainst:2},{...baseline,matchDate:'2013-03-11',goalsFor:null,goalsAgainst:null},
    {...baseline,matchDate:'2013-03-12'}],
  [{...baseline,opponent:'Đội Việt'},{...baseline,opponent:'Đo\u0323\u0302i Vie\u0323\u0302t'}],
  [{...baseline,opponent:'ΟΣ'},{...baseline,opponent:'ος'}],
  [{...baseline,matchDate:'bad'}, {...baseline,opponent:'\uFEFF'}, {...baseline,goalsAgainst:null}],
  [{...baseline,goalsFor:null,goalsAgainst:null}, {...baseline,matchDate:'2013-03-13',goalsFor:0,goalsAgainst:0}]
];
await writeFile(join(root,'summary-cases.json'),JSON.stringify(variants.map(inputs=>({inputs,expected:summarizeManualMatchReviews(inputs)}))));
