// Tests for entering a friend's parent by hand, against the made-up card pool.

import { describe, expect, it } from 'vitest';

import { cardPool } from './deck-test-data';
import {
  emptyHandUma,
  greenStars,
  handAncestor,
  handLineage,
  keyStars,
  toHandLineage,
  whiteMatches,
  type HandUma,
} from './hand-parent';

const uma: HandUma = {
  outfitId: 100101,
  blue: { key: 'speed', stars: 3 },
  pink: { key: 'turf', stars: 2 },
  green: 1,
  white: [2000112],
};

describe('hand parent', () => {
  it('offers only the star counts the card pool has', () => {
    expect(keyStars(cardPool, 'stat', 'speed')).toEqual([3]);
    expect(keyStars(cardPool, 'aptitude', 'turf')).toEqual([2]);
    expect(keyStars(cardPool, 'aptitude', 'long')).toEqual([]);
    expect(greenStars(cardPool, 100101)).toEqual([1]);
    expect(greenStars(cardPool, 999901)).toEqual([]);
  });

  it('finds white sparks by name, leaving out groups already taken', () => {
    expect(whiteMatches(cardPool, '', [])).toEqual([]);
    expect(whiteMatches(cardPool, 'pretend', []).map((m) => m.id)).toEqual([2000112]);
    expect(whiteMatches(cardPool, 'cup', []).map((m) => m.id)).toEqual([3000101]);
    expect(whiteMatches(cardPool, 'pretend', [2000112])).toEqual([]);
    // Stat sparks aren't white.
    expect(whiteMatches(cardPool, 'speed', [])).toEqual([]);
  });

  it('turns hand entry into spark IDs, and back', () => {
    expect(handAncestor(uma, cardPool)).toEqual({
      outfitId: 100101,
      sparks: [103, 1102, 10010101, 2000112],
    });
    expect(handAncestor(emptyHandUma(), cardPool)).toBeNull();
    // A star count the pool doesn't have is left out.
    expect(handAncestor({ ...uma, blue: { key: 'speed', stars: 1 } }, cardPool)?.sparks).toEqual([
      1102, 10010101, 2000112,
    ]);

    const lineage = handLineage(
      { parent: uma, grandparents: [emptyHandUma(), emptyHandUma(100101)] },
      cardPool,
    );
    expect(lineage).toEqual({
      parent: { outfitId: 100101, sparks: [103, 1102, 10010101, 2000112] },
      grandparents: [{ outfitId: 100101, sparks: [] }],
      veteranId: null,
    });
    expect(handLineage({ parent: emptyHandUma(), grandparents: [] }, cardPool)).toBeNull();
    expect(toHandLineage(lineage!, cardPool)).toEqual({
      parent: uma,
      grandparents: [emptyHandUma(100101)],
    });
  });
});
