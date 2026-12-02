import { describe, expect, it } from 'vitest';
import profile from './fm2013-live-profile.json' with { type: 'json' };
import { LIVE_ATTRIBUTE_CATEGORIES, liveAttributeCategory, parseFm2013LiveCapture, type LiveSnapshotContext } from './live-snapshot';
import {
  assertHistoricalArchiveAddition, assertHistoricalArchiveCompanion, encodeHistoricalArchive,
  historicalArchiveHeader, MAX_HISTORICAL_ARCHIVE_BYTES, portableHistoricalProjection, readHistoricalArchive,
  verifyHistoricalArchive
} from './historical-archive';
import { localTextSha256 } from './local-content-hash';
import { compareHistoricalObservations } from './historical-observation-comparison';
import {
  alignEditorToSavedRealism, createHistoricalSnapshotRecord, isHistoricalSnapshotRecord, isHistoricalSnapshotSummary,
  parseHistoricalSnapshotRecord, toHistoricalSnapshotSummary
} from './historical-live-snapshot';

const context: LiveSnapshotContext = {
  snapshotId: 'snapshot-test',
  careerId: 'Synthetic career label',
  capturedAt: '2026-10-31T09:00:00.000Z',
  mode: 'editor'
};

function player(nativeId: number) {
  return {
    nativeId,
    firstName: 'Synthetic',
    lastName: 'Player ' + nativeId,
    attributeBytes: profile.attributes.map(() => 75),
    positionBytes: profile.positions.map(() => 0),
    birthDateBytes: [59, 0, 208, 7],
    primaryNation: { nativeId: 88, name: 'Synthetic Nation' },
    club: { nativeId: 77, name: 'Synthetic Club', relation: 'player_team_pointer' }
  };
}

function pass(nativeKind: 'player' | 'playerStaff', records: ReturnType<typeof player>[]) {
  return {
    nativeKind,
    imageTypeMetadataVerified: true,
    coverage: {
      bytesScanned: 4096,
      matches: records.length,
      rejected: 0,
      duplicates: 0,
      faultCount: 0,
      stopReason: null,
      selectedMappingsExhausted: true,
      elapsedMs: 20
    },
    records
  };
}

function capture() {
  return {
    schema: profile.schema,
    profileVersion: profile.profileVersion,
    target: {
      pid: 101,
      arch: 'ia32',
      pointerSize: 4,
      imagePath: 'C:\\Games\\Football Manager 2013\\fm.exe',
      binarySha256: profile.binarySha256
    },
    gameDateBytes: [59, 0, 209, 7],
    passes: [pass('player', [player(42)]), pass('playerStaff', [player(43)])]
  };
}

const metadata = {
  fileName: 'synthetic-fm2013-capture.json',
  sourceSize: 4096,
  sourceSha256: 'a'.repeat(64),
  importedAt: '2026-10-31T09:05:00.000Z'
};

function makeRecord(mode: 'editor' | 'realism' = 'editor') {
  const parsed = parseFm2013LiveCapture(JSON.stringify(capture()), { ...context, mode });
  if (parsed.status === 'rejected') throw new Error(parsed.diagnostics.join(' '));
  return createHistoricalSnapshotRecord(parsed, metadata);
}

describe('historical FM2013 snapshot persistence schema', () => {
  it('creates a versioned Editor record with complete source metadata and a compact summary', () => {
    const record = makeRecord('editor');
    expect(isHistoricalSnapshotRecord(record)).toBe(true);
    expect(record).toMatchObject({
      schema: 'managerhub.fm2013-historical-snapshot',
      schemaVersion: 1,
      mode: 'editor',
      fileName: metadata.fileName,
      sourceSha256: metadata.sourceSha256,
      status: 'ready'
    });
    expect(record.snapshot.players[0]?.attributes.passing?.value).toBe(15);
    expect(record.snapshot.players[0]?.positions.goalkeeper?.value).toBe(0);
    const summary = toHistoricalSnapshotSummary(record);
    expect(isHistoricalSnapshotSummary(summary)).toBe(true);
    expect(summary).toMatchObject({ mode: 'editor', playerCount: 2, edition: 'FM2013', build: '13.3.3f359652' });
    expect(Object.isFrozen(record)).toBe(true);
    expect(Object.isFrozen(record.snapshot.players[0]?.attributes)).toBe(true);
    const reloaded = parseHistoricalSnapshotRecord(JSON.parse(JSON.stringify(record)));
    expect(isHistoricalSnapshotRecord(reloaded)).toBe(true);
    expect(Object.isFrozen(reloaded.snapshot.players[0]?.attributes)).toBe(true);
    expect(isHistoricalSnapshotSummary({ ...summary, playerCount: 0 })).toBe(false);
  });

  it('stores Realism as a separately redacted projection with no exact ratings or biography', () => {
    const record = makeRecord('realism');
    expect(isHistoricalSnapshotRecord(record)).toBe(true);
    const playerRecord = record.snapshot.players[0];
    expect(playerRecord?.attributes.passing).toMatchObject({ value: null, missingReason: 'redacted' });
    expect(playerRecord?.positions.goalkeeper).toMatchObject({ value: null, missingReason: 'redacted' });
    expect(playerRecord?.birthDate).toMatchObject({ value: null, missingReason: 'redacted' });
    expect(playerRecord?.primaryNation).toMatchObject({ value: null, missingReason: 'redacted' });
    expect(playerRecord?.calendarAge).toMatchObject({ value: null, missingReason: 'redacted' });
    expect(playerRecord?.actualCa).toMatchObject({ value: null, missingReason: 'redacted' });
    expect(JSON.stringify(record)).not.toContain('"value":15');
    expect(JSON.stringify(record)).not.toContain('Synthetic Nation');
  });

  it('adds Editor under an existing Realism snapshot ID without modifying Realism declarations', () => {
    const existing = makeRecord('realism');
    const parsed = parseFm2013LiveCapture(JSON.stringify(capture()), {
      ...context, mode: 'editor', snapshotId: 'reimport-different-id',
      careerId: 'Changed label', capturedAt: '2026-11-02T12:00:00.000Z'
    });
    if (parsed.status === 'rejected') throw new Error('Expected valid reimport');
    const incoming = createHistoricalSnapshotRecord(parsed, {
      ...metadata, importedAt: '2026-11-02T12:10:00.000Z'
    });
    const preservedRealism = JSON.stringify(existing);
    const added = alignEditorToSavedRealism(incoming, existing);
    expect(added.id).toBe(existing.id);
    expect(added.snapshot.players.map(player => player.id)).toEqual(existing.snapshot.players.map(player => player.id));
    expect(added.snapshot.careerId).toEqual(existing.snapshot.careerId);
    expect(added.snapshot.capturedAt).toBe(existing.snapshot.capturedAt);
    expect(added.importedAt).toBe(existing.importedAt);
    expect(added.snapshot.players[0]?.attributes.passing?.value).toBe(15);
    expect(isHistoricalSnapshotRecord(added)).toBe(true);
    expect(JSON.stringify(existing)).toBe(preservedRealism);
    expect(existing.snapshot.players[0]?.attributes.passing?.value).toBeNull();
    expect(Object.isFrozen(added)).toBe(true);
  });

  it('rejects an Editor upgrade for mismatched source hash or record identities', () => {
    const existing = makeRecord('realism');
    const incoming = makeRecord('editor');
    const mismatchedHash = { ...incoming, sourceSha256: 'b'.repeat(64) };
    expect(() => alignEditorToSavedRealism(mismatchedHash, existing)).toThrow('incompatible');
    const incompatiblePlayers = { ...incoming, snapshot: {
      ...incoming.snapshot, players: incoming.snapshot.players.slice().reverse()
    }};
    expect(() => alignEditorToSavedRealism(incompatiblePlayers, existing)).toThrow('incompatible');
  });

  it('rejects persisted Editor values relabelled as Realism or injected into a Realism field', () => {
    const editor = JSON.parse(JSON.stringify(makeRecord('editor'))) as Record<string, unknown>;
    editor.mode = 'realism';
    expect(isHistoricalSnapshotRecord(editor)).toBe(false);

    const realism = JSON.parse(JSON.stringify(makeRecord('realism'))) as {
      snapshot: { players: Array<{ attributes: Record<string, { value: number | null }> }> };
    };
    realism.snapshot.players[0]!.attributes.passing!.value = 15;
    expect(isHistoricalSnapshotRecord(realism)).toBe(false);
  });

  it('rejects unknown keys, changed build identity, malformed hashes and invalid player identities', () => {
    const original = JSON.parse(JSON.stringify(makeRecord())) as Record<string, unknown>;
    expect(isHistoricalSnapshotRecord({ ...original, unexpected: true })).toBe(false);
    expect(isHistoricalSnapshotRecord({ ...original, sourceSha256: 'not-a-hash' })).toBe(false);

    const changedBuild = JSON.parse(JSON.stringify(original)) as {
      snapshot: { build: string };
    } & Record<string, unknown>;
    changedBuild.snapshot.build = '13.3.3-other';
    expect(isHistoricalSnapshotRecord(changedBuild)).toBe(false);

    const duplicatePlayer = JSON.parse(JSON.stringify(original)) as {
      snapshot: { players: unknown[] };
    } & Record<string, unknown>;
    duplicatePlayer.snapshot.players[1] = duplicatePlayer.snapshot.players[0];
    expect(isHistoricalSnapshotRecord(duplicatePlayer)).toBe(false);
  });

  it('accepts legacy captures whose optional biography and position fields were not transported', () => {
    const input = JSON.parse(JSON.stringify(capture())) as {
      passes: Array<{ records: Array<Record<string, unknown>> }>;
    };
    for (const scan of input.passes) {
      for (const item of scan.records) {
        delete item.birthDateBytes;
        delete item.primaryNation;
        delete item.positionBytes;
      }
    }
    const parsed = parseFm2013LiveCapture(JSON.stringify(input), { ...context, mode: 'realism' });
    expect(parsed.status).toBe('ready');
    if (parsed.status === 'rejected') throw new Error('Expected a legacy capture to be admitted.');
    const record = createHistoricalSnapshotRecord(parsed, metadata);
    expect(isHistoricalSnapshotRecord(record)).toBe(true);
    expect(record.snapshot.players[0]?.birthDate.missingReason).toBe('not_decoded');
    expect(record.snapshot.players[0]?.primaryNation.missingReason).toBe('not_decoded');
    expect(record.snapshot.players[0]?.positions.goalkeeper?.missingReason).toBe('not_decoded');
  });

  it('keeps empty and partial capture states distinct when creating persisted records', () => {
    const emptyInput = capture();
    emptyInput.passes = [pass('player', []), pass('playerStaff', [])];
    const empty = parseFm2013LiveCapture(JSON.stringify(emptyInput), context);
    expect(empty.status).toBe('empty');
    if (empty.status === 'rejected') throw new Error('Expected empty capture.');
    expect(isHistoricalSnapshotRecord(createHistoricalSnapshotRecord(empty, metadata))).toBe(true);

    const partialInput = capture();
    partialInput.passes = [pass('player', [player(42)])];
    const partial = parseFm2013LiveCapture(JSON.stringify(partialInput), context);
    expect(partial.status).toBe('partial');
    if (partial.status === 'rejected') throw new Error('Expected partial capture.');
    expect(isHistoricalSnapshotRecord(createHistoricalSnapshotRecord(partial, metadata))).toBe(true);
  });

  it('rejects unsafe file names, out-of-range sizes and invalid timestamps', () => {
    const parsed = parseFm2013LiveCapture(JSON.stringify(capture()), context);
    if (parsed.status === 'rejected') throw new Error('Expected valid capture.');
    expect(() => createHistoricalSnapshotRecord(parsed, { ...metadata, fileName: '../capture.json' })).toThrow();
    expect(() => createHistoricalSnapshotRecord(parsed, { ...metadata, sourceSize: 48_000_001 })).toThrow();
    expect(() => createHistoricalSnapshotRecord(parsed, { ...metadata, importedAt: 'not-a-time' })).toThrow();
  });
});

describe('MH-04 manually selected historical observations', () => {
  function secondCapture(mode: 'editor' | 'realism' = 'editor') {
    const input = capture();
    const first = input.passes[0]?.records[0];
    const passingIndex = profile.attributes.findIndex(attribute => attribute.key === 'passing');
    if (!first || passingIndex < 0) throw new Error('Expected fixture passing attribute.');
    first.attributeBytes[passingIndex] = 80;
    const parsed = parseFm2013LiveCapture(JSON.stringify(input), {
      ...context, snapshotId: 'second-snapshot', capturedAt: '2026-11-01T09:00:00.000Z', mode
    });
    if (parsed.status === 'rejected') throw new Error('Expected comparison capture to parse.');
    return createHistoricalSnapshotRecord(parsed, { ...metadata, sourceSha256: 'b'.repeat(64) });
  }

  it('compares two explicitly selected records from matching edition, mode and reader version', () => {
    const first = makeRecord();
    const second = secondCapture();
    const difference = compareHistoricalObservations(first, second, first.snapshot.players[0]!, second.snapshot.players[0]!);
    expect(difference?.attributes.find(row => row.key === 'passing')).toMatchObject({
      label: 'Passing', difference: 1, first: { value: 15 }, second: { value: 16 }
    });
    expect(difference?.positions.find(row => row.key === 'goalkeeper')).toMatchObject({
      first: { value: 0 }, second: { value: 0 }, difference: 0
    });
    expect(difference?.attributes).toHaveLength(profile.attributes.length);
  });

  it('keeps Realism observations redacted and never derives differences from unknowns', () => {
    const first = makeRecord('realism');
    const second = secondCapture('realism');
    const result = compareHistoricalObservations(first, second, first.snapshot.players[0]!, second.snapshot.players[0]!);
    expect(result?.attributes.every(row => row.first.value === null && row.second?.value === null && row.difference === null)).toBe(true);
    expect(result?.positions.every(row => row.difference === null)).toBe(true);
  });

  it('does not copy the first observation when the second record lacks a field', () => {
    const first = makeRecord();
    const second = secondCapture();
    const player = second.snapshot.players[0]!;
    const { passing: _omitted, ...remainingAttributes } = player.attributes;
    const secondPlayer = { ...player, attributes: remainingAttributes };
    const secondWithMissing = {
      ...second,
      snapshot: { ...second.snapshot, players: [secondPlayer, ...second.snapshot.players.slice(1)] }
    };
    const result = compareHistoricalObservations(first, secondWithMissing, first.snapshot.players[0]!, secondPlayer);
    expect(result?.attributes.find(row => row.key === 'passing')).toMatchObject({ second: null, difference: null });
  });

  it('rejects mismatched visibility, same-source pairs and unrelated player objects', () => {
    const first = makeRecord();
    const second = secondCapture();
    const firstPlayer = first.snapshot.players[0]!;
    const secondPlayer = second.snapshot.players[0]!;
    expect(compareHistoricalObservations(first, first, firstPlayer, firstPlayer)).toBeNull();
    expect(compareHistoricalObservations(first, { ...second, sourceSha256: first.sourceSha256 }, firstPlayer, secondPlayer)).toBeNull();
    expect(compareHistoricalObservations(first, secondCapture('realism'), firstPlayer, secondPlayer)).toBeNull();
    expect(compareHistoricalObservations(first, second, secondPlayer, firstPlayer)).toBeNull();
    expect(compareHistoricalObservations(first, { ...second, snapshot: { ...second.snapshot, readerVersion: 'different' } }, firstPlayer, secondPlayer)).toBeNull();
  });
});


describe('historical evidence category registry', () => {
  it('preserves every native profile field and does not substitute export aliases', () => {
    for (const attribute of profile.attributes) expect(liveAttributeCategory(attribute.key)).toBe(attribute.category);
    expect(LIVE_ATTRIBUTE_CATEGORIES.map(group => profile.attributes.filter(attribute => liveAttributeCategory(attribute.key) === group).length)).toEqual([14, 14, 10, 11]);
    expect(liveAttributeCategory('creativity')).toBe('mental');
    expect(liveAttributeCategory('leftFoot')).toBe('physical');
    expect(liveAttributeCategory('vision')).toBe('other');
  });
});

describe('mode-isolated portable historical archive',()=>{
  it('roundtrips exact projection bytes and requires the exact original redacted companion',async()=>{
    const r=await portableHistoricalProjection(JSON.stringify(makeRecord('realism')),'realism',null);
    const e=await portableHistoricalProjection(JSON.stringify(makeRecord('editor')),'editor',r.binding.sha256);
    expect(await readHistoricalArchive(encodeHistoricalArchive(r),'realism')).toEqual(r);
    expect(await readHistoricalArchive(encodeHistoricalArchive(e),'editor')).toEqual(e);
    expect(()=>assertHistoricalArchiveCompanion(e,r)).not.toThrow();
    expect(()=>assertHistoricalArchiveCompanion({...e,binding:{...e.binding,realismSha256:'0'.repeat(64)}},r)).toThrow('matching Realism');
    expect(()=>assertHistoricalArchiveCompanion({...e,pairIdentity:'different'},r)).toThrow('matching Realism');
    expect(JSON.parse(r.raw).snapshot.players[0].attributes.passing.value).toBeNull();
  });
  it('rejects cross-mode header, duplicate keys, hidden ratings and tampered checksums',async()=>{
    const r=await portableHistoricalProjection(JSON.stringify(makeRecord('realism')),'realism',null);
    const e=await portableHistoricalProjection(JSON.stringify(makeRecord('editor')),'editor',r.binding.sha256);
    const raw=encodeHistoricalArchive(r);
    expect(()=>historicalArchiveHeader(encodeHistoricalArchive(e).slice(0,256),'realism')).toThrow('another visibility mode');
    await expect(readHistoricalArchive(encodeHistoricalArchive(e),'realism')).rejects.toThrow('another visibility mode');
    await expect(readHistoricalArchive(raw.replace(r.binding.sha256,'0'.repeat(64)),'realism')).rejects.toThrow('Invalid');
    await expect(readHistoricalArchive(raw.replace('archive.v1','archive.v2'),'realism')).rejects.toThrow('Invalid');
    const duplicate=r.raw.replace('"value":null','"value":15,"value":null');
    expect(duplicate).not.toBe(r.raw);
    await expect(portableHistoricalProjection(duplicate,'realism',null)).rejects.toThrow('Invalid');
    const hidden={...r,raw:r.raw.replace('"value":null','"value":15')};
    hidden.binding={sha256:await localTextSha256(hidden.raw,MAX_HISTORICAL_ARCHIVE_BYTES),realismSha256:null};
    await expect(readHistoricalArchive(encodeHistoricalArchive(hidden),'realism')).rejects.toThrow('Invalid');
  });
  it('refuses forged descriptor, collisions by source or ID, stale review and full capacity',async()=>{
    const archive=await portableHistoricalProjection(JSON.stringify(makeRecord('realism')),'realism',null);
    await expect(verifyHistoricalArchive({...archive,summary:{...archive.summary,fileName:'other.json'}})).rejects.toThrow('Invalid');
    const source={...archive.summary,id:'different-id'};
    const id={...archive.summary,sourceSha256:'b'.repeat(64)};
    expect(()=>assertHistoricalArchiveAddition(archive,[source],[source])).toThrow('conflicting');
    expect(()=>assertHistoricalArchiveAddition(archive,[id],[id])).toThrow('conflicting');
    expect(()=>assertHistoricalArchiveAddition(archive,[],[source])).toThrow('changed');
    const full=Array.from({length:10},(_,i)=>({...archive.summary,id:'other-'+i,sourceSha256:i.toString(16).repeat(64)}));
    expect(()=>assertHistoricalArchiveAddition(archive,full,full)).toThrow('limit');
  });
  it('rejects an oversized envelope before parsing',async()=>{
    await expect(readHistoricalArchive('x'.repeat(MAX_HISTORICAL_ARCHIVE_BYTES+1),'realism')).rejects.toThrow('limit');
  });
});
