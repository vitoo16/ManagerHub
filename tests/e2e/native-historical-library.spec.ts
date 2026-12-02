import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { createHash } from 'node:crypto';
import profile from '../../packages/domain/src/fm2013-live-profile.json' with { type: 'json' };
import { parseFm2013LiveCapture } from '../../packages/domain/src/live-snapshot';
import { createHistoricalSnapshotRecord, parseHistoricalSnapshotRecord, toHistoricalSnapshotSummary,
  type HistoricalSnapshotMode as Mode, type HistoricalSnapshotRecord as SnapshotRecord,
  type HistoricalSnapshotSummary as Summary } from '../../packages/domain/src/historical-live-snapshot';

function wire(passing=75) {
  const person={nativeId:42,firstName:'Synthetic',lastName:'Player',attributeBytes:profile.attributes.map(a=>a.key==='passing'?passing:75),
    positionBytes:profile.positions.map(()=>0),birthDateBytes:[59,0,208,7],primaryNation:{nativeId:88,name:'Synthetic Nation'},
    club:{nativeId:77,name:'Synthetic Club',relation:'player_team_pointer'}};
  return JSON.stringify({schema:profile.schema,profileVersion:profile.profileVersion,target:{pid:101,arch:'ia32',pointerSize:4,
    imagePath:'C:\\Games\\FM2013\\fm.exe',binarySha256:profile.binarySha256},gameDateBytes:[59,0,209,7],
    passes:['player','playerStaff'].map((nativeKind,i)=>({nativeKind,imageTypeMetadataVerified:true,
      coverage:{bytesScanned:4096,matches:i?0:1,rejected:0,duplicates:0,faultCount:0,stopReason:null,selectedMappingsExhausted:true,elapsedMs:20},
      records:i?[]:[person]}))});
}
function fixture(mode:Mode,id:string,label:string,passing:number) {
  const raw=wire(passing),capturedAt='2026-10-31T09:00:00.000Z';
  const capture=parseFm2013LiveCapture(raw,{snapshotId:id,careerId:label,capturedAt,mode});
  if (capture.status==='rejected') throw new Error(capture.diagnostics.join(' '));
  return createHistoricalSnapshotRecord(capture,{fileName:id+'.json',sourceSize:Buffer.byteLength(raw),
    sourceSha256:createHash('sha256').update(raw).digest('hex'),importedAt:capturedAt});
}
const originals=[fixture('realism','older','Older career',75),fixture('editor','older','Older career',75),
  fixture('realism','newer','Newer career',80),fixture('editor','newer','Newer career',80)];
const modes:Mode[]=['realism','editor'];
const list=originals.map(toHistoricalSnapshotSummary);
async function seed(page:Page) {
  await page.goto('/#/architecture');
  await page.evaluate(({originals,list})=>new Promise<void>((resolve,reject)=>{
    const request=indexedDB.open('managerhub-local',4);
    const names=['historical-realism-snapshots','historical-realism-summaries','historical-editor-snapshots','historical-editor-summaries','untouched'];
    request.onupgradeneeded=()=>{
      for(const name of names) request.result.createObjectStore(name,{keyPath:'id'});
    };
    request.onerror=()=>reject(request.error);
    request.onsuccess=()=>{
      const db=request.result,tx=db.transaction(names,'readwrite');
      originals.forEach(r=>tx.objectStore('historical-'+r.mode+'-snapshots').put(r));
      list.forEach(s=>tx.objectStore('historical-'+s.mode+'-summaries').put(s));
      tx.objectStore('untouched').put({id:'keep',value:'unchanged'});
      tx.oncomplete=()=>{db.close();resolve();};tx.onerror=()=>{db.close();reject(tx.error);};
    };
  }),{originals,list});
}

type Args={mode:Mode;expected?:string;id?:string;raw?:string;token?:string;primaryToken?:string;realismToken?:string|null;
  legacy?:Summary|null;action?:{kind:string;summaries?:Summary[]}};
async function host(page:Page,options:{failCopy?:boolean;failRead?:boolean;badAck?:boolean;locale?:'en'|'vi';badOpen?:boolean}={}) {
  const entries=new Map<string,SnapshotRecord>(),staged=new Map<Mode,{token:string;record:SnapshotRecord}>();
  const initialized={realism:false,editor:false},pending:{realism:Summary[];editor:Summary[]}={realism:[],editor:[]};
  let revision=0,failCopy=!!options.failCopy,failRead=!!options.failRead,badAck=!!options.badAck,badOpen=!!options.badOpen;
  const calls:Array<{cmd:string;mode:Mode;id?:string;kind?:string;legacy?:string;raw?:string}>=[];
  const token=()=>revision.toString(16).padStart(64,'0');
  const summaries=(mode:Mode)=>[...entries.values()].filter(r=>r.mode===mode).map(toHistoricalSnapshotSummary);
  const snapshot=(mode:Mode)=>({exists:revision>0,initialized:initialized[mode],token:token(),items:summaries(mode),pending:pending[mode]});
  await page.exposeFunction('__historyHost',(cmd:string,args:Args)=>{
    const mode=args.mode;
    calls.push({cmd,mode,id:args.id,kind:args.action?.kind,legacy:args.legacy?.id,raw:args.raw});
    if(cmd==='read_native_historical_library') {
      if(failRead)throw new Error('io');
      return snapshot(mode);
    }
    if(cmd==='open_native_historical_snapshot') {
      if(badOpen){badOpen=false;return JSON.stringify(originals[1]);}
      const found=entries.get(mode+':'+args.id);
      return found?JSON.stringify(found):null;
    }
    if(args.expected!==token())throw new Error('storage_conflict');
    if(cmd==='change_native_historical_library') {
      if(args.action?.kind==='begin') {if(initialized[mode])throw new Error('conflict');initialized[mode]=true;pending[mode]=args.action.summaries??[];}
      else {pending[mode]=[];}
      staged.clear();revision++;return snapshot(mode);
    }
    if(cmd==='stage_native_historical_snapshot') {
      const record=parseHistoricalSnapshotRecord(JSON.parse(args.raw!));
      if(record.mode!==mode)throw new Error('wrong mode');
      const stamp=createHash('sha256').update(args.raw!).digest('hex');
      staged.set(mode,{token:stamp,record});return stamp;
    }
    if(cmd==='abort_native_historical_snapshot'){if(staged.get(mode)?.token===args.token)staged.delete(mode);return;}
    if(cmd==='remove_native_historical_snapshot'){
      for(const m of modes)entries.delete(m+':'+args.id);
      revision++;return snapshot(mode);
    }
    if(cmd==='commit_native_historical_snapshot') {
      const primary=staged.get(mode);if(!primary||primary.token!==args.primaryToken)throw new Error('stage mismatch');
      if(failCopy&&args.legacy?.id==='newer'){failCopy=false;throw new Error('io');}
      if(!initialized[mode])throw new Error('not initialized');
      const duplicate=summaries(mode).find(row=>row.sourceSha256===primary.record.sourceSha256);
      const existing=summaries('realism').find(row=>row.sourceSha256===primary.record.sourceSha256);
      let status='saved',summary=toHistoricalSnapshotSummary(primary.record);
      if(duplicate){status='duplicate';summary=duplicate;}
      else {
        if(mode==='editor'&&!existing) {
          const r=staged.get('realism');if(!r||r.token!==args.realismToken||r.record.id!==primary.record.id)throw new Error('pair mismatch');
          entries.set('realism:'+r.record.id,r.record);
        } else if(mode==='editor') status='upgraded';
        entries.set(mode+':'+primary.record.id,primary.record);
      }
      if(args.legacy) pending[mode]=pending[mode].filter(row=>row.id!==args.legacy?.id);
      staged.clear();if(status!=='duplicate'||args.legacy)revision++;
      if(badAck){badAck=false;return {status,summary:{...summary,mode:mode==='editor'?'realism':'editor'}};}
      return {status,summary};
    }
    throw new Error('Unexpected historical command: '+cmd);
  });
  await page.addInitScript(({locale})=>{
    const audit:string[]=[];
    for(const name of ['get','getAll','getAllKeys','put','add','delete','clear'] as const){
      const original=IDBObjectStore.prototype[name];
      Object.defineProperty(IDBObjectStore.prototype,name,{value:function(this:IDBObjectStore,...args:unknown[]){
        if(this.name.startsWith('historical-'))audit.push(this.name+':'+name);
        return Reflect.apply(original,this,args);
      }});
    }
    Object.defineProperty(window,'__historyAudit',{value:audit});
    Object.defineProperty(window,'isTauri',{value:true});
    Object.defineProperty(window,'__TAURI_EVENT_PLUGIN_INTERNALS__',{value:{unregisterListener:()=>undefined}});
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{transformCallback:()=>1,invoke:async(command:string,args:object={})=>{
      if(command==='read_native_preferences')return {schema:'managerhub.preferences.v1',theme:locale==='vi'?'light':'dark',glass:'on',locale};
      if(command==='write_native_preferences')return (args as {value:unknown}).value;
      if(command==='selected_save')return null;
      if(command==='read_native_inspections')return {token:'0'.repeat(64),records:[]};
      if(command==='plugin:event|listen')return 1;
      if(command==='plugin:event|unlisten')return;
      if(command.includes('native_historical'))return (window as unknown as {__historyHost:(cmd:string,args:object)=>Promise<unknown>}).__historyHost(command,args);
      throw new Error('Unexpected command: '+command);
    }}});
  },{locale:options.locale??'en'});
  return {calls,entries,snapshot,enableReads:()=>{failRead=false;}};
}
const audit=(page:Page)=>page.evaluate(()=>(window as unknown as {__historyAudit:string[]}).__historyAudit.slice());
const notice=(page:Page)=>page.getByRole('region',{name:'Previous historical snapshots'});
const rows=(page:Page)=>page.locator('.historical-snapshot-row');
async function start(page:Page) {await page.goto('/?native=1#/history');await expect(page.getByRole('heading',{name:'Historical snapshots'})).toBeVisible();}
async function importCapture(page:Page,mode:'Editor'|'Realism',passing=75,label='Another career') {
  await page.getByRole('button',{name:mode,exact:true}).click();
  await page.getByLabel('Career label (user-declared)').fill(label);
  await page.getByLabel('Capture time (declared by source workflow)').fill('2026-12-01T09:00');
  await page.locator('input[type=file]').setInputFiles({name:'capture.json',mimeType:'application/json',buffer:Buffer.from(wire(passing))});
  await page.getByRole('button',{name:'Validate and import'}).click();
  await expect(page.getByRole('heading',{name:label})).toBeVisible();
}

test('Realism preview only reads Realism summaries/keys; explicit copy leaves both previous stores unchanged',async({page})=>{
  await seed(page);const s=await host(page);await start(page);
  await expect(notice(page)).toBeVisible();
  await notice(page).locator('summary').click();await expect(notice(page).getByText('older.json')).toBeVisible();
  expect(s.calls.length).toBeGreaterThan(0);
  expect(s.calls.every(c=>c.cmd==='read_native_historical_library')).toBe(true);
  expect((await audit(page)).sort()).toEqual(['historical-realism-snapshots:getAllKeys','historical-realism-summaries:getAll']);
  await notice(page).getByRole('button',{name:'Copy previous snapshots'}).click();
  await expect(rows(page)).toHaveCount(2);await expect(notice(page)).toHaveCount(0);
  expect(s.entries.size).toBe(2);
  expect(s.calls.every(c=>c.mode==='realism')).toBe(true);
  expect((await audit(page)).every(a=>a.startsWith('historical-realism-')&&!/:(put|add|delete|clear)$/.test(a))).toBe(true);
  await rows(page).first().getByRole('button',{name:'Open',exact:true}).click();
  await expect(page.getByRole('button',{name:'Saved on this device'})).toBeDisabled();
  await page.getByRole('button',{name:'Editor',exact:true}).click();
  await expect(notice(page)).toBeVisible();
  await notice(page).getByRole('button',{name:'Copy previous snapshots'}).click();
  await expect(rows(page)).toHaveCount(2);
  expect(s.entries.size).toBe(4);
  expect(s.entries.get('realism:older')).toEqual(originals[0]);
  expect(s.entries.get('editor:older')).toEqual(originals[1]);
  expect(s.calls.filter(c=>c.cmd==='commit_native_historical_snapshot'&&c.mode==='editor')).toHaveLength(2);
  await page.reload();
  await expect(rows(page)).toHaveCount(2);
  expect(await audit(page)).toEqual([]);
});

test('Editor copy pairs separately then resumes after failed commit, Realism can deduplicate later',async({page})=>{
  await seed(page);const s=await host(page,{failCopy:true});await start(page);
  await page.getByRole('button',{name:'Editor',exact:true}).click();
  await expect(notice(page)).toBeVisible();
  await notice(page).getByRole('button',{name:'Copy previous snapshots'}).click();
  await expect(page.getByRole('alert')).toContainText('Could not access the device historical library');
  expect(s.snapshot('editor').pending.map(x=>x.id)).toContain('newer');
  await page.reload();await page.getByRole('button',{name:'Editor',exact:true}).click();
  await expect(notice(page).getByRole('button',{name:'Resume snapshot copy'})).toBeVisible();
  await notice(page).getByRole('button',{name:'Resume snapshot copy'}).click();
  await expect(rows(page)).toHaveCount(2);await expect(notice(page)).toHaveCount(0);
  expect(s.entries.size).toBe(4);
  for (const r of originals) expect(s.entries.get(r.mode+':'+r.id)).toEqual(r);
  await page.getByRole('button',{name:'Realism',exact:true}).click();await expect(notice(page)).toBeVisible();
  await notice(page).getByRole('button',{name:'Copy previous snapshots'}).click();
  await expect(notice(page)).toHaveCount(0);await expect(rows(page)).toHaveCount(2);
  expect(s.entries.size).toBe(4);
});

test('native fresh explicit save, duplicate, upgrade, comparison, paired delete, no IndexedDB write',async({page})=>{
  const s=await host(page);await start(page);
  await expect(page.getByText('No historical snapshots saved')).toBeVisible();
  expect(s.calls.length).toBeGreaterThan(0);
  expect(s.calls.every(c=>c.cmd==='read_native_historical_library')).toBe(true);
  await importCapture(page,'Realism',75,'Canonical career');
  await page.getByRole('button',{name:'Save snapshot locally'}).click();
  await expect(page.getByRole('button',{name:'Saved on this device'})).toBeDisabled();
  const original=[...s.entries.values()][0]!;
  await importCapture(page,'Editor',75,'New label');
  await page.getByRole('button',{name:'Save snapshot locally'}).click();
  await expect(page.getByText('Editor projection added to the existing Realism snapshot.',{exact:false})).toBeVisible();
  expect(s.entries.get('realism:'+original.id)).toEqual(original);
  await importCapture(page,'Editor',80,'Second capture');
  await page.getByRole('button',{name:'Save snapshot locally'}).click();
  await expect(rows(page)).toHaveCount(2);
  await importCapture(page,'Editor',80,'Duplicate label');
  await page.getByRole('button',{name:'Save snapshot locally'}).click();
  await expect(page.getByText('This source capture is already saved', {exact:false})).toBeVisible();
  await expect(rows(page)).toHaveCount(2);
  await page.getByRole('tab',{name:'Compare historical observations'}).click();
  await page.getByLabel('Second saved snapshot').selectOption({index:1});
  await page.getByLabel('Second snapshot players').getByRole('button',{name:/Synthetic Player/}).click();
  await page.locator('.historical-comparison').getByRole('checkbox').check();
  await expect(page.locator('.historical-comparison-table').first().getByRole('row').filter({hasText:'Passing'})).toContainText('-1');
  await page.getByRole('button',{name:'Realism',exact:true}).click();
  await page.getByLabel('Second saved snapshot').selectOption({index:1});
  await page.getByLabel('Second snapshot players').getByRole('button',{name:/Synthetic Player/}).click();
  await page.locator('.historical-comparison').getByRole('checkbox').check();
  await expect(page.locator('.historical-comparison-table').first().getByRole('row').filter({hasText:'Passing'})).toContainText('Unknown / hidden');
  await rows(page).first().getByRole('button',{name:'Delete',exact:true}).click();
  await rows(page).first().getByRole('button',{name:'Confirm delete'}).click();
  await expect(rows(page)).toHaveCount(1);
  expect(s.entries.size).toBe(2);
  expect(await audit(page)).toEqual([]);
  const commands=s.calls.filter(c=>c.cmd==='stage_native_historical_snapshot');
  expect(commands.every(c=>!!c.raw)).toBe(true);
});

test('native read failure is fail-closed; no legacy probe until retry',async({page})=>{
  await seed(page);const s=await host(page,{failRead:true});await start(page);
  await expect(page.getByRole('alert')).toContainText('Could not access the device historical library');
  expect(await audit(page)).toEqual([]);
  s.enableReads();await page.getByRole('button',{name:'Retry device library'}).click();
  await expect(notice(page)).toBeVisible();
  await notice(page).getByRole('button',{name:'Keep device library without copying'}).click();
  await expect(notice(page)).toHaveCount(0);
  expect(s.entries.size).toBe(0);
  expect((await audit(page)).every(a=>a.endsWith(':getAll')||a.endsWith(':getAllKeys'))).toBe(true);
});

test('invalid native save acknowledgement never marks current import saved',async({page})=>{
  await host(page,{badAck:true});await start(page);
  await importCapture(page,'Realism',75);
  await page.getByRole('button',{name:'Save snapshot locally'}).click();
  await expect(page.getByRole('alert')).toContainText('The historical library changed');
  await expect(page.getByRole('button',{name:'Saved on this device'})).toHaveCount(0);
  await page.getByRole('button',{name:'Retry device library'}).click();
  await expect(rows(page)).toHaveCount(1);
});

test('Vietnamese light migration notice remains accessible at desktop/mobile widths',async({page},testInfo)=>{
  await seed(page);await host(page,{locale:'vi'});await page.goto('/?native=1#/history');
  const panel=page.getByRole('region',{name:'Snapshot lịch sử trước đây'});
  await expect(panel).toBeVisible();await panel.locator('summary').click();
  await expect(panel.getByText('older.json')).toBeVisible();
  const result=await new AxeBuilder({page}).include('.historical-migration').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(result.violations).toEqual([]);
  expect(await panel.evaluate(el=>el.scrollWidth<=el.clientWidth+2)).toBe(true);
  await panel.screenshot({path:testInfo.outputPath('migration-notice.png')});
});

test('wrong-mode payload from native host is not displayed in Realism',async({page})=>{
  await host(page,{badOpen:true});await start(page);
  await importCapture(page,'Realism',75);
  await page.getByRole('button',{name:'Save snapshot locally'}).click();
  await expect(rows(page)).toHaveCount(1);
  await rows(page).first().getByRole('button',{name:'Open',exact:true}).click();
  await expect(page.getByRole('alert')).toContainText('The historical library changed');
  await expect(page.getByText('Synthetic Nation',{exact:true})).toHaveCount(0);
  expect(await audit(page)).toEqual([]);
});
