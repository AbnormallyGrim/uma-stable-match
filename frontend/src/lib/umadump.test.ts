// UmaDump files written for these tests in UmaDump's format. Every ID and value is made up.

import { describe, expect, it } from 'vitest';

import {
  loadTrained,
  readCards,
  readOutfits,
  readTrained,
  chooseFile,
  saveTrained,
  UmaDumpError,
} from './umadump';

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

const trained = JSON.stringify([
  {
    viewer_id: 0,
    trained_chara_id: 7,
    card_id: 100101,
    memo: 'made up',
    factor_info_array: [{ factor_id: 103 }, { factor_id: 0 }, { factor_id: 2000101 }],
    succession_chara_array: [
      { position_id: 20, card_id: 100801, factor_info_array: [{ factor_id: 301 }] },
      { position_id: 10, card_id: 100901, factor_info_array: [{ factor_id: 202 }] },
    ],
  },
  {
    trained_chara_id: 8,
    card_id: 100201,
    succession_chara_array: [{ position_id: 10, card_id: 0, factor_info_array: [] }],
  },
]);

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

  it('reads trained umas with their parents in slot order, skipping empty slots', () => {
    expect(readTrained(trained)).toEqual([
      {
        id: 7,
        lineage: {
          parent: { outfit_id: 100101, sparks: [103, 2000101] },
          grandparents: [
            { outfit_id: 100901, sparks: [202] },
            { outfit_id: 100801, sparks: [301] },
          ],
        },
      },
      { id: 8, lineage: { parent: { outfit_id: 100201, sparks: [] }, grandparents: [] } },
    ]);
  });

  it('keeps nothing but the fields it reads', () => {
    const read = JSON.stringify(readTrained(trained));
    expect(read).not.toContain('memo');
    expect(read).not.toContain('viewer_id');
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

describe('trained umas', () => {
  it('are kept in the session storage given', () => {
    const umas = readTrained(trained);
    saveTrained(sessionStorage, umas);
    expect(loadTrained(sessionStorage)).toEqual(umas);
    expect(loadTrained(undefined)).toEqual([]);
  });
});
