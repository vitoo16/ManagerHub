import { describe, expect, it } from 'vitest';
import { evaluateDevelopmentScenario, planDevelopmentPriorities, type DevelopmentScenario } from '@managerhub/domain';
import { parseDevelopment, parseDevelopmentSource } from './native-development-contract';

const scenario: DevelopmentScenario = { target: {roleId:'central-midfielder', position:'MC', duty:'support'}, benchmark:16, overrides:{}, locked:[] };
const pair={A:scenario,B:scenario};
const sourcePayload={id:'17',uid:42,mode:'realism',sourceId:'a'.repeat(64),build:'13.3.3f359652',
  attributes:{passing:10,decisions:10},positions:{MC:20},leftFoot:12,rightFoot:18};
const source=parseDevelopmentSource(sourcePayload,'17',42,'realism');
const expected=evaluateDevelopmentScenario(source,'FM2013',source.build,scenario,'realism')!;
const projection={model:expected.model,before:{score:expected.before.score,coverage:expected.before.coverage},after:{score:expected.after.score,coverage:expected.after.coverage},
  rows:expected.rows.map(({rcaWeight: _rcaWeight,...row})=>row),rejected:expected.rejected,familiarity:expected.familiarity,feasibility:expected.feasibility,changes:expected.changes};
const allocation=planDevelopmentPriorities(source,'FM2013',source.build,scenario,5);
const response={id:'17',uid:42,mode:'realism',results:[projection,projection],allocation};
const request={scenario,points:5};

describe('native development IPC',()=>{
  it('accepts exact public results and allocation',()=>{
    expect(parseDevelopment(response,source,pair,request).allocation).toEqual(allocation);
  });
  it('rejects mode, revision and private field injection',()=>{
    expect(()=>parseDevelopmentSource({...sourcePayload,ability:null},'17',42,'realism')).toThrow();
    expect(()=>parseDevelopmentSource(sourcePayload,'18',42,'realism')).toThrow();
    expect(()=>parseDevelopment({...response,id:'18'},source,pair,request)).toThrow();
    expect(()=>parseDevelopment({...response,results:[{...projection,editor:{}},projection]},source,pair,request)).toThrow();
    expect(()=>parseDevelopment({...response,results:[{...projection,rows:projection.rows.map(row=>({...row,rcaWeight:1}))},projection]},source,pair,request)).toThrow();
  });
  it('rejects mutated priorities and allocation that is not exactly the reviewed scenario',()=>{
    expect(()=>parseDevelopment({...response,results:[{...projection,rows:projection.rows.map((row,i)=>i===0?{...row,priority:999}:row)},projection]},source,pair,request)).toThrow();
    expect(()=>parseDevelopment({...response,allocation:{...allocation,used:6}},source,pair,request)).toThrow();
    expect(()=>parseDevelopment({...response,allocation:{...allocation,scenario:{...scenario,overrides:{passing:20}}}},source,pair,request)).toThrow();
    expect(()=>parseDevelopment(response,source,pair,null)).toThrow();
  });
});
