import { diagnoseTacticalScenario, applyTacticalDiagnosticAdjustment } from '../../packages/domain/src/tactical-diagnostics.ts';
import { analyzeRoleInteractions, applyRoleInteractionAdjustment } from '../../packages/domain/src/role-interactions.ts';
import { previewTacticalAlternatives } from '../../packages/domain/src/tactical-advisor.ts';

export function nativeTacticalOracle(scenario,solution) {
  const shape=diagnoseTacticalScenario(scenario,solution);
  const roles=analyzeRoleInteractions(scenario,solution);
  const advisor=previewTacticalAlternatives(scenario,solution);
  const finding=warning=>{
    if(warning.key.startsWith('shape:'))return {kind:'shape',id:warning.key.slice(6)};
    const [,id,slots]=warning.key.split(':');
    return {kind:'role',finding:{id,slotIds:slots.split(',')}};
  };
  return {
    complete:shape.lineupEvidence==='complete-xi',
    shape:shape.diagnostics.map(d=>d.id),
    roles:roles.findings.map(({id,slotIds})=>({id,slotIds})),
    alternatives:advisor?.alternatives.map(a=>({
      finding:finding(a.warning),
      adjusted:a.adjustment.kind==='shape'?applyTacticalDiagnosticAdjustment(scenario,a.adjustment.id):applyRoleInteractionAdjustment(scenario,solution,a.adjustment.finding),
      cautionCount:a.cautionCount,resolved:a.resolved.map(w=>w.key),introduced:a.introduced.map(finding),targetResolved:a.targetResolved
    }))??[]
  };
}
