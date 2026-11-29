import { describe, expect, it } from 'vitest';
import { ATTRIBUTE_LABELS, type PlayerExport } from './player-import';
import { FORMATIONS, optimizeSquad } from './squad-optimizer';
import { planSetPieceRoles, SET_PIECE_ROUTINES, type SetPieceRoutine } from './set-piece-planning';

const roster: PlayerExport[] = FORMATIONS['4-3-3'].map((slot, i) => ({
  id: slot.id, name: slot.id, position: slot.position, age: 25, club: 'Example', nationality: null,
  attributes: Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).map(key => [key, 10 + (i % 10)])),
  source: 'game_export', verification: 'provisional'
}));
const solution = optimizeSquad(roster, '4-3-3');

describe('set piece planning', () => {
  it('plans six attack/defense routines for a complete XI, without duplicates or goalkeeper assignments', () => {
    expect(solution.complete).toBe(true);
    for (const routine of Object.keys(SET_PIECE_ROUTINES) as SetPieceRoutine[]) {
      const result = planSetPieceRoles(roster, solution, routine)!;
      expect(result.complete).toBe(true);
      const ids = result.roles.map(row => row.assignment?.playerId);
      expect(new Set(ids).size).toBe(3);
      expect(ids).not.toContain('gk');
      expect(result).toEqual(planSetPieceRoles(roster, solution, routine));
    }
  });
  it('preserves an explicit specialist and excludes them from other roles', () => {
    const plan = planSetPieceRoles(roster, solution, 'corner-attack', { 'counter-cover': 'st' })!;
    expect(plan.roles.find(row => row.role.id === 'counter-cover')?.assignment?.playerId).toBe('st');
    expect(plan.roles.filter(row => row.role.id !== 'counter-cover').map(row => row.assignment?.playerId)).not.toContain('st');
  });
  it('requires full observed role evidence and does not fabricate a replacement', () => {
    const incomplete = roster.map(player => ({ ...player, attributes: { ...player.attributes, corners: undefined } }));
    const result = planSetPieceRoles(incomplete, solution, 'corner-attack')!;
    expect(result.complete).toBe(false);
    expect(result.roles[0]?.assignment).toBeNull();
    expect(result.roles[0]?.candidates).toEqual([]);
  });
  it('rejects incomplete or duplicate XI and unknown players', () => {
    expect(planSetPieceRoles(roster, { ...solution, complete: false }, 'corner-attack')).toBeNull();
    expect(planSetPieceRoles(roster, { ...solution, lineup: [...solution.lineup.slice(0, 10), solution.lineup[0]!] }, 'corner-attack')).toBeNull();
    expect(planSetPieceRoles(roster.slice(1), solution, 'corner-attack')).toBeNull();
  });
});
