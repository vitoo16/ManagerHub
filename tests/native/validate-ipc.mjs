import { readFile } from 'node:fs/promises';
import './register-typescript.mjs';
const { parseNativePage, parseNativeSelection } = await import('../../apps/web/src/features/native-desktop/native-contract.ts');

const value = JSON.parse(await readFile(process.argv[2], 'utf8'));
const selection = parseNativeSelection(value.selection);
if (!selection || selection.source.writeCapability !== false) throw new Error('Native selection contract failed.');
const page = parseNativePage(value.page, selection.id, 'player', 0, 3);
if (page.total !== selection.source.database.counts.players) throw new Error('Native identity page count mismatch.');
