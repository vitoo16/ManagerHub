import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { createPreferenceArchive } from '../../apps/web/src/preference-archive';
import type { Preferences } from '../../apps/web/src/preferences';

const defaults: Preferences = {schema:'managerhub.preferences.v1',theme:'dark',glass:'on',locale:'en'};
const previous: Preferences = {...defaults,theme:'light',glass:'off',locale:'vi'};
const keys = ['mh-theme','mh-glass','mh-locale'] as const;

// The fake host retains state across reloads and enforces the same snapshot CAS.
// The actual bounded JSON store and failure paths are tested in preferences.rs.
async function host(page: Page, options: {saved: unknown; legacy?: boolean; failRead?: boolean; failWrite?: boolean; cancelExport?: boolean}) {
  let saved = options.saved;
  const exports: Array<{filename:string; size:number; bytes:number[]}> = [];
  const writes: Array<{expected: Preferences | null; value: Preferences}> = [];
  await page.exposeFunction('__mhPreferenceStore', async (command: string, args: (typeof writes)[number]) => {
    if (command === 'begin_native_export') {
      if (options.cancelExport) return null;
      const request = args as unknown as {filename:string;size:number};
      exports.push({...request,bytes:[]});
      return '1';
    }
    if (command === 'append_native_export') {
      const values = args as unknown as number[];
      exports.at(-1)!.bytes.push(...values);
      return exports.at(-1)!.bytes.length;
    }
    if (command === 'finish_native_export') return exports.at(-1)!.bytes.length;
    if (command === 'abort_native_export') return;
    if(command === 'read_native_preferences') {
      if(options.failRead) throw new Error('io');
      return saved;
    }
    writes.push(args);
    await new Promise(resolve => setTimeout(resolve, 40));
    if(options.failWrite || JSON.stringify(args.expected) !== JSON.stringify(saved)) throw new Error('storage_conflict');
    saved = args.value;
    return saved;
  });
  await page.addInitScript(({legacy, keys}) => {
    if(legacy) {
      localStorage.setItem(keys[0], 'light');
      localStorage.setItem(keys[1], 'off');
      localStorage.setItem(keys[2], 'vi');
    }
    const reads: string[] = [];
    const changes: string[] = [];
    const read = Storage.prototype.getItem;
    const write = Storage.prototype.setItem;
    const remove = Storage.prototype.removeItem;
    Storage.prototype.getItem = function(key) {
      if(keys.includes(key as typeof keys[number])) reads.push(key);
      return read.call(this,key);
    };
    Storage.prototype.setItem = function(key,value) {
      if(keys.includes(key as typeof keys[number])) changes.push(key);
      write.call(this,key,value);
    };
    Storage.prototype.removeItem = function(key) {
      if(keys.includes(key as typeof keys[number])) changes.push(key);
      remove.call(this,key);
    };
    Object.defineProperty(window,'__mhPreferenceAudit',{value:{reads,changes}});
    Object.defineProperty(window,'isTauri',{value:true});
    Object.defineProperty(window,'__TAURI_EVENT_PLUGIN_INTERNALS__',{value:{unregisterListener:()=>undefined}});
    Object.defineProperty(window,'__TAURI_INTERNALS__',{value:{
      transformCallback:()=>1, invoke:async(command:string,args:object={})=>{
        if (command === 'read_native_player_library') return {token:'0'.repeat(64),items:[],pending:[]};
        if (command === 'read_native_inspections') return {token:'0'.repeat(64),records:[]};
        if (command === 'native_recovery_status' || command === 'refresh_native_recovery') return {state:'not_initialized'};
        if(command === 'selected_save') return null;
        if(command === 'plugin:event|listen') return 1;
        if(command === 'plugin:event|unlisten') return;
        if(command === 'read_native_preferences' || command === 'write_native_preferences' ||
          ['begin_native_export','append_native_export','finish_native_export','abort_native_export'].includes(command)) {
          return (window as unknown as {__mhPreferenceStore:(command:string,args:object)=>Promise<unknown>})
            .__mhPreferenceStore(command,args instanceof ArrayBuffer ? Array.from(new Uint8Array(args)) : args);
        }
        throw new Error('Unexpected command: '+command);
      }
    }});
  },{legacy:options.legacy,keys});
  return {writes, exports, saved:()=>saved, replace:(value:Preferences)=> {saved=value;}};
}

async function audit(page:Page) {
  return page.evaluate(()=>(window as unknown as {__mhPreferenceAudit:{reads:string[];changes:string[]}}).__mhPreferenceAudit);
}

async function appearance(page: Page, expected: Preferences) {
  const html = page.locator('html');
  await expect(html).toHaveAttribute('data-theme',expected.theme);
  await expect(html).toHaveAttribute('data-glass',expected.glass);
  await expect(html).toHaveAttribute('lang',expected.locale);
}

test('native preferences win over browser keys, queue acknowledged writes, survive reload', async ({page})=>{
  const store=await host(page,{saved:defaults,legacy:true});
  await page.goto('/');
  await appearance(page,defaults);
  await expect(page.getByRole('button',{name:'Switch to light mode'})).toBeEnabled();
  expect(await audit(page)).toEqual({reads:[],changes:[]});
  expect(store.writes).toEqual([]);
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'Disable glass effects'}).click();
  await page.getByRole('button',{name:'Switch language to Vietnamese'}).click();
  await appearance(page,previous);
  await expect.poll(store.saved).toEqual(previous);
  expect(store.writes).toEqual([
    {expected:defaults,value:{...defaults,theme:'light'}},
    {expected:{...defaults,theme:'light'},value:{...defaults,theme:'light',glass:'off'}},
    {expected:{...defaults,theme:'light',glass:'off'},value:previous}
  ]);
  expect(await audit(page)).toEqual({reads:[],changes:[]});
  await page.reload();
  await appearance(page,previous);
  expect(store.writes).toHaveLength(3);
  expect(await audit(page)).toEqual({reads:[],changes:[]});
});

for(const copy of [true,false]) {
  test('native legacy preview: '+(copy?'explicit copy':'explicit defaults')+' retains browser preferences',async({page})=>{
    const store=await host(page,{saved:null,legacy:true});
    await page.goto('/');
    await appearance(page,defaults);
    await expect(page.getByRole('region',{name:'Previous appearance preferences'})).toBeVisible();
    await expect(page.getByText('Theme: Light · Glass: Off · Language: Tiếng Việt')).toBeVisible();
    await expect(page.getByRole('button',{name:'Switch to light mode'})).toBeDisabled();
    const scan=await new AxeBuilder({page}).include('.preference-notice').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
    expect(scan.violations).toEqual([]);
    expect(store.writes).toEqual([]);
    const inspected=await audit(page);
    expect(inspected.reads).toEqual([...keys]);
    expect(inspected.changes).toEqual([]);
    await page.getByRole('button',{name:copy?'Copy previous preferences':'Keep defaults'}).click();
    const expected=copy?previous:defaults;
    await appearance(page,expected);
    await expect(page.locator('.preference-actions')).toHaveCount(0);
    expect(store.writes).toEqual([{expected:null,value:expected}]);
    expect(await audit(page)).toEqual(inspected);
    expect(await page.evaluate(()=>[localStorage.getItem('mh-theme'),localStorage.getItem('mh-glass'),localStorage.getItem('mh-locale')]))
      .toEqual(['light','off','vi']);
    await page.reload();
    await appearance(page,expected);
    expect(store.writes).toHaveLength(1);
    expect(await audit(page)).toEqual({reads:[],changes:[]});
  });
}

test('failed legacy copy leaves both stores unchanged and permits session-only appearance',async({page})=>{
  const store=await host(page,{saved:null,legacy:true,failWrite:true});
  await page.goto('/');
  await page.getByRole('button',{name:'Copy previous preferences'}).click();
  await expect(page.getByText('Device preferences could not be loaded or saved.',{exact:false})).toBeVisible();
  await expect(page.locator('.preference-actions')).toHaveCount(0);
  await appearance(page,defaults);
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await appearance(page,{...defaults,theme:'light'});
  expect(store.writes).toEqual([{expected:null,value:previous}]);
  expect(store.saved()).toBeNull();
  expect((await audit(page)).changes).toEqual([]);
});

test('fresh native preferences are created only after an explicit change',async({page})=>{
  const store=await host(page,{saved:null});
  await page.goto('/');
  await appearance(page,defaults);
  await expect(page.getByRole('button',{name:'Switch to light mode'})).toBeEnabled();
  expect(store.writes).toEqual([]);
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await expect.poll(store.saved).toEqual({...defaults,theme:'light'});
  expect(store.writes).toEqual([{expected:null,value:{...defaults,theme:'light'}}]);
  expect((await audit(page)).changes).toEqual([]);
});

for(const failRead of [true,false]) {
  test('native preferences fail closed on '+(failRead?'host read failure':'malformed response'),async({page})=>{
    const store=await host(page,{saved:{...defaults,theme:'invalid'},legacy:true,failRead});
    await page.goto('/');
    await appearance(page,defaults);
    await expect(page.getByText('Device preferences could not be loaded or saved.',{exact:false})).toBeVisible();
    await expect(page.getByRole('region',{name:'Previous appearance preferences'})).toHaveCount(0);
    await page.getByRole('button',{name:'Switch to light mode'}).click();
    await appearance(page,{...defaults,theme:'light'});
    expect(store.writes).toEqual([]);
    expect(await audit(page)).toEqual({reads:[],changes:[]});
  });
}

test('native conflicting write stops the queue without overwriting either store',async({page})=>{
  const store=await host(page,{saved:defaults,legacy:true,failWrite:true});
  await page.goto('/');
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'Disable glass effects'}).click();
  await expect(page.getByText('Device preferences could not be loaded or saved.',{exact:false})).toBeVisible();
  await appearance(page,{...defaults,theme:'light',glass:'off'});
  expect(store.writes).toHaveLength(1);
  expect(store.saved()).toEqual(defaults);
  expect(await audit(page)).toEqual({reads:[],changes:[]});
  await page.reload();
  await appearance(page,defaults);
});

test('browser keeps local theme, glass and language on reload without native IPC',async({page})=>{
  await page.goto('/');
  await appearance(page,defaults);
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await page.getByRole('button',{name:'Disable glass effects'}).click();
  await page.getByRole('button',{name:'Switch language to Vietnamese'}).click();
  await appearance(page,previous);
  await page.reload();
  await appearance(page,previous);
  expect(await page.evaluate(()=>[localStorage.getItem('mh-theme'),localStorage.getItem('mh-glass'),localStorage.getItem('mh-locale')]))
    .toEqual(['light','off','vi']);
});

async function selectBackup(page:Page, value:Preferences) {
  await page.getByLabel('Choose appearance backup',{exact:true}).setInputFiles({
    name:'appearance.json',mimeType:'application/json',buffer:Buffer.from(await createPreferenceArchive(value))
  });
}

test('native portable appearance backup previews without changing settings and restores only after acknowledgement',async({page})=>{
  const store=await host(page,{saved:defaults,legacy:true});
  await page.goto('/#/architecture');
  const panel=page.getByRole('region',{name:'Appearance backup'});
  await panel.getByRole('button',{name:'Export appearance backup'}).click();
  await expect(panel.getByText('File saved to the selected location.')).toBeVisible();
  expect(store.exports).toHaveLength(1);
  const archive=store.exports[0]!;
  expect(archive.filename).toBe('managerhub-appearance-backup-v1.json');
  expect(Buffer.from(archive.bytes).toString()).toBe(await createPreferenceArchive(defaults));
  expect(archive.bytes.length).toBe(archive.size);
  await selectBackup(page,previous);
  await expect(panel.getByText('Theme: Light · Glass: Off · Language: Tiếng Việt')).toBeVisible();
  await appearance(page,defaults);
  expect(store.writes).toEqual([]);
  const scan=await new AxeBuilder({page}).include('.appearance-backup').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(scan.violations).toEqual([]);
  await panel.getByRole('button',{name:'Cancel'}).click();
  expect(store.writes).toEqual([]);
  await selectBackup(page,previous);
  await panel.getByRole('button',{name:'Restore appearance preferences'}).click();
  await expect(page.getByText('Đã khôi phục tùy chọn giao diện.')).toBeVisible();
  await appearance(page,previous);
  expect(store.writes).toEqual([{expected:defaults,value:previous}]);
  expect(await audit(page)).toEqual({reads:[],changes:[]});
  const lightScan=await new AxeBuilder({page}).include('.appearance-backup').withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa']).analyze();
  expect(lightScan.violations).toEqual([]);
  await page.reload();
  await appearance(page,previous);
  expect(store.writes).toHaveLength(1);
});

test('native appearance backup refuses invalid and stale previews and preserves a conflicting device record',async({page})=>{
  const store=await host(page,{saved:defaults});
  await page.goto('/#/architecture');
  const panel=page.getByRole('region',{name:'Appearance backup'});
  await page.getByLabel('Choose appearance backup',{exact:true}).setInputFiles({
    name:'corrupt.json',mimeType:'application/json',buffer:Buffer.from((await createPreferenceArchive(previous)).replace('"light"','"dark"'))
  });
  await expect(panel.getByRole('alert')).toHaveText('Invalid or incompatible appearance backup.');
  expect(store.writes).toEqual([]);
  await selectBackup(page,previous);
  await expect(panel.getByRole('button',{name:'Restore appearance preferences'})).toBeEnabled();
  await page.getByRole('button',{name:'Switch to light mode'}).click();
  await expect(panel.getByRole('button',{name:'Restore appearance preferences'})).toBeDisabled();
  await expect.poll(store.saved).toEqual({...defaults,theme:'light'});
  await selectBackup(page,previous);
  const other={...defaults,glass:'off'} as const;
  store.replace(other);
  await panel.getByRole('button',{name:'Restore appearance preferences'}).click();
  await expect(panel.getByRole('alert')).toHaveText('Could not restore appearance preferences. Reopen ManagerHub to check saved settings.');
  await appearance(page,{...defaults,theme:'light'});
  expect(store.saved()).toEqual(other);
  expect(store.writes).toHaveLength(2);
  expect((await audit(page)).changes).toEqual([]);
  await expect(panel.getByRole('button',{name:'Choose appearance backup'})).toBeDisabled();
});

test('native appearance archive export cancellation is not reported as success',async({page})=>{
  const store=await host(page,{saved:null,cancelExport:true});
  await page.goto('/#/architecture');
  const panel=page.getByRole('region',{name:'Appearance backup'});
  await panel.getByRole('button',{name:'Export appearance backup'}).click();
  await expect(panel.getByRole('button',{name:'Export appearance backup'})).toBeEnabled();
  await expect(panel.getByText('File saved to the selected location.')).toHaveCount(0);
  expect(store.exports).toEqual([]);
  expect(store.writes).toEqual([]);
  await selectBackup(page,defaults);
  await expect(panel.getByText('The appearance settings are identical.')).toBeVisible();
  await panel.getByRole('button',{name:'Restore appearance preferences'}).click();
  await expect.poll(store.saved).toEqual(defaults);
  expect(store.writes).toEqual([{expected:null,value:defaults}]);
});

test('browser portable appearance backup roundtrip and stale stored values',async({page})=>{
  await page.goto('/#/architecture');
  const panel=page.getByRole('region',{name:'Appearance backup'});
  const downloadPromise=page.waitForEvent('download');
  await panel.getByRole('button',{name:'Export appearance backup'}).click();
  const download=await downloadPromise;
  expect(download.suggestedFilename()).toBe('managerhub-appearance-backup-v1.json');
  const stream=await download.createReadStream();
  const chunks: Buffer[]=[];
  for await (const chunk of stream) chunks.push(chunk);
  expect(Buffer.concat(chunks).toString()).toBe(await createPreferenceArchive(defaults));
  await selectBackup(page,previous);
  await expect(panel.getByRole('button',{name:'Restore appearance preferences'})).toBeEnabled();
  await page.evaluate(()=>localStorage.setItem('mh-theme','light'));
  await panel.getByRole('button',{name:'Restore appearance preferences'}).click();
  await expect(panel.getByRole('alert')).toHaveText('Appearance preferences changed. Reopen ManagerHub and preview the backup again.');
  await appearance(page,defaults);
  await page.reload();
  await appearance(page,{...defaults,theme:'light'});
  await selectBackup(page,previous);
  await panel.getByRole('button',{name:'Restore appearance preferences'}).click();
  await expect(page.getByText('Đã khôi phục tùy chọn giao diện.')).toBeVisible();
  await appearance(page,previous);
  await page.reload();
  await appearance(page,previous);
});
