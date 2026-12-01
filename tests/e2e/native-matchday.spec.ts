import {expect,test} from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import {buildSyntheticFm2013Save} from '../../packages/domain/src/fm2013-offline/synthetic';
import {parseFm2013Container,extractFm2013Member} from '../../packages/domain/src/fm2013-offline/afe-container';
import {parseFm2013GameDb} from '../../packages/domain/src/fm2013-offline/game-db-parser';
import {buildMatchdayContingency,buildLeadershipCandidates,searchOpponentClubs} from '../../packages/domain/src/matchday';
import {optimizeSquad,declaredPositions} from '../../packages/domain/src/squad-optimizer';
import {compareSquadScenarios,type SquadPlanConfig} from '../../packages/domain/src/squad-scenarios';
import type {MatchdayRequest} from '../../apps/web/src/features/native-desktop/native-matchday-contract';

test('native Matchday retains temporary Plan C, rejects delayed replies and keeps opponent dossier in the shared save',async({page},testInfo)=>{
  test.setTimeout(90000);
  const positions=[{GK:20},{DL:20},{DC:20},{DC:20},{DR:20},{DM:20},{MC:20,AMC:20},{MC:20},{AML:20},{ST:20},{AMR:20}];
  const bytes=await buildSyntheticFm2013Save({compressed:true,family:'afe',players:Array.from({length:33},(_,i)=>({
    uid:40000+i,firstName:'Player',lastName:String(i).padStart(2,'0'),birthDoy:100,birthYear:1990,nationRow:0,clubRow:i<22?0:1,
    ca:130,pa:150,rep:5000,wageGbp:10000,marketValueGbp:100000,heightCm:180,weightKg:75,squadNumber:1+i%22,
    positions:positions[i%11]!,baseAttr:i<11?18:i<22?12:15
  }))});
  const db=parseFm2013GameDb((await extractFm2013Member(bytes,await parseFm2013Container(bytes),'game_db.dat'))!);
  const sourceId='c'.repeat(64),club=db.clubs[0]!,other=db.clubs[1]!;
  const roster=db.players.map(p=>({id:sourceId.slice(0,12)+':'+p.uid,name:p.displayName,position:p.positionSummary,
    attributes:p.attributes,age:p.calendarAge,clubUid:p.clubUid}));
  const members=roster.filter(p=>p.clubUid===club.uid),requests:MatchdayRequest[]=[];
  const initialPlan={formation:'4-3-3' as const,lockedSlots:{},excludedPlayerIds:[]};
  const base=optimizeSquad(members,initialPlan.formation,initialPlan);
  let slowCompleted=false;
  await page.exposeFunction('__mhMatchdayOracle',async(command:string,args:{plans?:SquadPlanConfig[];request?:MatchdayRequest},context:{id:string;mode:string;clubUid:number})=>{
    if(command==='query_native_squad'){
      const solutions=args.plans!.map(plan=>optimizeSquad(members,plan.formation,plan));
      return {...context,total:members.length,unknownPositions:members.filter(p=>declaredPositions(p.position).size===0).length,
        solutions,comparison:compareSquadScenarios(solutions[0]!,solutions[1]!)};
    }
    const request=args.request!;
    requests.push(request);
    let data;
    if(request.kind==='contingency'){
      if(request.absentIds.length===1){await new Promise(resolve=>setTimeout(resolve,700));slowCompleted=true;}
      data=buildMatchdayContingency(members,request.plan,optimizeSquad(members,request.plan.formation,request.plan),request.absentIds,request.strategy);
      if(data)data.releasedPins.sort();
    }else if(request.kind==='leadership'){
      data=buildLeadershipCandidates(members,optimizeSquad(members,request.plan.formation,request.plan));
    }else if(request.kind==='opponent_search'){
      data=searchOpponentClubs(db.clubs,club.uid,request.query);
    }else{
      const {uid,fullName,shortName,playerCount}=db.clubs.find(c=>c.uid===request.uid)!;
      data={club:{uid,fullName,shortName,playerCount},solution:optimizeSquad(roster.filter(p=>p.clubUid===uid),request.formation)};
    }
    return {...context,request,data};
  });
  await page.addInitScript(({sourceId,club,counts,headerGameDate})=>{
    const selected={id:'1',sessionId:'1',context:{mode:'realism',managedClub:club},draftPending:false,draft:null,
      source:{path:'C:/career.fm',fileName:'career.fm',size:100,sha256:sourceId,compressed:true,memberCount:3,
        summary:{databaseLabel:'Synthetic',gameVersion:'13.3.3f359652',gameDate:headerGameDate},managedHumans:[],
        languageDb:null,writeCapability:false,database:{gameDbVersion:0x774,headerGameDate,checksumVerified:false,counts}}};
    Object.defineProperty(window,'isTauri',{value:true});
    Object.defineProperty(window,'__TAURI_EVENT_PLUGIN_INTERNALS__',{value:{unregisterListener:()=>undefined}});
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{
      transformCallback:()=>1,invoke:async(command:string,args:Record<string,unknown>={})=>{
        if(command==='selected_save')return selected;
        if(command==='plugin:event|listen')return 1;
        if(command==='plugin:event|unlisten'||command==='cancel_selection')return;
        if(['query_native_squad','query_native_matchday'].includes(command)){
          if(args.id!==selected.id)throw 'stale_selection';
          return (window as unknown as {__mhMatchdayOracle:(command:string,args:object,context:object)=>Promise<unknown>})
            .__mhMatchdayOracle(command,args,{id:selected.id,mode:selected.context.mode,clubUid:club.uid});
        }
        throw new Error('Unexpected native command '+command);
      }
    }});
    localStorage.setItem('mh-theme','dark');
    localStorage.setItem('mh-language','en');
  },{sourceId,club:{uid:club.uid,name:club.fullName,playerCount:club.playerCount},counts:db.counts,headerGameDate:db.headerGameDate});
  await page.goto('/#/squad');
  const workspace=page.locator('.native-squad-workspace');
  await workspace.getByRole('tab',{name:'Matchday Manager',exact:true}).click();
  const panel=workspace.locator('.matchday-panel');
  const sections=panel.getByRole('tablist');
  const table=panel.getByRole('table',{name:'Matchday selection'});
  const absent=table.getByRole('checkbox');
  await expect(absent).toHaveCount(11);
  await absent.nth(0).check();
  await expect.poll(()=>requests.some(r=>r.kind==='contingency'&&r.absentIds.length===1)).toBeTruthy();
  await absent.nth(1).check();
  const result=buildMatchdayContingency(members,initialPlan,base,base.lineup.slice(0,2).map(r=>r.playerId),'preserve-slots')!;
  expect(result.solution.complete).toBeTruthy();
  for(const row of result.incoming)await expect(table.getByRole('row').filter({hasText:base.lineup.find(x=>x.slot.id===row.slot.id)!.name})).toContainText(row.name);
  await expect.poll(()=>slowCompleted).toBeTruthy();
  await expect(table.getByRole('row').nth(2)).toContainText(result.solution.lineup[1]!.name);
  await absent.nth(2).check();
  await expect(absent.nth(3)).toBeDisabled();
  await panel.getByLabel('Contingency strategy').selectOption('reorganize');
  await expect.poll(()=>requests.some(r=>r.kind==='contingency'&&r.absentIds.length===3&&r.strategy==='reorganize')).toBeTruthy();
  await expect(panel.getByRole('status').filter({hasText:'Starting eleven ready'})).toBeVisible();
  await panel.screenshot({path:testInfo.outputPath('native-plan-c-dark-en.png')});
  const axe=await new AxeBuilder({page}).include('.matchday-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(axe.violations.map(v=>v.id)).toEqual([]);
  await sections.getByRole('tab',{name:'Leadership planning'}).click();
  await expect(panel.getByRole('table',{name:'Leadership candidates'}).getByRole('row')).toHaveCount(12);
  const captain=panel.getByRole('combobox',{name:'Proposed captain',exact:true}),vice=panel.getByRole('combobox',{name:'Proposed vice captain',exact:true});
  const initialVice=await vice.inputValue();
  await captain.selectOption(initialVice);
  expect(await captain.inputValue()).not.toEqual(await vice.inputValue());
  await panel.screenshot({path:testInfo.outputPath('native-leadership-dark-en.png')});
  await sections.getByRole('tab',{name:'Opposition dossier'}).click();
  await panel.getByLabel('Find opponent club').fill(other.shortName);
  await panel.getByRole('combobox',{name:'Opponent club',exact:true}).selectOption(String(other.uid));
  await expect(panel.getByText('Position coverage and blockers',{exact:true})).toBeVisible();
  await expect(panel.locator('.squad-coverage-row')).toHaveCount(11);
  await panel.screenshot({path:testInfo.outputPath('native-opposition-dark-en.png')});
  await sections.getByRole('tab',{name:'Plan C'}).click();
  await expect(absent.nth(0)).toBeChecked();
  await expect(absent.nth(1)).toBeChecked();
  await workspace.getByRole('tab',{name:'Starting eleven',exact:true}).click();
  await workspace.getByRole('tab',{name:'Matchday Manager',exact:true}).click();
  await expect(absent.nth(2)).toBeChecked();
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'VI Switch language to Vietnamese',exact:true}).click();
  await expect(panel.getByRole('table',{name:'Lựa chọn trước trận'})).toBeVisible();
  await panel.screenshot({path:testInfo.outputPath('native-plan-c-light-vi.png')});
  await sections.getByRole('tab',{name:'Lập kế hoạch thủ lĩnh'}).click();
  await expect(panel.getByRole('table',{name:'Ứng viên thủ lĩnh'})).toBeVisible();
  const viAxe=await new AxeBuilder({page}).include('.matchday-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(viAxe.violations.map(v=>v.id)).toEqual([]);
  await panel.screenshot({path:testInfo.outputPath('native-leadership-light-vi.png')});
  expect(requests.some(r=>r.kind==='opponent'&&r.uid===other.uid)).toBeTruthy();
});
