import { FORMATIONS, type SquadSolution } from '@managerhub/domain/squad-optimizer';
import { canonicalScenario, type TacticalScenario } from '@managerhub/domain/tactical-scenarios';
import { TACTICAL_DIAGNOSTIC_VERSION, tacticalDiagnostic, tacticalShapeKey, type TacticalDiagnosticId, type TacticalDiagnosticReport } from '@managerhub/domain/tactical-diagnostics';
import { ROLE_INTERACTION_VERSION, isRoleAdjustmentId, roleInteraction, tacticalRoleKey, type RoleInteractionFinding, type RoleInteractionId, type RoleInteractionReport } from '@managerhub/domain/role-interactions';
import type { previewTacticalAlternatives } from '@managerhub/domain';
import { exactKeys, integer, record, type NativeSourceSelection } from './native-contract';

const SHAPES = ['incomplete-xi','high-line-low-press','advanced-fullbacks-without-cover','open-central-channel'] as const;
const ROLES = ['incomplete-role-evidence','flank-advance-exposure','central-cover-partnership','uncovered-central-pivot','central-midfield-congestion'] as const;
type Advisor = NonNullable<ReturnType<typeof previewTacticalAlternatives>>;
type Alternative = Advisor['alternatives'][number];
export interface TacticalAnalysis {
  readonly shape: TacticalDiagnosticReport;
  readonly roles: RoleInteractionReport;
  readonly advisor: Advisor | null;
  readonly adjustments?: ReadonlyMap<string,TacticalScenario>;
}
const fail = (): never => { throw new Error('Malformed native tactical report'); };

export function parseNativeTactical(value: unknown, selected: NativeSourceSelection, scenario: TacticalScenario, solution: SquadSolution): TacticalAnalysis {
  if (!record(value) || !exactKeys(value,['id','clubUid','mode','report']) ||
    value.id !== selected.id || value.mode !== selected.context.mode ||
    value.clubUid !== (selected.context.managedClub?.uid ?? null) || !record(value.report)) return fail();
  const report = value.report;
  const complete = solution.complete && solution.formation === scenario.formation;
  if (!exactKeys(report,['complete','shape','roles','alternatives']) || report.complete !== complete ||
    !Array.isArray(report.shape) || report.shape.length > 4 || !Array.isArray(report.roles) || report.roles.length > 16 ||
    !Array.isArray(report.alternatives) || report.alternatives.length > 16) return fail();
  const slots = FORMATIONS[scenario.formation];
  const names = new Map(solution.lineup.map(item => [item.slot.id,item.name]));
  const parseShape = (id: unknown) => {
    if (!SHAPES.includes(id as TacticalDiagnosticId) || (id === 'incomplete-xi') === complete) return fail();
    return tacticalDiagnostic(id as TacticalDiagnosticId);
  };
  const parseRole = (input: unknown) => {
    if (!record(input) || !exactKeys(input,['id','slotIds']) || !ROLES.includes(input.id as RoleInteractionId) ||
      (input.id === 'incomplete-role-evidence') === complete || !Array.isArray(input.slotIds) ||
      input.slotIds.length > 3 || new Set(input.slotIds).size !== input.slotIds.length ||
      !input.slotIds.every(id => typeof id === 'string' && slots.some(slot => slot.id === id) && names.has(id))) return fail();
    const id = input.id as RoleInteractionId;
    const ids = input.slotIds as string[];
    const expected = id === 'incomplete-role-evidence' ? 0 : id === 'central-cover-partnership' ? 1 :
      id === 'uncovered-central-pivot' ? slots.filter(s=>s.position==='CM'||s.position==='DM').length : 2;
    if (ids.length !== expected) return fail();
    return roleInteraction(id,ids,ids.map(id=>names.get(id)!));
  };
  const diagnostics = report.shape.map(parseShape);
  const findings = report.roles.map(parseRole);
  if (new Set(diagnostics.map(d=>d.id)).size !== diagnostics.length || new Set(findings.map(tacticalRoleKey)).size !== findings.length ||
      (!complete && (diagnostics.length !== 1 || findings.length !== 1 || report.alternatives.length !== 0))) return fail();
  const status = complete ? 'complete-xi' : 'incomplete-xi';
  const shape: TacticalDiagnosticReport = {model:TACTICAL_DIAGNOSTIC_VERSION,source:'manager-authored-scenario',lineupEvidence:status,diagnostics};
  const roles: RoleInteractionReport = {model:ROLE_INTERACTION_VERSION,source:'native-save-and-manager-scenario',status,findings};
  const shapeItem = (id: unknown) => {
    const item = parseShape(id);
    if (item.id === 'incomplete-xi') return fail();
    return {warning:{key:tacticalShapeKey(item.id),title:item.title,players:[]},adjustment:{kind:'shape' as const,id:item.id},explanation:item.adjustment};
  };
  const roleItem = (finding: RoleInteractionFinding) => {
    if (!isRoleAdjustmentId(finding.id)) return fail();
    return {warning:{key:tacticalRoleKey(finding),title:finding.title,players:finding.playerNames},adjustment:{kind:'role' as const,finding},explanation:finding.suggestion};
  };
  const parseFinding = (input: unknown) => {
    if (!record(input)) return fail();
    if (input.kind==='shape' && exactKeys(input,['kind','id'])) return shapeItem(input.id);
    if (input.kind==='role' && exactKeys(input,['kind','finding'])) return roleItem(parseRole(input.finding));
    return fail();
  };
  if (!complete) return {shape,roles,advisor:null,adjustments:new Map()};
  const baseline = [...diagnostics.map(item=>shapeItem(item.id)),...findings.filter(f=>isRoleAdjustmentId(f.id)).map(roleItem)];
  const byKey = new Map(baseline.map(item=>[item.warning.key,item]));
  if (report.alternatives.length !== baseline.length) return fail();
  const adjustments = new Map<string,TacticalScenario>();
  const alternatives: Alternative[] = report.alternatives.map((entry:unknown) => {
    if (!record(entry) || !exactKeys(entry,['finding','adjusted','cautionCount','resolved','introduced','targetResolved']) ||
      !integer(entry.cautionCount,0,16) || !Array.isArray(entry.resolved) || entry.resolved.length>baseline.length ||
      !Array.isArray(entry.introduced) || entry.introduced.length>16 || typeof entry.targetResolved!=='boolean') return fail();
    const item = parseFinding(entry.finding);
    const key = item.warning.key;
    if (!byKey.has(key) || adjustments.has(key)) return fail();
    const resolved = entry.resolved.map((key:unknown) => typeof key==='string' ? byKey.get(key)?.warning ?? fail() : fail());
    const introduced = entry.introduced.map(f=>parseFinding(f).warning);
    if (new Set(resolved.map(f=>f.key)).size!==resolved.length ||
      new Set(introduced.map(f=>f.key)).size!==introduced.length || introduced.some(f=>byKey.has(f.key)) ||
      entry.cautionCount!==baseline.length-resolved.length+introduced.length ||
      entry.targetResolved!==resolved.some(f=>f.key===key)) return fail();
    adjustments.set(key,canonicalScenario(entry.adjusted,scenario.formation));
    return {...item,cautionCount:entry.cautionCount,resolved,introduced,targetResolved:entry.targetResolved};
  });
  return {shape,roles,advisor:{cautions:baseline.map(item=>item.warning),alternatives},adjustments};
}
