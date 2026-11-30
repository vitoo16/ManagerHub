import { readFile } from 'node:fs/promises';
import './register-typescript.mjs';
const { parseNativePage, parseNativeSelection } = await import('../../apps/web/src/features/native-desktop/native-contract.ts');

const value = JSON.parse(await readFile(process.argv[2], 'utf8'));
const selection = parseNativeSelection(value.selection);
if (!selection || selection.source.writeCapability !== false) throw new Error('Native selection contract failed.');
const page = parseNativePage(value.page, selection.id, 'player', 0, 3);
if (page.total !== selection.source.database.counts.players) throw new Error('Native identity page count mismatch.');

const { parseNativeEntity } = await import('../../apps/web/src/features/native-desktop/native-entity-contract.ts');
if (new Set(value.details.map(detail => detail.kind)).size !== 7) throw new Error('Missing entity kinds.');
for (const detail of value.details) {
  const { kind } = detail;
  const uid = detail.record.identity.uid;
  parseNativeEntity(detail, selection.id, kind, uid, selection.context.mode);
  for (const rejected of [
    { ...detail, id: '99999' },
    { ...detail, mode: selection.context.mode === 'editor' ? 'realism' : 'editor' },
    { ...detail, record: { ...detail.record, private: null } },
    { ...detail, record: { ...detail.record, actualCa: 100 } },
    { ...detail, record: { ...detail.record, identity: { ...detail.record.identity, uid: uid + 1 } } }
  ]) {
    let accepted = false;
    try { parseNativeEntity(rejected, selection.id, kind, uid, selection.context.mode); accepted = true; } catch {}
    if (accepted) throw new Error('Native entity contract accepted a stale or widened response.');
  }
}
