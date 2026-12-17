import { installNativeExportMock, nativeExport, type NativeExportWindow } from './helpers/native-export';
import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { encodePlayerArchive, portablePlayerRecordFromValue } from '../../packages/domain/src/player-archive';
import { parsePlayerExport } from '../../packages/domain/src/player-import';
import { makeSavedPlayerExport, summarizeSavedExport, type SavedPlayerExportSummary as Summary } from '../../packages/domain/src/player-library';
import { squadDatasetSha256 } from '../../packages/domain/src/squad-plan-library';

const date='2026-12-01T13:10:00.000Z';
const records=[
  makeSavedPlayerExport(parsePlayerExport('Name,Position,Passing,Finishing\nAlpha,ST,11,19','alpha.csv',date),'old-1',date),
  makeSavedPlayerExport(parsePlayerExport('Name,Position,Finishing,Passing\nBravo,MC,13,17','bravo.csv',date),'old-2',date)
];
const summaries=records.map(summarizeSavedExport);
type Snapshot={token:string;items:Summary[];pending:Summary[]};
const hash=(items:Summary[],pending:Summary[])=>createHash('sha256').update(JSON.stringify({items,pending})).digest('hex');
const snap=(items:Summary[],pending:Summary[]):Snapshot=>({token:hash(items,pending),items,pending});

async function seed(page:Page) {
  await page.goto('/#/architecture');
  await page.evaluate(({records,summaries})=>new Promise<void>((resolve,reject)=>{
    const request=indexedDB.open('managerhub-local',3);
    request.onupgradeneeded=()=>{
      request.result.createObjectStore('player-exports',{keyPath:'id'});
      request.result.createObjectStore('player-export-summaries',{keyPath:'id'});
      request.result.createObjectStore('untouched',{keyPath:'id'});
    };
    request.onerror=()=>reject(request.error);
    request.onsuccess=()=>{
      const db=request.result,tx=db.transaction(['player-exports','player-export-summaries','untouched'],'readwrite');
      records.forEach(r=>tx.objectStore('player-exports').put(r));
      summaries.forEach(r=>tx.objectStore('player-export-summaries').put(r));
      tx.objectStore('untouched').put({id:'keep',value:'original'});
      tx.oncomplete=()=>{db.close();resolve();};tx.onerror=()=>{db.close();reject(tx.error);};
    };
  }),{records,summaries});
}
async function legacyState(page:Page) {
  return page.evaluate(()=>new Promise<unknown>((resolve,reject)=>{
    const request=indexedDB.open('managerhub-local');request.onerror=()=>reject(request.error);
    request.onsuccess=()=>{
      const db=request.result,tx=db.transaction(['player-exports','player-export-summaries','untouched'],'readonly');
      const r=tx.objectStore('player-exports').getAll(),s=tx.objectStore('player-export-summaries').getAll(),u=tx.objectStore('untouched').getAll();
      tx.oncomplete=()=>{resolve({version:db.version,records:r.result,summaries:s.result,other:u.result});db.close();};tx.onerror=()=>{db.close();reject(tx.error);};
    };
  }));
}
const expectedLegacy={version:3,records,summaries,other:[{id:'keep',value:'original'}]};
async function host(page:Page,initial:Snapshot|null,options:{failCopy?:boolean;failRead?:boolean;badAck?:boolean;locale?:'en'|'vi'}={}) {
  let current=initial;
  const payloads=new Map<string,string>();
  let failCopy=options.failCopy??false,failRead=options.failRead??false,badAck=options.badAck??false;
  const calls:Array<{cmd:string;id?:string;kind?:string;legacy?:boolean;archiveSha256?:string}>=[];
  await page.exposeFunction('__playerLibraryHost',(cmd:string,args:{expected?:string|null;raw?:string;legacy?:boolean;archiveSha256?:string;id?:string;action?:{kind:string;summaries?:Summary[];id?:string}})=>{
    calls.push({cmd,id:args.id,kind:args.action?.kind,legacy:args.legacy,archiveSha256:args.archiveSha256});
    if(cmd==='read_native_player_library') {if(failRead)throw new Error('io');return current;}
    if(cmd==='open_native_player_export') return payloads.get(args.id!)??null;
    if(args.expected!==(current?.token??null))throw new Error('storage_conflict');
    const items=[...(current?.items??[])],pending=[...(current?.pending??[])];
    if(cmd==='save_native_player_export') {
      const r=JSON.parse(args.raw!);
      if(args.archiveSha256 && (args.legacy || args.archiveSha256!==createHash('sha256').update(args.raw!).digest('hex') || items.some(row=>row.id===r.id)))throw new Error('storage_conflict');
      if(failCopy && r.id==='old-2') {failCopy=false;throw new Error('io');}
      payloads.set(r.id,args.raw!);items.push(summarizeSavedExport(r));
      current=snap(items,pending.filter(row=>row.id!==r.id));
      if(badAck){badAck=false;return snap([],[]);}
    }else if(args.action?.kind==='begin') current=snap([],args.action.summaries!);
    else if(args.action?.kind==='finish_partial') current=snap(items,[]);
    else if(args.action?.kind==='remove'){payloads.delete(args.action.id!);current=snap(items.filter(row=>row.id!==args.action!.id),[]);}
    else throw new Error('unexpected operation');
    return current;
  });
  await installNativeExportMock(page);
  await page.addInitScript(({locale})=>{
    const audit:string[]=[];
    const open=IDBFactory.prototype.open;
    IDBFactory.prototype.open=function(name,version){audit.push(version===undefined?'probe':'versioned');return version===undefined?open.call(this,name):open.call(this,name,version);};
    const get=IDBObjectStore.prototype.get,getAll=IDBObjectStore.prototype.getAll;
    IDBObjectStore.prototype.get=function(key){if(this.name==='player-exports')audit.push(`roster:${key}`);return get.call(this,key);};
    IDBObjectStore.prototype.getAll=function(query,count){if(this.name==='player-exports')audit.push('bulk-rosters');return getAll.call(this,query,count);};
    Object.defineProperty(window,'__rosterAudit',{value:audit});
    Object.defineProperty(window,'isTauri',{value:true});
    Object.defineProperty(window,'__TAURI_EVENT_PLUGIN_INTERNALS__',{value:{unregisterListener:()=>undefined}});
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{transformCallback:()=>1,invoke:async(command:string,args:object={},options?:unknown)=>{
        if(command.endsWith('_native_export'))return (window as unknown as NativeExportWindow).__mhNativeExport(command,args,options);
      if(command==='read_native_preferences')return {schema:'managerhub.preferences.v1',theme:locale==='vi'?'light':'dark',glass:'on',locale};
      if(command==='write_native_preferences')return (args as {value:unknown}).value;
      if (command === 'native_recovery_status' || command === 'refresh_native_recovery') return {state:'not_initialized'};
      if(command==='selected_save')return null;
      if(command==='read_native_inspections')return {token:'0'.repeat(64),records:[]};
      if(command==='plugin:event|listen')return 1;
      if(command==='plugin:event|unlisten')return;
      if(command.includes('native_player_library')||command.includes('native_player_export'))return (window as unknown as {__playerLibraryHost:(cmd:string,args:object)=>Promise<unknown>}).__playerLibraryHost(command,args);
      throw new Error('Unexpected command: '+command);
    }}});
  },{locale:options.locale??'en'});
  return {calls,payloads,current:()=>current,enableReads:()=>{failRead=false;}};
}
const audit=(page:Page)=>page.evaluate(()=>(window as unknown as {__rosterAudit:string[]}).__rosterAudit.slice());
const notice=(page:Page)=>page.getByRole('region',{name:'Previous browser player exports'});
const rosterPanel=(page:Page)=>page.locator('.saved-player-library');
async function navigate(page:Page,route:string){await page.evaluate(route=>{location.hash=route;},route);}

test('native migration previews only summaries, copies each roster, preserves plan fingerprint and shares owners',async({page})=>{
  await seed(page);const store=await host(page,null);
  await page.goto('/?native=1#/players');
  await expect(notice(page)).toBeVisible();
  await notice(page).locator('summary').click();
  await expect(notice(page).getByText('alpha.csv')).toBeVisible();
  expect(store.calls.map(c=>c.cmd)).toEqual(['read_native_player_library']);
  expect(await audit(page)).toEqual(['probe']);
  const axe=await new AxeBuilder({page}).include('.player-library-migration').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(axe.violations).toEqual([]);
  await notice(page).getByRole('button',{name:'Copy previous player lists'}).click();
  await expect(rosterPanel(page).getByText('2 saved')).toBeVisible();
  await expect(notice(page)).toHaveCount(0);
  expect(await audit(page)).toEqual(['probe','probe','roster:old-1','probe','roster:old-2']);
  for(const r of records){const restored=JSON.parse(store.payloads.get(r.id)!);expect(restored).toEqual(r);expect(await squadDatasetSha256(restored.dataset)).toBe(await squadDatasetSha256(r.dataset));}
  expect(await legacyState(page)).toEqual(expectedLegacy);
  const row=rosterPanel(page).getByRole('listitem').filter({hasText:'alpha.csv'});
  await row.getByRole('button',{name:'Open',exact:true}).click();
  await expect(page.getByText('Alpha',{exact:true}).first()).toBeVisible();
  await navigate(page,'/overview');
  await expect(page.locator('.overview-resume__saved')).toContainText('alpha.csv');
  await navigate(page,'/players');
  await row.getByRole('button',{name:'Delete',exact:true}).click();
  await row.getByRole('button',{name:'Confirm delete'}).click();
  await expect(row).toHaveCount(0);
  await navigate(page,'/overview');
  await expect(page.locator('.overview-resume__saved')).not.toContainText('alpha.csv');
  await expect(page.locator('.overview-resume__saved')).toContainText('bravo.csv');
  await page.reload();
  await expect(page.locator('.overview-resume__saved')).toContainText('bravo.csv');
  expect(await audit(page)).toEqual([]);
  expect(await legacyState(page)).toEqual(expectedLegacy);
  await navigate(page,'/squad');
  const picker=page.locator('.squad-roster-picker');
  await expect(picker).toBeVisible();
  await picker.getByLabel('Saved player list').selectOption('old-2');
  await picker.getByRole('button',{name:'Open saved list'}).click();
  await expect(picker).toHaveCount(0);
  expect(store.calls.some(c=>c.cmd==='open_native_player_export'&&c.id==='old-2')).toBe(true);
});

test('interrupted migration reload resumes only remaining record',async({page})=>{
  await seed(page);const store=await host(page,null,{failCopy:true});
  await page.goto('/?native=1#/players');
  await notice(page).getByRole('button',{name:'Copy previous player lists'}).click();
  await expect(rosterPanel(page).getByRole('alert')).toContainText('Could not access the device player library');
  expect(store.current()?.items.map(r=>r.id)).toEqual(['old-1']);
  await page.reload();
  await expect(notice(page).getByText('Resume player library copy')).toBeVisible();
  expect(await audit(page)).toEqual([]);
  await notice(page).getByRole('button',{name:'Resume copy'}).click();
  await expect(rosterPanel(page).getByText('2 saved')).toBeVisible();
  await expect(notice(page)).toHaveCount(0);
  expect(await audit(page)).toEqual(['probe','roster:old-2']);
  expect(await legacyState(page)).toEqual(expectedLegacy);
});

test('native empty choice and new roster only save explicitly; no old export read',async({page})=>{
  await seed(page);const store=await host(page,null);
  await page.goto('/?native=1#/players');
  await notice(page).getByRole('button',{name:'Start empty on this device'}).click();
  await expect(rosterPanel(page).getByText('No saved exports yet.',{exact:false})).toBeVisible();
  await page.getByLabel('Select a player export file').setInputFiles({name:'new.csv',mimeType:'text/csv',buffer:Buffer.from('Name,Position,Passing,Finishing\nCharlie,ST,13,18')});
  await expect(page.getByRole('button',{name:'Save on this device'})).toBeEnabled();
  expect(store.payloads.size).toBe(0);
  await page.getByRole('button',{name:'Save on this device'}).click();
  await expect(page.getByRole('button',{name:'Saved on this device'})).toBeDisabled();
  expect(store.payloads.size).toBe(1);expect(await audit(page)).toEqual(['probe']);
  await page.reload();await expect(rosterPanel(page).getByText('new.csv')).toBeVisible();
  expect(await audit(page)).toEqual([]);expect(await legacyState(page)).toEqual(expectedLegacy);
});

test('native read failure never probes browser; retry restores authoritative metadata',async({page})=>{
  await seed(page);const store=await host(page,snap([],[]),{failRead:true});
  await page.goto('/?native=1#/players');
  await expect(rosterPanel(page).getByRole('alert')).toBeVisible();
  expect(await audit(page)).toEqual([]);await expect(notice(page)).toHaveCount(0);
  store.enableReads();await rosterPanel(page).getByRole('button',{name:'Retry'}).click();
  await expect(rosterPanel(page).getByText('No saved exports yet.',{exact:false})).toBeVisible();
  expect(await audit(page)).toEqual([]);
});

test('wrong acknowledgement blocks mutation and reload shows actual copy status',async({page})=>{
  await seed(page);const store=await host(page,null,{badAck:true});
  await page.goto('/?native=1#/players');
  await notice(page).getByRole('button',{name:'Copy previous player lists'}).click();
  await expect(rosterPanel(page).getByRole('alert')).toContainText('operation could not be verified');
  expect(store.current()?.items.length).toBe(1);
  await rosterPanel(page).getByRole('button',{name:'Retry'}).click();
  await expect(notice(page).getByText('Resume player library copy')).toBeVisible();
  await notice(page).getByRole('button',{name:'Leave remaining in browser'}).click();
  await expect(rosterPanel(page).getByText('1 saved')).toBeVisible();
  await expect(notice(page)).toHaveCount(0);expect(store.payloads.size).toBe(1);
  expect(await legacyState(page)).toEqual(expectedLegacy);
});

test('Vietnamese light migration preview matches existing theme and remains accessible',async({page})=>{
  await seed(page);await host(page,null,{locale:'vi'});
  await page.goto('/?native=1#/players');
  const panel=page.getByRole('region',{name:'Danh sách cầu thủ đã lưu trong trình duyệt'});
  await expect(panel).toBeVisible();await panel.locator('summary').click();
  await expect(panel.getByText('alpha.csv')).toBeVisible();
  const axe=await new AxeBuilder({page}).include('.player-library-migration').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(axe.violations).toEqual([]);
  await page.screenshot({path:test.info().outputPath('migration-light-vi.png'),fullPage:true});
  await panel.screenshot({path:test.info().outputPath('migration-panel.png')});
});


test('fresh native library performs no schema creation and no automatic write',async({page})=>{
  const store=await host(page,null);
  await page.goto('/?native=1#/players');
  await expect(rosterPanel(page).getByText('No saved exports yet.',{exact:false})).toBeVisible();
  expect(await audit(page)).toEqual(['probe']);
  expect(await page.evaluate(async()=> (await indexedDB.databases()).some(item=>item.name==='managerhub-local'))).toBe(false);
  expect(store.current()).toBeNull();expect(store.calls.map(c=>c.cmd)).toEqual(['read_native_player_library']);
});

test('malformed native roster response cannot replace the current player list',async({page})=>{
  const store=await host(page,snap([summaries[0]!],[]));
  const forged=structuredClone(records[0]!);
  const raw=JSON.stringify({...forged,dataset:{...forged.dataset,players:forged.dataset.players.map(p=>({...p,actualCa:199}))}});
  store.payloads.set(forged.id,raw);
  await page.goto('/?native=1#/players');
  await expect(rosterPanel(page).getByText('alpha.csv')).toBeVisible();
  await page.getByLabel('Select a player export file').setInputFiles({name:'current.csv',mimeType:'text/csv',buffer:Buffer.from('Name,Position,Passing,Finishing\nCurrent Player,ST,13,18')});
  await expect(page.getByText('Current Player',{exact:true}).first()).toBeVisible();
  await rosterPanel(page).getByRole('button',{name:'Open',exact:true}).click();
  await expect(rosterPanel(page).getByRole('alert')).toBeVisible();
  await expect(page.getByText('Current Player',{exact:true}).first()).toBeVisible();
  expect(await audit(page)).toEqual([]);
});

const archivePanel=(page:Page)=>page.getByRole('region',{name:'Player export backup'});
const portable=makeSavedPlayerExport(parsePlayerExport('Name,Position,Passing,Finishing\nCharlie,ST,16,18','portable.csv',date),'portable-id',date);
async function chooseArchive(page:Page,raw:string) {
  await archivePanel(page).getByLabel('Choose player archive').setInputFiles({name:'archive.json',mimeType:'application/json',buffer:Buffer.from(raw)});
}
async function expandArchive(page:Page) {
  await archivePanel(page).getByRole('button',{name:'Backup or restore player list'}).click();
}

test('browser archive roundtrip is add-only, explicit and preserves exact roster bytes',async({page})=>{
  await seed(page);
  await page.goto('/?archive=1#/players');
  await expect(rosterPanel(page).getByText('2 saved')).toBeVisible();
  await rosterPanel(page).getByRole('listitem').filter({hasText:'alpha.csv'}).getByRole('button',{name:'Open',exact:true}).click();
  await expect(page.getByText('Alpha',{exact:true}).first()).toBeVisible();
  await expandArchive(page);
  await archivePanel(page).getByLabel('Player list to back up').selectOption('old-1');
  const downloading=page.waitForEvent('download');
  await archivePanel(page).getByRole('button',{name:'Export player archive'}).click();
  const download=await downloading;
  expect(await readFile((await download.path())!,'utf8')).toBe(encodePlayerArchive(await portablePlayerRecordFromValue(records[0])));
  const archive=encodePlayerArchive(await portablePlayerRecordFromValue(portable));
  await chooseArchive(page,archive);
  await expect(archivePanel(page).getByText('New player list',{exact:true})).toBeVisible();
  expect(await legacyState(page)).toEqual({...expectedLegacy,version:4});
  await archivePanel(page).getByRole('button',{name:'Confirm player archive import'}).click();
  await expect(rosterPanel(page).getByText('3 saved')).toBeVisible();
  await expect(page.getByText('Alpha',{exact:true}).first()).toBeVisible();
  await expect(page.getByText('Charlie',{exact:true})).toHaveCount(0);
  const state=await legacyState(page) as typeof expectedLegacy;
  expect(state.records.find(row=>row.id===portable.id)).toEqual(portable);
  expect(state.summaries.find(row=>row.id===portable.id)).toEqual(summarizeSavedExport(portable));
  expect(state.other).toEqual(expectedLegacy.other);
  await page.reload();
  await expect(rosterPanel(page).getByText('3 saved')).toBeVisible();
  await expandArchive(page);
  await chooseArchive(page,archive);
  await expect(archivePanel(page).getByText('Identical saved player list')).toBeVisible();
  await expect(archivePanel(page).getByRole('button',{name:'Confirm player archive import'})).toBeDisabled();
});

test('native archive restores through single Rust owner and keeps browser source untouched',async({page})=>{
  await seed(page);const store=await host(page,snap([],[]));
  await page.goto('/?native=1#/players');
  await expect(rosterPanel(page).getByText('No saved exports yet.',{exact:false})).toBeVisible();
  await expandArchive(page);
  const record=await portablePlayerRecordFromValue(portable);
  await chooseArchive(page,encodePlayerArchive(record));
  await expect(archivePanel(page).getByText('New player list',{exact:true})).toBeVisible();
  expect(store.payloads.size).toBe(0);
  await archivePanel(page).getByRole('button',{name:'Confirm player archive import'}).click();
  await expect(rosterPanel(page).getByText('1 saved')).toBeVisible();
  expect(store.payloads.get(portable.id)).toBe(record.raw);
  expect(store.calls.filter(c=>c.cmd==='save_native_player_export')).toEqual([{cmd:'save_native_player_export',legacy:false,archiveSha256:record.sha256,id:undefined,kind:undefined}]);
  expect(await audit(page)).toEqual([]);
  expect(await legacyState(page)).toEqual(expectedLegacy);
  await archivePanel(page).getByLabel('Player list to back up').selectOption(portable.id);
  const artifact=await nativeExport(page,()=>archivePanel(page).getByRole('button',{name:'Export player archive'}).click());
  expect(artifact.filename).toBe('managerhub-player-export-archive-v1.json');
  expect(artifact.text).toBe(encodePlayerArchive(record));
});

test('native archive rejects identical, same-summary collision and corrupted digest before writing',async({page})=>{
  const store=await host(page,snap([summaries[0]!],[]));
  const original=await portablePlayerRecordFromValue(records[0]);
  store.payloads.set(records[0]!.id,original.raw);
  await page.goto('/?native=1#/players');
  await expandArchive(page);
  await chooseArchive(page,encodePlayerArchive(original));
  await expect(archivePanel(page).getByText('Identical saved player list')).toBeVisible();
  await expect(archivePanel(page).getByRole('button',{name:'Confirm player archive import'})).toBeDisabled();
  const base=records[0]!;
  const conflict={...base,dataset:{...base.dataset,players:base.dataset.players.map(p=>({...p,attributes:{...p.attributes,passing:12}}))}};
  await chooseArchive(page,encodePlayerArchive(await portablePlayerRecordFromValue(conflict)));
  await expect(archivePanel(page).getByText('Conflicting player list ID')).toBeVisible();
  await expect(archivePanel(page).getByRole('button',{name:'Confirm player archive import'})).toBeDisabled();
  await chooseArchive(page,encodePlayerArchive(original).replace(original.sha256,'0'.repeat(64)));
  await expect(archivePanel(page).getByRole('alert')).toContainText('Invalid or incompatible player archive');
  expect(store.calls.filter(c=>c.cmd==='save_native_player_export')).toHaveLength(0);
  expect(store.payloads.get(records[0]!.id)).toBe(original.raw);
});

test('Vietnamese archive preview remains accessible and fits both viewports',async({page})=>{
  await host(page,snap([],[]),{locale:'vi'});
  await page.goto('/?native=1#/players');
  const panel=page.getByRole('region',{name:'Sao lưu danh sách cầu thủ'});
  await panel.getByRole('button',{name:'Sao lưu hoặc khôi phục danh sách'}).click();
  await panel.getByLabel('Chọn tệp sao lưu cầu thủ').setInputFiles({name:'archive.json',mimeType:'application/json',buffer:Buffer.from(encodePlayerArchive(await portablePlayerRecordFromValue(portable)))});
  await expect(panel.getByText('Danh sách mới',{exact:true})).toBeVisible();
  expect(await panel.evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBe(true);
  const axe=await new AxeBuilder({page}).include('.player-archive').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(axe.violations).toEqual([]);
  await panel.screenshot({path:test.info().outputPath('archive-panel-light-vi.png')});
});

test('browser archive confirmation detects catalogue changes from another connection',async({page})=>{
  await seed(page);
  await page.goto('/?archive=1#/players');
  await expect(rosterPanel(page).getByText('2 saved')).toBeVisible();
  await expandArchive(page);
  await chooseArchive(page,encodePlayerArchive(await portablePlayerRecordFromValue(portable)));
  await expect(archivePanel(page).getByText('New player list',{exact:true})).toBeVisible();
  const external={...portable,id:'external-id'};
  await page.evaluate(({record,summary})=>new Promise<void>((resolve,reject)=>{
    const request=indexedDB.open('managerhub-local');
    request.onerror=()=>reject(request.error);
    request.onsuccess=()=>{
      const db=request.result,tx=db.transaction(['player-exports','player-export-summaries'],'readwrite');
      tx.objectStore('player-exports').add(record);tx.objectStore('player-export-summaries').add(summary);
      tx.oncomplete=()=>{db.close();resolve();};tx.onerror=()=>{db.close();reject(tx.error);};
    };
  }),{record:external,summary:summarizeSavedExport(external)});
  await archivePanel(page).getByRole('button',{name:'Confirm player archive import'}).click();
  await expect(archivePanel(page).getByRole('alert')).toContainText('not confirmed');
  await expect(rosterPanel(page).getByText('3 saved')).toBeVisible();
  const state=await legacyState(page) as typeof expectedLegacy;
  expect(state.records.map(r=>r.id).sort()).toEqual(['external-id','old-1','old-2']);
  expect(state.other).toEqual(expectedLegacy.other);
});

test('native archive acknowledgement failure requires authoritative retry before another import',async({page})=>{
  const store=await host(page,snap([],[]),{badAck:true});
  await page.goto('/?native=1#/players');
  await expandArchive(page);
  const record=await portablePlayerRecordFromValue(portable);
  await chooseArchive(page,encodePlayerArchive(record));
  await expect(archivePanel(page).getByText('New player list',{exact:true})).toBeVisible();
  await archivePanel(page).getByRole('button',{name:'Confirm player archive import'}).click();
  await expect(rosterPanel(page).getByRole('alert')).toContainText('operation could not be verified');
  await expect(archivePanel(page)).toHaveCount(0);
  expect(store.payloads.get(portable.id)).toBe(record.raw);
  await rosterPanel(page).getByRole('button',{name:'Retry'}).click();
  await expect(rosterPanel(page).getByText('1 saved')).toBeVisible();
  await expandArchive(page);
  await chooseArchive(page,encodePlayerArchive(record));
  await expect(archivePanel(page).getByText('Identical saved player list')).toBeVisible();
  await expect(archivePanel(page).getByRole('button',{name:'Confirm player archive import'})).toBeDisabled();
  expect(store.calls.filter(c=>c.cmd==='save_native_player_export')).toHaveLength(1);
});
