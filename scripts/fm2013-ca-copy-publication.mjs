import { link, mkdtemp, rm, rmdir, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';

export async function publishVerifiedCopy(path, bytes, verify) {
  const scratch = await mkdtemp(join(dirname(path), '.managerhub-ca-'));
  const staged = join(scratch, 'copy.fm');
  try {
    await writeFile(staged, bytes, { flag: 'wx', flush: true });
    await verify(staged);
    await link(staged, path);
  } finally {
    try {
      await rm(staged, { force: true });
      await rmdir(scratch);
    } catch (err) {
      console.warn('Could not clean the private staging directory:', err.message);
    }
  }
}
