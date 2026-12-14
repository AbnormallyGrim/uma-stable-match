// UmaDump files written for these tests in UmaDump's format. Every ID and value is made up.

import { describe, expect, it } from 'vitest';

import { veteranRow } from './deck-test-data';
import { chooseFile, readCards, readOutfits, readVeterans, UmaDumpError } from './umadump';

const supportCards = JSON.stringify([
  {
    viewer_id: 0,
    support_card_id: 30001,
    limit_break_count: 4,
    possess_time: '2026-01-01 00:00:00',
    extra_data: { level: 50, max_level: 50 },
  },
  { viewer_id: 0, support_card_id: 20001, limit_break_count: 2, extra_data: { level: 30 } },
]);

const outfits = JSON.stringify([
  { card_id: 100101, rarity: 4, talent_level: 1, create_time: '2026-01-01 00:00:00' },
]);

const trained = JSON.stringify([veteranRow()]);

describe('UmaDump files', () => {
  it('reads owned cards with their limit break and level', () => {
    expect(readCards(supportCards)).toEqual([
      { id: 30001, limit_break: 4, level: 50 },
      { id: 20001, limit_break: 2, level: 30 },
    ]);
  });

  it('reads owned outfits with their stars', () => {
    expect(readOutfits(outfits)).toEqual([{ id: 100101, stars: 4 }]);
  });

  it('reads veterans with their parents and grandparents by slot, skipping empty ones', () => {
    expect(readVeterans(trained)).toEqual([
      {
        id: 7,
        outfitId: 100101,
        stars: 4,
        awakening: 3,
        stats: { speed: 1241, stamina: 700, power: 900, guts: 400, wit: 1332 },
        aptitudes: {
          turf: 'S',
          dirt: 'G',
          short: 'F',
          mile: 'C',
          medium: 'A',
          long: 'B',
          front: 'G',
          pace: 'A',
          late: 'B',
          end: 'C',
        },
        runningStyle: 'pace',
        rank: 20,
        rankScore: 15000,
        scenarioId: 4,
        fans: 123000,
        wins: 12,
        trainedAt: '2026-01-02 03:04:05',
        locked: true,
        skills: [
          { id: 200011, level: 1 },
          { id: 100011, level: 4 },
        ],
        deck: [
          { id: 30001, limitBreak: 4 },
          { id: 20001, limitBreak: 2 },
        ],
        sparks: [103, 1102],
        parents: [
          { outfitId: 100901, sparks: [202], grandparents: [{ outfitId: 100201, sparks: [] }] },
          { outfitId: 100801, sparks: [301], grandparents: [{ outfitId: 100101, sparks: [201] }] },
        ],
      },
    ]);
  });

  it('keeps nothing but the fields the tab shows', () => {
    const read = JSON.stringify(readVeterans(trained));
    for (const dropped of ['memo', 'viewer', 'nickname', 'saddle', 'race_result', 'exp', '98765']) {
      expect(read).not.toContain(dropped);
    }
  });

  it('turns away a veteran missing a field it needs', () => {
    const short: Record<string, unknown> = veteranRow();
    delete short.rank_score;
    expect(() => readVeterans(JSON.stringify([short]))).toThrow(UmaDumpError);
  });

  it('says why a file can’t be read', () => {
    const reason = (read: () => unknown) => {
      try {
        read();
      } catch (error) {
        return error instanceof UmaDumpError ? error.reason : 'other';
      }
      return null;
    };
    expect(reason(() => readCards('{'))).toBe('not-json');
    expect(reason(() => readCards('{"cards": []}'))).toBe('not-umadump');
    expect(reason(() => readOutfits('[{"card_id": "x", "rarity": 3}]'))).toBe('not-umadump');
    expect(reason(() => readCards('[{"support_card_id": 1, "limit_break_count": 0}]'))).toBe(
      'incomplete',
    );
  });
});

describe('chooseFile', () => {
  it('reads the tab’s own file among several, skipping the rest', () => {
    expect(
      chooseFile('outfits', ['support_card_data.json', 'card_data.json', 'notes.txt']),
    ).toEqual({ kind: 'read', index: 1, skipped: ['support_card_data.json', 'notes.txt'] });
  });

  it('names the tab a single file belongs on, or says it isn’t used', () => {
    expect(chooseFile('cards', ['trained_chara_data.json'])).toEqual({
      kind: 'elsewhere',
      name: 'trained_chara_data.json',
      tab: 'veterans',
    });
    expect(chooseFile('cards', ['event_data.json'])).toEqual({
      kind: 'unused',
      name: 'event_data.json',
    });
  });

  it('turns away several files when none is the tab’s', () => {
    expect(chooseFile('veterans', ['card_data.json', 'event_data.json'])).toEqual({ kind: 'none' });
  });
});
