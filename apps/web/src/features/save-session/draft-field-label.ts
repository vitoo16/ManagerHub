import type { DraftChangeEntry } from '@managerhub/domain/fm2013-offline';
import { ATTRIBUTE_LABELS, type AttributeKey } from '@managerhub/domain/player-import';
import { HIDDEN_KEYS, PERSONALITY_KEYS } from '../player-attribute-fields';
import { PLAYER_SCALAR_FIELDS } from './player-scalar-fields';
import { STAFF_SCALAR_FIELDS } from './staff-scalar-fields';
import { STAFF_ATTR_KEYS } from './staff-attribute-fields';
import { CLUB_SCALAR_FIELDS } from './club-scalar-fields';
import { STADIUM_FIELDS } from './stadium-scalar-fields';

export function draftFieldLabel({ entityKind, field }: Pick<DraftChangeEntry, 'entityKind' | 'field'>): string {
  if (field === 'contractExpiresAt') return 'Contract expiry';
  if (entityKind === 'staff') {
    if (field.startsWith('attributes.')) return STAFF_ATTR_KEYS.find(item => item.key === field.split('.')[1])?.label ?? field;
    return STAFF_SCALAR_FIELDS.find(item => item.id === field)?.label ?? field;
  }
  if (entityKind === 'club') return CLUB_SCALAR_FIELDS.find(item => item.id === field)?.label ?? field;
  if (entityKind === 'stadium') return STADIUM_FIELDS.find(item => item.id === field)?.label ?? field;
  const [group, key] = field.split('.');
  if (group === 'attributes') return ATTRIBUTE_LABELS[key as AttributeKey] ?? field;
  if (group === 'hiddenPlaying') return HIDDEN_KEYS.find(item => item.key === key)?.label ?? field;
  if (group === 'personality') return PERSONALITY_KEYS.find(item => item.key === key)?.label ?? field;
  if (group === 'positions') return key ?? field;
  return PLAYER_SCALAR_FIELDS.find(item => item.id === field)?.label ?? field;
}
