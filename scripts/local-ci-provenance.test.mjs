import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

const sourceScript = fileURLToPath(new URL('./local-ci.mjs', import.meta.url));
const stageScript = fileURLToPath(new URL('./local-stage-release.mjs', import.meta.url));
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
const fixtureEnv = { ...process.env };
const localGitVariables = execFileSync('git', ['rev-parse', '--local-env-vars'], {
  encoding: 'utf8', windowsHide: true,
}).trim().split(/\r?\n/u);
for (const name of localGitVariables) delete fixtureEnv[name];
const git = (root, args) => execFileSync('git', args, {
  cwd: root, encoding: 'utf8', windowsHide: true, env: fixtureEnv,
}).trim();

function fixture(run, stageCommand = 'node --version') {
  const root = mkdtempSync(join(tmpdir(), 'managerhub-ci-provenance-'));
  try {
    mkdirSync(join(root, 'scripts'));
    mkdirSync(join(root, 'ci'));
    writeFileSync(join(root, 'scripts', 'local-ci.mjs'), readFileSync(sourceScript));
    writeFileSync(join(root, 'scripts', 'local-stage-release.mjs'), readFileSync(stageScript));
    writeFileSync(join(root, 'tracked.txt'), 'initial\n');
    writeFileSync(join(root, '.gitignore'), '.local-ci/\n');
    writeFileSync(join(root, 'package-lock.json'), '{"lockfileVersion":3}\n');
    writeFileSync(join(root, 'Cargo.lock'), 'pinned-native-lock\n');
    writeFileSync(join(root, 'rust-toolchain.toml'), 'pinned-toolchain\n');
    const config = { repository: 'fixture/managerhub', nodeMajor: Number(process.versions.node.split('.')[0]),
      stages: [{ id: 'fixture-stage', command: stageCommand }],
      profiles: { quick: ['fixture-stage'], release: ['fixture-stage'], 'release-native': ['fixture-stage'],
        'release-legacy': ['fixture-stage'] }, nativeInputs: ['Cargo.lock', 'rust-toolchain.toml'] };
    writeFileSync(join(root, 'ci', 'local-pipeline.json'), JSON.stringify(config) + '\n');
    git(root, ['init', '-q']);
    git(root, ['config', '--local', 'core.autocrlf', 'false']);
    git(root, ['add', '.']);
    git(root, ['-c', 'user.email=ci@example.invalid', '-c', 'user.name=CI Fixture', 'commit', '-qm', 'fixture']);
    return run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}
const latest = (root, profile) => {
  const paths = readdirSync(join(root, '.local-ci', 'runs')).filter(name => name.endsWith('-' + profile));
  assert.equal(paths.length, 1);
  const runDir = join(root, '.local-ci', 'runs', paths[0]);
  return { runDir, summary: JSON.parse(readFileSync(join(runDir, 'summary.json'), 'utf8')) };
};
const launch = (root, profile) => spawnSync(process.execPath, [join(root, 'scripts', 'local-ci.mjs'), '--profile', profile],
  { cwd: root, encoding: 'utf8', windowsHide: true, env: fixtureEnv });

test('clean Local CI embeds exact commit, lockfile/profile hashes and stage log checksum', () => fixture(root => {
  const head = git(root, ['rev-parse', 'HEAD']);
  const result = launch(root, 'quick');
  assert.equal(result.status, 0, result.stderr || result.stdout);
  const { runDir, summary } = latest(root, 'quick');
  assert.equal(summary.success, true);
  assert.equal(summary.acceptanceEligible, true);
  assert.equal(summary.source.gitHead, head);
  assert.equal(summary.source.cleanAtStart, true);
  assert.equal(summary.source.cleanAtEnd, true);
  assert.equal(summary.source.sameGitHeadAtEnd, true);
  assert.equal(summary.source.sameBranchAtEnd, true);
  assert.equal(summary.source.sameInputsAtEnd, true);
  assert.equal(summary.source.ciConfigSha256, sha(readFileSync(join(root, 'ci', 'local-pipeline.json'))));
  assert.equal(summary.source.packageLockSha256, sha(readFileSync(join(root, 'package-lock.json'))));
  assert.equal(summary.source.nativeInputSha256['Cargo.lock'], sha(readFileSync(join(root, 'Cargo.lock'))));
  assert.equal(summary.source.nativeInputSha256['rust-toolchain.toml'], sha(readFileSync(join(root, 'rust-toolchain.toml'))));
  assert.equal(summary.stages[0].status, 'passed');
  assert.equal(summary.stages[0].logSha256, sha(readFileSync(join(runDir, summary.stages[0].logfile))));
}, 'node -e "if (process.env.CI !== \'true\') process.exit(1);"'));

test('dirty Quick can diagnose but is explicitly ineligible; dirty Release refuses before stages', () => fixture(root => {
  writeFileSync(join(root, 'tracked.txt'), 'modified\n');
  const quick = launch(root, 'quick');
  assert.equal(quick.status, 0, quick.stderr || quick.stdout);
  const { summary } = latest(root, 'quick');
  assert.equal(summary.success, true);
  assert.equal(summary.source.cleanAtStart, false);
  assert.equal(summary.acceptanceEligible, false);
  for (const profile of ['release', 'release-native', 'release-legacy']) {
    const release = launch(root, profile);
    assert.equal(release.status, 2);
    assert.match(release.stderr, /Refusing Release on a dirty worktree/u);
  }
  const runs = readdirSync(join(root, '.local-ci', 'runs'));
  assert.equal(runs.length, 1);
}));

test('moving HEAD during a passing stage makes overall CI fail closed', () => fixture(root => {
  const result = launch(root, 'quick');
  assert.equal(result.status, 1, result.stderr || result.stdout);
  const { summary } = latest(root, 'quick');
  assert.equal(summary.stages[0].status, 'passed');
  assert.equal(summary.source.sameGitHeadAtEnd, false);
  assert.equal(summary.success, false);
  assert.equal(summary.acceptanceEligible, false);
}, 'git -c user.email=ci@example.invalid -c user.name=CI commit -q --allow-empty -m moved-during-ci'));

test('changing a native lock input during a passing stage invalidates CI', () => fixture(root => {
  const result = launch(root, 'quick');
  assert.equal(result.status, 1, result.stderr || result.stdout);
  const { summary } = latest(root, 'quick');
  assert.equal(summary.stages[0].status, 'passed');
  assert.equal(summary.source.sameInputsAtEnd, false);
  assert.equal(summary.acceptanceEligible, false);
}, `node -e "require('fs').appendFileSync('Cargo.lock', 'changed')"`));


test('release staging selects current desktop version and rejects ambiguous installers', () => fixture(root => {
  const configPath = join(root, 'ci', 'local-pipeline.json');
  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  config.releaseOutputs = ['web-dist'];
  config.desktopBundle = { directory: 'bundle', config: 'desktop.json' };
  writeFileSync(configPath, JSON.stringify(config));
  writeFileSync(join(root, 'desktop.json'), JSON.stringify({ productName: 'ManagerHub', version: '0.1.0',
    bundle: { targets: ['nsis', 'msi'] } }));
  writeFileSync(join(root, '.gitignore'), '.local-ci/\nweb-dist/\nbundle/\n');
  mkdirSync(join(root, 'web-dist'));
  writeFileSync(join(root, 'web-dist', 'index.html'), '<html></html>');
  mkdirSync(join(root, 'bundle', 'nsis'), { recursive: true });
  mkdirSync(join(root, 'bundle', 'msi'), { recursive: true });
  writeFileSync(join(root, 'bundle', 'nsis', 'ManagerHub_0.1.0_x64-setup.exe'), 'fixture');
  writeFileSync(join(root, 'bundle', 'msi', 'ManagerHub_0.1.0_x64_en-US.msi'), 'fixture');
  writeFileSync(join(root, 'bundle', 'nsis', 'ManagerHub_0.0.1_x64-setup.exe'), 'stale');
  git(root, ['add', '.']);
  git(root, ['-c', 'user.email=ci@example.invalid', '-c', 'user.name=CI Fixture', 'commit', '-qm', 'release fixture']);
  const stage = () => spawnSync(process.execPath, [join(root, 'scripts', 'local-stage-release.mjs')],
    { cwd: root, encoding: 'utf8', windowsHide: true, env: fixtureEnv });
  const result = stage();
  assert.equal(result.status, 0, result.stderr || result.stdout);
  const releaseRoot = join(root, '.local-ci', 'releases');
  const directory = join(releaseRoot, readdirSync(releaseRoot)[0]);
  const receipt = JSON.parse(readFileSync(join(directory, 'manifest.json'), 'utf8'));
  assert.equal(receipt.files.length, 3);
  assert(!receipt.files.some(path => path.includes('0.0.1')));
  writeFileSync(join(root, 'bundle', 'nsis', 'ManagerHub_0.1.0_arm64-setup.exe'), 'ambiguous');
  assert.notEqual(stage().status, 0);
}));

test('release profiles retain shared regression, legacy gate and combined baseline', () => {
  const config = JSON.parse(readFileSync(new URL('../ci/local-pipeline.json', import.meta.url), 'utf8'));
  const shared = ['install', 'lint', 'format', 'typecheck', 'unit-and-node', 'build-budget',
    'playwright-install', 'desktop-mobile-e2e', 'native-windows', 'rust-toolchain',
    'rust-format', 'rust-clippy', 'rust-test'];
  assert.deepEqual(config.profiles.full, shared);
  assert.deepEqual(config.profiles['release-native'], [...shared, 'gpui-installed-package-smoke']);
  assert.deepEqual(config.profiles['release-legacy'], [...shared, 'desktop-package', 'desktop-smoke', 'stage-release']);
  assert.deepEqual(config.profiles.release, [...shared, 'desktop-package', 'desktop-smoke',
    'gpui-package-smoke', 'stage-release']);
  const command = id => config.stages.find(stage => stage.id === id)?.command;
  assert.equal(command('gpui-installed-package-smoke'), 'node scripts/gpui-stage-release.mjs --smoke --installed-smoke');
  assert.equal(command('gpui-package-smoke'), 'node scripts/gpui-stage-release.mjs --smoke');
  assert.equal(command('desktop-smoke'), 'powershell.exe -NoProfile -File scripts/desktop-smoke.ps1');
  for (const stages of Object.values(config.profiles)) {
    assert.equal(new Set(stages).size, stages.length);
    assert(stages.every(id => typeof command(id) === 'string'));
  }
});

test('split release clean-source receipt never claims product acceptance', () => fixture(root => {
  for (const profile of ['release-native', 'release-legacy']) {
    const result = launch(root, profile);
    assert.equal(result.status, 0, result.stderr || result.stdout);
    const { summary } = latest(root, profile);
    assert.equal(summary.profile, profile);
    assert.equal(summary.acceptanceEligible, true);
    assert.equal(summary.productionAccepted, false);
  }
}));

test('split release fails on a failed stage without treating it as skipped', () => fixture(root => {
  for (const profile of ['release-native', 'release-legacy']) {
    const result = launch(root, profile);
    assert.equal(result.status, 1, result.stderr || result.stdout);
    const { summary } = latest(root, profile);
    assert.equal(summary.stages[0].status, 'failed');
    assert.equal(summary.success, false);
    assert.equal(summary.acceptanceEligible, false);
  }
}, 'node -e "process.exit(1)"'));

test('release rejects a worktree made dirty by a passing stage', () => fixture(root => {
  for (const profile of ['release', 'release-native', 'release-legacy']) {
    const result = launch(root, profile);
    assert.equal(result.status, 1, result.stderr || result.stdout);
    const { summary } = latest(root, profile);
    assert.equal(summary.stages[0].status, 'passed');
    assert.equal(summary.source.cleanAtEnd, false);
    assert.equal(summary.success, false);
    assert.equal(summary.acceptanceEligible, false);
    git(root, ['restore', 'tracked.txt']);
  }
}, 'node -e "require(\'fs\').appendFileSync(\'tracked.txt\', \'changed\')"'));
