import { expect, test } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { buildSyntheticFm2013Save } from '../../packages/domain/src/fm2013-offline/synthetic';
import { parseFm2013Container, extractFm2013Member } from '../../packages/domain/src/fm2013-offline/afe-container';
import { parseFm2013GameDb } from '../../packages/domain/src/fm2013-offline/game-db-parser';
import { buildClubContractRunway, evaluateTransferAssumptions, compareTransferLineup } from '../../packages/domain/src/club-planning';
import { optimizeSquad, declaredPositions } from '../../packages/domain/src/squad-optimizer';
import { compareSquadScenarios } from '../../packages/domain/src/squad-scenarios';
import type { SquadPlanConfig } from '../../packages/domain/src/squad-plan-state';
import type { ClubPlanningRequest } from '../../apps/web/src/features/native-desktop/native-club-planning-contract';

test('native club planning shares read-only session, rejects stale transfer results and localizes reports', async ({ page }, testInfo) => {
  const bytes=await buildSyntheticFm2013Save({compressed:true,family:'afe'});
  const db=parseFm2013GameDb((await extractFm2013Member(bytes,await parseFm2013Container(bytes),'game_db.dat'))!);
  const sourceId='b'.repeat(64);
  const club=db.clubs.find(c=>c.uid===9001)!;
  const players=db.players;
  const roster=players.map(p=>({id:sourceId.slice(0,12)+':'+p.uid,name:p.displayName,position:p.positionSummary,attributes:p.attributes}));
  const requests:ClubPlanningRequest[]=[];
  let slowCompleted=false;
  await page.exposeFunction('__mhPlanningOracle', async (command:string,args:{plans?:SquadPlanConfig[];request?:ClubPlanningRequest},context:{id:string;mode:string;clubUid:number})=>{
    const members=roster.filter(p=>players.find(row=>p.id.endsWith(':'+row.uid))!.clubUid===context.clubUid);
    if(command==='query_native_squad'){
      const solutions=args.plans!.map(plan=>optimizeSquad(members,plan.formation,plan));
      return {...context,total:members.length,unknownPositions:members.filter(p=>declaredPositions(p.position).size===0).length,
        solutions,comparison:compareSquadScenarios(solutions[0]!,solutions[1]!)};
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
        if(command==='selected_save')return selected;
        if(command==='plugin:event|listen')return 1;
        if(command==='plugin:event|unlisten'||command==='cancel_selection')return;
        if(command==='query_native_squad'||command==='query_native_club_planning'){
          if(args.id!==selected.id)throw 'stale_selection';
          return await (window as unknown as {__mhPlanningOracle:(command:string,args:object,context:object)=>Promise<unknown>})
            .__mhPlanningOracle(command,args,{id:selected.id,mode:selected.context.mode,clubUid:club.uid});
        }
        throw new Error('Unexpected native command '+command);
      }
    }});
    localStorage.setItem('mh-theme','dark');
    localStorage.setItem('mh-language','en');
  }, {sourceId,club:{uid:club.uid,name:club.fullName,playerCount:club.playerCount},counts:db.counts,headerGameDate:db.headerGameDate});
  await page.goto('/#/squad');
  const workspace=page.locator('.native-squad-workspace');
  await workspace.getByRole('tab',{name:'Club planning',exact:true}).click();
  const planning=workspace.getByRole('tablist',{name:'Club planning sections'});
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
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'VI Switch language to Vietnamese',exact:true}).click();
  await expect(panel.getByRole('table',{name:'Đội hình xuất phát giả định'})).toBeVisible();
  await expect(panel.getByRole('combobox',{name:'Cầu thủ',exact:true})).toBeVisible();
  await panel.screenshot({path:testInfo.outputPath('native-transfer-light-vi.png')});
  const light=await new AxeBuilder({page}).include('.squad-section-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(light.violations.map(v=>v.id)).toEqual([]);
});
