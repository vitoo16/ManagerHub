// Local build evidence helpers. No runtime dependency or network publication.
import { createHash } from 'node:crypto';
import { lstatSync, readFileSync, readdirSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';

export const TARGET = 'x86_64-pc-windows-msvc';
export const PACKAGE = 'managerhub-desktop-native';
export const NSIS_VERSION = '3.12';
export const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');

export function checkNativePe(bytes) {
  if (bytes.length < 128 || bytes.toString('ascii', 0, 2) !== 'MZ') throw new Error('Missing DOS executable header');
  const pe = bytes.readUInt32LE(0x3c);
  if (pe < 64 || pe > 65536 || pe + 96 > bytes.length ||
      bytes.toString('ascii', pe, pe + 4) !== 'PE\0\0' ||
      bytes.readUInt16LE(pe + 4) !== 0x8664 ||
      bytes.readUInt16LE(pe + 20) < 72 ||
      bytes.readUInt16LE(pe + 24) !== 0x20b ||
      bytes.readUInt16LE(pe + 92) !== 2) throw new Error('Expected x64 PE32+ Windows GUI executable');
}

export function parseCargoTree(raw) {
  const entries = new Map();
  for (const line of raw.trim().split(/\r?\n/u)) {
    const match = /^([\w-]+) v([^\s|]+)(?: [^|]+)?\|([^|]*?)(?: \(\*\))?$/u.exec(line);
    if (!match) throw new Error('Unexpected Cargo tree row');
    const [, name, version, license] = match;
    if (/^(?:tauri(?:-|$)|wry$|webview2(?:-|$)|gpui-webview(?:-|$)|electron$)/iu.test(name)) {
      throw new Error('Forbidden embedded WebView/runtime package: ' + name);
    }
    entries.set(name + '@' + version, { name, version, license: license.trim() || null });
  }
  if (!Array.from(entries.values()).some(row => row.name === PACKAGE) ||
      !Array.from(entries.values()).some(row => row.name === 'gpui-kit')) {
    throw new Error('Missing native GPUI package graph');
  }
  return [...entries.values()].sort((a, b) => (a.name + '@' + a.version).localeCompare(b.name + '@' + b.version, 'en'));
}

export function parseNativeDllImports(output) {
  const dlls = [...new Set([...output.matchAll(/^\s*([a-z0-9_.-]+\.dll)\s*$/gimu)].map(match => match[1].toLowerCase()))].sort();
  if (dlls.length === 0) throw new Error('MSVC dumpbin did not report native DLL dependencies');
  if (dlls.some(name => /(?:webview2|node\.dll|electron|chrome)/iu.test(name))) {
    throw new Error('Forbidden runtime DLL in native executable');
  }
  return dlls;
}

export function selectNativeArtifact(events, manifest) {
  const executables = events.filter(event => event.reason === 'compiler-artifact' && typeof event.manifest_path === 'string' &&
    resolve(event.manifest_path) === resolve(manifest) && event.target?.name === PACKAGE &&
    event.target?.kind?.includes('bin') && typeof event.executable === 'string');
  if (executables.length !== 1 || !events.some(event => event.reason === 'build-finished' && event.success)) {
    throw new Error('Cargo did not report one successful native executable artifact');
  }
  return executables[0].executable;
}

// Cargo compiler artifacts identify the actual source directories. Do not scan
// arbitrary local data or include absolute build-machine paths in the notices.
export function collectNotices(events, graph) {
  const byKey = new Map(graph.map(row => [row.name + '@' + row.version, row]));
  const seen = new Set();
  const sections = ['ManagerHub Native — dependency notice inventory\n',
    'This is an inventory of declared licenses and bundled notices, not a distribution-license approval.\n'];
  for (const event of events) {
    if (event.reason !== 'compiler-artifact' || typeof event.manifest_path !== 'string') continue;
    const dir = dirname(event.manifest_path);
    if (seen.has(dir)) continue;
    seen.add(dir);
    const row = byKey.get(basename(dir).replace(/-(?=\d+\.\d+\.\d+(?:[-+]|$))/u, '@'));
    if (!row || !row.license) continue;
    const files = readdirSync(dir, { withFileTypes: true }).filter(entry =>
      entry.isFile() && /^(?:licen[sc]e|copying|copyright|notice|unlicense)(?:$|[._-])/iu.test(entry.name));
    sections.push('\n------------------------------------------------------------\n' + row.name + ' ' + row.version + '\nDeclared: ' + row.license + '\n');
    for (const file of files.sort((a, b) => a.name.localeCompare(b.name, 'en'))) {
      const path = join(dir, file.name);
      const meta = lstatSync(path);
      if (!meta.isFile() || meta.isSymbolicLink() || meta.size > 2 * 1024 * 1024) throw new Error('Invalid dependency notice');
      sections.push('\n' + file.name + '\n' + readFileSync(path, 'utf8') + '\n');
    }
    if (!files.length) sections.push('No top-level notice text found; review package source before distribution.\n');
  }
  const result = sections.join('');
  if (Buffer.byteLength(result) > 32 * 1024 * 1024) throw new Error('Dependency notices exceed candidate bound');
  return result;
}

export function assertSameSource(before, after) {
  if (!before.clean || !after.clean || before.head !== after.head || before.tree !== after.tree ||
      before.lockSha256 !== after.lockSha256 || before.toolchainSha256 !== after.toolchainSha256) {
    throw new Error('The committed source or locked inputs changed during candidate build');
  }
}
