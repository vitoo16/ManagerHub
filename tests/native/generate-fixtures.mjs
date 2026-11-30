import { registerHooks } from 'node:module';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { writeFile } from 'node:fs/promises';

// Run the existing TypeScript oracle directly; no duplicated fixture writer.
registerHooks({
  resolve(specifier, context, next) {
    try { return next(specifier, context); }
    catch (error) {
      if (specifier.startsWith('.') && !specifier.endsWith('.ts')) return next(specifier + '.ts', context);
      throw error;
    }
  }
});

const { buildSyntheticFm2013Save, SYNTHETIC_TEST_HMAC_KEY } =
  await import('../../packages/domain/src/fm2013-offline/synthetic.ts');
const { parseFm2013Container, extractFm2013Member, parseSaveGameSummary } =
  await import('../../packages/domain/src/fm2013-offline/afe-container.ts');
const { SAVE_COMPATIBILITY_PROFILES } = await import('../../packages/domain/src/save-compatibility.ts');

const directory = process.argv[2];
if (!directory) throw new Error('A temporary fixture output directory is required.');
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const cases = [];
for (const profile of SAVE_COMPATIBILITY_PROFILES.filter(profile => profile.family === 'afe' && profile.verification === 'verified')) {
  for (const compressed of [false, true]) {
    cases.push({ file: `${profile.build}-${compressed ? 'compressed' : 'plain'}.fm`,
      spec: { gameVersion: profile.build, compressed } });
  }
}
cases.push({ file: 'without-summary.fm', spec: { omitSummary: true } });
const manifest = [];
for (const { file, spec } of cases) {
  const bytes = await buildSyntheticFm2013Save(spec);
  const container = await parseFm2013Container(bytes);
  const members = [];
  for (const member of container.allMembers) {
    const raw = await extractFm2013Member(bytes, container, member.filename);
    if (!raw) throw new Error('Expected a root member.');
    members.push({ path: member.fullPath, offset: member.offset, storedBytes: member.storedBytes,
      uncompressedBytes: member.reportedUncompressedBytes, sha256: sha(raw) });
  }
  const summaryBytes = await extractFm2013Member(bytes, container, 'save_game_summary.dat');
  const summary = summaryBytes && parseSaveGameSummary(summaryBytes);
  await writeFile(join(directory, file), bytes, { flag: 'wx' });
  manifest.push({ file, sha256: sha(bytes), size: bytes.length, compressed: container.compressed, members,
    summary: summary ? { databaseLabel: summary.dbString, gameVersion: summary.gameVersion, gameDate: summary.gameDate } : null });
}
await writeFile(join(directory, 'manifest.json'), JSON.stringify({
  fixtures: manifest, syntheticKey: Array.from(SYNTHETIC_TEST_HMAC_KEY)
}), { flag: 'wx' });
