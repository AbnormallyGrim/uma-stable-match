import { describe, expect, it } from 'vitest';

import {
  checkCollection,
  clearCollection,
  COLLECTION_KEY,
  cycleCard,
  cycleOutfit,
  emptyCollection,
  loadCollection,
  saveCollection,
  type Collection,
} from './collection';
import { cardPool } from './deck-test-data';

const speed = cardPool.cards[0]!;
const outfit = cardPool.outfits[0]!;

describe('storage', () => {
  it('keeps and reads back a collection', () => {
    const collection: Collection = {
      cards: [{ id: 30001, limit_break: 2, level: 40 }],
      outfits: [{ id: 100101, stars: 4 }],
    };
    expect(saveCollection(localStorage, collection)).toBe(true);
    expect(loadCollection(localStorage)).toEqual(collection);
    clearCollection(localStorage);
    expect(loadCollection(localStorage)).toEqual(emptyCollection());
  });

  it('reads an unreadable collection as empty, and drops broken entries', () => {
    localStorage.setItem(COLLECTION_KEY, '{');
    expect(loadCollection(localStorage)).toEqual(emptyCollection());
    localStorage.setItem(
      COLLECTION_KEY,
      JSON.stringify({ cards: [{ id: 'x' }, { id: 1, limit_break: 0, level: 1 }], outfits: [] }),
    );
    expect(loadCollection(localStorage).cards).toEqual([{ id: 1, limit_break: 0, level: 1 }]);
    clearCollection(localStorage);
  });

  it('says when it could not keep the collection', () => {
    expect(saveCollection(undefined, emptyCollection())).toBe(false);
  });
});

describe('checkCollection', () => {
  it('keeps what the card pool accepts and lists the rest', () => {
    const { collection, problems } = checkCollection(
      {
        cards: [
          { id: 30001, limit_break: 4, level: 50 },
          { id: 30001, limit_break: 0, level: 1 },
          { id: 99999, limit_break: 0, level: 1 },
          { id: 20001, limit_break: 5, level: 1 },
        ],
        outfits: [
          { id: 100101, stars: 2 },
          { id: 999999, stars: 3 },
        ],
      },
      cardPool,
    );
    expect(collection).toEqual({ cards: [{ id: 30001, limit_break: 4, level: 50 }], outfits: [] });
    expect(problems).toEqual([
      { kind: 'repeated-card', id: 30001 },
      { kind: 'unknown-card', id: 99999 },
      { kind: 'bad-limit-break', id: 20001 },
      { kind: 'bad-stars', id: 100101 },
      { kind: 'unknown-outfit', id: 999999 },
    ]);
  });

  it('refuses a level above the card’s highest at its limit break', () => {
    const { problems } = checkCollection(
      { cards: [{ id: 30001, limit_break: 0, level: 31 }], outfits: [] },
      cardPool,
    );
    expect(problems).toEqual([{ kind: 'bad-level', id: 30001 }]);
  });
});

describe('cycleCard', () => {
  it('steps from not owned through LB0 to MLB, then back to not owned', () => {
    let collection = emptyCollection();
    const seen: (number | null)[] = [];
    for (let tap = 0; tap < 6; tap++) {
      collection = cycleCard(collection, speed);
      seen.push(collection.cards[0]?.limit_break ?? null);
    }
    expect(seen).toEqual([0, 1, 2, 3, 4, null]);
  });

  it('sets the highest level for the limit break and leaves other cards alone', () => {
    const other = { id: 20001, limit_break: 1, level: 12 };
    const collection = cycleCard({ cards: [other], outfits: [] }, speed);
    expect(collection.cards).toEqual([other, { id: 30001, limit_break: 0, level: 30 }]);
  });
});

describe('cycleOutfit', () => {
  it('starts at the default stars and goes up to 5, then back to not owned', () => {
    let collection = emptyCollection();
    const seen: (number | null)[] = [];
    for (let tap = 0; tap < 4; tap++) {
      collection = cycleOutfit(collection, outfit);
      seen.push(collection.outfits[0]?.stars ?? null);
    }
    expect(seen).toEqual([3, 4, 5, null]);
  });
});
