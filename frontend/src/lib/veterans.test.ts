// Veterans' rank rules, sparks, filters and storage, with a made-up card pool.

import { describe, expect, it } from 'vitest';

import { cardPool, veteranRow } from './deck-test-data';
import { readVeterans } from './umadump';
import {
  asParent,
  careerRank,
  clearVeterans,
  emptyVeteranView,
  loadVeterans,
  OLD_TRAINED_KEY,
  parentTotals,
  saveVeterans,
  showVeterans,
  statGrade,
  VETERANS_KEY,
} from './veterans';

const [veteran] = readVeterans(JSON.stringify([veteranRow()]));
const her = veteran!;

describe('careerRank', () => {
  it('counts from G at 1 to SS+ at 18, then the U ranks with sub-ranks', () => {
    expect([1, 2, 9, 10, 17, 18].map(careerRank)).toEqual(['G', 'G+', 'C', 'C+', 'SS', 'SS+']);
    expect([19, 20, 28, 29, 30].map(careerRank)).toEqual(['UG', 'UG1', 'UG9', 'UF', 'UF1']);
  });
});

describe('statGrade', () => {
  it('follows the game’s steps below 1200', () => {
    const at = [1, 50, 51, 100, 399, 400, 500, 999, 1000, 1149, 1150, 1199];
    expect(at.map(statGrade)).toEqual([
      'G',
      'G',
      'G+',
      'F',
      'D+',
      'C',
      'C+',
      'A+',
      'S',
      'SS',
      'SS+',
      'SS+',
    ]);
  });

  it('gives a U letter per hundred from 1200, with a sub-rank per ten', () => {
    expect([1200, 1209, 1241, 1300, 1332, 1999].map(statGrade)).toEqual([
      'UG',
      'UG',
      'UG4',
      'UF',
      'UF3',
      'US9',
    ]);
  });
});

describe('veterans', () => {
  it('total her blue and pink stars with her parents’ by what they raise', () => {
    const totals = parentTotals(
      { ...her, parents: [{ outfitId: 1, sparks: [103, 201, 10010101], grandparents: [] }] },
      cardPool.sparks,
    );
    expect(totals.map((t) => [t.colour, t.spark.name, t.stars])).toEqual([
      ['blue', 'Speed', 6],
      ['pink', 'Turf', 2],
      ['blue', 'Stamina', 1],
    ]);
  });

  it('give a parent for a deck request: her sparks and her parents’', () => {
    expect(asParent(her)).toEqual({
      parent: { outfit_id: 100101, sparks: [103, 1102] },
      grandparents: [
        { outfit_id: 100901, sparks: [202] },
        { outfit_id: 100801, sparks: [301] },
      ],
    });
  });

  it('are shown by search, her own sparks and scenario, in the chosen order', () => {
    const other = { ...her, id: 8, rankScore: 1, sparks: [201], scenarioId: 1, skills: [] };
    const list = [other, her];
    const view = emptyVeteranView();
    expect(showVeterans(list, cardPool, view).map((v) => v.id)).toEqual([7, 8]);
    expect(showVeterans(list, cardPool, { ...view, blue: ['stamina'] }).map((v) => v.id)).toEqual([
      8,
    ]);
    expect(showVeterans(list, cardPool, { ...view, pink: ['turf'] }).map((v) => v.id)).toEqual([7]);
    expect(showVeterans(list, cardPool, { ...view, scenarios: [1] }).map((v) => v.id)).toEqual([8]);
    expect(showVeterans(list, cardPool, { ...view, query: 'SAMPLE' })).toEqual([]);
    expect(showVeterans(list, cardPool, { ...view, query: 'unique sprint' })).toEqual([her]);
    expect(showVeterans(list, cardPool, { ...view, query: 'plain' })).toHaveLength(2);
  });

  it('are kept in session storage, replacing the older shape', () => {
    sessionStorage.setItem(OLD_TRAINED_KEY, '[]');
    expect(saveVeterans(sessionStorage, [her])).toBe(true);
    expect(sessionStorage.getItem(OLD_TRAINED_KEY)).toBeNull();
    expect(loadVeterans(sessionStorage)).toEqual([her]);
    sessionStorage.setItem(VETERANS_KEY, '[{"id": 1, "lineage": {}}]');
    expect(loadVeterans(sessionStorage)).toEqual([]);
    clearVeterans(sessionStorage);
    expect(sessionStorage.getItem(VETERANS_KEY)).toBeNull();
    expect(saveVeterans(undefined, [her])).toBe(false);
  });
});
