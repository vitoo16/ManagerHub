import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, rmdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { checkNativePe, parseCargoTree, parseNativeDllImports, selectNativeArtifact, collectNotices, assertSameSource, resolveCommercialBuild, resolveSigningConfig, buildSignToolArgs, DEFAULT_TIMESTAMP_URL, sha256, PACKAGE } from './gpui-release-lib.mjs';
import { prepareSmokeHost, smokeHostEnvironment, smokeHostPath, validateSmokeHost } from './gpui-smoke-host.mjs';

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

test('native smoke selects an explicit absolute host or the system 5.1 path', () => {
  const SystemRoot = 'C:\\Windows';
  assert.equal(smokeHostPath({ SystemRoot }), 'C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe');
  assert.equal(smokeHostPath({ SystemRoot, MANAGERHUB_SMOKE_POWERSHELL: 'D:/PowerShell 7/pwsh.exe' }),
    'D:\\PowerShell 7\\pwsh.exe');
  for (const path of ['', 'pwsh.exe', '\\pwsh.exe', 'C:pwsh.exe', 'C:/PowerShell/pwsh.ps1']) {
    assert.throws(() => smokeHostPath({ SystemRoot, MANAGERHUB_SMOKE_POWERSHELL: path }), /absolute/u);
  }
});

test('native smoke removes inherited module paths while retaining policy and system variables', () => {
  const env = { PSModulePath: 'desktop modules', pSModulePATH: 'core modules', PSExecutionPolicyPreference: 'AllSigned',
    SystemRoot: 'C:\\Windows', PATH: 'tools' };
  assert.deepEqual(smokeHostEnvironment(env), {
    PSExecutionPolicyPreference: 'AllSigned', SystemRoot: env.SystemRoot, PATH: env.PATH,
  });
  assert.equal(env.PSModulePath, 'desktop modules');
});

test('smoke preflight validates actual host identity, edition, version and permitted policy evidence', () => {
  const executablePath = 'C:\\PowerShell\\pwsh.exe';
  const report = { executablePath, version: '7.7.0', edition: 'Core', executionPolicy: 'RemoteSigned',
    executionPolicyScopes: {
      MachinePolicy: 'Undefined', UserPolicy: 'Undefined', Process: 'Undefined',
      CurrentUser: 'Undefined', LocalMachine: 'RemoteSigned',
    },
  };
  assert.equal(validateSmokeHost(report, 'c:/powershell/pwsh.exe'), report);
  assert.doesNotThrow(() => validateSmokeHost({ ...report, edition: 'Desktop', version: '5.1.26100.1' }, executablePath));
  for (const changed of [{ executablePath: 'C:\\other\\pwsh.exe' }, { version: '7.3.0' },
    { version: '7.7.0-preview.1' }, { edition: 'Desktop' }, { executionPolicy: 'Restricted' },
    { executionPolicy: 'Bypass' }, { executionPolicyScopes: {} }]) {
    assert.throws(() => validateSmokeHost({ ...report, ...changed }, executablePath), /BLOCKED:/u);
  }
});

test('missing explicitly selected smoke host fails before packaging without implicit fallback',
  { skip: process.platform !== 'win32' }, () => {
    const directory = mkdtempSync(join(tmpdir(), 'gpui-host-'));
    try {
      assert.throws(() => prepareSmokeHost('scripts/gpui-smoke.ps1', process.cwd(), {
        ...process.env, MANAGERHUB_SMOKE_POWERSHELL: join(directory, 'missing.exe'),
      }), /selected smoke PowerShell executable is unavailable/u);
    } finally { rmdirSync(directory); }
  });

test('commercial build resolution defaults disabled and requires production pubkey when enabled', () => {
  assert.deepEqual(resolveCommercialBuild({}), { enabled: false, pubkeyHex: null });
  assert.deepEqual(resolveCommercialBuild({ MANAGERHUB_COMMERCIAL_BUILD: '0' }), { enabled: false, pubkeyHex: null });
  assert.throws(() => resolveCommercialBuild({ MANAGERHUB_COMMERCIAL_BUILD: 'yes' }), /Invalid MANAGERHUB_COMMERCIAL_BUILD/u);
  assert.throws(() => resolveCommercialBuild({ MANAGERHUB_COMMERCIAL_BUILD: '1' }), /MANAGERHUB_LICENSE_PUBKEY_HEX/u);
  assert.throws(() => resolveCommercialBuild({
    MANAGERHUB_COMMERCIAL_BUILD: '1',
    MANAGERHUB_LICENSE_PUBKEY_HEX: 'not-hex',
  }), /MANAGERHUB_LICENSE_PUBKEY_HEX/u);
  const pubkey = 'a'.repeat(64);
  assert.deepEqual(resolveCommercialBuild({
    MANAGERHUB_COMMERCIAL_BUILD: '1',
    MANAGERHUB_LICENSE_PUBKEY_HEX: pubkey.toUpperCase(),
  }), { enabled: true, pubkeyHex: pubkey });
});

test('Authenticode signing config defaults unsigned, validates thumbprint/PFX, and rejects malformed inputs', () => {
  assert.equal(resolveSigningConfig({}), null);
  const thumb = '0123456789abcdef0123456789abcdef01234567';
  const thumbCfg = resolveSigningConfig({ MANAGERHUB_SIGN_THUMBPRINT: thumb });
  assert.deepEqual(thumbCfg, {
    mode: 'thumbprint',
    thumbprint: thumb.toUpperCase(),
    timestampUrl: DEFAULT_TIMESTAMP_URL,
    signtool: 'signtool.exe',
  });
  assert.deepEqual(buildSignToolArgs(thumbCfg, 'C:\\app.exe'), [
    'sign', '/fd', 'SHA256', '/sha1', thumb.toUpperCase(), '/tr', DEFAULT_TIMESTAMP_URL, '/td', 'SHA256', 'C:\\app.exe',
  ]);
  const pfxCfg = resolveSigningConfig({
    MANAGERHUB_SIGN_PFX: 'D:\\Vault\\codesign.pfx',
    MANAGERHUB_SIGN_PASSWORD: 'secret',
    MANAGERHUB_TIMESTAMP_URL: 'https://timestamp.sectigo.com',
  });
  assert.equal(pfxCfg.mode, 'pfx');
  assert.equal(pfxCfg.timestampUrl, 'https://timestamp.sectigo.com');
  assert.deepEqual(buildSignToolArgs(pfxCfg, 'C:\\setup.exe'), [
    'sign', '/fd', 'SHA256', '/f', 'D:\\Vault\\codesign.pfx', '/p', 'secret', '/tr', 'https://timestamp.sectigo.com', '/td', 'SHA256', 'C:\\setup.exe',
  ]);
  assert.throws(() => resolveSigningConfig({
    MANAGERHUB_SIGN_THUMBPRINT: thumb,
    MANAGERHUB_SIGN_PFX: 'D:\\Vault\\codesign.pfx',
    MANAGERHUB_SIGN_PASSWORD: 'secret',
  }), /Ambiguous signing config/u);
  assert.throws(() => resolveSigningConfig({ MANAGERHUB_SIGN_THUMBPRINT: 'bad' }), /40-char SHA-1/u);
  assert.throws(() => resolveSigningConfig({ MANAGERHUB_SIGN_PFX: 'relative.pfx', MANAGERHUB_SIGN_PASSWORD: 'pw' }), /absolute Windows/u);
  assert.throws(() => resolveSigningConfig({ MANAGERHUB_SIGN_PFX: 'D:\\Vault\\codesign.pfx' }), /MANAGERHUB_SIGN_PASSWORD/u);
  assert.throws(() => resolveSigningConfig({
    MANAGERHUB_SIGN_THUMBPRINT: thumb,
    MANAGERHUB_TIMESTAMP_URL: 'ftp://invalid.example',
  }), /MANAGERHUB_TIMESTAMP_URL/u);
});
