import assert from 'node:assert/strict';
import test from 'node:test';
import { runWriterCertification } from './fm2013-writer-certification.mjs';

const common = ['--source', 'source.fm', '--executable', 'fm.exe', '--receipt', 'receipt.json',
  '--trace', 'trace.etl', '--output', 'output.fm'];

test('requires an explicit plan for field certification and never falls back to a CA-only command', async () => {
  await assert.rejects(runWriterCertification(common, 'fields'), /Missing --plan/u);
  await assert.rejects(runWriterCertification([...common, '--plan', 'fields.json', '--player', '12', '--ca', '101'], 'fields'), /selected certification command/u);
  await assert.rejects(runWriterCertification([...common, '--player', '12', '--ca', '101', '--plan', 'fields.json'], 'ca'), /selected certification command/u);
});

test('CA command retains distinct player, bounded batch and destination constraints', async () => {
  await assert.rejects(runWriterCertification([...common, '--player', '12', '--ca', '201'], 'ca'), /valid certification targets/u);
  await assert.rejects(runWriterCertification([...common, '--player', '12', '--ca', '101', '--player', '12', '--ca', '102'], 'ca'), /valid certification targets/u);
  await assert.rejects(runWriterCertification([...common.slice(0, -1), 'output.fm:stream', '--player', '12', '--ca', '101'], 'ca'), /fresh .fm destination/u);
});
