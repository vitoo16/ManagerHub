import { createHash } from 'node:crypto';
import { installNativeExportMock, nativeExport, type NativeExportWindow } from './helpers/native-export';
import { expect, test } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { ATTRIBUTE_LABELS } from '../../packages/domain/src/player-import';
import { FORMATIONS, declaredPositions, eligibleSlotCandidates, optimizeSquad, type FormationId, type SquadConstraints } from '../../packages/domain/src/squad-optimizer';
import { compareSquadScenarios } from '../../packages/domain/src/squad-scenarios';
import { nativeSetPieceOracle } from '../native/set-piece-oracle.mjs';
import type { SetPieceRoutine } from '../../packages/domain/src/set-piece-planning';
import { nativeTacticalOracle } from '../native/tactical-oracle.mjs';
import type { TacticalScenario } from '../../packages/domain/src/tactical-scenarios';
import type { PlayerExport } from '../../packages/domain/src/player-import';

test('native squad plans share the source, keep A/B separate, search bounded candidates and export', async ({page}, testInfo) => {
  test.setTimeout(120_000);
  const sourceId = 'a'.repeat(64);
  const positions = ['GK','LB','CB','CB','RB','CM','CM','CM','LW','ST','RW','GK','DM','DM','AM (C)'];
  const roster = positions.map((position,i)=>({
    id:sourceId.slice(0,12)+':'+(1000+i), name:'Player '+String(i+1).padStart(2,'0'), position,
    club:'Native City', attributes:Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).map(key=>[key, i<11?16:12]))
  })) as PlayerExport[];
  type Plan = SquadConstraints & {formation:FormationId};
  const calls:string[]=[];
  const nativeArtifacts=new Map<string,string>();
  const keyFor=(kind:string,clubUid:number|null)=>kind+':'+clubUid;
  await page.exposeFunction('__mhSquadOracle', async (command:string,args:{kind?:string;raw?:string;archive?:string;expectedSha256?:string|null;importOnly?:boolean;routine?:SetPieceRoutine;preferences?:Record<string,string>;plans?:Plan[];formation?:FormationId;slotId?:string|null;search?:string;scenario?:TacticalScenario;lineup?:Record<string,string>},context:{id:string;mode:string;clubUid:number|null})=>{
    calls.push(command);
    const rows=context.clubUid===null || context.clubUid===9001 ? roster : [];
    const validatePlans=(plans:Plan[])=>{
      for(const plan of plans){
        for(const [slot,id] of Object.entries(plan.lockedSlots??{})){
          if(!rows.some(p=>p.id===id&&declaredPositions(p.position).has(FORMATIONS[plan.formation].find(s=>s.id===slot)!.position)))throw new Error('invalid_query');
        }
        if(plan.excludedPlayerIds?.some(id=>!rows.some(p=>p.id===id)))throw new Error('invalid_query');
      }
    };
    if(command==='validate_native_squad_plans'){
      validatePlans(args.plans!);return {...context,plans:args.plans};
    }
    if(command==='review_native_artifact_archive'){
      const backup=JSON.parse(args.archive!);
      const sha256=createHash('sha256').update(backup.raw).digest('hex');
      if(backup.kind!==args.kind||backup.sha256!==sha256||(args.expectedSha256!==null&&args.expectedSha256!==sha256))throw new Error('invalid_query');
      const record=JSON.parse(backup.raw);
      const binding=createHash('sha256').update(JSON.stringify({source:'native-save',sourceSha256:sourceId,clubUid:context.clubUid})).digest('hex');
      if(record.datasetSha256!==binding)throw new Error('invalid_query');
      if(args.kind==='squad_plans')validatePlans([record.plans.A,record.plans.B]);
      const key=keyFor(args.kind!,context.clubUid);
      const existing=nativeArtifacts.get(key);
      let status=existing===backup.raw?'identical':existing!==undefined?'conflict':'available';
      if(status==='available'&&args.expectedSha256===sha256){nativeArtifacts.set(key,backup.raw);status='restored';}
      return {kind:args.kind,sha256,status};
    }
    if(command.endsWith('_native_artifact')){
      const key=keyFor(args.kind!,context.clubUid);
      if(command==='forget_native_artifact'){nativeArtifacts.delete(key);return;}
      const raw=command==='read_native_artifact'?nativeArtifacts.get(key):args.raw;
      if(raw===undefined)return null;
      const record=JSON.parse(raw);
      if(args.kind==='squad_plans')validatePlans([record.plans.A,record.plans.B]);
      if(command==='write_native_artifact'){
        if(args.importOnly&&nativeArtifacts.has(key))throw new Error('storage_conflict');
        nativeArtifacts.set(key,raw);return;
      }
      return raw;
    }
    if(command==='query_native_squad') {
      const solutions=args.plans!.map(plan=>optimizeSquad(rows,plan.formation,plan));
      return {...context,total:rows.length,unknownPositions:rows.filter(p=>declaredPositions(p.position).size===0).length,solutions,
        comparison:compareSquadScenarios(solutions[0]!,solutions[1]!)};
    }
    if(command==='query_native_set_piece') {
      const formation=args.formation!;
      const lineup=args.lineup!;
      const complete=Object.keys(lineup).length===11;
      const solution=complete?{formation,complete,lineup:FORMATIONS[formation].map(slot=>({
        slot,playerId:lineup[slot.id],name:rows.find(p=>p.id===lineup[slot.id])!.name,roleScore:80,coverage:1
      })),diagnostics:[],averageRoleScore:80,reason:null,model:'role-fit-heuristic-v1'}:null;
      // Deliberately allow a slower, previous routine response to arrive late.
      if(args.routine==='free-kick-attack') await new Promise(resolve=>setTimeout(resolve,300));
      return {...context,formation,routine:args.routine,preferences:args.preferences,plan:nativeSetPieceOracle(rows,solution,args.routine,args.preferences)};
    }
    if(command==='query_native_tactical') {
      const scenario=args.scenario!;
      const lineup=args.lineup!;
      const complete=Object.keys(lineup).length===11;
      const solution=complete?{formation:scenario.formation,complete,lineup:FORMATIONS[scenario.formation].map(slot=>({
        slot,playerId:lineup[slot.id],name:rows.find(p=>p.id===lineup[slot.id])!.name,roleScore:80,coverage:1
      })),diagnostics:[],averageRoleScore:80,reason:null,model:'role-fit-heuristic-v1'}:null;
      return {...context,report:nativeTacticalOracle(scenario,solution)};
    }
    const slot=FORMATIONS[args.formation!].find(item=>item.id===args.slotId);
    const search=args.search??'';
    const records=slot ? eligibleSlotCandidates(rows,slot,search,60).map(row=>({...row,position:rows.find(p=>p.id===row.playerId)!.position}))
      : rows.filter(row=>[row.name,row.position,row.club].some(text=>text?.toLowerCase().includes(search.toLowerCase()))).slice(0,60)
        .map(row=>({playerId:row.id,name:row.name,position:row.position,score:null,coverage:null}));
    return {...context,formation:args.formation,slotId:args.slotId,search,records,total:records.length};
  });
  await installNativeExportMock(page);
  await page.addInitScript(({sourceId,total})=>{
    const club={uid:9001,name:'Native City',playerCount:total};
    const source={path:'C:/career.fm',fileName:'career.fm',size:100,sha256:sourceId,compressed:true,memberCount:3,
      summary:{databaseLabel:'Synthetic',gameVersion:'13.3.3f359652',gameDate:null},managedHumans:[],languageDb:null,writeCapability:false,
      database:{gameDbVersion:0x774,headerGameDate:null,checksumVerified:false,counts:{players:total,staff:0,humans:0,clubs:1,teams:0,stadiums:0,nations:0,competitions:0,cities:0,awards:0,injuries:0,derbies:0,currencies:0,languages:0,totalPersons:total}}};
    let revision=1;
    let selected={id:'1',sessionId:'1',source,draftPending:false,
      draft:null as null|{changedFields:number;undoCount:number;redoCount:number;historyTruncated:boolean},
      context:{mode:'realism',managedClub:club as typeof club|null}};
    Object.defineProperty(window,'isTauri',{value:true});
    Object.defineProperty(window,'__TAURI_EVENT_PLUGIN_INTERNALS__',{value:{unregisterListener:()=>undefined}});
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{
      transformCallback:()=>1,
      invoke:async(command:string,args:Record<string,unknown>={},options?:unknown)=>{
        if(command.endsWith('_native_export'))return (window as unknown as NativeExportWindow).__mhNativeExport(command,args,options);
        if (command === 'read_native_preferences') return {schema:'managerhub.preferences.v1',theme:'dark',glass:'on',locale:'en'};
        if (command === 'write_native_preferences') return args.value;
        if (command === 'read_native_player_library') return {token:'0'.repeat(64),items:[],pending:[]};
        if (command === 'read_native_inspections') return {token:'0'.repeat(64),records:[]};
        if (command === 'native_recovery_status' || command === 'refresh_native_recovery') return {state:'not_initialized'};
        if (command === 'selected_save')return selected;
        if(command==='plugin:event|listen')return 1;
        if(command==='plugin:event|unlisten'||command==='cancel_selection')return;
        if(args.id!==selected.id)throw 'stale_selection';
        if(command==='set_native_context'){
          const mode=args.mode as string;
          selected={...selected,id:String(++revision),context:{mode,managedClub:args.managedClubUid===null?null:club},
            draft:mode==='editor'?{changedFields:0,undoCount:0,redoCount:0,historyTruncated:false}:null};
          return selected;
        }
        if(command.endsWith('_native_artifact')||command==='review_native_artifact_archive'||command==='validate_native_squad_plans'||command==='query_native_squad'||command==='query_native_squad_candidates'||command==='query_native_tactical'||command==='query_native_set_piece'){
          const query=(window as unknown as {__mhSquadOracle:(command:string,args:object,context:object)=>Promise<unknown>}).__mhSquadOracle;
          return await query(command,args,{id:selected.id,mode:selected.context.mode,clubUid:selected.context.managedClub?.uid??null});
        }
        throw new Error('Unexpected native command '+command);
      }
    }});
  },{sourceId,total:roster.length});
  await page.goto('/#/squad');
  await page.getByRole('button',{name:'EN Switch language to English',exact:true}).click();
  const workspace=page.locator('.view-flow').filter({has:page.locator('.native-squad-context')});
  const lineup=workspace.getByRole('list',{name:'Assigned starting eleven'});
  await expect(lineup.getByRole('listitem')).toHaveCount(11);
  await expect(workspace.getByRole('img',{name:'Pitch layout with eleven players'})).toBeVisible();
  await expect(workspace.getByText('Native City',{exact:true})).toBeVisible();
  await expect(workspace).not.toContainText('Actual CA');
  await workspace.screenshot({path:testInfo.outputPath('native-lineup-dark.png')});

  await workspace.getByRole('tab',{name:'Adjust squad'}).click();
  await workspace.getByRole('button',{name:'Search',exact:true}).click();
  const candidates=workspace.getByRole('region',{name:'Squad candidates'});
  await expect(candidates.getByText('Player 12',{exact:true})).toBeVisible();
  await candidates.locator('.native-squad-candidate').filter({hasText:'Player 12'}).getByRole('button',{name:'Lock',exact:true}).click();
  await expect(workspace.getByRole('button',{name:'Remove lock gk'})).toBeVisible();
  await workspace.getByRole('tab',{name:'Starting eleven'}).click();
  await expect(lineup.getByText('Player 12',{exact:true})).toBeVisible();
  await workspace.getByRole('button',{name:'Plan B',exact:true}).click();
  await expect(lineup.getByText('Player 01',{exact:true})).toBeVisible();
  await workspace.getByRole('tab',{name:'Plan comparison'}).click();
  await expect(workspace.getByLabel('Comparison of feasible squads')).toBeVisible();
  await workspace.getByRole('tab',{name:'Starting eleven'}).click();
  await workspace.getByLabel('Formation',{exact:true}).selectOption('4-2-3-1');
  await expect(workspace.getByText('Starting eleven ready',{exact:true})).toBeVisible();
  await workspace.getByRole('tab',{name:'Plan comparison'}).click();
  await expect(workspace.getByText('Not directly comparable')).toBeVisible();
  const library=workspace.getByRole('region',{name:'Saved squad plans'});
  await library.getByRole('button',{name:'Save plans locally'}).click();
  await expect(library).toContainText('Plans A and B saved on this device for this exact save and club.');
  const squadKey=keyFor('squad_plans',9001);
  const raw=nativeArtifacts.get(squadKey)!;
  const record=JSON.parse(raw);
  const legacyKey='mh.squad-plans-native.v1:'+record.datasetSha256;
  expect(await page.evaluate(key=>localStorage.getItem(key),legacyKey)).toBeNull();
  expect(Object.keys(record).sort()).toEqual(['active','datasetSha256','plans','savedAt','schema']);
  expect(record.active).toBe('B');expect(record.plans.A.lockedSlots.gk).toBe(roster[11]!.id);
  expect(record.plans.B.formation).toBe('4-2-3-1');expect(raw).not.toContain('Player 12');
  const backupPanel=library.locator('.artifact-backup-controls');
  await backupPanel.getByText('Artifact backup',{exact:true}).click();
  const exported=await nativeExport(page,()=>backupPanel.getByRole('button',{name:'Export artifact backup'}).click());
  expect(exported.filename).toBe('managerhub-squad-plans-backup-v1.json');
  const backup=JSON.parse(exported.text);
  expect(backup.sha256).toBe(createHash('sha256').update(raw).digest('hex'));
  expect(backup.raw).toBe(raw);
  const upload=(text:string)=>backupPanel.getByLabel('Choose artifact backup').setInputFiles({name:'plans.json',mimeType:'application/json',buffer:Buffer.from(text)});
  await upload(exported.text);
  await expect(backupPanel.getByText('This saved record already exists; nothing needs to change.')).toBeVisible();
  expect(nativeArtifacts.get(squadKey)).toBe(raw);
  await upload(JSON.stringify({...backup,sha256:'0'.repeat(64)}));
  await expect(backupPanel.getByText('Backup rejected. Select a valid backup for this exact source and scope.')).toBeVisible();
  nativeArtifacts.delete(squadKey);
  await upload(exported.text);
  await expect(backupPanel.getByText('Backup verified. One saved record can be imported.')).toBeVisible();
  expect(nativeArtifacts.has(squadKey)).toBe(false);
  const axe=await new AxeBuilder({page}).include('.artifact-backup-controls').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(axe.violations).toEqual([]);
  await backupPanel.getByRole('button',{name:'Confirm backup import'}).click();
  await expect(backupPanel.getByText('Backup imported. Use Restore to apply it to the current workspace.')).toBeVisible();
  expect(nativeArtifacts.get(squadKey)).toBe(raw);
  const changed=JSON.stringify({...record,savedAt:'2026-12-02T00:00:00.000Z'});
  await upload(JSON.stringify({...backup,raw:changed,sha256:createHash('sha256').update(changed).digest('hex')}));
  await expect(backupPanel.getByText('A different saved record already exists. Nothing will be overwritten.')).toBeVisible();
  await expect(backupPanel.getByRole('button',{name:'Confirm backup import'})).toHaveCount(0);
  expect(nativeArtifacts.get(squadKey)).toBe(raw);
  await backupPanel.getByRole('button',{name:'Close backup preview'}).click();
  await backupPanel.getByText('Artifact backup',{exact:true}).click();
  await workspace.getByLabel('Formation',{exact:true}).selectOption('4-3-3');
  await workspace.getByRole('button',{name:'Plan A',exact:true}).click();
  await library.getByRole('button',{name:'Restore saved plans'}).click();
  await expect(library).toContainText('Plans A and B restored from this device.');
  await expect(workspace.getByRole('button',{name:'Plan B',exact:true})).toHaveAttribute('aria-pressed','true');
  await expect(workspace.getByLabel('Formation',{exact:true})).toHaveValue('4-2-3-1');
  const forged=JSON.parse(raw);forged.plans.A.lockedSlots.gk='a'.repeat(12)+':999999';
  nativeArtifacts.set(squadKey,JSON.stringify(forged));
  await library.getByRole('button',{name:'Restore saved plans'}).click();
  await expect(library).toContainText('Saved plans could not be validated. Your current plans were not changed.');
  await expect(workspace.getByLabel('Formation',{exact:true})).toHaveValue('4-2-3-1');
  nativeArtifacts.set(squadKey,raw);
  await library.screenshot({path:testInfo.outputPath('native-saved-lineups.png')});

  await workspace.getByRole('button',{name:'Plan A',exact:true}).click();
  await workspace.getByRole('tab',{name:'Adjust squad'}).click();
  await workspace.getByLabel('Selection task').selectOption('');
  await workspace.getByRole('button',{name:'Search',exact:true}).click();
  await candidates.locator('.native-squad-candidate').filter({hasText:'Player 02'}).getByRole('button',{name:'Exclude',exact:true}).click();
  await expect(workspace.getByText('Exclude players · 1',{exact:true})).toBeVisible();
  await expect(workspace.getByRole('button',{name:'Remove exclusion · 1001'})).toBeEnabled();
  await workspace.getByRole('button',{name:'Remove exclusion · 1001'}).click();
  await expect(workspace.getByText('Exclude players · 0',{exact:true})).toBeVisible();
  await workspace.getByRole('tab',{name:'Starting eleven'}).click();
  await expect(lineup.getByText('Player 12',{exact:true})).toBeVisible();
  await page.getByRole('button',{name:'Editor mode',exact:true}).click();
  await library.getByRole('button',{name:'Restore saved plans'}).click();
  await expect(library).toContainText('Plans A and B restored from this device.');
  await expect(workspace.getByRole('button',{name:'Plan B',exact:true})).toHaveAttribute('aria-pressed','true');
  await workspace.getByRole('button',{name:'Plan A',exact:true}).click();
  await library.getByRole('button',{name:'Forget saved plans'}).click();
  await library.getByRole('button',{name:'Confirm forget plans'}).click();
  await expect(library).toContainText('Saved plans for this save and club were removed. Current session plans remain unchanged.');
  await library.getByRole('button',{name:'Restore saved plans'}).click();
  await expect(library).toContainText('No saved plans found for this exact save and club.');
  // Only an explicit Restore + confirmation can copy a same-origin legacy record.
  await page.evaluate(({key,raw})=>localStorage.setItem(key,raw),{key:legacyKey,raw});
  page.once('dialog',dialog=>dialog.dismiss());
  await library.getByRole('button',{name:'Restore saved plans'}).click();
  await expect(library).toContainText('Previous browser data was not imported. Your current selections are unchanged.');
  expect(nativeArtifacts.has(squadKey)).toBeFalsy();
  page.once('dialog',dialog=>{expect(dialog.message()).toContain('Copy it to native device storage');return dialog.accept();});
  await library.getByRole('button',{name:'Restore saved plans'}).click();
  await expect(library).toContainText('Plans A and B restored from this device.');
  expect(nativeArtifacts.get(squadKey)).toBe(raw);
  expect(await page.evaluate(key=>localStorage.getItem(key),legacyKey)).toBe(raw);
  await workspace.getByRole('button',{name:'Plan A',exact:true}).click();

  await expect(lineup.getByText('Player 12',{exact:true})).toBeVisible();
  await workspace.getByRole('tab',{name:'Position coverage and blockers'}).click();
  await expect(workspace.locator('.squad-coverage-row')).toHaveCount(11);
  const artifact=await nativeExport(page,()=>workspace.getByRole('button',{name:'Export both plans as CSV'}).click());
  expect(artifact.filename).toContain('plans.csv');
  const csv=artifact.text;
  expect(csv).toContain('Player 12');
  expect(csv).toContain('decoded_save (FM2013 13.3.3f359652 · editor)');
  expect(csv).not.toContain('potentialAbility');
  expect(calls.filter(command=>command==='query_native_squad').length).toBeGreaterThan(3);
  expect(calls).toContain('query_native_squad_candidates');

  await workspace.getByRole('tab',{name:'Tactical Lab',exact:true}).click();
  const lab=workspace.getByRole('region',{name:'Tactical Lab'});
  await lab.getByRole('button',{name:'Defending',exact:true}).click();
  await lab.getByLabel('Proposed defensive line').selectOption('high');
  await lab.getByLabel('Proposed pressing').selectOption('low');
  const diagnostics=lab.getByRole('region',{name:'Tactical diagnostics'});
  await expect(diagnostics.getByText('High line with low pressing',{exact:true})).toBeVisible();
  await lab.getByRole('button',{name:'In possession',exact:true}).click();
  const left=lab.locator('[data-slot="lb"]');
  for(let i=0;i<4;i++) await left.press('ArrowUp');
  await lab.getByRole('tab',{name:'Role partnerships',exact:true}).click();
  const roles=lab.getByRole('region',{name:'Role partnerships'});
  await expect(roles.getByText('Advancing wing-back and winger share a flank',{exact:true})).toBeVisible();
  await lab.getByRole('tab',{name:'Tactical advisor',exact:true}).click();
  const advisor=lab.getByRole('region',{name:'Tactical advisor'});
  await advisor.getByRole('button',{name:'Apply suggested adjustment to High line with low pressing',exact:true}).click();
  await lab.getByRole('button',{name:'Defending',exact:true}).click();
  await expect(lab.getByLabel('Proposed defensive line')).toHaveValue('balanced');
  await workspace.getByRole('tab',{name:'Starting eleven'}).click();
  await workspace.getByRole('tab',{name:'Tactical Lab',exact:true}).click();
  await lab.getByRole('button',{name:'Defending',exact:true}).click();
  await expect(lab.getByRole('button',{name:'Undo last tactical adjustment'})).toBeEnabled();
  await lab.getByRole('button',{name:'Undo last tactical adjustment'}).click();
  await expect(lab.getByLabel('Proposed defensive line')).toHaveValue('high');
  await workspace.getByRole('button',{name:'Plan B',exact:true}).click();
  await expect(lab.getByLabel('Proposed defensive line')).toHaveValue('balanced');
  await workspace.getByRole('button',{name:'Plan A',exact:true}).click();
  await expect(lab.getByLabel('Proposed defensive line')).toHaveValue('high');
  await lab.getByRole('button',{name:'Save tactical scenarios'}).click();
  await expect(lab.getByText('Tactical scenarios A and B saved on this device.',{exact:true})).toBeVisible();
  const savedTactics=JSON.parse(nativeArtifacts.get(keyFor('tactical_scenarios',9001))!);
  expect(Object.keys(savedTactics).sort()).toEqual(['datasetSha256','savedAt','scenarios','schema']);
  expect(await page.evaluate(key=>localStorage.getItem(key),'mh.tactical-scenarios.v1:'+savedTactics.datasetSha256)).toBeNull();
  await lab.getByRole('button',{name:'Reset tactical plan'}).click();
  await lab.getByRole('button',{name:'Restore tactical scenarios'}).click();
  await expect(lab.getByLabel('Proposed defensive line')).toHaveValue('high');
  await expect(diagnostics.getByText('High line with low pressing',{exact:true})).toBeVisible();
  const tacticalCsv=(await nativeExport(page,()=>lab.getByRole('button',{name:'Export tactical plan as CSV'}).click())).text;
  expect(tacticalCsv).toContain('High line with low pressing');
  expect(tacticalCsv).toContain('native source / heuristic XI');
  expect(calls).toContain('query_native_tactical');
  await lab.screenshot({path:testInfo.outputPath('native-tactical-dark-en.png')});
  const tacticalAxe=await new AxeBuilder({page}).include('.tactical-lab').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(tacticalAxe.violations.map(v=>v.id)).toEqual([]);

  await workspace.getByRole('tab',{name:'Set pieces',exact:true}).click();
  const setPieces=workspace.locator('.set-piece-planner');
  await expect(setPieces.getByText('Specialists assigned',{exact:true})).toBeVisible();
  const taker=setPieces.getByRole('combobox',{name:'Choose specialist · Corner taker',exact:true});
  await expect(taker.locator('option')).toHaveCount(11);
  const fixed=await taker.locator('option').last().getAttribute('value');
  await taker.selectOption(fixed!);
  await expect(setPieces.getByText('Specialists assigned',{exact:true})).toBeVisible();
  await expect(taker).toHaveValue(fixed!);
  const fixedName=await taker.locator('option:checked').textContent();
  await expect(setPieces.locator('.set-piece-planner__role').first().locator('.set-piece-planner__assignment strong')).toHaveText(fixedName!.split(' · ')[0]!);
  await workspace.getByRole('tab',{name:'Starting eleven',exact:true}).click();
  await workspace.getByRole('tab',{name:'Set pieces',exact:true}).click();
  await expect(taker).toHaveValue(fixed!);
  const routine=setPieces.getByRole('combobox',{name:'Set piece routine',exact:true});
  const beforeSlow=calls.filter(c=>c==='query_native_set_piece').length;
  await routine.selectOption('free-kick-attack');
  await expect.poll(()=>calls.filter(c=>c==='query_native_set_piece').length).toBeGreaterThan(beforeSlow);
  await routine.selectOption('throw-in-defend');
  await expect(setPieces.getByRole('combobox',{name:'Choose specialist · Aerial marker',exact:true})).toBeVisible();
  await expect(setPieces.getByText('Specialists assigned',{exact:true})).toBeVisible();
  await expect(setPieces.getByRole('combobox',{name:'Choose specialist · Free-kick taker',exact:true})).toHaveCount(0);
  await setPieces.screenshot({path:testInfo.outputPath('native-set-piece-dark-en.png')});
  const piecesDark=await new AxeBuilder({page}).include('.set-piece-planner').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(piecesDark.violations.map(v=>v.id)).toEqual([]);
  await workspace.getByRole('button',{name:'Plan B',exact:true}).click();
  await expect(routine).toHaveValue('corner-attack');
  await workspace.getByRole('button',{name:'Plan A',exact:true}).click();
  await expect(routine).toHaveValue('corner-attack');
  await expect(setPieces.getByText('Specialists assigned',{exact:true})).toBeVisible();

  await workspace.getByRole('tab',{name:'Adjust squad'}).click();
  await workspace.getByRole('button',{name:'Search',exact:true}).click();
  await expect(workspace.getByRole('region',{name:'Squad candidates'})).toBeVisible();
  await workspace.screenshot({path:testInfo.outputPath('native-constraints-dark-en.png')});
  const dark=await new AxeBuilder({page}).include('.native-squad-constraints').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(dark.violations.map(v=>v.id)).toEqual([]);
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'VI Switch language to Vietnamese',exact:true}).click();
  await expect(workspace.getByRole('region',{name:'Ứng viên đội hình'})).toBeVisible();
  await workspace.screenshot({path:testInfo.outputPath('native-constraints-light-vi.png')});
  const light=await new AxeBuilder({page}).include('.native-squad-constraints').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(light.violations.map(v=>v.id)).toEqual([]);
  await workspace.getByRole('tab',{name:'Phòng phân tích chiến thuật',exact:true}).click();
  await expect(workspace.getByRole('region',{name:'Chẩn đoán chiến thuật'})).toBeVisible();
  await workspace.locator('.tactical-lab').screenshot({path:testInfo.outputPath('native-tactical-light-vi.png')});
  const tacticalLight=await new AxeBuilder({page}).include('.tactical-lab').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(tacticalLight.violations.map(v=>v.id)).toEqual([]);
  await workspace.getByRole('tab',{name:'Tình huống cố định',exact:true}).click();
  await expect(setPieces.getByText('Đã phân công chuyên biệt',{exact:true})).toBeVisible();
  await setPieces.screenshot({path:testInfo.outputPath('native-set-piece-light-vi.png')});
  const piecesLight=await new AxeBuilder({page}).include('.set-piece-planner').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
  expect(piecesLight.violations.map(v=>v.id)).toEqual([]);
});
