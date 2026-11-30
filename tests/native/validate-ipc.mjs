import { readFile } from 'node:fs/promises';
import './register-typescript.mjs';
const { parseNativePage, parseNativeSelection } = await import('../../apps/web/src/features/native-desktop/native-contract.ts');

const value = JSON.parse(await readFile(process.argv[2], 'utf8'));
const selection = parseNativeSelection(value.selection);
if (!selection || selection.source.writeCapability !== false) throw new Error('Native selection contract failed.');
const page = parseNativePage(value.page, selection.id, 'player', 0, 3);
if (page.total !== selection.source.database.counts.players) throw new Error('Native identity page count mismatch.');

const { parseNativePerson } = await import('../../apps/web/src/features/native-desktop/native-person-contract.ts');
for (const kind of ['player', 'staff']) {
  const detail = value[kind];
  const uid = detail.record.identity.uid;
  parseNativePerson(detail, selection.id, kind, uid);
  for (const rejected of [
    { ...detail, id: '99999' },
    { ...detail, record: { ...detail.record, private: null } },
    { ...detail, record: { ...detail.record, actualCa: 100 } },
    { ...detail, record: { ...detail.record, identity: { ...detail.record.identity, uid: uid + 1 } } }
  ]) {
    let accepted = false;
    try { parseNativePerson(rejected, selection.id, kind, uid); accepted = true; } catch {}
    if (accepted) throw new Error('Native person contract accepted a stale or widened response.');
  }
}
