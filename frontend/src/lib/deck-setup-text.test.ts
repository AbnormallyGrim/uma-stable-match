// Tests for how the setup page words what a setup needs and what's wrong with it.

import { describe, expect, it } from 'vitest';

import { cardPool } from './deck-test-data';
import { blockText, gapText, problemText, whoText } from './deck-setup-text';

describe('deck setup text', () => {
  it('words what is still needed', () => {
    expect(gapText('trainee')).toBe('Pick a trainee.');
    expect(gapText('team-trials')).toBe('Team Trials decks can’t be built yet.');
  });

  it('names parents and grandparents from one', () => {
    expect(whoText({ parent: 0 })).toBe('Parent 1');
    expect(whoText({ parent: 1, grandparent: 0 })).toBe('Parent 2’s grandparent 1');
  });

  it('words each problem, naming sparks from the card pool', () => {
    expect(problemText({ kind: 'bad-stars', min: 3 }, cardPool)).toBe(
      'Her stars must be 3★ to 5★.',
    );
    expect(problemText({ kind: 'stat-out-of-range', stat: 'wit' }, cardPool)).toBe(
      'Wit must be a whole number from 0 to 2000.',
    );
    expect(problemText({ kind: 'same-parents', parent: 1 }, cardPool)).toBe(
      'Parent 2 is the same uma as the other parent.',
    );
    expect(
      problemText({ kind: 'repeated-spark', at: { parent: 0, grandparent: 1 }, id: 103 }, cardPool),
    ).toBe('Parent 1’s grandparent 2 has the Speed spark more than once.');
    expect(problemText({ kind: 'not-own-unique', at: { parent: 0 }, id: 424242 }, cardPool)).toBe(
      'Parent 1 can only have her own unique skill spark, not 424242.',
    );
    expect(
      problemText({ kind: 'too-many-sparks', at: { parent: 1 }, type: 'aptitude' }, cardPool),
    ).toBe('Parent 2 has more than one pink spark.');
  });

  it('says in a few words why a parent cannot be picked', () => {
    expect(blockText([], cardPool)).toBeNull();
    expect(blockText([{ kind: 'parent-is-trainee', parent: 0 }], cardPool)).toBe(
      'Same uma as the trainee',
    );
    expect(blockText([{ kind: 'same-parents', parent: 1 }], cardPool)).toBe(
      'Same uma as the other parent',
    );
    expect(blockText([{ kind: 'unknown-uma', at: { parent: 0 } }], cardPool)).toBe(
      'Parent 1 isn’t in the card list.',
    );
  });
});
