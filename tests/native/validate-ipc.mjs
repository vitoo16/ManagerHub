import { readFile } from 'node:fs/promises';
import { parseNativeSelection } from '../../apps/web/src/features/native-desktop/native-contract.ts';

const value = JSON.parse(await readFile(process.argv[2], 'utf8'));
const selection = parseNativeSelection(value);
if (!selection || selection.source.writeCapability !== false) throw new Error('Native selection contract failed.');
