//! Research only: derive candidate RTTI markers from the exact FM2013 executable.
//! No memory reads, target execution, patching, runtime profile edits or save access.
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import profile from '../packages/domain/src/fm2013-live-profile.json' with { type: 'json' };
import { readBoundedRegularFile } from './local-research-files.mjs';
import { inventoryPe32RttiVtables } from './pe32-rtti-vtables.mjs';

// Search terms are not asserted native class names or object-field offsets.
const KEYWORDS = ['STAFF', 'NON_PLAYER', 'NONPLAYER', 'STADIUM', 'STADIA', 'GROUND', 'STATISTIC', 'SEASON', 'COMPETITION'];

export function inventoryFm2013Rtti(bytes) {
  if (!Buffer.isBuffer(bytes) || bytes.length < 64 || bytes.length > 64 * 1024 * 1024 ||
      createHash('sha256').update(bytes).digest('hex') !== profile.binarySha256) {
    throw Error('unsupported_fm2013_executable');
  }
  const inventory = inventoryPe32RttiVtables(bytes, { keywords: KEYWORDS });
  if (inventory.imageSize !== profile.gameDate.imageSize) throw Error('unexpected_image_size');
  return { build: profile.build, keywords: [...KEYWORDS], ...inventory, layoutVerified: false,
    liveReadCertified: false, writeCertified: false };
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    if (process.argv.length !== 4 || process.argv[2] !== '--exe' || !process.argv[3]) {
      throw Error('Usage: node scripts/fm2013-rtti-inventory.mjs --exe <fm.exe>');
    }
    const bytes = await readBoundedRegularFile(resolve(process.argv[3]), 64 * 1024 * 1024);
    console.log(JSON.stringify(inventoryFm2013Rtti(bytes), null, 2));
  } catch (error) {
    console.error(error.message || String(error));
    process.exitCode = 1;
  }
}
