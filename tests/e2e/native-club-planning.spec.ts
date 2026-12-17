import { createWorkbenchOracle, saveWorkbench, restoreWorkbench } from './helpers/native-workbench';
import { expect, test } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { buildSyntheticFm2013Save } from '../../packages/domain/src/fm2013-offline/synthetic';
import { parseFm2013Container, extractFm2013Member } from '../../packages/domain/src/fm2013-offline/afe-container';
import { parseFm2013GameDb } from '../../packages/domain/src/fm2013-offline/game-db-parser';
import { buildClubContractRunway, buildYouthPipeline, evaluateTransferAssumptions, compareTransferLineup } from '../../packages/domain/src/club-planning';
import { buildClubContinuity } from '../../packages/domain/src/club-continuity';
import { analyzeRoles } from '../../packages/domain/src/player-analysis';
import { optimizeSquad, declaredPositions } from '../../packages/domain/src/squad-optimizer';
import { compareSquadScenarios } from '../../packages/domain/src/squad-scenarios';
import type { SquadPlanConfig } from '../../packages/domain/src/squad-plan-state';
import type { ClubPlanningRequest } from '../../apps/web/src/features/native-desktop/native-club-planning-contract';

test('native club planning shares read-only session, rejects stale transfer results and localizes reports', async ({ page }, testInfo) => {
  test.setTimeout(90_000);
  const bytes=await buildSyntheticFm2013Save({compressed:true,family:'afe'});
  const db=parseFm2013GameDb((await extractFm2013Member(bytes,await parseFm2013Container(bytes),'game_db.dat'))!);
  const sourceId='b'.repeat(64);
  const club=db.clubs.find(c=>c.uid===9001)!;
  const players=db.players;
  const roster=players.map(p=>({id:sourceId.slice(0,12)+':'+p.uid,name:p.displayName,position:p.positionSummary,attributes:p.attributes,
    nativeId:p.uid,age:p.calendarAge,birthDate:p.birthDate,contractExpiresAt:p.contract?.expiresAt??null,
    weeklyWageGbp:p.contract?.weeklyWageGbp??null,isLoanedIn:p.isLoanedIn}));
  const requests:ClubPlanningRequest[]=[];
  let slowCompleted=false;
  const profileQueries:number[]=[];
  const peopleQueries:string[]=[];
  const workbench=createWorkbenchOracle(sourceId);
  await page.exposeFunction('__mhPlanningOracle', async (command:string,args:{plans?:SquadPlanConfig[];request?:ClubPlanningRequest;uid?:number;kind?:string;target?:unknown;offset?:number;query?:{search:string;clubUid:number|null}},context:{id:string;mode:string;clubUid:number})=>{
    const members=roster.filter(p=>players.find(row=>p.id.endsWith(':'+row.uid))!.clubUid===context.clubUid);
    if(command==='read_native_workbench'||command==='change_native_workbench')return workbench(command,args,context,members);
    if(command==='query_native_squad'){
      const solutions=args.plans!.map(plan=>optimizeSquad(members,plan.formation,plan));
      return {...context,total:members.length,unknownPositions:members.filter(p=>declaredPositions(p.position).size===0).length,
        solutions,comparison:compareSquadScenarios(solutions[0]!,solutions[1]!)};
    }
    const identity=(p:typeof players[number])=>({uid:p.uid,rowId:p.rowId,name:p.displayName,clubUid:p.clubUid});
    if(command==='query_native_people'){
      const query=args.query!;
      peopleQueries.push(query.search);
      const found=players.filter(p=>String(p.uid)===query.search&&(query.clubUid===null||query.clubUid===p.clubUid));
      return {id:context.id,kind:'player',query,offset:args.offset,total:found.length,records:found.map(p=>({
        identity:identity(p),personKind:'player',calendarAge:p.calendarAge,primaryNationUid:p.primaryNationUid,
        primaryNationName:p.primaryNationName,clubName:p.clubShortName??p.clubName,
        weeklyWageGbp:p.contract?.weeklyWageGbp??null,contractExpiresAt:p.contract?.expiresAt??null,
        positionSummary:p.positionSummary,marketValueGbp:p.marketValueGbp,isLoanedIn:p.isLoanedIn,
        parentClubUid:p.parentClubUid,parentClubName:p.parentClubName,squadNumber:p.squadNumber
      }))};
    }
    if(command==='query_native_detail'){
      const p=players.find(p=>p.uid===args.uid)!;
      profileQueries.push(p.uid);
      const keys=['personTag','firstName','lastName','commonName','clubName','birthDate','calendarAge','primaryNationUid','primaryNationName',
        'fullName','clubShortName','parentClubName','birthCityUid','teamUid','teamType','positionSummary','positions','attributes',
        'leftFoot','rightFoot','heightCm','weightKg','morale','marketValueGbp','intCaps','intGoals','isLoanedIn','parentClubUid','contract'] as const;
      return {id:context.id,mode:context.mode,kind:'player',record:{identity:identity(p),...Object.fromEntries(keys.map(k=>[k,p[k]])),birthCityName:p.birthCityName??null}};
    }
    if(command==='query_native_role_fits'){
      return {id:context.id,uid:args.uid,target:args.target,roles:analyzeRoles(roster.find(p=>p.nativeId===args.uid)!)};
    }
    const request=args.request!;
    requests.push(request);
    if(request.kind==='runway'){
      const report=buildClubContractRunway(players,club.uid,db.headerGameDate);
      const finance=Object.fromEntries(['financeType','balanceGbp','transferBudgetGbp','transferBudgetSeasonGbp','weeklyWageBillGbp','weeklyWageBudgetGbp'].map(k=>[k,club[k as keyof typeof club]]));
      return {...context,request,data:{...report,finance,total:report.rows.length,rows:report.rows.slice(request.offset,request.offset+15),
        flatWageCost:club.weeklyWageBillGbp===null?null:club.weeklyWageBillGbp*request.weeks}};
    }
    if(request.kind==='search'){
      const data=players.filter(p=>request.decision==='buy'?p.clubUid!==club.uid&&!p.isLoanedIn:p.clubUid===club.uid&&(request.decision==='keep'||!p.isLoanedIn))
        .filter(p=>p.displayName.toLowerCase().includes(request.query)||String(p.uid)===request.query).slice(0,24)
        .map(p=>({uid:p.uid,displayName:p.displayName,clubUid:p.clubUid,clubName:p.clubName,wage:p.contract?.weeklyWageGbp??null,isLoanedIn:p.isLoanedIn}));
      return {...context,request,data};
    }
    if(request.kind==='youth'){
      const youth=buildYouthPipeline(members,request.formation,request.maxAge);
      return {...context,request,data:{...youth,total:youth.rows.length,rows:youth.rows.slice(request.offset,request.offset+10)}};
    }
    if(request.kind==='continuity'){
      const data=buildClubContinuity(members,request.plan,optimizeSquad(members,request.plan.formation,request.plan),
        db.headerGameDate,request.criteria);
      if(data)data.releasedPins.sort();
      return {...context,request,data};
    }
    if(request.assumptions.feeGbp===1000000){
      await new Promise(resolve=>setTimeout(resolve,500));
      slowCompleted=true;
    }
    const player=players.find(p=>p.uid===request.uid)!;
    const financial=evaluateTransferAssumptions(club,player,request.assumptions);
    const lineup=compareTransferLineup(members,roster.find(p=>p.id.endsWith(':'+request.uid))!,request.formation,request.assumptions.decision);
    return {...context,request,data:{financial,lineup}};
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
        if (command === 'read_native_preferences') return {schema:'managerhub.preferences.v1',theme:'dark',glass:'on',locale:'en'};
        if (command === 'write_native_preferences') return args.value;
        if (command === 'read_native_player_library') return {token:'0'.repeat(64),items:[],pending:[]};
        if (command === 'read_native_inspections') return {token:'0'.repeat(64),records:[]};
        if (command === 'native_recovery_status' || command === 'refresh_native_recovery') return {state:'not_initialized'};
        if (command === 'selected_save')return selected;
        if(command==='plugin:event|listen')return 1;
        if(command==='plugin:event|unlisten'||command==='cancel_selection')return;
        if(['read_native_workbench','change_native_workbench','query_native_squad','query_native_club_planning','query_native_people','query_native_detail','query_native_role_fits'].includes(command)){
          if(args.id!==selected.id)throw 'stale_selection';
          return await (window as unknown as {__mhPlanningOracle:(command:string,args:object,context:object)=>Promise<unknown>})
            .__mhPlanningOracle(command,args,{id:selected.id,mode:selected.context.mode,clubUid:club.uid});
        }
        throw new Error('Unexpected native command '+command);
      }
    }});
  }, {sourceId,club:{uid:club.uid,name:club.fullName,playerCount:club.playerCount},counts:db.counts,headerGameDate:db.headerGameDate});
  await page.goto('/#/squad');
  const workspace=page.locator('.native-squad-workspace');
  await workspace.getByRole('tab',{name:'Club planning',exact:true}).click();
  const planning=workspace.getByRole('tablist',{name:/Club planning sections|Các mục lập kế hoạch CLB/});
  const panel=workspace.locator('.squad-section-panel .editor-section').first();
  await expect(panel.getByRole('table',{name:'Contract runway'}).getByRole('row')).toHaveCount(club.playerCount+1);
  await panel.getByLabel('Horizon (weeks)').selectOption('13');
  await expect.poll(()=>requests.some(r=>r.kind==='runway'&&r.weeks===13)).toBeTruthy();
  await expect(panel.getByRole('table',{name:'Contract runway'})).toBeVisible();
  await panel.screenshot({path:testInfo.outputPath('native-contract-runway-dark-en.png')});
  await planning.getByRole('tab',{name:'Transfer what-if'}).click();
  await panel.getByLabel('Find transfer player').fill('Mateo Silva');
  await panel.getByRole('combobox',{name:'Player',exact:true}).selectOption('20001');
  await panel.getByLabel('Upfront cost (£)').fill('1000000');
  await panel.getByLabel('New weekly club wage (£)').fill('20000');
  await panel.getByRole('button',{name:'Evaluate transfer scenario'}).click();
  await expect.poll(()=>requests.some(r=>r.kind==='transfer'&&r.assumptions.feeGbp===1000000)).toBeTruthy();
  await panel.getByLabel('Upfront cost (£)').fill('20000000');
  await panel.getByRole('button',{name:'Evaluate transfer scenario'}).click();
  const result=panel.getByRole('region',{name:'Transfer scenario result'});
  await expect(result).toContainText('Modeled limits exceeded');
  await expect(result).toContainText('12 → 13');
  await expect(result.getByRole('table',{name:'Hypothetical starting eleven'})).toBeVisible();
  // Delayed preceding request cannot replace the current scenario.
  await expect.poll(()=>requests.some(r=>r.kind==='transfer'&&r.assumptions.feeGbp===20000000)).toBeTruthy();
  await expect.poll(()=>slowCompleted).toBeTruthy();
  await expect(result).toContainText('Modeled limits exceeded');
  await panel.screenshot({path:testInfo.outputPath('native-transfer-dark-en.png')});
  const dark=await new AxeBuilder({page}).include('.squad-section-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(dark.violations.map(v=>v.id)).toEqual([]);
  await planning.getByRole('tab',{name:'Youth pipeline'}).click();
  await panel.getByLabel('Maximum age').selectOption('23');
  const youth=panel.getByRole('table',{name:'Youth pipeline'});
  await expect(youth).toBeVisible();
  await expect.poll(()=>requests.some(r=>r.kind==='youth'&&r.maxAge===23)).toBeTruthy();
  await panel.screenshot({path:testInfo.outputPath('native-youth-dark-en.png')});
  const youthAxe=await new AxeBuilder({page}).include('.squad-section-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(youthAxe.violations.map(v=>v.id)).toEqual([]);
  await planning.getByRole('tab',{name:'Succession and club strategy'}).click();
  await panel.getByRole('combobox',{name:'Planning horizon (years)',exact:true}).selectOption('5');
  const summary=panel.getByLabel('Continuity summary');
  await expect(summary).toBeVisible();
  await expect(panel.getByRole('status').filter({hasText:'Starting eleven incomplete'})).toBeVisible();
  await panel.getByRole('combobox',{name:'Planning horizon (years)',exact:true}).selectOption('1');
  await expect(panel.getByRole('table',{name:'Succession map'}).getByRole('row')).toHaveCount(12);
  await expect(summary).toContainText('2013');
  await panel.getByLabel('Weekly wage ceiling per player (£)').fill('0');
  await expect(panel.getByRole('status').filter({hasText:'Starting eleven incomplete'})).toBeVisible();
  await expect.poll(()=>requests.some(r=>r.kind==='continuity'&&r.criteria.maximumWeeklyWageGbp===0)).toBeTruthy();
  await saveWorkbench(panel);
  await panel.getByRole('combobox',{name:'Planning horizon (years)',exact:true}).selectOption('5');
  await restoreWorkbench(panel);
  await expect(panel.getByRole('combobox',{name:'Planning horizon (years)',exact:true})).toHaveValue('1');
  expect(await page.evaluate(()=>Object.keys(localStorage).some(k=>k.startsWith('mh.football-workbench.')))).toBe(false);
  await panel.screenshot({path:testInfo.outputPath('native-succession-dark-en.png')});
  const successionAxe=await new AxeBuilder({page}).include('.squad-section-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(successionAxe.violations.map(v=>v.id)).toEqual([]);
  await planning.getByRole('tab',{name:'Transfer what-if'}).click();
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'VI Switch language to Vietnamese',exact:true}).click();
  await expect(panel.getByRole('table',{name:'Đội hình xuất phát giả định'})).toBeVisible();
  await expect(panel.getByRole('combobox',{name:'Cầu thủ',exact:true})).toBeVisible();
  await panel.screenshot({path:testInfo.outputPath('native-transfer-light-vi.png')});
  const light=await new AxeBuilder({page}).include('.squad-section-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(light.violations.map(v=>v.id)).toEqual([]);
  await planning.getByRole('tab',{name:'Kế nhiệm và chiến lược CLB'}).click();
  await expect(panel.getByRole('table',{name:'Bản đồ kế nhiệm'})).toBeVisible();
  await expect(panel.getByLabel('Trần lương tuần mỗi cầu thủ (£)')).toBeVisible();
  await panel.screenshot({path:testInfo.outputPath('native-succession-light-vi.png')});
  await planning.getByRole('tab',{name:'Lộ trình cầu thủ trẻ'}).click();
  await expect(panel.getByRole('table',{name:'Lộ trình cầu thủ trẻ'})).toBeVisible();
  await panel.screenshot({path:testInfo.outputPath('native-youth-light-vi.png')});
  // The language changes the label; reset to English for exact navigation assertions.
  await page.getByRole('button',{name:/EN .*English/}).click();
  await planning.getByRole('tab',{name:'Youth pipeline'}).click();
  await expect(youth).toBeVisible();
  const prospect=buildYouthPipeline(roster.filter(p=>players.find(x=>x.uid===p.nativeId)!.clubUid===club.uid),'4-3-3',23).rows[0]!;
  await youth.getByRole('row').filter({hasText:prospect.name}).getByRole('button',{name:'Open in Player Lab'}).click();
  await expect(page).toHaveURL(/#\/players/);
  await expect.poll(()=>peopleQueries.includes(String(prospect.uid))).toBeTruthy();
  await expect.poll(()=>profileQueries.includes(prospect.uid!)).toBeTruthy();
  await expect(page.getByRole('region',{name:'Native public profile'})).toContainText(prospect.name);

});
