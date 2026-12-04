import { installNativeExportMock, nativeExport, type NativeExportWindow } from './helpers/native-export';
import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import type { SaveIdentity } from '../../packages/domain/src/types';

const legacy: SaveIdentity = {
  id:'a'.repeat(64), name:'previous-career.fm', importedAt:'2026-12-01T12:00:00.000Z',
  lastModified:1700000000000, size:512, sha256:'a'.repeat(64),
  signature:'02 01 61 66 65 2E', detectedFamily:'afe', edition:'FM2013', build:'13.3.3f359652',
  support:'decoded', inspectionStatus:'inspected', warnings:[],
  archiveIndex:{family:'fmf-index-candidate',evidence:'experimental',memberCount:1,directoryOffset:256,
    members:[{filename:'game_info.dat',offset:0,storedBytes:128,reportedUncompressedBytes:256}]}
};
type Snapshot = {token:string;records:SaveIdentity[]};
type Archive = {schema:string;records:SaveIdentity[];sha256:string};
type Change = {kind:'copy';records:SaveIdentity[]} | {kind:'save';record:SaveIdentity} | {kind:'remove';id:string} | {kind:'import';archive:Archive};
function snapshot(records:SaveIdentity[]):Snapshot {
  return {token:createHash('sha256').update(JSON.stringify(records)).digest('hex'),records};
}

async function seedLegacy(page:Page) {
  await page.goto('/#/architecture');
  await page.evaluate(async record => {
    // Legacy v3 with a sparse schema; the migration probe may not upgrade it.
    const db = await new Promise<IDBDatabase>((resolve,reject)=>{
      const request=indexedDB.open('managerhub-local',3);
      request.onupgradeneeded=()=>{
        request.result.createObjectStore('save-inspections',{keyPath:'id'});
        request.result.createObjectStore('untouched',{keyPath:'id'});
      };
      request.onsuccess=()=>resolve(request.result);
      request.onerror=()=>reject(request.error);
    });
    await new Promise<void>((resolve,reject)=>{
      const tx=db.transaction(['save-inspections','untouched'],'readwrite');
      tx.objectStore('save-inspections').put(record);
      tx.objectStore('untouched').put({id:'other',data:'preserve'});
      tx.oncomplete=()=>resolve();tx.onerror=()=>reject(tx.error);
    });
    db.close();
  },legacy);
}

async function legacyState(page:Page) {
  return page.evaluate(async()=>{
    const db=await new Promise<IDBDatabase>((resolve,reject)=>{
      const request=indexedDB.open('managerhub-local');
      request.onsuccess=()=>resolve(request.result);
      request.onerror=()=>reject(request.error);
    });
    try{
      const tx=db.transaction(['save-inspections','untouched'],'readonly');
      const get = (store:string) => new Promise<unknown[]>((resolve,reject)=>{
        const request=tx.objectStore(store).getAll();request.onsuccess=()=>resolve(request.result);request.onerror=()=>reject(request.error);
      });
      const [records,other]=await Promise.all([get('save-inspections'),get('untouched')]);
      return {version:db.version,records,other};
    }finally{db.close();}
  });
}

async function host(page:Page, initial:Snapshot|null, options:{readFailure?:boolean;conflict?:boolean;badAcknowledgement?:boolean}={}) {
  let saved=initial;
  let failure=options.readFailure??false;
  let conflict=options.conflict??false;
  const calls:Array<{expected:string|null;change:Change}>=[];
  await page.exposeFunction('__inspectionStore', async(command:string,args:{expected:string|null;raw:string})=>{
    if(command==='read_native_inspections'){
      if(failure)throw new Error('io');
      return saved;
    }
    const change=JSON.parse(args.raw) as Change;
    calls.push({expected:args.expected,change});
    if(conflict){
      conflict=false;saved=snapshot([{...legacy,name:'new-device-career.fm'}]);throw new Error('storage_conflict');
    }
    if(args.expected!==(saved?.token??null))throw new Error('storage_conflict');
    let records=[...(saved?.records??[])];
    if(change.kind==='copy') {expect(saved).toBeNull();records=change.records;}
    else if(change.kind==='save'){records=records.filter(record=>record.id!==change.record.id);records.push(change.record);}
    else if(change.kind==='remove') records=records.filter(record=>record.id!==change.id);
    else {
      expect(change.archive.schema).toBe('managerhub.inspection-archive.v1');
      expect(change.archive.sha256).toBe(createHash('sha256').update(JSON.stringify(change.archive.records)).digest('hex'));
      for(const row of change.archive.records){
        const existing=records.find(record=>record.id===row.id);
        if(existing)expect(existing).toEqual(row);
        else records.push(row);
      }
    }
    saved=snapshot(records);return options.badAcknowledgement ? snapshot([]) : saved;
  });
  await installNativeExportMock(page);
  await page.addInitScript(()=>{
    const accesses:string[]=[];
    const verifiedPicks:unknown[]=[];
    Object.assign(window,{__mhVerifiedPicks:verifiedPicks});
    const open=IDBFactory.prototype.open;
    IDBFactory.prototype.open=function(name,version?){
      if(name==='managerhub-local')accesses.push(version===undefined?'read-only-probe':'versioned');
      return version===undefined?open.call(this,name):open.call(this,name,version);
    };
    Object.defineProperty(window,'__mhLegacyAccess',{value:accesses});
    Object.defineProperty(window,'isTauri',{value:true});
    Object.defineProperty(window,'__TAURI_EVENT_PLUGIN_INTERNALS__',{value:{unregisterListener:()=>undefined}});
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{
      transformCallback:()=>1,invoke:async(command:string,args:object={},options?:unknown)=>{
        if(command.endsWith('_native_export'))return (window as unknown as NativeExportWindow).__mhNativeExport(command,args,options);
        if(command==='read_native_player_library')return {token:'0'.repeat(64),items:[],pending:[]};
        if(command==='read_native_preferences')return {schema:'managerhub.preferences.v1',theme:'dark',glass:'on',locale:'en'};
        if(command==='write_native_preferences')return (args as {value:unknown}).value;
        if (command === 'native_recovery_status' || command === 'refresh_native_recovery') return {state:'not_initialized'};
        if(command==='selected_save')return null;
        if(command==='pick_save'){verifiedPicks.push(args);return null;}
        if(command==='plugin:event|listen')return 1;
        if(command==='plugin:event|unlisten')return;
        if(command==='read_native_inspections'||command==='change_native_inspections'){
          return (window as unknown as {__inspectionStore:(command:string,args:object)=>Promise<unknown>}).__inspectionStore(command,args);
        }
        throw new Error('Unexpected command: '+command);
      }
    }});
  });
  return {calls,saved:()=>saved,enableReads:()=>{failure=false;}};
}
const legacyAccess=(page:Page)=>page.evaluate(()=>(window as unknown as {__mhLegacyAccess:string[]}).__mhLegacyAccess);
const expectedLegacy={version:3,records:[legacy],other:[{id:'other',data:'preserve'}]};

test('native inspection copy is explicit, retains legacy schema, restores metadata only and survives reload',async({page})=>{
  await seedLegacy(page);
  const store=await host(page,null);
  await page.goto('/?native=1#/saves');
  const notice=page.locator('[aria-label="Previous browser inspection metadata"]');
  await expect(notice).toBeVisible();
  await notice.getByText('Preview inspection records').click();
  await expect(notice.getByText('previous-career.fm', {exact:false})).toBeVisible();
  expect(store.calls).toEqual([]);
  expect(await legacyAccess(page)).toEqual(['read-only-probe']);
  const axe=await new AxeBuilder({page}).include('[aria-label="Previous browser inspection metadata"]').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(axe.violations).toEqual([]);
  await notice.getByRole('button',{name:'Copy previous inspection metadata'}).click();
  await expect(page.getByRole('button',{name:'Remove saved metadata'})).toBeVisible();
  await expect(page.getByText('Saved metadata on this device')).toBeVisible();
  await expect(page.getByText('Previously inspected · Reopen original to verify').first()).toBeVisible();
  await expect(page.getByText('Not decoded',{exact:true}).first()).toBeVisible();
  await page.getByRole('button',{name:'Open verified original .fm'}).click();
  await expect.poll(()=>page.evaluate(()=>(window as unknown as {__mhVerifiedPicks:unknown[]}).__mhVerifiedPicks)).toEqual([{expectedSha256:legacy.sha256}]);
  expect(store.calls).toEqual([{expected:null,change:{kind:'copy',records:[legacy]}}]);
  expect(await legacyState(page)).toEqual(expectedLegacy);
  await page.reload();
  await expect(page.getByRole('button',{name:'Remove saved metadata'})).toBeVisible();
  expect(await legacyAccess(page)).toEqual([]);
  expect(store.calls).toHaveLength(1);
  page.once('dialog',dialog=>dialog.accept());
  await page.getByRole('button',{name:'Remove saved metadata'}).click();
  await expect(page.getByRole('button',{name:'Save inspection metadata on this device'})).toBeVisible();
  expect(store.saved()?.records).toEqual([]);
  await page.reload();
  await expect(page.getByText('Inspected files (0)')).toBeVisible();
  expect(await legacyAccess(page)).toEqual([]);
  expect(await legacyState(page)).toEqual(expectedLegacy);
});

test('native empty choice persists without altering legacy storage; new metadata saves use device IPC',async({page})=>{
  await seedLegacy(page);
  const store=await host(page,null);
  await page.goto('/?native=1#/saves');
  await page.getByRole('button',{name:'Start empty'}).click();
  await expect(page.getByText('Inspected files (0)')).toBeVisible();
  await expect(page.getByText('Previous browser inspection metadata')).toHaveCount(0);
  expect(store.calls).toEqual([{expected:null,change:{kind:'copy',records:[]}}]);
  await page.locator('input[type="file"]').setInputFiles({name:'fresh.fm',mimeType:'application/octet-stream',buffer:Buffer.from([2,1,97,102,101,46])});
  await page.getByRole('button',{name:'Save inspection metadata on this device'}).click();
  await expect(page.getByRole('button',{name:'Remove saved metadata'})).toBeVisible();
  expect(store.saved()?.records).toHaveLength(1);
  expect(store.saved()?.records[0]?.name).toBe('fresh.fm');
  expect(store.saved()?.records[0]?.support).toBe('signature_only');
  await page.reload();
  await expect(page.getByRole('button',{name:'Remove saved metadata'})).toBeVisible();
  expect(await legacyAccess(page)).toEqual([]);
  expect(await legacyState(page)).toEqual(expectedLegacy);
});

test('native read failure does not read legacy or permit destructive recovery',async({page})=>{
  await seedLegacy(page);
  const store=await host(page,snapshot([legacy]),{readFailure:true});
  await page.goto('/?native=1#/saves');
  await expect(page.getByText('Could not access device inspection metadata.',{exact:false})).toBeVisible();
  expect(await legacyAccess(page)).toEqual([]);
  expect(store.calls).toEqual([]);
  await expect(page.getByRole('button',{name:'Clear incompatible saved metadata'})).toHaveCount(0);
  store.enableReads();
  await page.getByRole('button',{name:'Retry device library'}).click();
  await expect(page.getByRole('button',{name:'Remove saved metadata'})).toBeVisible();
  expect(await legacyAccess(page)).toEqual([]);
});

test('native migration conflict stops writes; retry loads device winner without changing previous data',async({page})=>{
  await seedLegacy(page);
  const store=await host(page,null,{conflict:true});
  await page.goto('/?native=1#/saves');
  await page.getByRole('button',{name:'Copy previous inspection metadata'}).click();
  await expect(page.getByText('Could not access device inspection metadata.',{exact:false})).toBeVisible();
  await expect(page.getByRole('button',{name:'Copy previous inspection metadata'})).toBeDisabled();
  expect(store.calls).toHaveLength(1);
  await page.getByRole('button',{name:'Retry device library'}).click();
  await expect(page.getByText('new-device-career.fm',{exact:true}).first()).toBeVisible();
  await expect(page.getByText('Previous browser inspection metadata')).toHaveCount(0);
  expect(store.calls).toHaveLength(1);
  expect(await legacyState(page)).toEqual(expectedLegacy);
});

test('fresh native catalogue remains absent until user saves and probe leaves no IndexedDB schema',async({page})=>{
  const store=await host(page,null);
  await page.goto('/#/saves');
  await expect(page.getByText('Inspected files (0)')).toBeVisible();
  await expect.poll(()=>legacyAccess(page)).toEqual(['read-only-probe']);
  await expect(page.getByText('Previous browser inspection metadata')).toHaveCount(0);
  expect(store.calls).toEqual([]);
  expect(await page.evaluate(async()=> (await indexedDB.databases()).some(db=>db.name==='managerhub-local'||db.name==='managerhub-save-db'))).toBe(false);
  await page.locator('input[type="file"]').setInputFiles({name:'new.fm',mimeType:'application/octet-stream',buffer:Buffer.from([2,1,97,102,101,46])});
  await page.getByRole('button',{name:'Save inspection metadata on this device'}).click();
  await expect(page.getByRole('button',{name:'Remove saved metadata'})).toBeVisible();
  expect(store.calls[0]?.expected).toBeNull();
  expect(store.saved()?.records[0]?.name).toBe('new.fm');
});

test('native cache preview rejects incompatible schema without upgrading or deleting it',async({page})=>{
  await page.goto('/#/architecture');
  await page.evaluate(async()=>{
    const db=await new Promise<IDBDatabase>((resolve,reject)=>{
      const req=indexedDB.open('managerhub-save-db',2);
      req.onupgradeneeded=()=>req.result.createObjectStore('save-db-records',{keyPath:'id'});
      req.onsuccess=()=>resolve(req.result);req.onerror=()=>reject(req.error);
    });
    await new Promise<void>((resolve,reject)=>{
      const tx=db.transaction('save-db-records','readwrite');
      tx.objectStore('save-db-records').put({id:'preserve',payload:'not a native source'});
      tx.oncomplete=()=>resolve();tx.onerror=()=>reject(tx.error);
    });
    db.close();
  });
  await host(page,snapshot([]));
  await page.goto('/?native=1#/saves');
  await expect(page.getByText('Previous decoded-save cache schema is incompatible.',{exact:false})).toBeVisible();
  await expect(page.getByRole('button',{name:'Open local .fm'})).toBeEnabled();
  await page.getByRole('button',{name:'Retry cache preview'}).click();
  await expect(page.getByText('Previous decoded-save cache schema is incompatible.',{exact:false})).toBeVisible();
  expect(await page.evaluate(async()=>{
    const db=await new Promise<IDBDatabase>((resolve,reject)=>{
      const req=indexedDB.open('managerhub-save-db');req.onsuccess=()=>resolve(req.result);req.onerror=()=>reject(req.error);
    });
    try {
      const row=await new Promise<unknown>((resolve,reject)=>{
        const req=db.transaction('save-db-records','readonly').objectStore('save-db-records').get('preserve');
        req.onsuccess=()=>resolve(req.result);req.onerror=()=>reject(req.error);
      });
      return {version:db.version,stores:[...db.objectStoreNames],row};
    } finally {db.close();}
  })).toEqual({version:2,stores:['save-db-records'],row:{id:'preserve',payload:'not a native source'}});
});

test('native migration rejects a valid-shaped acknowledgement missing the copied record',async({page})=>{
  await seedLegacy(page);
  const store=await host(page,null,{badAcknowledgement:true});
  await page.goto('/?native=1#/saves');
  await page.getByRole('button',{name:'Copy previous inspection metadata'}).click();
  await expect(page.getByText('Could not access device inspection metadata.',{exact:false})).toBeVisible();
  await expect(page.getByRole('button',{name:'Copy previous inspection metadata'})).toBeDisabled();
  expect(store.calls).toHaveLength(1);
  await page.getByRole('button',{name:'Retry device library'}).click();
  await expect(page.getByRole('button',{name:'Remove saved metadata'})).toBeVisible();
  expect(store.calls).toHaveLength(1);
  expect(await legacyState(page)).toEqual(expectedLegacy);
});

const imported: SaveIdentity = {...legacy,id:'b'.repeat(64),sha256:'b'.repeat(64),name:'portable-career.fm'};
function archiveFile(records: SaveIdentity[]) {
  const archive={schema:'managerhub.inspection-archive.v1',records,sha256:createHash('sha256').update(JSON.stringify(records)).digest('hex')};
  return {name:'inspection-backup.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(archive))};
}

async function selectArchive(page:Page, file:ReturnType<typeof archiveFile>) {
  const panel=page.locator('[aria-label="Inspection metadata backup"]');
  if(await panel.getByRole('button',{name:'Import inspection archive'}).isEnabled()) {
    await panel.getByRole('button',{name:'Import inspection archive'}).click();
  }
  await panel.locator('input[accept=".json"]').setInputFiles(file);
  return panel;
}

test('browser inspection archive previews, imports atomically, downloads and reopens without overwriting',async({page})=>{
  await seedLegacy(page);
  await page.goto('/#/saves');
  await expect(page.getByText('Saved metadata on this browser')).toBeVisible();
  const panel=await selectArchive(page,archiveFile([legacy,imported]));
  await expect(panel.getByText('1 new · 1 identical · 0 conflicting')).toBeVisible();
  expect((await legacyState(page)).records).toEqual([legacy]);
  const axe=await new AxeBuilder({page}).include('[aria-label="Inspection metadata backup"]').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(axe.violations).toEqual([]);
  await panel.getByRole('button',{name:'Confirm archive import'}).click();
  await expect(panel.getByText('Inspection archive imported.',{exact:false})).toBeVisible();
  expect((await legacyState(page)).records).toEqual([legacy,imported]);
  expect((await legacyState(page)).other).toEqual(expectedLegacy.other);
  const downloadPromise=page.waitForEvent('download');
  await panel.getByRole('button',{name:'Export inspection archive'}).click();
  const download=await downloadPromise;
  expect(download.suggestedFilename()).toBe('managerhub-inspection-archive-v1.json');
  const raw=await readFile((await download.path())!,'utf8');
  const exported=JSON.parse(raw) as Archive;
  expect(exported.records).toEqual([legacy,imported]);
  expect(exported.sha256).toBe(createHash('sha256').update(JSON.stringify(exported.records)).digest('hex'));
  await page.reload();
  await expect(page.getByText('portable-career.fm',{exact:true}).first()).toBeVisible();
  await selectArchive(page,{name:'roundtrip.json',mimeType:'application/json',buffer:Buffer.from(raw)});
  await expect(panel.getByText('0 new · 2 identical · 0 conflicting')).toBeVisible();
  await expect(panel.getByRole('button',{name:'Confirm archive import'})).toBeDisabled();
});

test('native archive remains preview-only until confirmation and exact add-only acknowledgement',async({page})=>{
  await seedLegacy(page);
  const store=await host(page,snapshot([legacy]));
  await page.goto('/?native=1#/saves');
  await expect(page.getByText('Saved metadata on this device')).toBeVisible();
  const panel=await selectArchive(page,archiveFile([legacy,imported]));
  await expect(panel.getByText('1 new · 1 identical · 0 conflicting')).toBeVisible();
  expect(store.calls).toEqual([]);
  await panel.getByRole('button',{name:'Confirm archive import'}).click();
  await expect(panel.getByText('Inspection archive imported.',{exact:false})).toBeVisible();
  expect(store.calls).toHaveLength(1);
  expect(store.calls[0]?.expected).toBe(snapshot([legacy]).token);
  expect(store.saved()?.records).toEqual([legacy,imported]);
  expect(await legacyState(page)).toEqual(expectedLegacy);
  await page.reload();
  await expect(page.getByText('portable-career.fm',{exact:true}).first()).toBeVisible();
});

test('native portable archive rejects conflicts and corrupted checksums without storage requests',async({page})=>{
  const store=await host(page,snapshot([legacy]));
  await page.goto('/#/saves');
  await expect(page.getByText('Saved metadata on this device')).toBeVisible();
  const panel=await selectArchive(page,archiveFile([{...legacy,name:'different.fm'},imported]));
  await expect(panel.getByText('1 new · 0 identical · 1 conflicting')).toBeVisible();
  await expect(panel.getByRole('button',{name:'Confirm archive import'})).toBeDisabled();
  const raw=archiveFile([imported]).buffer.toString().replace('portable-career.fm','tampered.fm');
  await selectArchive(page,{name:'tampered.json',mimeType:'application/json',buffer:Buffer.from(raw)});
  await expect(panel.getByText('Invalid or incompatible inspection archive.')).toBeVisible();
  await expect(panel.getByRole('button',{name:'Confirm archive import'})).toHaveCount(0);
  expect(store.calls).toEqual([]);
  expect(store.saved()?.records).toEqual([legacy]);
});

test('native archive fails closed on incomplete acknowledgement',async({page})=>{
  const store=await host(page,snapshot([legacy]),{badAcknowledgement:true});
  await page.goto('/#/saves');
  await expect(page.getByText('Saved metadata on this device')).toBeVisible();
  const panel=await selectArchive(page,archiveFile([imported]));
  await expect(panel.getByText('1 new · 0 identical · 0 conflicting')).toBeVisible();
  await panel.getByRole('button',{name:'Confirm archive import'}).click();
  await expect(page.getByText('Could not access device inspection metadata.',{exact:false})).toBeVisible();
  await expect(panel.getByText('Inspection archive imported.',{exact:false})).toHaveCount(0);
  await expect(panel.getByRole('button',{name:'Import inspection archive'})).toBeDisabled();
  await page.getByRole('button',{name:'Retry device library'}).click();
  await expect(page.getByText('portable-career.fm',{exact:true}).first()).toBeVisible();
  expect(store.calls).toHaveLength(1);
});

test('browser archive aborts when another tab changes the reviewed catalogue',async({page})=>{
  await seedLegacy(page);
  await page.goto('/#/saves');
  await expect(page.getByText('Saved metadata on this browser')).toBeVisible();
  const panel=await selectArchive(page,archiveFile([imported]));
  await expect(panel.getByText('1 new · 0 identical · 0 conflicting')).toBeVisible();
  await page.evaluate(async record=>{
    const db=await new Promise<IDBDatabase>((resolve,reject)=>{
      const request=indexedDB.open('managerhub-local');
      request.onsuccess=()=>resolve(request.result);request.onerror=()=>reject(request.error);
    });
    await new Promise<void>((resolve,reject)=>{
      const tx=db.transaction('save-inspections','readwrite');
      tx.objectStore('save-inspections').put(record);
      tx.oncomplete=()=>resolve();tx.onerror=()=>reject(tx.error);
    });
    db.close();
  },{...legacy,name:'edited-elsewhere.fm'});
  await panel.getByRole('button',{name:'Confirm archive import'}).click();
  await expect(page.getByText('Inspection metadata changed or could not be imported.',{exact:false})).toBeVisible();
  expect((await legacyState(page)).records).toEqual([{...legacy,name:'edited-elsewhere.fm'}]);
  await expect(panel.getByText('Inspection archive imported.',{exact:false})).toHaveCount(0);
});

test('native archive stale token never retries or replaces the concurrent winner',async({page})=>{
  const store=await host(page,snapshot([legacy]),{conflict:true});
  await page.goto('/#/saves');
  await expect(page.getByText('Saved metadata on this device')).toBeVisible();
  const panel=await selectArchive(page,archiveFile([imported]));
  await expect(panel.getByText('1 new · 0 identical · 0 conflicting')).toBeVisible();
  await panel.getByRole('button',{name:'Confirm archive import'}).click();
  await expect(page.getByText('Could not access device inspection metadata.',{exact:false})).toBeVisible();
  expect(store.calls).toHaveLength(1);
  expect(store.saved()?.records).toEqual([{...legacy,name:'new-device-career.fm'}]);
  await page.getByRole('button',{name:'Retry device library'}).click();
  // The inspection session list intentionally retains already-inspected identities;
  // the refreshed backup baseline must be the actual concurrent device winner.
  await expect(panel.getByRole('button',{name:'Export inspection archive'})).toBeEnabled();
  await selectArchive(page,archiveFile([{...legacy,name:'new-device-career.fm'}]));
  await expect(panel.getByText('0 new · 1 identical · 0 conflicting')).toBeVisible();
  expect(store.calls).toHaveLength(1);
});

test('archive preview is bilingual and fits light-theme desktop and mobile',async({page},testInfo)=>{
  await seedLegacy(page);
  await page.evaluate(()=>{localStorage.setItem('mh-locale','vi');localStorage.setItem('mh-theme','light');});
  await page.goto('/?archive=1#/saves');
  const panel=page.getByLabel('Sao lưu thông tin kiểm tra save',{exact:true});
  await expect(panel).toBeVisible();
  await panel.getByRole('button',{name:'Nhập bản sao lưu'}).click();
  await panel.locator('input[accept=".json"]').setInputFiles(archiveFile([legacy,imported]));
  await expect(panel.getByText('1 mới · 1 trùng khớp · 0 xung đột')).toBeVisible();
  expect(await panel.evaluate(element=>element.scrollWidth<=element.clientWidth+1)).toBe(true);
  const axe=await new AxeBuilder({page}).include('[aria-label="Sao lưu thông tin kiểm tra save"]').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(axe.violations).toEqual([]);
  await panel.screenshot({path:testInfo.outputPath('inspection-archive-vi-light.png')});
});

test('native inspection export cancels and refuses overwrite without browser fallback, then exports exact archive',async({page})=>{
  await host(page,snapshot([legacy]));
  await page.goto('/?native=1#/saves');
  const panel=page.locator('[aria-label="Inspection metadata backup"]');
  const button=panel.getByRole('button',{name:'Export inspection archive'});
  await expect(button).toBeEnabled();
  const downloads:string[]=[];
  page.on('download',download=>downloads.push(download.suggestedFilename()));
  await page.evaluate(()=>{(window as unknown as NativeExportWindow).__mhExportOutcome='cancel';});
  await button.click();
  await expect(button).toBeEnabled();
  await expect(panel.getByRole('alert')).toHaveCount(0);
  await page.evaluate(()=>{(window as unknown as NativeExportWindow).__mhExportOutcome='conflict';});
  await button.click();
  await expect(panel.getByRole('alert')).toHaveText('Choose a new filename. Existing files are never replaced.');
  await page.evaluate(()=>{(window as unknown as NativeExportWindow).__mhExportOutcome='save';});
  const result=await nativeExport(page,()=>button.click());
  expect(result.filename).toBe('managerhub-inspection-archive-v1.json');
  const archive=JSON.parse(result.text);
  expect(archive.records).toEqual([legacy]);
  expect(archive.sha256).toBe(createHash('sha256').update(JSON.stringify(archive.records)).digest('hex'));
  await expect(panel.getByRole('status').filter({hasText:'File saved to the selected location.'})).toBeVisible();
  await expect(panel.getByRole('alert')).toHaveCount(0);
  expect(downloads).toEqual([]);
});
