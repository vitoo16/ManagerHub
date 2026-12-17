import { createWorkbenchOracle, saveWorkbench, restoreWorkbench } from './helpers/native-workbench';
import { installNativeExportMock, nativeExport, type NativeExportWindow } from './helpers/native-export';
import {expect,test} from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import {buildSyntheticFm2013Save} from '../../packages/domain/src/fm2013-offline/synthetic';
import {decodeFm2013Save,saveDatabaseToPlayerDataset} from '../../packages/domain/src/fm2013-offline/index';
import {bindFootballWorkbench,encodeFootballWorkbench,footballWorkbenchStorageKey,makeWorkbenchRecord} from '../../packages/domain/src/football-workbench-library';
import {createWorkbenchArchive} from '../../packages/domain/src/football-workbench-archive';
import {buildTrainingFocus} from '../../packages/domain/src/training-focus';
import {buildMatchReviewContext} from '../../packages/domain/src/match-review';
import {analyzeRoles} from '../../packages/domain/src/player-analysis';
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
  const decoded=await decodeFm2013Save(bytes,{fileName:'career.fm'});
  const db={...decoded,headerGameDate:decoded.source.gameDate};
  const sourceId=decoded.source.saveId,club=db.clubs[0]!,other=db.clubs[1]!;
  const legacyDataset=saveDatabaseToPlayerDataset(decoded,'realism',{clubUid:club.uid});
  const roster=db.players.map(p=>({id:sourceId.slice(0,12)+':'+p.uid,name:p.displayName,position:p.positionSummary,
    attributes:p.attributes,age:p.calendarAge,clubUid:p.clubUid,nativeId:p.uid}));
  const members=roster.filter(p=>p.clubUid===club.uid),requests:MatchdayRequest[]=[];
  const initialPlan={formation:'4-3-3' as const,lockedSlots:{},excludedPlayerIds:[]};
  const base=optimizeSquad(members,initialPlan.formation,initialPlan);
  let slowCompleted=false,slowTrainingCompleted=false;
  const profileQueries:number[]=[];
  const dataset={source:'decoded_save' as const,fileName:'career.fm',saveId:sourceId,clubFilterUid:club.uid,clubFilterName:club.shortName||club.fullName,
    saveEdition:'FM2013',saveBuild:'13.3.3f359652',saveGameDate:db.headerGameDate,saveVerification:'provisional' as const,players:members};

  const workbench=createWorkbenchOracle(sourceId,legacyDataset);
  await page.exposeFunction('__mhMatchdayOracle',async(command:string,args:{plans?:SquadPlanConfig[];request?:MatchdayRequest;uid?:number;kind?:string;target?:unknown;offset?:number;query?:{search:string;clubUid:number|null}},context:{id:string;mode:string;clubUid:number})=>{
    if(['read_native_workbench','change_native_workbench','read_native_workbench_legacy_binding'].includes(command))return workbench(command,args,context,members);
    if(command==='query_native_squad'){
      const solutions=args.plans!.map(plan=>optimizeSquad(members,plan.formation,plan));
      return {...context,total:members.length,unknownPositions:members.filter(p=>declaredPositions(p.position).size===0).length,
        solutions,comparison:compareSquadScenarios(solutions[0]!,solutions[1]!)};
    }
    const identity=(p:typeof db.players[number])=>({uid:p.uid,rowId:p.rowId,name:p.displayName,clubUid:p.clubUid});
    if(command==='query_native_people'){
      const query=args.query!;
      const found=db.players.filter(p=>String(p.uid)===query.search&&(query.clubUid===null||query.clubUid===p.clubUid));
      return {id:context.id,kind:'player',query,offset:args.offset,total:found.length,records:found.map(p=>({
        identity:identity(p),personKind:'player',calendarAge:p.calendarAge,primaryNationUid:p.primaryNationUid,
        primaryNationName:p.primaryNationName,clubName:p.clubShortName??p.clubName,
        weeklyWageGbp:p.contract?.weeklyWageGbp??null,contractExpiresAt:p.contract?.expiresAt??null,
        positionSummary:p.positionSummary,marketValueGbp:p.marketValueGbp,isLoanedIn:p.isLoanedIn,
        parentClubUid:p.parentClubUid,parentClubName:p.parentClubName,squadNumber:p.squadNumber
      }))};
    }
    if(command==='query_native_detail'){
      const p=db.players.find(p=>p.uid===args.uid)!;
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
    let data;
    if(request.kind==='contingency'){
      if(request.absentIds.length===1){await new Promise(resolve=>setTimeout(resolve,700));slowCompleted=true;}
      data=buildMatchdayContingency(members,request.plan,optimizeSquad(members,request.plan.formation,request.plan),request.absentIds,request.strategy);
      if(data)data.releasedPins.sort();
    }else if(request.kind==='leadership'){
      data=buildLeadershipCandidates(members,optimizeSquad(members,request.plan.formation,request.plan));
    }else if(request.kind==='training'){
      if(request.benchmark===20&&!slowTrainingCompleted){await new Promise(resolve=>setTimeout(resolve,700));slowTrainingCompleted=true;}
      data=buildTrainingFocus(members,optimizeSquad(members,request.plan.formation,request.plan),request.benchmark);
    }else if(request.kind==='review'){
      data=buildMatchReviewContext(dataset,request.plan,request.active,optimizeSquad(members,request.plan.formation,request.plan));
    }else if(request.kind==='opponent_search'){
      data=searchOpponentClubs(db.clubs,club.uid,request.query);
    }else if(request.kind==='opponent'){
      const {uid,fullName,shortName,playerCount}=db.clubs.find(c=>c.uid===request.uid)!;
      data={club:{uid,fullName,shortName,playerCount},solution:optimizeSquad(roster.filter(p=>p.clubUid===uid),request.formation)};
    }
    if(data===undefined)throw new Error('Unexpected matchday request '+request.kind);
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
        if(['read_native_workbench','change_native_workbench','read_native_workbench_legacy_binding','query_native_squad','query_native_matchday','query_native_people','query_native_detail','query_native_role_fits'].includes(command)){
          if(args.id!==selected.id)throw 'stale_selection';
          return (window as unknown as {__mhMatchdayOracle:(command:string,args:object,context:object)=>Promise<unknown>})
            .__mhMatchdayOracle(command,args,{id:selected.id,mode:selected.context.mode,clubUid:club.uid});
        }
        throw new Error('Unexpected native command '+command);
      }
    }});
  },{sourceId,club:{uid:club.uid,name:club.shortName||club.fullName,playerCount:club.playerCount},counts:db.counts,headerGameDate:db.headerGameDate});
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
  await saveWorkbench(panel);
  await panel.getByRole('button',{name:'Clear absences'}).click();
  await expect(absent.nth(0)).not.toBeChecked();
  await restoreWorkbench(panel);
  await expect(absent.nth(2)).toBeChecked();
  await panel.screenshot({path:testInfo.outputPath('native-plan-c-dark-en.png')});
  const axe=await new AxeBuilder({page}).include('.matchday-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(axe.violations.map(v=>v.id)).toEqual([]);
  await sections.getByRole('tab',{name:'Leadership planning'}).click();
  await expect(panel.getByRole('table',{name:'Leadership candidates'}).getByRole('row')).toHaveCount(12);
  const captain=panel.getByRole('combobox',{name:'Proposed captain',exact:true}),vice=panel.getByRole('combobox',{name:'Proposed vice captain',exact:true});
  const initialVice=await vice.inputValue();
  await captain.selectOption(initialVice);
  expect(await captain.inputValue()).not.toEqual(await vice.inputValue());
  await saveWorkbench(panel);
  await panel.getByRole('button',{name:'Reset recommendations'}).click();
  await restoreWorkbench(panel);
  await expect(captain).toHaveValue(initialVice);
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
  await sections.getByRole('tab',{name:'Training focus'}).click();
  const training=panel.getByRole('table',{name:'Individual training priorities'});
  await expect(training.getByRole('row')).toHaveCount(12);
  const benchmark=panel.getByRole('combobox',{name:'Training reference attribute',exact:true});
  await benchmark.selectOption('20');
  await expect.poll(()=>requests.some(r=>r.kind==='training'&&r.benchmark===20)).toBeTruthy();
  await benchmark.selectOption('1');
  await expect(training.getByRole('row').nth(1).getByRole('cell').nth(1)).toHaveText('—');
  await expect.poll(()=>slowTrainingCompleted).toBeTruthy();
  await expect(training.getByRole('row').nth(1).getByRole('cell').nth(1)).toHaveText('—');
  await benchmark.selectOption('20');
  await expect(training.getByRole('row').nth(1).getByRole('cell').nth(1)).not.toHaveText('—');
  const savedBenchmark=await benchmark.inputValue();
  await saveWorkbench(panel);
  await benchmark.selectOption(savedBenchmark==='1'?'20':'1');
  await restoreWorkbench(panel);
  await expect(benchmark).toHaveValue(savedBenchmark);
  await panel.screenshot({path:testInfo.outputPath('native-training-dark-en.png')});
  const trainingAxe=await new AxeBuilder({page}).include('.matchday-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(trainingAxe.violations.map(v=>v.id)).toEqual([]);
  await sections.getByRole('tab',{name:'Post-match review'}).click();
  const exportReview=panel.getByRole('button',{name:'Export match review as CSV'});
  await expect.poll(()=>requests.some(r=>r.kind==='review'&&r.active==='A')).toBeTruthy();
  const countBeforeTyping=requests.length;
  await panel.getByLabel('Opponent name').fill('Harbor City');
  await panel.getByLabel('Observed match date').fill('2013-03-01');
  await panel.getByLabel('Goals for',{exact:true}).fill('2');
  await expect(exportReview).toBeDisabled();
  await panel.getByLabel('Goals against',{exact:true}).fill('1');
  await panel.getByLabel('Observed match notes').fill('=SUM(1,2)');
  await expect(exportReview).toBeEnabled();
  expect(requests.length).toBe(countBeforeTyping);
  const artifact=await nativeExport(page,()=>exportReview.click());
  expect(artifact.filename).toBe('ManagerHub-career-match-review.csv');
  const csv=artifact.text;
  expect(csv).toContain('"decoded_save","career.fm","provisional","FM2013","13.3.3f359652"');
  expect(csv).toContain("'=SUM(1,2)");
  expect(csv).toContain('Manager-authored lineup; not actual match selection');
  expect(csv).toContain('Manual user observation; not verified match data');
  for(const player of base.lineup)expect(csv).toContain(player.name);
  expect(csv.match(/,"Intended XI",/g)?.length).toBe(11);
  await saveWorkbench(panel);
  await panel.getByLabel('Observed match notes').fill('temporary');
  await restoreWorkbench(panel);
  await expect(panel.getByLabel('Observed match notes')).toHaveValue('=SUM(1,2)');
  const reviewArchive=await nativeExport(page,()=>panel.getByRole('button',{name:'Export snapshot backup',exact:true}).click());
  expect(reviewArchive.filename).toBe('managerhub-review-workbench-v1.json');
  expect(JSON.parse(reviewArchive.text)).toMatchObject({storage:'native',kind:'review'});
  await panel.getByRole('button',{name:'Remove selected snapshot',exact:true}).click();
  await panel.getByRole('button',{name:'Confirm remove snapshot',exact:true}).click();
  await expect(panel.getByText('No saved snapshots for this workbench source and plan.')).toBeVisible();
  const archiveFile={name:reviewArchive.filename,mimeType:'application/json',buffer:Buffer.from(reviewArchive.text)};
  await panel.getByRole('region',{name:'Saved workbench snapshots',exact:true}).getByLabel('Choose snapshot archive',{exact:true}).setInputFiles(archiveFile);
  await expect(panel.getByText('1 new · 0 identical · 0 conflicting',{exact:true})).toBeVisible();
  await expect(panel.getByText('No saved snapshots for this workbench source and plan.')).toBeVisible();
  await panel.getByRole('button',{name:'Confirm snapshot import',exact:true}).click();
  await expect(panel.getByText('Snapshot archive imported. Existing snapshots and the original save are unchanged.')).toBeVisible();
  await panel.getByRole('combobox',{name:'Saved snapshot',exact:true}).selectOption({index:1});
  await panel.getByLabel('Observed match notes').fill('temporary again');
  await restoreWorkbench(panel);
  await expect(panel.getByLabel('Observed match notes')).toHaveValue('=SUM(1,2)');
  await panel.getByRole('region',{name:'Saved workbench snapshots',exact:true}).getByLabel('Choose snapshot archive',{exact:true}).setInputFiles(archiveFile);
  await expect(panel.getByText('0 new · 1 identical · 0 conflicting',{exact:true})).toBeVisible();
  await expect(panel.getByRole('button',{name:'Confirm snapshot import',exact:true})).toBeDisabled();
  await panel.getByRole('button',{name:'Cancel',exact:true}).click();
  expect(await page.evaluate(()=>Object.keys(localStorage).some(k=>k.startsWith('mh.football-workbench.')))).toBe(false);

  // Actual Browser v1 codec, separate host-verified revision and explicit old-record preservation.
  const legacyBinding=await bindFootballWorkbench(legacyDataset,initialPlan,'A',optimizeSquad(legacyDataset.players,initialPlan.formation,initialPlan));
  const nativeRecord=JSON.parse(JSON.parse(reviewArchive.text).raw).records[0];
  const legacyRecord=makeWorkbenchRecord('review',legacyBinding,{...nativeRecord.value,observation:'Legacy browser note'},'legacy-review','2026-12-03T00:00:00.000Z');
  const staleRecord={...legacyRecord,id:'stale-review',revision:'f'.repeat(64)};
  const legacyRaw=encodeFootballWorkbench([legacyRecord,staleRecord],'review',legacyBinding);
  const legacyKey=footballWorkbenchStorageKey(legacyBinding,'review');
  await page.evaluate(({key,raw})=>localStorage.setItem(key,raw),{key:legacyKey,raw:legacyRaw});
  const library=panel.getByRole('region',{name:'Saved workbench snapshots',exact:true});
  await library.getByRole('button',{name:'Check previous browser snapshots',exact:true}).click();
  await expect(library.getByText('Browser snapshot migration preview',{exact:true})).toBeVisible();
  await expect(library.getByText('1 new · 0 identical · 0 conflicting',{exact:true})).toBeVisible();
  await expect(library.getByText('Browser records skipped (different revision): 1.',{exact:true})).toBeVisible();
  await expect(library.getByRole('combobox',{name:'Saved snapshot',exact:true}).locator('option')).toHaveCount(2);
  await library.screenshot({path:testInfo.outputPath('workbench-legacy-preview-dark-en.png')});
  const migrationAxe=await new AxeBuilder({page}).include('.matchday-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(migrationAxe.violations.map(v=>v.id)).toEqual([]);
  await page.evaluate(({key,raw})=>localStorage.setItem(key,raw+' '),{key:legacyKey,raw:legacyRaw});
  await library.getByRole('button',{name:'Confirm browser snapshot copy',exact:true}).click();
  await expect(library.getByText('Snapshots changed in another session. View them again before editing.')).toBeVisible();
  await expect(library.getByRole('combobox',{name:'Saved snapshot',exact:true}).locator('option')).toHaveCount(2);
  await page.evaluate(({key,raw})=>localStorage.setItem(key,raw),{key:legacyKey,raw:legacyRaw});
  await library.getByRole('button',{name:'Check previous browser snapshots',exact:true}).click();
  await expect(library.getByText('1 new · 0 identical · 0 conflicting',{exact:true})).toBeVisible();
  await library.getByRole('button',{name:'Confirm browser snapshot copy',exact:true}).click();
  await expect(library.getByText('Compatible browser snapshots copied to device storage. The original browser records and save are unchanged.')).toBeVisible();
  expect(await page.evaluate(key=>localStorage.getItem(key),legacyKey)).toBe(legacyRaw);
  await expect(library.getByRole('combobox',{name:'Saved snapshot',exact:true}).locator('option')).toHaveCount(3);
  await expect(panel.getByLabel('Observed match notes')).toHaveValue('=SUM(1,2)');
  await library.getByRole('combobox',{name:'Saved snapshot',exact:true}).selectOption('legacy-review');
  await restoreWorkbench(panel);
  await expect(panel.getByLabel('Observed match notes')).toHaveValue('Legacy browser note');

  const fileRecord={...legacyRecord,id:'legacy-file'};
  const browserBackup=await createWorkbenchArchive(encodeFootballWorkbench([fileRecord,legacyRecord,staleRecord],'review',legacyBinding),'browser','review',legacyBinding);
  await library.getByLabel('Choose snapshot archive',{exact:true}).setInputFiles({name:'browser-backup.json',mimeType:'application/json',buffer:Buffer.from(browserBackup)});
  await expect(library.getByText('1 new · 1 identical · 0 conflicting',{exact:true})).toBeVisible();
  await library.getByRole('button',{name:'Confirm browser snapshot copy',exact:true}).click();
  await expect(library.getByText('Compatible browser snapshots copied to device storage. The original browser records and save are unchanged.')).toBeVisible();
  await expect(library.getByRole('combobox',{name:'Saved snapshot',exact:true}).locator('option')).toHaveCount(4);
  expect(await page.evaluate(key=>localStorage.getItem(key),legacyKey)).toBe(legacyRaw);
  await library.getByRole('combobox',{name:'Saved snapshot',exact:true}).selectOption(nativeRecord.id);
  await restoreWorkbench(panel);
  await expect(panel.getByLabel('Observed match notes')).toHaveValue('=SUM(1,2)');
  await panel.screenshot({path:testInfo.outputPath('native-review-dark-en.png')});
  await sections.getByRole('tab',{name:'Plan C'}).click();
  await expect(absent.nth(2)).toBeChecked();
  await sections.getByRole('tab',{name:'Post-match review'}).click();
  await expect(panel.getByLabel('Observed match notes')).toHaveValue('=SUM(1,2)');
  await expect(exportReview).toBeEnabled();
  await sections.getByRole('tab',{name:'Plan C'}).click();
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'VI Switch language to Vietnamese',exact:true}).click();
  await expect(panel.getByRole('table',{name:'Lựa chọn trước trận'})).toBeVisible();
  await panel.screenshot({path:testInfo.outputPath('native-plan-c-light-vi.png')});
  await sections.getByRole('tab',{name:'Lập kế hoạch thủ lĩnh'}).click();
  await expect(panel.getByRole('table',{name:'Ứng viên thủ lĩnh'})).toBeVisible();
  const viAxe=await new AxeBuilder({page}).include('.matchday-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(viAxe.violations.map(v=>v.id)).toEqual([]);
  await panel.screenshot({path:testInfo.outputPath('native-leadership-light-vi.png')});
  await sections.getByRole('tab',{name:'Đánh giá sau trận'}).click();
  await expect(panel.getByLabel('Ghi chú quan sát trận đấu')).toHaveValue('=SUM(1,2)');
  await expect(panel.getByRole('button',{name:'Xuất đánh giá sau trận CSV'})).toBeEnabled();
  await panel.screenshot({path:testInfo.outputPath('native-review-light-vi.png')});
  const reviewAxe=await new AxeBuilder({page}).include('.matchday-panel').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(reviewAxe.violations.map(v=>v.id)).toEqual([]);
  await sections.getByRole('tab',{name:'Trọng tâm huấn luyện'}).click();
  const viTraining=panel.getByRole('table',{name:'Ưu tiên huấn luyện cá nhân'});
  await expect(viTraining.getByRole('row')).toHaveCount(12);
  await panel.screenshot({path:testInfo.outputPath('native-training-light-vi.png')});
  expect(requests.some(r=>r.kind==='opponent'&&r.uid===other.uid)).toBeTruthy();
  // Manual notes are retained across tabs, but must never follow a different Plan.
  await workspace.getByRole('button',{name:'Phương án B',exact:true}).click();
  await sections.getByRole('tab',{name:'Đánh giá sau trận'}).click();
  await expect(panel.getByLabel('Ghi chú quan sát trận đấu')).toHaveValue('');
  await expect(panel.getByRole('button',{name:'Xuất đánh giá sau trận CSV'})).toBeDisabled();
  await expect.poll(()=>requests.some(r=>r.kind==='review'&&r.active==='B')).toBeTruthy();
  await workspace.getByRole('button',{name:'Phương án A',exact:true}).click();
  await sections.getByRole('tab',{name:'Trọng tâm huấn luyện'}).click();
  await expect(viTraining.getByRole('row')).toHaveCount(12);
  const firstPlayer=base.lineup[0]!;
  await viTraining.getByRole('row').nth(1).getByRole('button').click();
  await expect.poll(()=>profileQueries.includes(Number(firstPlayer.playerId.slice(13)))).toBeTruthy();
});
