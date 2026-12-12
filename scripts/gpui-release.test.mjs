import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { checkNativePe, parseCargoTree, parseNativeDllImports, selectNativeArtifact, collectNotices, assertSameSource, sha256, PACKAGE } from './gpui-release-lib.mjs';

const pe = () => {
  const bytes = Buffer.alloc(512);
  bytes.write('MZ', 'ascii');
  bytes.writeUInt32LE(128, 0x3c);
  bytes.write('PE\0\0', 128, 'ascii');
  bytes.writeUInt16LE(0x8664, 132);
  bytes.writeUInt16LE(240, 148);
  bytes.writeUInt16LE(0x20b, 152);
  bytes.writeUInt16LE(2, 220);
  return bytes;
};
test('release gate rejects console, x86, malformed and non-PE bytes', () => {
  checkNativePe(pe());
  for (const [offset, bad] of [[132, 0x14c], [152, 0x10b], [220, 3]]) {
    const bytes = pe();
    bytes.writeUInt16LE(bad, offset);
    assert.throws(() => checkNativePe(bytes), /Windows GUI/u);
  }
  const invalid = pe();
  invalid.writeUInt32LE(0xffffffff, 0x3c);
  assert.throws(() => checkNativePe(invalid));
  assert.throws(() => checkNativePe(Buffer.from('not an exe')));
});

const graphFixture = `${PACKAGE} v0.1.0 (/path/workspace)|
gpui-kit v0.12.0|Apache-2.0
serde v1.0.228|MIT OR Apache-2.0
serde v1.0.228|MIT OR Apache-2.0 (*)
serde_derive v1.0.228 (proc-macro)|MIT OR Apache-2.0`;
test('only the selected native normal graph is eligible, no WebView or Tauri dependency', () => {
  const rows = parseCargoTree(graphFixture);
  assert.equal(rows.length, 4);
  assert.equal(rows.find(row => row.name === 'serde').license, 'MIT OR Apache-2.0');
  for (const name of ['wry', 'tauri', 'tauri-runtime-wry', 'webview2-com', 'gpui-webview']) {
    assert.throws(() => parseCargoTree(graphFixture + '\n' + name + ' v1.0.0|MIT'), /Forbidden/u);
  }
  assert.throws(() => parseCargoTree('serde v1.0.228|MIT'), /Missing native/u);
});
test('MSVC DLL inventory is normalized and forbids embedded browser runtimes', () => {
  const output = 'Image has the following dependencies:\r\n    KERNEL32.dll\r\n    d3d11.dll\r\n    kernel32.DLL\r\n    VCRUNTIME140.dll\r\n';
  assert.deepEqual(parseNativeDllImports(output), ['d3d11.dll', 'kernel32.dll', 'vcruntime140.dll']);
  assert.throws(() => parseNativeDllImports(output + '    WebView2Loader.dll\r\n'), /Forbidden/u);
  assert.throws(() => parseNativeDllImports('no imports'), /did not report/u);
});
test('artifact selection trusts Cargo success and exact native manifest, not stale guessed path', () => {
  const manifest = join(tmpdir(), 'managerhub', 'Cargo.toml');
  const event = { reason: 'compiler-artifact', manifest_path: manifest,
    target: { name: PACKAGE, kind: ['bin'] }, executable: join(tmpdir(), 'exact.exe') };
  const finished = { reason: 'build-finished', success: true };
  assert.equal(selectNativeArtifact([event, finished], manifest), event.executable);
  for (const events of [[event], [event, { ...finished, success: false }], [event, event, finished],
    [{ ...event, manifest_path: 'other/Cargo.toml' }, finished],
    [{ ...event, target: { name: PACKAGE, kind: ['lib'] } }, finished]]) {
    assert.throws(() => selectNativeArtifact(events, manifest), /one successful/u);
  }
});
test('notices include only known dependency license texts and no private paths', () => {
  const root = mkdtempSync(join(tmpdir(), 'gpui-notices-'));
  try {
    const dir = join(root, 'gpui-kit-0.12.0');
    mkdirSync(dir);
    writeFileSync(join(dir, 'LICENSE'), 'Synthetic notice');
    writeFileSync(join(dir, 'unrelated.txt'), 'Not a license');
    const graph = parseCargoTree(graphFixture);
    const event = { reason: 'compiler-artifact', manifest_path: join(dir, 'Cargo.toml') };
    const notice = collectNotices([event, event], graph);
    assert.match(notice, /gpui-kit 0.12.0/u);
    assert.match(notice, /Synthetic notice/u);
    assert.equal(notice.match(/Synthetic notice/gu).length, 1);
    assert(!notice.includes(root));
    assert(!notice.includes('Not a license'));
  } finally { rmSync(root, { recursive: true, force: true }); }
});
test('candidate provenance refuses dirty, moved or altered source and lock/toolchain', () => {
  const initial = { clean: true, head: 'commit', tree: 'tree', lockSha256: sha256('locked'), toolchainSha256: sha256('pin') };
  assert.doesNotThrow(() => assertSameSource(initial, { ...initial }));
  for (const [key, value] of [['clean', false], ['head', 'new'], ['tree', 'new'], ['lockSha256', 'bad'], ['toolchainSha256', 'bad']]) {
    assert.throws(() => assertSameSource(initial, { ...initial, [key]: value }), /changed/u);
  }
});
test('installer protects shared data and keeps only exact program files in uninstall scope', () => {
  const script = readFileSync(new URL('../apps/desktop-native/installer/setup.nsi', import.meta.url), 'utf8');
  assert.match(script, /^RequestExecutionLevel user$/mu);
  assert.match(script, /\$LOCALAPPDATA\\Programs\\ManagerHub Native/u);
  assert.match(script, /ManagerHubNative"/u);
  assert.match(script, /CheckOrdinary/u);
  assert.match(script, /Rename "\$INSTDIR\\current" "\$INSTDIR\\previous"/u);
  assert.doesNotMatch(script, /RMDir\s+\/r|DeleteRegKey\s+HKLM|com\.managerhub\.desktop|\.fm"|nsProcess|taskkill/iu);
  assert.doesNotMatch(script, /\bExec(?:Wait)?\s/u);
});
test('Linux stage cannot claim a Windows installer candidate', { skip: process.platform === 'win32' }, () => {
  const script = new URL('./gpui-stage-release.mjs', import.meta.url);
  const result = spawnSync(process.execPath, [fileURLToPath(script)], { encoding: 'utf8' });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /BLOCKED: x64 Windows/u);
  assert.doesNotMatch(result.stdout, /Local GPUI installer candidate/u);
});

test('installed QA smoke cannot install without explicit opt-in', { skip: process.platform !== 'win32' }, () => {
  const script = fileURLToPath(new URL('./gpui-stage-release.mjs', import.meta.url));
  const env = { ...process.env };
  delete env.MANAGERHUB_QA_INSTALL;
  const result = spawnSync(process.execPath, [script, '--smoke', '--installed-smoke'], { encoding: 'utf8', env });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /BLOCKED: installed smoke requires MANAGERHUB_QA_INSTALL=1/u);
  assert.doesNotMatch(result.stdout, /Local GPUI installer candidate/u);
  const invalid = spawnSync(process.execPath, [script, '--installed-smoke'], { encoding: 'utf8', env });
  assert.equal(invalid.status, 1);
  assert.match(invalid.stderr, /Usage:/u);
});
