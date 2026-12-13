import { describe, expect, it } from 'vitest';

import {
  checkCollection,
  clearCollection,
  COLLECTION_KEY,
  cycleCard,
  setCardLimitBreak,
  setOutfitStars,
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

describe('setCardLimitBreak', () => {
  it('adds a card at a limit break with that limit break’s highest level', () => {
    const other = { id: 20001, limit_break: 1, level: 12 };
    const collection = setCardLimitBreak({ cards: [other], outfits: [] }, speed, 0);
    expect(collection.cards).toEqual([other, { id: 30001, limit_break: 0, level: 30 }]);
  });

  it('changes an owned card in place, keeping to LB0 to MLB', () => {
    let collection = setCardLimitBreak(emptyCollection(), speed, 2);
    expect(collection.cards).toEqual([{ id: 30001, limit_break: 2, level: 40 }]);
    collection = setCardLimitBreak(collection, speed, 9);
    expect(collection.cards).toEqual([{ id: 30001, limit_break: 4, level: 50 }]);
    collection = setCardLimitBreak(collection, speed, -1);
    expect(collection.cards).toEqual([{ id: 30001, limit_break: 0, level: 30 }]);
  });

  it('removes the card for null', () => {
    const collection = setCardLimitBreak(emptyCollection(), speed, 1);
    expect(setCardLimitBreak(collection, speed, null).cards).toEqual([]);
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
});

describe('setOutfitStars', () => {
  it('keeps the stars from the outfit’s default to 5, and removes it for null', () => {
    let collection = setOutfitStars(emptyCollection(), outfit, 1);
    expect(collection.outfits).toEqual([{ id: 100101, stars: 3 }]);
    collection = setOutfitStars(collection, outfit, 9);
    expect(collection.outfits).toEqual([{ id: 100101, stars: 5 }]);
    expect(setOutfitStars(collection, outfit, null).outfits).toEqual([]);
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
