import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { createHash } from 'node:crypto';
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
  const calls:Array<{cmd:string;id?:string;kind?:string;legacy?:boolean}>=[];
  await page.exposeFunction('__playerLibraryHost',(cmd:string,args:{expected?:string|null;raw?:string;legacy?:boolean;id?:string;action?:{kind:string;summaries?:Summary[];id?:string}})=>{
    calls.push({cmd,id:args.id,kind:args.action?.kind,legacy:args.legacy});
    if(cmd==='read_native_player_library') {if(failRead)throw new Error('io');return current;}
    if(cmd==='open_native_player_export') return payloads.get(args.id!)??null;
    if(args.expected!==(current?.token??null))throw new Error('storage_conflict');
    const items=[...(current?.items??[])],pending=[...(current?.pending??[])];
    if(cmd==='save_native_player_export') {
      const r=JSON.parse(args.raw!);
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
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{transformCallback:()=>1,invoke:async(command:string,args:object={})=>{
      if(command==='read_native_preferences')return {schema:'managerhub.preferences.v1',theme:locale==='vi'?'light':'dark',glass:'on',locale};
      if(command==='write_native_preferences')return (args as {value:unknown}).value;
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
