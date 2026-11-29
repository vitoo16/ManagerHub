import type { DecodedStaffAttributes } from '@managerhub/domain/fm2013-offline';

export const STAFF_ATTR_KEYS: readonly { readonly key: keyof DecodedStaffAttributes; readonly label: string; readonly group: 'coaching' | 'specialist' }[] = [
  { key: 'attacking', label: 'Coaching Attacking', group: 'coaching' },
  { key: 'defending', label: 'Coaching Defending', group: 'coaching' },
  { key: 'fitness', label: 'Coaching Fitness', group: 'coaching' },
  { key: 'goalkeepers', label: 'Coaching Goalkeepers', group: 'coaching' },
  { key: 'mental', label: 'Coaching Mental', group: 'coaching' },
  { key: 'technical', label: 'Coaching Technical', group: 'coaching' },
  { key: 'tactical', label: 'Coaching Tactical', group: 'coaching' },
  { key: 'player', label: 'Coaching Outfield', group: 'coaching' },
  { key: 'manManagement', label: 'Man Management', group: 'specialist' },
  { key: 'workingWithYoungsters', label: 'Working With Youngsters', group: 'specialist' },
  { key: 'judgingPlayerAbility', label: 'Judging Player Ability', group: 'specialist' },
  { key: 'judgingPlayerPotential', label: 'Judging Player Potential', group: 'specialist' },
  { key: 'tacticalKnowledge', label: 'Tactical Knowledge', group: 'specialist' },
  { key: 'motivating', label: 'Motivating', group: 'specialist' },
  { key: 'levelOfDiscipline', label: 'Level of Discipline', group: 'specialist' },
  { key: 'determination', label: 'Determination', group: 'specialist' },
  { key: 'adaptability', label: 'Adaptability', group: 'specialist' },
  { key: 'physiotherapy', label: 'Physiotherapy', group: 'specialist' }
];
