#!/usr/bin/env node
// Build a Windows-only, local, unsigned native candidate from a committed tree.
// No publish or user-data migration. Installed smoke is opt-in on a QA-owned Windows account.
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { TARGET, PACKAGE, NSIS_VERSION, sha256, checkNativePe, parseCargoTree, parseNativeDllImports, selectNativeArtifact, collectNotices, assertSameSource, resolveCommercialBuild, resolveSigningConfig, buildSignToolArgs } from './gpui-release-lib.mjs';
import { prepareSmokeHost } from './gpui-smoke-host.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const read = path => readFileSync(join(root, path));
const command = (program, args, cwd = root) => execFileSync(program, args, {
  cwd, encoding: 'utf8', windowsHide: true, maxBuffer: 32 * 1024 * 1024,
}).trim();
const git = args => command('git', args);
const source = () => ({
  clean: git(['status', '--porcelain']) === '',
  head: git(['rev-parse', 'HEAD']),
  tree: git(['rev-parse', 'HEAD^{tree}']),
  lockSha256: sha256(read('Cargo.lock')),
  toolchainSha256: sha256(read('rust-toolchain.toml')),
});
async function cargoBuild(commercial) {
  const buildArgs = ['build', '--release', '--locked', '-p', PACKAGE,
    '--target', TARGET, '--message-format=json-render-diagnostics'];
  if (commercial.enabled) buildArgs.push('--features', 'commercial-licensing');
  const child = spawn('cargo', buildArgs, {
    cwd: root, windowsHide: true, stdio: ['ignore', 'pipe', 'inherit'],
  });
  const exit = new Promise((done, reject) => {
    child.once('error', reject);
    child.once('close', (code, signal) => done({ code, signal }));
  });
  const events = [];
  for await (const line of createInterface({ input: child.stdout, crlfDelay: Infinity })) {
    const event = JSON.parse(line);
    if (event.reason === 'compiler-message') {
      if (event.message?.rendered) process.stderr.write(event.message.rendered);
    } else if (event.reason === 'compiler-artifact' || event.reason === 'build-finished') {
      events.push(event);
    }
  }
  const result = await exit;
  if (result.code !== 0) throw new Error('Native Cargo build failed: ' + (result.signal ?? result.code));
  return events;
}
function signArtifact(targetPath, signing) {
  if (!signing) return;
  execFileSync(signing.signtool, buildSignToolArgs(signing, targetPath), {
    cwd: root, windowsHide: true, stdio: 'inherit',
  });
  execFileSync(signing.signtool, ['verify', '/pa', targetPath], {
    cwd: root, windowsHide: true, stdio: 'inherit',
  });
}
async function main() {
  if (process.platform !== 'win32' || process.arch !== 'x64') {
    throw new Error('BLOCKED: x64 Windows with the pinned Rust/MSVC and NSIS toolchains is required.');
  }
  const commercial = resolveCommercialBuild(process.env);
  const signing = resolveSigningConfig(process.env);
  const args = process.argv.slice(2);
  const installedSmoke = args.includes('--installed-smoke');
  if (args.some(arg => !['--smoke', '--installed-smoke'].includes(arg)) ||
      new Set(args).size !== args.length || (installedSmoke && !args.includes('--smoke'))) {
    throw new Error('Usage: node scripts/gpui-stage-release.mjs [--smoke [--installed-smoke]]');
  }
  if (installedSmoke && process.env.MANAGERHUB_QA_INSTALL !== '1') {
    throw new Error('BLOCKED: installed smoke requires MANAGERHUB_QA_INSTALL=1 on a QA-owned Windows account.');
  }
  for (const key of ['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'RUSTC', 'RUSTC_WRAPPER',
    'RUSTC_WORKSPACE_WRAPPER', 'CARGO_BUILD_RUSTC_WRAPPER', 'CARGO_BUILD_RUSTFLAGS',
    'RUSTUP_TOOLCHAIN', 'CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS']) {
    if (process.env[key]) throw new Error('Refusing nonstandard candidate compiler override: ' + key);
  }
  const before = source();
  if (!before.clean) throw new Error('Refusing native candidate from a dirty worktree.');
  const smokeHost = args.includes('--smoke') && prepareSmokeHost(join(root, 'scripts/gpui-smoke.ps1'), root);
  if (smokeHost) console.log('Native smoke host: ' + JSON.stringify(smokeHost.receipt));
  const rust = command('rustc', ['-Vv']);
  const pin = /^channel\s*=\s*"([\d.]+)"$/mu.exec(read('rust-toolchain.toml').toString())?.[1];
  if (!pin || !rust.split(/\r?\n/u).includes('release: ' + pin) || !rust.split(/\r?\n/u).includes('host: ' + TARGET)) {
    throw new Error('Pinned native MSVC Rust host is required.');
  }
  const nsis = process.env.MAKENSIS ?? 'makensis.exe';
  const nsisVersion = command(nsis, ['/VERSION']);
  if (!new RegExp('^v?' + NSIS_VERSION.replaceAll('.', '\\.') + '$', 'u').test(nsisVersion)) {
    throw new Error('Requires NSIS ' + NSIS_VERSION + '; found ' + nsisVersion);
  }
  const treeArgs = ['tree', '--locked', '-p', PACKAGE, '--target', TARGET,
    '-e', 'normal', '--prefix', 'none', '--format', '{p}|{l}'];
  if (commercial.enabled) treeArgs.push('--features', 'commercial-licensing');
  const rawGraph = command('cargo', treeArgs);
  const graph = parseCargoTree(rawGraph);
  const version = graph.find(row => row.name === PACKAGE).version;
  if (!/^\d+\.\d+\.\d+$/u.test(version)) throw new Error('Unsupported installer package version');
  const events = await cargoBuild(commercial);
  const exe = selectNativeArtifact(events, join(root, 'apps/desktop-native/Cargo.toml'));
  const binary = readFileSync(exe);
  checkNativePe(binary);
  const dllImports = parseNativeDllImports(command('dumpbin.exe', ['/DEPENDENTS', exe]));
  const notices = collectNotices(events, graph);
  assertSameSource(before, source());
  const directory = join(root, '.local-ci', 'gpui-releases');
  mkdirSync(directory, { recursive: true });
  const stage = mkdtempSync(join(directory, before.head.slice(0, 12) + '-'));
  const payload = join(stage, 'payload');
  mkdirSync(payload);
  const stagedExe = join(payload, PACKAGE + '.exe');
  writeFileSync(stagedExe, binary, { flag: 'wx' });
  signArtifact(stagedExe, signing);
  writeFileSync(join(payload, 'THIRD-PARTY-NOTICES.txt'), notices, { flag: 'wx' });
  copyFileSync(join(root, 'apps/desktop-native/assets/fonts/OFL.txt'), join(payload, 'BeVietnamPro-OFL.txt'));
  const files = [PACKAGE + '.exe', 'THIRD-PARTY-NOTICES.txt', 'BeVietnamPro-OFL.txt'].map(name => {
    const bytes = readFileSync(join(payload, name));
    return { name, bytes: bytes.length, sha256: sha256(bytes) };
  });
  const manifest = {
    schema: 'managerhub.gpui-candidate.v1',
    kind: signing ? 'SIGNED_NATIVE_CANDIDATE' : 'LOCAL_UNSIGNED_NATIVE_CANDIDATE_ONLY',
    signed: Boolean(signing),
    signingMode: signing ? signing.mode : 'unsigned',
    commercialLicensing: commercial.enabled,
    productionAccepted: false,
    distributionLicenseReview: false,
    source: before, version, target: TARGET, rust, nsisVersion,
    cargo: command('cargo', ['-V']),
    graph,
    dllImports,
    files,
    createdAt: new Date().toISOString(),
  };
  const manifestPath = join(payload, 'release-manifest.json');
  writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n', { flag: 'wx' });
  copyFileSync(join(root, 'apps/desktop-native/installer/setup.nsi'), join(stage, 'setup.nsi'));
  copyFileSync(join(root, 'apps/desktop-native/assets/brand/icon.ico'), join(stage, 'icon.ico'));
  copyFileSync(join(root, 'apps/desktop-native/assets/brand/nsis-welcome.bmp'), join(stage, 'nsis-welcome.bmp'));
  copyFileSync(join(root, 'apps/desktop-native/assets/brand/nsis-header.bmp'), join(stage, 'nsis-header.bmp'));
  console.log(command(nsis, ['/V2', '/WX', '/DVERSION=' + version, 'setup.nsi'], stage));
  const setup = join(stage, 'ManagerHub-Native-Setup.exe');
  signArtifact(setup, signing);
  const setupBytes = readFileSync(setup);
  if (setupBytes.length < 1024 || setupBytes.toString('ascii', 0, 2) !== 'MZ') {
    throw new Error('NSIS did not create a Windows installer');
  }
  assertSameSource(before, source());
  // Only a completed build obtains the outer receipt. Incomplete temporary
  // stages do not have one and must never be considered a signed release.
  writeFileSync(join(stage, 'candidate-receipt.json'), JSON.stringify({
    schema: 'managerhub.gpui-candidate-receipt.v1',
    kind: manifest.kind,
    signed: Boolean(signing),
    commercialLicensing: commercial.enabled,
    productionAccepted: false, source: before,
    installer: { name: 'ManagerHub-Native-Setup.exe', bytes: statSync(setup).size, sha256: sha256(setupBytes) },
    manifestSha256: sha256(readFileSync(manifestPath)),
    runtimeAcceptance: 'not-run',
    ...(smokeHost && { smokeHost: smokeHost.receipt }),
  }, null, 2) + '\n', { flag: 'wx' });
  console.log('Local GPUI installer candidate: ' + stage);
  if (smokeHost) console.log(smokeHost.run(stage));
  if (installedSmoke) {
    // The portable smoke has already checked process-tree cleanup. Install only
    // the newly built candidate, never discover or reuse an older installer.
    assertSameSource(before, source());
    if (sha256(readFileSync(setup)) !== sha256(setupBytes)) throw new Error('Installer changed before QA installation.');
    execFileSync(setup, ['/S'], { cwd: stage, windowsHide: true, timeout: 120_000, stdio: 'inherit' });
    console.log(smokeHost.run(stage, true));
    assertSameSource(before, source());
  }
}
main().catch(error => { console.error(error.message); process.exitCode = 1; });
