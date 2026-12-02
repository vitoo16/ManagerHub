import { evaluateDevelopmentScenario, planDevelopmentPriorities } from '../../packages/domain/src/player-development.ts';

import {compactRcaReport} from './ability-oracle.mjs';
// Wire projection of the existing independent TS implementation; test-only.
export function developmentResult(player, build, scenario, mode) {
  const source = evaluateDevelopmentScenario(player,'FM2013',build,scenario,mode);
  if (!source) return null;
  const {model, before, after, rows, rejected, familiarity, feasibility, changes,
    rcaBefore, rcaAfter, advisoryRcaBefore, advisoryRcaAfter, advisoryRcaDelta, advisoryExceedsPa} = source;
  return {model,before:{score:before.score,coverage:before.coverage},after:{score:after.score,coverage:after.coverage},
    rows:rows.map(({rcaWeight,...row})=>({...row,...(rcaWeight===null?{}:{rcaWeight})})),
    rejected:[...rejected].sort(),familiarity,feasibility,changes,
    ...(mode==='editor' ? {editor:{rcaBefore:compactRcaReport(rcaBefore),rcaAfter:compactRcaReport(rcaAfter),advisoryRcaBefore,advisoryRcaAfter,advisoryRcaDelta,advisoryExceedsPa}} : {})};
}
export const developmentAllocation = (player,build,scenario,points) => planDevelopmentPriorities(player,'FM2013',build,scenario,points);
