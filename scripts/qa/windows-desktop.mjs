// Run from Codex node_repl with the Windows Computer Use plugin.
import { appendFile, mkdir, realpath, writeFile } from 'node:fs/promises';
import { basename, join, relative, resolve, sep } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

export async function desktopQa({ sky, evidenceDir, checkout, executablePaths }) {
  const root = (await realpath(checkout)).toLowerCase();
  await mkdir(evidenceDir, { recursive: true });
  const output = await realpath(evidenceDir);
  const within = relative(root, output.toLowerCase());
  if (!within || (within !== '..' && !within.startsWith(`..${sep}`) && !within.includes(':'))) {
    throw Error('Use an evidence directory outside the checkout.');
  }
  const apps = new Map(Object.entries(executablePaths).map(([key, path]) => [key, resolve(path)]));
  const log = (record) => appendFile(join(output, 'actions.jsonl'), JSON.stringify({
    timestamp: new Date().toISOString(), ...record,
  }) + '\n');

  async function window(key) {
    const path = apps.get(key);
    if (!path) throw Error(`Unknown QA target ${key}`);
    const matches = (await sky.list_windows()).filter((item) =>
      item.app.toLowerCase() === `process:${path.toLowerCase()}`);
    if (matches.length !== 1) throw Error(`${basename(path)}: expected one window, found ${matches.length}`);
    return sky.get_window({ app: matches[0].app, id: matches[0].id });
  }

  const observe = (target, screenshot = false) => sky.get_window_state({
    window: target, include_screenshot: screenshot, include_text: true,
  });

  function control(state, name) {
    const matches = (state.accessibility?.tree ?? '').split('\n').map((line) =>
      /^\s*(\d+) button (.+)$/u.exec(line)).filter((entry) => entry?.[2] === name);
    if (matches.length !== 1) throw Error(`Expected one enabled UIA button named ${name}, found ${matches.length}`);
    return Number(matches[0][1]);
  }

  async function until(target, verify, timeoutMs = 8000) {
    const end = performance.now() + timeoutMs;
    // Leave room for the action and evidence capture in the desktop tool call.
    const pollMs = Math.max(1000, Math.ceil(timeoutMs / 6));
    do {
      const state = await observe(target);
      if (verify(state.accessibility?.tree ?? '', state)) return state;
      const remaining = end - performance.now();
      if (remaining > 0) await delay(Math.min(pollMs, remaining));
    } while (performance.now() < end);
    throw Error(`Expected UI state was absent after ${timeoutMs} ms`);
  }

  async function capture(target, label) {
    if (!/^[a-z0-9-]+$/iu.test(label)) throw Error('Use a simple screenshot label.');
    const state = await observe(target, true);
    if (!state.screenshots.length) throw Error('No screenshot was returned.');
    for (const [index, shot] of state.screenshots.entries()) {
      const data = /^data:image\/(png|jpeg);base64,(.+)$/su.exec(shot.url);
      if (!data) throw Error('Unsupported screenshot encoding.');
      await writeFile(join(output, `${label}-${index}.${data[1]}`), Buffer.from(data[2], 'base64'), { flag: 'wx' });
    }
    return state;
  }

  async function step({ id, target, action, verify, timeoutMs, screenshot }) {
    if (!verify) throw Error('Every step requires an expected UI state.');
    await log({ id, phase: 'start', window: target.id });
    const start = performance.now();
    try {
      await action();
      const state = await until(target, verify, timeoutMs);
      const elapsedMs = performance.now() - start;
      const latest = screenshot ? await capture(target, id) : state;
      await log({ id, status: 'PASS', elapsedMs });
      return { state: latest, elapsedMs };
    } catch (error) {
      const reason = String(error);
      const interrupted = /user input was detected|non-target window|desktop is locked/iu.test(reason);
      await log({ id, status: interrupted ? 'BLOCKED' : 'FAIL', error: reason });
      if (!interrupted) await capture(target, `${id}-failure`).catch(() => {});
      throw error;
    }
  }

  function point(state, x, y) {
    const shot = state.screenshots[0];
    if (!shot?.width || !shot.height || !Number.isFinite(x) || !Number.isFinite(y)
      || x < 0 || y < 0 || x >= shot.width || y >= shot.height) {
      throw Error('Coordinate is outside the current screenshot or its bounds are unavailable.');
    }
    return { window: state.window, screenshotId: shot.id, x, y };
  }

  return {
    window, observe, control, capture, until, step, log,
    focus: (target) => sky.activate_window({ window: target }),
    button: (state, name) => sky.click({ window: state.window, element_index: control(state, name) }),
    click: (state, x, y) => sky.click(point(state, x, y)),
    scroll: (state, x, y, scrollY) => sky.scroll({ ...point(state, x, y), scrollX: 0, scrollY }),
    key: (state, key) => sky.press_key({ window: state.window, key }),
    type(state, text, expectedFocus) {
      if (!expectedFocus.test(state.accessibility?.focused_element ?? '')) throw Error('Unexpected text focus.');
      return sky.type_text({ window: state.window, text });
    },
    async drag(state, fromX, fromY, toX, toY) {
      const { window: target, screenshotId } = point(state, fromX, fromY);
      await sky.drag({ window: target, screenshotId, from_x: fromX, from_y: fromY, to_x: toX, to_y: toY });
    },
  };
}
