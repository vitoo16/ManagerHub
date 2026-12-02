import './register-typescript.mjs';
import { writeFile } from 'node:fs/promises';
const { buildSyntheticFm2013Save } = await import('../../packages/domain/src/fm2013-offline/synthetic.ts');

const count = Number(process.argv[2]);
const output = process.argv[3];
if (![10_000, 50_000, 150_000].includes(count) || !output?.endsWith('.fm')) {
  throw new Error('Usage: generate-benchmark.mjs <10000|50000|150000> <new temporary .fm path>');
}
const positions = ['GK', 'DL', 'DC', 'DR', 'DM', 'MC', 'AML', 'AMR', 'AMC', 'ST'];
const clubs = Array.from({ length: 3 }, (_, i) => ({
  uid: 1000 + i, fullName: `Synthetic Club ${i}`, shortName: `Club ${i}`, nationRow: i % 2,
  yearFounded: 1900, balanceGbp: 100000, transferBudgetGbp: 100000, weeklyWageBudgetGbp: 50000, reputation: 1200
}));
const players = Array.from({ length: count }, (_, i) => ({
  uid: 100000 + i, firstName: `Synthetic${i}`, lastName: `Player${i % 1000}`, birthDoy: 100, birthYear: 1990,
  nationRow: i % 2, clubRow: i % clubs.length, ca: 100, pa: 140, rep: 1200, wageGbp: 3000,
  marketValueGbp: i * 1000, heightCm: 180, weightKg: 75, squadNumber: i % 50 + 1,
  positions: { [positions[Math.floor(i / clubs.length) % positions.length]]: 20 }, baseAttr: 10 + i % 5
}));
const fixture = await buildSyntheticFm2013Save({ clubs, players, compressed: true, gameVersion: '13.3.3f359652' });
await writeFile(output, fixture, { flag: 'wx' });
console.log(`Generated ${count} synthetic players (${fixture.length} bytes)`);
