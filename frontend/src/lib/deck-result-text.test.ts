import { describe, expect, it } from 'vitest';

import { reasonsLine, reasonText } from './deck-result-text';
import type { DeckPick } from './deck-setup';

const pick = (reasons: DeckPick['reasons']): DeckPick => ({
  id: 30001,
  limit_break: 4,
  level: 50,
  borrowed: false,
  value_added: 1,
  adds: { speed: 0, stamina: 0, power: 0, guts: 0, wit: 0 },
  rainbow_share: 0,
  reasons,
});

describe('reasonText', () => {
  it('words each known code', () => {
    expect(reasonText({ code: 'adds_stat', stat: 'speed', amount: 120 })).toBe('+120 Speed');
    expect(reasonText({ code: 'saves_rests', turns: 1 })).toBe('Saves 1 rest turn');
    expect(reasonText({ code: 'saves_rests', turns: 3 })).toBe('Saves 3 rest turns');
    expect(reasonText({ code: 'rainbows', share: 0.624 })).toBe(
      'Friendship training on 62% of its turns',
    );
    expect(reasonText({ code: 'cm_skills', count: 2 })).toBe(
      'Can hint 2 of the Champions Meeting’s skills',
    );
    expect(reasonText({ code: 'borrowed' })).toBe('Borrowed');
  });

  it('leaves out codes it doesn’t know and numbers it can’t read', () => {
    expect(reasonText({ code: 'made_up_code', amount: 3 })).toBeNull();
    expect(reasonText({ code: 'adds_stat', stat: 'charm', amount: 3 })).toBeNull();
    expect(reasonText({ code: 'saves_rests', turns: '2' })).toBeNull();
  });
});

describe('reasonsLine', () => {
  it('joins stats with commas and the rest with dots, without the borrowed tag', () => {
    const line = reasonsLine(
      pick([
        { code: 'adds_stat', stat: 'speed', amount: 120 },
        { code: 'adds_stat', stat: 'power', amount: 40 },
        { code: 'saves_rests', turns: 2 },
        { code: 'borrowed' },
        { code: 'made_up_code' },
      ]),
    );
    expect(line).toBe('+120 Speed, +40 Power · Saves 2 rest turns');
  });

  it('starts with the next reason when no stat is added', () => {
    expect(reasonsLine(pick([{ code: 'cm_skills', count: 1 }]))).toBe(
      'Can hint 1 of the Champions Meeting’s skills',
    );
  });
});
