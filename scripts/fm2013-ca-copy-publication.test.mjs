import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { lstat, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { publishVerifiedCopy } from './fm2013-ca-copy-publication.mjs';

async function scratch(t) {
  const directory = await mkdtemp(join(tmpdir(), 'managerhub-ca-copy-test-'));
  t.after(() => rm(directory, { recursive: true, force: true }));
  return directory;
}

test('failed verification leaves no destination and removes the staged copy', async t => {
  const directory = await scratch(t);
  const output = join(directory, 'verified.fm');
  await assert.rejects(publishVerifiedCopy(output, Buffer.from('test data'), async staged => {
    assert.equal(await readFile(staged, 'utf8'), 'test data');
    throw new Error('verification failed');
  }), /verification failed/u);
  assert.deepEqual(await readdir(directory), []);
});

test('racing publishers leave exactly one complete destination and preserve the source', async t => {
  const directory = await scratch(t);
  const source = join(directory, 'original.fm');
  const output = join(directory, 'verified.fm');
  await writeFile(source, 'immutable original');
  const values = ['first result', 'second result'];
  const outcomes = await Promise.allSettled(values.map(value =>
    publishVerifiedCopy(output, Buffer.from(value), async staged => {
      assert.equal(await readFile(staged, 'utf8'), value);
    })
  ));
  const winner = outcomes.findIndex(result => result.status === 'fulfilled');
  assert.ok(winner >= 0);
  assert.equal(outcomes[1 - winner].reason?.code, 'EEXIST');
  assert.equal(await readFile(output, 'utf8'), values[winner]);
  assert.equal(await readFile(source, 'utf8'), 'immutable original');
  assert.deepEqual((await readdir(directory)).sort(), ['original.fm', 'verified.fm']);
});

test('forced process exit before publication leaves source and destination safe and allows a retry', { timeout: 10000 }, async t => {
  const directory = await scratch(t);
  const source = join(directory, 'original.fm');
  const output = join(directory, 'verified.fm');
  await writeFile(source, 'immutable original');
  const publisher = new URL('./fm2013-ca-copy-publication.mjs', import.meta.url).href;
  const program = [
    `import { publishVerifiedCopy } from ${JSON.stringify(publisher)};`,
    'await publishVerifiedCopy(process.argv[1], Buffer.from("unpublished staged data"), () => {',
    '  process.send("staged");',
    '  return new Promise(() => setInterval(() => {}, 1000));',
    '});'
  ].join('\n');
  const child = spawn(process.execPath, ['--input-type=module', '--eval', program, output],
    { stdio: ['ignore', 'ignore', 'inherit', 'ipc'] });
  const exited = once(child, 'exit');
  try {
    const signal = await Promise.race([
      once(child, 'message').then(([message]) => message),
      exited.then(() => 'unexpected exit')
    ]);
    assert.equal(signal, 'staged');
    assert.equal(child.kill('SIGKILL'), true);
    await exited;
    await assert.rejects(lstat(output), { code: 'ENOENT' });
    assert.equal(await readFile(source, 'utf8'), 'immutable original');
    const uncommitted = (await readdir(directory)).find(name => name.startsWith('.managerhub-ca-'));
    assert.ok(uncommitted);
    assert.equal(await readFile(join(directory, uncommitted, 'copy.fm'), 'utf8'), 'unpublished staged data');
    await publishVerifiedCopy(output, Buffer.from('verified retry'), async staged => {
      assert.equal(await readFile(staged, 'utf8'), 'verified retry');
    });
    assert.equal(await readFile(output, 'utf8'), 'verified retry');
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill('SIGKILL');
    await exited;
  }
});
