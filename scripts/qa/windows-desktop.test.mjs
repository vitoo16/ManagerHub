import assert from 'node:assert/strict';
import { mkdtemp, readFile, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';
import { desktopQa } from './windows-desktop.mjs';

test('returns the last observed selectors and records an input conflict as blocked', async (t) => {
  const evidenceDir = await mkdtemp(join(tmpdir(), 'managerhub-uat-test-'));
  t.after(() => rm(evidenceDir, { recursive: true, force: true }));
  const executable = resolve('qa-app.exe');
  const target = { app: `process:${executable}`, id: 1 };
  let nextIndex = 0;
  const sky = {
    list_windows: async () => [target, { app: 'process:other.exe', id: 2 }],
    get_window: async () => target,
    get_window_state: async ({ include_screenshot }) => ({
      window: target,
      accessibility: { tree: `\t${nextIndex++} button Ready` },
      screenshots: include_screenshot ? [{
        id: 'local-shot', width: 20, height: 20, url: 'data:image/png;base64,AA==',
      }] : [],
    }),
  };
  const qa = await desktopQa({ sky, evidenceDir, checkout: '.', executablePaths: { app: executable } });
  const window = await qa.window('app');
  const { state } = await qa.step({
    id: 'ready', target: window, action: async () => {},
    verify: (tree) => /button Ready/u.test(tree), screenshot: true,
  });
  assert.equal(qa.control(state, 'Ready'), 1);
  assert.throws(() => qa.click(state, Number.NaN, 5), /outside the current screenshot/u);
  await assert.rejects(qa.step({
    id: 'interrupted', target: window, verify: () => false,
    action: async () => { throw Error('user input was detected in this window'); },
  }), /user input was detected/u);
  const rows = (await readFile(join(evidenceDir, 'actions.jsonl'), 'utf8')).trim().split('\n')
    .map((line) => JSON.parse(line));
  assert.equal(rows[1].status, 'PASS');
  assert.equal(rows[3].status, 'BLOCKED');
  assert.deepEqual((await readdir(evidenceDir)).sort(), ['actions.jsonl', 'ready-0.png']);
});
