import './register-typescript.mjs';
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { ATTRIBUTE_LABELS, parsePlayerExport } = await import('../../packages/domain/src/player-import.ts');
const { isNativePlayerExport } = await import('../../packages/domain/src/player-library.ts');
const { readPlayerArchive, encodePlayerArchive, portablePlayerRecordFromValue } = await import('../../packages/domain/src/player-archive.ts');
const [action, root] = process.argv.slice(2);
const date = '2026-12-05T08:00:00.000Z';
const columns = ['Tên cầu thủ', 'Vị trí', 'Tuổi', 'CLB', 'Nationality', ...Object.values(ATTRIBUTE_LABELS), 'CA', 'PA', 'Pas'];
const full = ['\uFEFF' + columns.join(';'), ['"Nguyễn, Văn A"', 'ST', '22', '"Harbor; City"', 'Việt Nam', ...columns.slice(5,-3).map((_,i)=>String(i%20+1)), '190','199','20'].join(';'),
  ['"B ""quoted""\nName"', 'MC','09','—','-', ...columns.slice(5,-3).map((_,i)=>i%3===0?'--':i%3===1?'-':'12'), '150','200','15'].join(';'),
  ';ST;23;Club;Vietnam;19'].join('\r\n');
const simple = 'Player\tPos\tAge\tClub\tNat\tPas\tPace\tCurrent Ability\nAna\tGK\t60\tHarbor\tBrazil\t20\t9\t180\nB\tST\t61\t-\t—\t0\t21\t';
const html = '<html><body><table><tr><td>Menu</td><td>Ignore</td></tr></table>' +
  '<script>const x = "<table><tr><td>fake</td><td>99</td></tr></table>";</script>' +
  '<table><thead><tr><th>Full Name</th><th>Position</th><th>Age</th><th>Club</th><th>Passing</th><th>Pace</th><th>PA</th></tr></thead>' +
  '<tbody><tr><td><a href="https://example.invalid/never">Nguyễn&nbsp;Văn &amp; A</a><script>bad()</script><img src="https://example.invalid/never"></td><td>ST</td><td>21</td><td>Harbor &lt;City&gt;</td><td>15</td><td>19</td><td>200</td></tr>' +
  '<tr><td>Second &#x1F600;</td><td>MC</td><td>12</td><td>—</td><td>?</td><td>-</td><td>180</td></tr>' +
  '<tr><td>—</td><td>GK</td><td>22</td><td>Club</td><td>20</td><td>20</td><td>100</td></tr></tbody></table></body></html>';
const equivalent = 'Full Name,Position,Age,Club,Passing,Pace,PA\nNguyễn Văn & A,ST,21,Harbor <City>,15,19,200\nSecond 😀,MC,12,—,?,-,180\n—,GK,22,Club,20,20,100';
const omitted = '<table><tr><th>Name<th>Position<th>Pas<tr><td>One<td>ST<td>15<tr><td>Two<td>GK<td>-</table>';
const cases = [
  ['all.csv', full, full],
  ['simple.tsv', simple, simple],
  ['table.html', html, equivalent],
  ['omitted.htm', omitted, 'Name,Position,Pas\nOne,ST,15\nTwo,GK,-'],
  ['names.csv', 'Player,Club\nExample,Club', 'Player,Club\nExample,Club'],
];
if (action === 'generate') {
  for (const [file, raw, csv] of cases) {
    await writeFile(join(root,file),raw);
    const expected = parsePlayerExport(csv,file,date);
    await writeFile(join(root,file+'.expected.json'),JSON.stringify(expected));
  }
} else if(action === 'verify') {
  for(const [file, , csv] of cases) {
    const archive = await readPlayerArchive(await readFile(join(root,file+'.archive.json'),'utf8'));
    const record=JSON.parse(archive.raw);
    assert(isNativePlayerExport(record));
    assert.deepEqual(record.dataset,parsePlayerExport(csv,file,date));
    assert.equal(JSON.stringify(record.dataset),JSON.stringify(parsePlayerExport(csv,file,date)), "Exact browser property order for the same direct import");
    assert.equal(encodePlayerArchive(await portablePlayerRecordFromValue(record)),encodePlayerArchive(archive));
  }
  console.log('Actual TypeScript CSV parser and native exports agree for all five normalized datasets; exact native archive bytes re-export unchanged.');
} else if (action === 'verify-html-browser') {
  const { build }=await import('vite');
  const { chromium }=await import('@playwright/test');
  const bundle=await build({configFile:false,logLevel:'silent',build:{write:false,minify:false,lib:{entry:'packages/domain/src/player-import.ts',name:'ManagerHubImport',formats:['iife']}}});
  const code=bundle[0].output.find(item=>item.type==='chunk').code;
  const browser=await chromium.launch({...(process.env.CHROMIUM_PATH?{executablePath:process.env.CHROMIUM_PATH}:{}),headless:true});
  try {
    const page=await browser.newPage();
    await page.route('**/*',route=>route.abort());
    await page.addScriptTag({content:code});
    for(const [file,raw] of cases.filter(([f])=>/\.html?$/u.test(f))){
      const expected=await page.evaluate(({raw,file,date})=>globalThis.ManagerHubImport.parsePlayerHtml(raw,file,date),{raw,file,date});
      const archive=await readPlayerArchive(await readFile(join(root,file+'.archive.json'),'utf8'));
      assert.deepEqual(JSON.parse(archive.raw).dataset,expected);
    }
  } finally {await browser.close();}
  console.log('Actual Chromium DOMParser-based TypeScript HTML parsing agrees for both native HTML fixtures.');
} else throw new Error('Unknown player export oracle action');
