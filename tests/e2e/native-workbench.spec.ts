import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { ATTRIBUTE_LABELS } from '../../packages/domain/src/player-import';
import { analyzeRoles } from '../../packages/domain/src/player-analysis';
import { HIDDEN_KEYS, POSITION_KEYS } from '../../apps/web/src/features/player-attribute-fields';
import type { NativeSourceSelection } from '../../apps/web/src/features/native-desktop/native-contract';

const positions=Object.fromEntries(POSITION_KEYS.map(key=>[key,10]));
const ordinary=Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).map(key=>[key,10]));
const hiddenPlaying=Object.fromEntries(HIDDEN_KEYS.map(field=>[field.key,10]));
const players=[
  {uid:1001,rowId:1,name:'Primary Player',clubUid:9001,clubName:'Native Athletic',attributes:{...ordinary,passing:18}},
  {uid:1002,rowId:2,name:'Slow Candidate',clubUid:9001,clubName:'Native Athletic',attributes:{...ordinary,passing:6}},
  {uid:1003,rowId:3,name:'Outside Candidate',clubUid:9002,clubName:'River Club',attributes:{...ordinary,passing:12}}
];
const roleRows=players.map(player=>analyzeRoles({attributes:player.attributes}));
const editorRoleRows=players.map(player=>analyzeRoles({attributes:player.uid===1001?{...player.attributes,passing:4}:player.attributes}));
const selection:NativeSourceSelection={
  id:'1',sessionId:'1',context:{mode:'realism',managedClub:{uid:9001,name:'Native Athletic',playerCount:2}},
  draftPending:false,draft:null,source:{
    fileName:'native-career.fm',path:'C:/native-career.fm',sha256:'a'.repeat(64),size:1000,compressed:true,memberCount:3,
    summary:{databaseLabel:'Synthetic',gameVersion:'13.3.3f359652',gameDate:'2014-03-01'},
    database:{gameDbVersion:0x774,headerGameDate:'2014-03-01',checksumVerified:false,
      counts:{players:3,staff:1,humans:0,clubs:2,teams:0,stadiums:0,nations:0,competitions:0,cities:0,awards:0,
        injuries:0,derbies:0,currencies:0,languages:0,totalPersons:4}},
    managedHumans:[],languageDb:null,writeCapability:false
  }
};
type Audit={command:string;args:Record<string,unknown>};
async function installHost(page:Page,staged=false) {
  await page.addInitScript(({selection,players,positions,hiddenPlaying,roleRows,editorRoleRows,staged})=>{
    let active:NativeSourceSelection|null=selection;
    let revision=1;
    const audit:Audit[]=[];
    const completed:number[]=[];
    Object.assign(window,{__mhWorkbenchAudit:audit,__mhWorkbenchCompleted:completed});
    Object.defineProperty(window,'isTauri',{value:true});
    Object.defineProperty(window,'__TAURI_EVENT_PLUGIN_INTERNALS__',{value:{unregisterListener:()=>undefined}});
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{
      transformCallback:()=>1,invoke:async(command:string,args:Record<string,unknown>={})=>{
        audit.push({command,args});
        if(command==='plugin:event|listen')return 1;
        if(command==='plugin:event|unlisten')return;
        if(command==='read_native_preferences')return {schema:'managerhub.preferences.v1',theme:'dark',glass:'on',locale:'en'};
        if(command==='write_native_preferences')return args.value;
        if(command==='read_native_inspections')return {token:'0'.repeat(64),records:[]};
        if(command==='read_native_player_library')return {token:'0'.repeat(64),items:[],pending:[]};
        if (command === 'native_recovery_status' || command === 'refresh_native_recovery') return {state:'not_initialized'};
        if(command==='selected_save')return active;
        if(command==='pick_save'){
          const id=String(++revision);
          active={...selection,id,sessionId:id,context:{mode:'realism',managedClub:null},
            source:{...selection.source,fileName:'second-career.fm',path:'C:/second-career.fm',sha256:'b'.repeat(64),
              summary:null,database:{...selection.source.database,headerGameDate:null}}};
          return active;
        }
        if(!active||active.id!==args.id)throw 'stale_selection';
        if(command==='close_selected'){active=null;return;}
        if(command==='set_native_context'){
          const mode=args.mode as 'editor'|'realism';
          active={...active,id:String(++revision),context:{mode,managedClub:args.managedClubUid===null?null:selection.context.managedClub},
            draftPending:mode==='editor'&&staged,
            draft:mode==='editor'?{changedFields:staged?1:0,undoCount:staged?1:0,redoCount:0,historyTruncated:false}:null};
          return active;
        }
        const id=active.id;const mode=active.context.mode;
        if(command==='query_native_people'){
          const query=args.query as {search:string;clubUid:number|null;sort:string};
          const matching=players.filter(p=>(query.clubUid===null||p.clubUid===query.clubUid)&&
            (!query.search||p.name.toLowerCase().includes(query.search.toLowerCase())||String(p.uid)===query.search));
          if(query.sort==='name_asc')matching.sort((a,b)=>a.name.localeCompare(b.name));
          return {id,kind:'player',total:matching.length,offset:args.offset,query,records:matching.slice(Number(args.offset),Number(args.offset)+Number(args.limit)).map(p=>({
            identity:{uid:p.uid,rowId:p.rowId,name:p.name,clubUid:p.clubUid},personKind:'player',calendarAge:24,primaryNationUid:null,primaryNationName:null,
            clubName:p.clubName,weeklyWageGbp:null,contractExpiresAt:null,positionSummary:'MC (C)',marketValueGbp:null,isLoanedIn:false,
            parentClubUid:null,parentClubName:null,squadNumber:null
          }))};
        }
        if(command==='query_native_detail'){
          const p=players.find(item=>item.uid===args.uid);
          if(!p||args.kind!=='player')throw 'invalid_query';
          if(p.uid===1002)await new Promise(resolve=>setTimeout(resolve,650));
          completed.push(p.uid);
          return {id,kind:'player',mode,record:{
            identity:{uid:p.uid,rowId:p.rowId,name:p.name,clubUid:p.clubUid},personTag:2,
            firstName:p.name.split(' ')[0],lastName:p.name.split(' ')[1],commonName:null,fullName:p.name,
            primaryNationName:null,clubName:p.clubName,clubShortName:p.clubName,birthDate:null,calendarAge:24,
            teamType:null,primaryNationUid:null,birthCityUid:null,birthCityName:null,teamUid:null,contract:null,
            positions,attributes:p.attributes,positionSummary:'MC (C)',leftFoot:10,rightFoot:10,heightCm:180,weightKg:75,morale:10,
            marketValueGbp:0,intCaps:0,intGoals:0,isLoanedIn:false,parentClubUid:null,parentClubName:null,
            ...(mode==='editor'?{private:{actualCa:187,potentialAbility:199,homeReputation:100,currentReputation:200,worldReputation:300,hiddenPlaying,personality:null}}:{})
          }};
        }
        if(command==='query_native_role_fits'){
          if(args.target!==null)throw 'invalid_query';
          const index=players.findIndex(p=>p.uid===args.uid);
          if(index<0)throw 'invalid_query';
          return {id,uid:args.uid,target:null,roles:(mode==='editor'&&staged?editorRoleRows:roleRows)[index]};
        }
        throw new Error('Unexpected command: '+command);
      }
    }});
  },{selection,players,positions,hiddenPlaying,roleRows,editorRoleRows,staged});
}
async function commands(page:Page):Promise<Audit[]> {
  return page.evaluate(()=>(window as unknown as {__mhWorkbenchAudit:Audit[]}).__mhWorkbenchAudit);
}

test('native overview uses only active index metadata, reacts to scope/mode and restores browser overview on close',async({page},testInfo)=>{
  await installHost(page);
  await page.goto('/');
  const overview=page.locator('.native-career-overview');
  await expect(overview.getByRole('heading',{name:'Career overview'})).toBeVisible();
  await expect(overview).toContainText('native-career.fm');
  await expect(overview).toContainText('2014-03-01');
  await expect(overview).toContainText('Native Athletic');
  await expect(overview.locator('dd').nth(3)).toHaveText('2');
  await expect(overview.locator('.stat-card').filter({hasText:'Players'})).toContainText('3');
  await expect(overview.getByRole('button',{name:'Open Classic Editor'})).toHaveCount(0);
  await expect(page.getByText('Current player list',{exact:true})).toHaveCount(0);
  await expect(page.getByRole('button',{name:'Import player list'})).toHaveCount(0);
  expect((await commands(page)).filter(row=>row.command==='read_native_player_library'||row.command.startsWith('query_native_'))).toEqual([]);
  const scan=await new AxeBuilder({page}).include('.native-career-overview').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(scan.violations).toEqual([]);
  await overview.screenshot({path:testInfo.outputPath('native-overview-dark-en.png')});
  const panel=page.locator('.native-save-selection');
  await panel.getByRole('button',{name:'All clubs'}).click();
  await expect(overview.locator('dd').nth(3)).toHaveText('3');
  await panel.getByRole('button',{name:'Editor mode'}).click();
  await expect(overview.getByRole('button',{name:'Open Classic Editor'})).toBeVisible();
  await expect(overview).toContainText('Native draft fields: 0');
  await overview.getByRole('button',{name:'Open Classic Editor'}).click();
  await expect(page.getByRole('heading',{name:'Classic Editor'})).toBeVisible();
  await page.goto('/#/architecture');
  await expect(page.getByRole('region',{name:'Appearance backup'})).toBeVisible();
  await expect(page.getByText('Native session active. Close it to use browser-only modules during migration.')).toHaveCount(0);
  await page.goto('/#/overview');
  await expect(overview).toContainText('native-career.fm');
  expect((await commands(page)).filter(row=>row.command==='pick_save')).toEqual([]);
  await panel.getByRole('button',{name:'Close selected file'}).click();
  await expect(overview).toHaveCount(0);
  await expect(page.getByRole('heading',{name:'Continue where you left off'})).toBeVisible();
  await panel.getByRole('button',{name:'Open local .fm'}).click();
  await expect(overview).toContainText('second-career.fm');
  await expect(overview).not.toContainText('native-career.fm');
  await expect(overview).not.toContainText('2014-03-01');
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'Switch language to Vietnamese'}).click();
  await expect(overview.getByRole('heading',{name:'Tổng quan sự nghiệp'})).toBeVisible();
  await expect(overview).toContainText('second-career.fm');
  await overview.screenshot({path:testInfo.outputPath('native-overview-light-vi.png')});
  const light=await new AxeBuilder({page}).include('.native-career-overview').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(light.violations).toEqual([]);
});

test('native player compare uses bounded same-save queries, discards late detail and clears comparison on mode switch',async({page},testInfo)=>{
  await installHost(page,true);
  await page.goto('/');
  await page.locator('.native-career-overview').getByRole('button',{name:'Open Player Lab'}).click();
  const panel=page.locator('.native-save-selection');
  await panel.getByRole('button',{name:'Primary Player',exact:true}).click();
  await panel.getByRole('button',{name:'Compare',exact:true}).click();
  const compare=panel.getByRole('region',{name:'Head-to-head analysis'});
  const picker=compare.getByLabel('Comparison player');
  await expect(picker.locator('option[value="1003"]')).toHaveCount(1);
  await expect(picker.locator('option[value="1001"]')).toHaveCount(0);
  await compare.getByLabel('Filter by managed club').check();
  await expect(picker.locator('option[value="1003"]')).toHaveCount(0);
  await expect(picker.locator('option[value="1002"]')).toHaveCount(1);
  await compare.getByLabel('Filter by managed club').uncheck();
  await expect(picker.locator('option[value="1003"]')).toHaveCount(1);
  await picker.selectOption('1002');
  await expect.poll(async()=>(await commands(page)).some(row=>row.command==='query_native_detail'&&row.args.uid===1002)).toBe(true);
  await picker.selectOption('1003');
  const table=compare.getByRole('table',{name:'Observed player attribute comparisons'});
  await expect(table.getByRole('columnheader',{name:'Outside Candidate'})).toBeVisible();
  const passing=table.getByRole('row').filter({hasText:'Passing'});
  await expect(passing.getByRole('cell')).toHaveText(['18','12']);
  await expect.poll(()=>page.evaluate(()=>(window as unknown as {__mhWorkbenchCompleted:number[]}).__mhWorkbenchCompleted)).toContain(1002);
  await expect(table.getByRole('columnheader',{name:'Outside Candidate'})).toBeVisible();
  await expect(table.getByRole('columnheader',{name:'Slow Candidate'})).toHaveCount(0);
  await expect(table.locator('tbody tr')).toHaveCount(12);
  const scan=await new AxeBuilder({page}).include('.native-compare-active').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(scan.violations).toEqual([]);
  await compare.screenshot({path:testInfo.outputPath('native-compare.png')});
  await compare.getByRole('tab',{name:'Role fit'}).click();
  const roles=compare.getByRole('table',{name:'Role fit comparisons'});
  await expect(roles).toBeVisible();
  const own=roleRows[0]![0]!;const other=roleRows[2]!.find(row=>row.id===own.id)!;
  await expect(roles.getByRole('row').filter({hasText:own.title}).getByRole('cell')).toHaveText([String(own.score),String(other.score)]);
  const audit=await commands(page);
  expect(audit.filter(row=>row.command==='query_native_role_fits').map(row=>row.args.uid)).toEqual([1001,1003]);
  const searches=audit.filter(row=>row.command==='query_native_people'&&row.args.limit===31);
  expect(searches.length).toBeGreaterThanOrEqual(3);
  expect(searches.every(row=>row.args.offset===0&&row.args.id==='1')).toBe(true);
  expect(audit.filter(row=>row.command==='pick_save')).toEqual([]);
  await panel.getByRole('button',{name:'Editor mode'}).click();
  await expect(compare).toHaveCount(0);
  await panel.getByRole('button',{name:'Compare',exact:true}).click();
  await expect(picker).toHaveValue('');
  await expect(picker.locator('option[value="1003"]')).toHaveCount(1);
  await picker.selectOption('1003');
  await expect(table).toBeVisible();
  await expect(compare).not.toContainText('187');
  await expect(compare).not.toContainText('199');
  await expect(compare).toContainText('Attribute comparison uses original source values; Role Fit uses staged Editor attributes.');
  await expect(passing.getByRole('cell')).toHaveText(['18','12']);
  await compare.getByRole('tab',{name:'Role fit'}).click();
  const stagedRole=editorRoleRows[0]!.find(row=>row.id==='deep-playmaker')!;
  const originalRole=roleRows[0]!.find(row=>row.id===stagedRole.id)!;
  expect(stagedRole.score).not.toEqual(originalRole.score);
  await expect(roles.getByRole('row').filter({hasText:stagedRole.title}).getByRole('cell')).toHaveText([
    String(stagedRole.score),String(roleRows[2]!.find(row=>row.id===stagedRole.id)!.score)
  ]);

  await panel.getByRole('button',{name:'Realism mode'}).click();
  await expect(compare).toHaveCount(0);
  await expect(panel.getByText('Ability & Reputation',{exact:true})).toHaveCount(0);
});

test('native player attribute report reuses source detail with bounded views and explicit Editor provenance',async({page},testInfo)=>{
  await installHost(page,true);
  await page.goto('/');
  await page.locator('.native-career-overview').getByRole('button',{name:'Open Player Lab'}).click();
  const panel=page.locator('.native-save-selection');
  await panel.getByRole('button',{name:'Primary Player',exact:true}).click();
  const tab=panel.getByRole('button',{name:'Attributes',exact:true});
  await expect(tab).toBeVisible();
  const detailBefore=(await commands(page)).filter(row=>row.command==='query_native_detail');
  await tab.click();
  const report=panel.getByRole('region',{name:'Native attribute report'});
  const summary=report.getByRole('table',{name:'Attribute group summary'});
  await expect(summary.getByRole('row').filter({hasText:'Technical'}).getByRole('cell')).toHaveText(['10.6','14/14']);
  await expect(summary.getByRole('row').filter({hasText:'Goalkeeping'}).getByRole('cell')).toHaveText(['10.0','12/12']);
  await expect(report.locator('.insight-line').filter({hasText:'Passing'}).locator('strong')).toHaveText('18');
  await expect(report).not.toContainText('187');
  await expect(report).not.toContainText('199');
  const scan=()=>new AxeBuilder({page}).include('.native-attribute-report').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect((await scan()).violations).toEqual([]);
  await report.screenshot({path:testInfo.outputPath('native-attribute-overview-dark-en.png')});
  await report.getByRole('tab',{name:'Attribute table'}).click();
  await report.getByLabel('Attribute group',{exact:true}).selectOption('all');
  await report.getByLabel('Sort highest first').check();
  await expect(report).toContainText('48 of 48 attributes observed');
  await expect(report.locator('.mh-attribute-row')).toHaveCount(14);
  await expect(report.locator('.mh-attribute-row').first()).toContainText('Passing');
  await expect(report.locator('.mh-attribute-row').first().locator('dd')).toHaveText('18');
  await expect(report.getByRole('group',{name:'Attribute page'})).toContainText('1 / 4');
  await report.getByRole('button',{name:'Next attributes'}).click();
  await expect(report.getByRole('group',{name:'Attribute page'})).toContainText('2 / 4');
  await report.getByRole('button',{name:'Next attributes'}).click();
  await report.getByRole('button',{name:'Next attributes'}).click();
  await expect(report.locator('.mh-attribute-row')).toHaveCount(6);
  await expect(report.getByRole('button',{name:'Next attributes'})).toBeDisabled();
  await report.getByLabel('Attribute group',{exact:true}).selectOption('Goalkeeping');
  await expect(report.locator('.mh-attribute-row')).toHaveCount(12);
  expect((await scan()).violations).toEqual([]);
  await report.locator('.scout-panel').screenshot({path:testInfo.outputPath('native-attribute-table-dark-en.png')});
  expect((await commands(page)).filter(row=>row.command==='query_native_detail')).toEqual(detailBefore);
  expect((await commands(page)).filter(row=>row.command==='query_native_role_fits'||row.command==='pick_save')).toEqual([]);
  await panel.getByRole('button',{name:'Editor mode'}).click();
  await expect(report).toHaveCount(0);
  await tab.click();
  await expect(report).toContainText('This report shows original source attributes, not staged Editor changes.');
  await expect(summary.getByRole('row').filter({hasText:'Technical'}).getByRole('cell')).toHaveText(['10.6','14/14']);
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'Switch language to Vietnamese'}).click();
  const localized=panel.getByRole('region',{name:'Báo cáo chỉ số native'});
  await expect(localized).toContainText('Báo cáo hiển thị chỉ số gốc');
  expect((await scan()).violations).toEqual([]);
  await localized.screenshot({path:testInfo.outputPath('native-attribute-overview-light-vi.png')});
  expect(await localized.evaluate(element=>element.scrollWidth<=element.clientWidth+1)).toBe(true);
});

test('native workspace motion survives repeated navigation and respects reduced motion', async ({page}) => {
  await installHost(page);
  await page.emulateMedia({reducedMotion:'no-preference'});
  const warnings:string[]=[];
  page.on('console',message=>{
    if(message.type()==='warning'&&/GSAP target .*not found/u.test(message.text())) warnings.push(message.text());
  });
  await page.goto('/#/saves');
  const target=page.locator('main [data-animate="workspace"]');
  const title=target.locator('.page-title h1');
  await expect(title).toHaveText('Save Library');
  await target.evaluate(node=>{
    (node as HTMLElement).style.setProperty('--motion-test','retained');
    const transforms:string[]=[];
    Object.assign(window,{__mhWorkspaceTransforms:transforms});
    new MutationObserver(()=>{
      const transform=(node as HTMLElement).style.transform;
      if(transform) transforms.push(transform);
    }).observe(node,{attributes:true,attributeFilter:['style']});
  });
  const transforms=()=>page.evaluate(()=>(window as unknown as {__mhWorkspaceTransforms:string[]}).__mhWorkspaceTransforms.length);
  await page.goto('/#/players');
  await expect(title).toHaveText('Player Lab');
  await expect.poll(transforms).toBeGreaterThan(0);
  await expect.poll(()=>target.evaluate(node=>(node as HTMLElement).style.transform)).toBe('');
  await expect(target).toHaveCSS('--motion-test','retained');

  // Interrupt in-flight transitions without reopening or replacing the shared career.
  for(let i=0;i<50;i++){
    await page.goto(i%2===0?'/#/saves':'/#/players');
    await expect(title).toHaveText(i%2===0?'Save Library':'Player Lab');
  }
  await expect.poll(()=>target.evaluate(node=>(node as HTMLElement).style.transform)).toBe('');
  await expect(target).toHaveCSS('--motion-test','retained');

  await page.emulateMedia({reducedMotion:'reduce'});
  await expect.poll(()=>page.evaluate(()=>window.matchMedia('(prefers-reduced-motion: reduce)').matches)).toBe(true);
  const before=await transforms();
  await page.goto('/#/saves');
  await expect(title).toHaveText('Save Library');
  // Two frames allow the deferred callback to execute if the media preference was ignored.
  await page.evaluate(()=>new Promise<void>(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve()))));
  expect(await transforms()).toBe(before);
  await expect(target).toHaveCSS('--motion-test','retained');
  await page.goto('/#/overview');
  await expect(page.locator('.native-career-overview')).toContainText('native-career.fm');
  expect((await commands(page)).filter(row=>row.command==='pick_save')).toEqual([]);
  expect(warnings).toEqual([]);
});
