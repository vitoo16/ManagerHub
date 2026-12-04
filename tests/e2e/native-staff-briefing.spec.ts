import { installNativeExportMock, nativeExport, type NativeExportWindow } from './helpers/native-export';
import {expect,test} from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import {buildSyntheticFm2013Save} from '../../packages/domain/src/fm2013-offline/synthetic';
import {parseFm2013Container,extractFm2013Member} from '../../packages/domain/src/fm2013-offline/afe-container';
import {parseFm2013GameDb} from '../../packages/domain/src/fm2013-offline/game-db-parser';
import {buildClubContractRunway,buildYouthPipeline} from '../../packages/domain/src/club-planning';
import {reviewTacticalCautions} from '../../packages/domain/src/tactical-advisor';
import {optimizeSquad,declaredPositions} from '../../packages/domain/src/squad-optimizer';
import {compareSquadScenarios,type SquadPlanConfig} from '../../packages/domain/src/squad-scenarios';
import {composeStaffBriefing,createStaffBriefingCsv} from '../../packages/domain/src/staff-briefing';
import type {StaffBriefingRequest} from '../../apps/web/src/features/native-desktop/native-staff-briefing-contract';

test('native staff briefing is scoped to the active plan, exports compact evidence and rejects stale or malformed results',async({page},testInfo)=>{
  test.setTimeout(90000);
  const positions=[{GK:20},{DL:20},{DC:20},{DC:20},{DR:20},{DM:20},{MC:20},{MC:20},{AML:20},{ST:20},{AMR:20}];
  const bytes=await buildSyntheticFm2013Save({compressed:true,family:'afe',players:Array.from({length:33},(_,i)=>({
    uid:40000+i,firstName:'Player',lastName:String(i),birthDoy:1,birthYear:i>=11&&i<22?1995:1990,
    nationRow:0,clubRow:i<22?0:1,ca:130,pa:150,rep:5000,wageGbp:i===0?-1:10000,
    marketValueGbp:100000,heightCm:180,weightKg:75,squadNumber:1+i%22,positions:positions[i%11]!,baseAttr:i<11?18:14
  }))});
  const db=parseFm2013GameDb((await extractFm2013Member(bytes,await parseFm2013Container(bytes),'game_db.dat'))!);
  const sourceId='d'.repeat(64),club=db.clubs[0]!;
  const members=db.players.filter(p=>p.clubUid===club.uid).map(p=>({id:sourceId.slice(0,12)+':'+p.uid,name:p.displayName,
    position:p.positionSummary,attributes:p.attributes,age:p.calendarAge,clubUid:p.clubUid,nativeId:p.uid}));
  const requests:StaffBriefingRequest[]=[];
  let slowCompleted=false,failB=true;
  function facts(request:StaffBriefingRequest) {
    const solution=optimizeSquad(members,request.plan.formation,request.plan);
    const youth=buildYouthPipeline(members,request.plan.formation,21)!;
    const {knownWage,missingWage,missingExpiry,expiringWithinYear,expired}=buildClubContractRunway(db.players,club.uid,db.headerGameDate);
    return {clubName:club.fullName,cautions:reviewTacticalCautions(request.scenario,solution)?.length??null,
      noScoredCandidate:solution.diagnostics.filter(row=>row.scoredCandidates===0).length,
      oneScoredCandidate:solution.diagnostics.filter(row=>row.scoredCandidates===1).length,
      prospects:youth.rows.length,prospectsWithFit:youth.rows.filter(row=>row.best!==null).length,unknownAge:youth.unknownAge,
      contracts:{knownWage,missingWage,missingExpiry,expiringWithinYear,expired}};
  }
  await page.exposeFunction('__mhBriefingOracle',async(command:string,args:{plans?:SquadPlanConfig[];request?:StaffBriefingRequest},context:{id:string;mode:string;clubUid:number})=>{
    if(command==='query_native_squad'){
      const solutions=args.plans!.map(plan=>optimizeSquad(members,plan.formation,plan));
      return {...context,total:members.length,unknownPositions:members.filter(p=>declaredPositions(p.position).size===0).length,
        solutions,comparison:compareSquadScenarios(solutions[0]!,solutions[1]!)};
    }
    const request=args.request!;
    expect(request.kind).toBe('briefing');
    requests.push(request);
    if(request.active==='A'&&!slowCompleted){await new Promise(resolve=>setTimeout(resolve,1200));slowCompleted=true;}
    const data=facts(request);
    if(request.active==='B'&&failB){failB=false;return {...context,request,data:{...data,private:200}};}
    return {...context,request,data};
  });
  await installNativeExportMock(page);
  await page.addInitScript(({sourceId,club,counts,headerGameDate})=>{
    const selected={id:'1',sessionId:'1',context:{mode:'realism',managedClub:club},draftPending:false,draft:null,
      source:{path:'C:/career.fm',fileName:'career.fm',size:100,sha256:sourceId,compressed:true,memberCount:3,
        summary:{databaseLabel:'Synthetic',gameVersion:'13.3.3f359652',gameDate:headerGameDate},managedHumans:[],
        languageDb:null,writeCapability:false,database:{gameDbVersion:0x774,headerGameDate,checksumVerified:false,counts}}};
    Object.defineProperty(window,'isTauri',{value:true});
    Object.defineProperty(window,'__TAURI_EVENT_PLUGIN_INTERNALS__',{value:{unregisterListener:()=>undefined}});
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{
      transformCallback:()=>1,invoke:async(command:string,args:Record<string,unknown>={},options?:unknown)=>{
        if(command.endsWith('_native_export'))return (window as unknown as NativeExportWindow).__mhNativeExport(command,args,options);
        if (command === 'read_native_preferences') return {schema:'managerhub.preferences.v1',theme:'dark',glass:'on',locale:'en'};
        if (command === 'write_native_preferences') return args.value;
        if (command === 'read_native_player_library') return {token:'0'.repeat(64),items:[],pending:[]};
        if (command === 'read_native_inspections') return {token:'0'.repeat(64),records:[]};
        if (command === 'native_recovery_status' || command === 'refresh_native_recovery') return {state:'not_initialized'};
        if (command === 'selected_save')return selected;
        if(command==='plugin:event|listen')return 1;
        if(command==='plugin:event|unlisten'||command==='cancel_selection')return;
        if(['query_native_squad','query_native_matchday'].includes(command)){
          if(args.id!==selected.id)throw 'stale_selection';
          return (window as unknown as {__mhBriefingOracle:(command:string,args:object,context:object)=>Promise<unknown>})
            .__mhBriefingOracle(command,args,{id:selected.id,mode:selected.context.mode,clubUid:club.uid});
        }
        throw new Error('Unexpected native command '+command);
      }
    }});
  },{sourceId,club:{uid:club.uid,name:club.shortName||club.fullName,playerCount:club.playerCount},counts:db.counts,headerGameDate:db.headerGameDate});
  await page.goto('/#/squad');
  const workspace=page.locator('.native-squad-workspace'),panel=workspace.locator('.staff-briefing-panel');
  const exportReport=panel.getByRole('button',{name:'Export staff briefing as CSV'});
  await workspace.getByRole('tab',{name:'Staff briefing',exact:true}).click();
  await expect.poll(()=>requests.some(r=>r.active==='A')).toBeTruthy();
  await workspace.getByRole('button',{name:'Plan B',exact:true}).click();
  await expect(panel.getByRole('alert')).toBeVisible();
  await expect(exportReport).toHaveCount(0);
  await panel.getByRole('button',{name:'Retry'}).click();
  await expect(exportReport).toBeEnabled();
  await expect.poll(()=>slowCompleted).toBeTruthy();
  await expect(panel).toContainText('Plan B');
  await expect(panel.getByRole('region')).toHaveCount(4);
  const request=requests.filter(r=>r.active==='B').at(-1)!;
  const expected=facts(request);
  await expect(panel.getByRole('region',{name:'Head Scout'}).locator('dd')).toHaveText([String(expected.noScoredCandidate),String(expected.oneScoredCandidate)]);
  await expect(panel.getByRole('region',{name:'Development Coach'}).locator('dd')).toHaveText([String(expected.prospects),String(expected.prospectsWithFit),String(expected.unknownAge)]);
  await expect(panel.getByRole('region',{name:'Sporting Director'}).locator('dd')).toHaveCount(5);
  const artifact=await nativeExport(page,()=>exportReport.click());
  expect(artifact.filename).toBe('ManagerHub-career-staff-briefing.csv');
  expect(artifact.text).toBe(createStaffBriefingCsv(composeStaffBriefing({
    source:'decoded_save',fileName:'career.fm',edition:'FM2013',build:'13.3.3f359652',verification:'provisional',
    gameDate:db.headerGameDate,clubName:club.fullName,plan:'B',formation:request.plan.formation
  },expected)));
  await panel.screenshot({path:testInfo.outputPath('staff-briefing-dark-en.png')});
  const axe=await new AxeBuilder({page}).include('.staff-briefing-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(axe.violations.map(v=>v.id)).toEqual([]);
  await panel.getByRole('button',{name:'Review supporting analysis · Head Scout'}).click();
  await expect(workspace.getByRole('tab',{name:'Position coverage and blockers'})).toHaveAttribute('aria-selected','true');
  await workspace.getByRole('tab',{name:'Staff briefing',exact:true}).click();
  await workspace.getByRole('combobox',{name:'Formation'}).selectOption('4-2-3-1');
  await expect(panel.getByRole('region',{name:'Assistant Manager'}).locator('dd')).toHaveText(['—','—']);
  await expect(exportReport).toBeEnabled();
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'VI Switch language to Vietnamese',exact:true}).click();
  await expect(panel.getByRole('region',{name:'Trợ lý HLV'})).toBeVisible();
  await expect(panel.getByRole('button',{name:'Xuất báo cáo ban huấn luyện CSV'})).toBeEnabled();
  await panel.screenshot({path:testInfo.outputPath('staff-briefing-light-vi.png')});
  const viAxe=await new AxeBuilder({page}).include('.staff-briefing-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(viAxe.violations.map(v=>v.id)).toEqual([]);
});
