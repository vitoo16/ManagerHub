#!/usr/bin/env node
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const config = JSON.parse(readFileSync(join(root, 'ci/local-pipeline.json'), 'utf8'));
const git = (args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim();
if (git(['status', '--porcelain'])) throw new Error('Refusing release staging from a dirty worktree.');
const sha = git(['rev-parse', 'HEAD']);
const destination = join(root, '.local-ci', 'releases', sha.slice(0, 12) + '-' + Date.now());
mkdirSync(destination, { recursive: true });
const staged = [...config.releaseOutputs];
if (config.desktopBundle) {
  const desktopConfig = JSON.parse(readFileSync(join(root, config.desktopBundle.config), 'utf8'));
  const prefix = desktopConfig.productName + '_' + desktopConfig.version + '_';
  const extensions = { nsis: '.exe', msi: '.msi' };
  for (const target of desktopConfig.bundle.targets) {
    if (!Object.hasOwn(extensions, target)) throw new Error('Unsupported desktop installer target: ' + target);
    const directory = join(config.desktopBundle.directory, target);
    const installers = readdirSync(join(root, directory), { withFileTypes: true }).filter(entry =>
      entry.isFile() && entry.name.startsWith(prefix) && entry.name.endsWith(extensions[target]));
    if (installers.length !== 1) throw new Error('Expected exactly one current-version installer for ' + target);
    staged.push(join(directory, installers[0].name));
  }
}
for (const path of staged) {
  const source = resolve(root, path);
  if (!existsSync(source)) throw new Error('Missing build output: ' + path);
  const stat = statSync(source);
  if (stat.isDirectory() ? readdirSync(source).length === 0 : !stat.isFile() || stat.size === 0) {
    throw new Error('Empty or invalid build output: ' + path);
  }
  const target = join(destination, path);
  mkdirSync(dirname(target), { recursive: true });
  cpSync(source, target, { recursive: true });
}
writeFileSync(join(destination, 'manifest.json'), JSON.stringify({
  repository: config.repository, sha, createdAt: new Date().toISOString(),
  files: staged, kind: 'LOCAL_RELEASE_CANDIDATE_ONLY',
  verifiedProductionDeployment: false,
}, null, 2) + '\n');
console.log('Staged local release candidate: ' + destination);
