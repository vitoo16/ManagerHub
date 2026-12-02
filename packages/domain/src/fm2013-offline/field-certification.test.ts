import { describe, expect, it } from 'vitest';
import { decodeFm2013Save, summarizeDraftChanges, normalizeOverlayAgainstDatabase, EMPTY_SAVE_DRAFT_OVERLAY, isExperimentalWriteProfile } from './index';
import { parseFieldCertificationTargets, prepareFieldCertificationPlan } from './field-certification';
import { writeFm2013FieldCertificationCopy, writePatchedFm2013Save } from './writer';
import * as browserWriter from './writer-dev';
import { buildSyntheticFm2013Save, SYNTHETIC_TEST_HMAC_KEY } from './synthetic';

const options = { signingKey: SYNTHETIC_TEST_HMAC_KEY };
const ca = { entityKind: 'player', uid: 10011, field: 'actualCa', before: 168, after: 169 } as const;

async function fixture() {
  const bytes = await buildSyntheticFm2013Save({ gameVersion: '13.3.3f359652' });
  return { bytes, database: await decodeFm2013Save(bytes, options) };
}

describe('explicit field verification targets', () => {
  it('rejects malformed, duplicate, oversized and potentially unsafe paths or values', () => {
    for (const value of [null, {}, [], Array(65).fill(ca), [ca, ca], [{ ...ca, extra: true }],
      [{ ...ca, entityKind: 'unknown' }], [{ ...ca, uid: 0 }], [{ ...ca, before: null }],
      [{ ...ca, after: '169' }], [{ ...ca, after: 168 }], [{ ...ca, field: 'attributes.__proto__' }],
      [{ ...ca, field: 'constructor' }], [{ ...ca, field: 'a.b.c' }]]) {
      expect(() => parseFieldCertificationTargets(value)).toThrow();
    }
  });

  it('reuses draft admission and rejects stale baselines, unmapped fields and invalid values', async () => {
    const { database } = await fixture();
    expect(prepareFieldCertificationPlan(database, [ca]).overlay.players[10011]).toEqual({ actualCa: 169 });
    expect(() => prepareFieldCertificationPlan(database, [{ ...ca, before: 167 }])).toThrow('baseline');
    expect(() => prepareFieldCertificationPlan(database, [{ ...ca, uid: 999999 }])).toThrow('Unknown player UID');
    expect(() => prepareFieldCertificationPlan(database, [{ ...ca, field: 'inventedField' }])).toThrow('Unknown player field');
    expect(() => prepareFieldCertificationPlan(database, [{ ...ca, after: 201 }])).toThrow('actualCa');
    expect(() => prepareFieldCertificationPlan(database, [{ ...ca, field: 'attributes.invented' }])).toThrow('Unknown');
    expect(() => prepareFieldCertificationPlan(database, [
      { entityKind: 'stadium', uid: 8000, field: 'capacity', before: 60000, after: 100 }
    ])).toThrow();
  });

  it('requires explicit acknowledgement of the shared punching field and writes it only once', async () => {
    const { bytes, database } = await fixture();
    const p = database.players.find(player => player.uid === 10011)!;
    const after = p.attributes.punching === 20 ? 19 : 20;
    const punch = { entityKind: 'player', uid: p.uid, field: 'attributes.punching', before: p.attributes.punching, after } as const;
    expect(() => prepareFieldCertificationPlan(database, [punch])).toThrow('aliases');
    const { overlay, changes } = prepareFieldCertificationPlan(database, [punch, { ...punch, field: 'attributes.tendencyToPunch', before: p.attributes.tendencyToPunch }]);
    const result = await writePatchedFm2013Save(bytes, overlay, options);
    expect(result.patchedFieldCount).toBe(changes.length);
    const edited = result.database.players.find(player => player.uid === p.uid)!;
    expect(edited.attributes.punching).toBe(after);
    expect(edited.attributes.tendencyToPunch).toBe(after);
  });

  it('prepares a mixed field batch for player, staff, club and stadium without implicit CA or PA changes', async () => {
    const { bytes, database } = await fixture();
    const original = bytes.slice();
    const player = database.players.find(p => p.uid === 10011)!;
    const staff = database.staff.find(s => s.uid === 50001)!;
    const club = database.clubs.find(c => c.uid === 9001)!;
    const stadium = database.stadiums.find(s => s.uid === 8000)!;
    const candidate = normalizeOverlayAgainstDatabase(database, {
      ...EMPTY_SAVE_DRAFT_OVERLAY,
      players: { [player.uid]: {
        potentialAbility: 196, homeReputation: 8991, currentReputation: 8992, worldReputation: 8993,
        morale: 19, marketValueGbp: 42000000, heightCm: 190, weightKg: 88, leftFoot: 18, rightFoot: 17,
        intCaps: 31, intGoals: 15, weeklyWageGbp: 210000, contractExpiresAt: '2019-06-30', squadNumber: 99,
        positions: { AMC: 20 }, attributes: { finishing: 20, pace: 19 }, hiddenPlaying: { consistency: 19 }, personality: { professionalism: 20 }
      } },
      staff: { [staff.uid]: { staffCa: 175, staffPa: 185, homeReputation: 8994, currentReputation: 8995, worldReputation: 8996,
        weeklyWageGbp: 40000, contractExpiresAt: '2019-06-30', attributes: { tacticalKnowledge: 20, workingWithYoungsters: 20 } } },
      clubs: { [club.uid]: { balanceGbp: 120000000, transferBudgetGbp: 85000000, transferBudgetSeasonGbp: 80000000,
        weeklyWageBudgetGbp: 1800000, trainingFacilities: 20, youthFacilities: 19, youthCoaching: 18, youthRecruitment: 19, yearFounded: 1895 } },
      stadiums: { [stadium.uid]: { capacity: 68000, seatingCapacity: 67000, expansionCapacity: 80000 } }
    });
    const changes = summarizeDraftChanges(database, candidate);
    const targets = changes.map(({ entityKind, uid, field, before, after }) => ({ entityKind, uid, field, before, after }));
    expect(targets).toHaveLength(41);
    const plan = prepareFieldCertificationPlan(database, targets);
    expect(plan.overlay).toEqual(candidate);
    expect(plan.changes).toEqual(changes);
    const result = await writePatchedFm2013Save(bytes, plan.overlay, options);
    expect(result.patchedFieldCount).toBe(targets.length);
    expect(result.database.players.find(p => p.uid === player.uid)?.actualCa).toBe(player.actualCa);
    const reversed = targets.map(target => ({ ...target, before: target.after, after: target.before }));
    expect(prepareFieldCertificationPlan(result.database, reversed).changes).toHaveLength(targets.length);
    expect(bytes).toEqual(original);
  });

  it('roundtrips every supported nested rating using bounded field batches', async () => {
    const { bytes, database } = await fixture();
    const player = database.players.find(p => p.uid === 10011)!;
    const staff = database.staff.find(s => s.uid === 50001)!;
    const groups = [
      { entityKind: 'player', uid: player.uid, group: 'positions', fields: player.positions },
      { entityKind: 'player', uid: player.uid, group: 'attributes', fields: player.attributes },
      { entityKind: 'player', uid: player.uid, group: 'hiddenPlaying', fields: player.hiddenPlaying },
      { entityKind: 'player', uid: player.uid, group: 'personality', fields: player.personality! },
      { entityKind: 'staff', uid: staff.uid, group: 'attributes', fields: staff.attributes! }
    ];
    for (const { entityKind, uid, group, fields } of groups) {
      const targets = Object.entries(fields).map(([key, before]) => ({
        entityKind, uid, field: `${group}.${key}`, before, after: before === 20 ? 19 : 20
      }));
      expect(targets.length).toBeGreaterThan(0);
      const plan = prepareFieldCertificationPlan(database, targets);
      const output = await writePatchedFm2013Save(bytes, plan.overlay, options);
      expect(output.patchedFieldCount).toBe(targets.length);
      const reversed = targets.map(target => ({ ...target, before: target.after, after: target.before }));
      expect(prepareFieldCertificationPlan(output.database, reversed).changes).toHaveLength(targets.length);
    }
  });

  it('rejects a mismatched database layout even when the save claims the exact build', async () => {
    const bytes = await buildSyntheticFm2013Save({ gameVersion: '13.3.3f359652', gameDbVersion: 0x773 });
    const db = await decodeFm2013Save(bytes, options);
    expect(isExperimentalWriteProfile(db.source)).toBe(false);
    await expect(writePatchedFm2013Save(bytes, EMPTY_SAVE_DRAFT_OVERLAY, options)).rejects.toThrow('database layout');
  });

  it('takes an immutable snapshot of mutable input before asynchronous write preparation', async () => {
    const { bytes, database } = await fixture();
    const mutable = new Uint8Array(bytes);
    Object.defineProperty(mutable, 'slice', { value: mutable.subarray.bind(mutable) });
    const pending = writePatchedFm2013Save(mutable, {
      ...EMPTY_SAVE_DRAFT_OVERLAY, players: { 10011: { actualCa: 169 } }
    }, { ...options, expectedOriginalSha256: database.source.sha256 });
    mutable.fill(0);
    const result = await pending;
    expect(result.originalSha256).toBe(database.source.sha256);
    expect(result.database.players.find(p => p.uid === 10011)?.actualCa).toBe(169);
  });

  it('keeps the local field certification entrypoint out of browser exports and rejects an unverified executable', async () => {
    const { bytes, database } = await fixture();
    expect(browserWriter).not.toHaveProperty('writeFm2013FieldCertificationCopy');
    await expect(writeFm2013FieldCertificationCopy(bytes, new Uint8Array(16), {
      reviewedSourceSha256: database.source.sha256, outputFileName: 'research.fm', targets: [ca]
    })).rejects.toThrow('verified FM2013 executable');
  });
});
