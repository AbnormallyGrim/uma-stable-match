import { afterEach, describe, expect, it, vi } from 'vitest';

import { cardPool, rawTierList } from './deck-test-data';
import {
  biggestGain,
  copyGains,
  fetchTierList,
  movement,
  myCardsSummary,
  newCards,
  ownedLimitBreaks,
  parseTierList,
  rankedCards,
  readTierView,
  tierRows,
  tierViewQuery,
  type RankedCard,
  type TierCard,
} from './tier-list';

/** Sets every limit break's score with `score`, keeping the rest. */
const withScores = (card: RankedCard, score: (lb: number) => number): RankedCard => ({
  ...card,
  byLimitBreak: card.byLimitBreak.map((e, lb) => ({
    ...e,
    score: score(lb),
  })) as TierCard['byLimitBreak'],
});

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('parseTierList', () => {
  it('reads each scenario’s ranked cards', () => {
    const list = parseTierList(rawTierList);
    expect(list.version).toBe('1-bbbbbbbbbbbb');
    expect(list.gameVersion).toBe(1);
    expect(list.scenarios.map((s) => s.name)).toEqual(['Pretend Finale', 'Made-Up Cup']);
    expect(list.scenarios[0]!.cards[0]).toEqual({
      id: 30001,
      type: 'speed',
      rarity: 'SSR',
      hintSkills: 3,
      byLimitBreak: [
        { score: 40, rank: 2, tier: 'A', previousTier: null },
        { score: 55, rank: 1, tier: 'S', previousTier: null },
        { score: 90, rank: 1, tier: 'SS', previousTier: null },
        { score: 95.4, rank: 1, tier: 'SS', previousTier: null },
        { score: 101, rank: 1, tier: 'SS', previousTier: null },
      ],
    });
  });

  it('leaves out cards it cannot use', () => {
    const good = rawTierList.scenarios[0]!.cards[0]!;
    const list = parseTierList({
      ...rawTierList,
      scenarios: [
        {
          id: 1,
          name: 'X',
          cards: [
            good,
            { ...good, id: 2, tier: 'Z', type: 'mystery' },
            { ...good, id: 3, by_limit_break: good.by_limit_break.slice(1) },
            {
              ...good,
              id: 4,
              by_limit_break: [...good.by_limit_break.slice(1), { score: 1, rank: 1, tier: 'Z' }],
            },
          ],
        },
        { id: 0, name: 'no id', cards: [] },
      ],
    });
    expect(list.scenarios).toHaveLength(1);
    expect(list.scenarios[0]!.cards.map((c) => c.id)).toEqual([30001]);
  });

  it('refuses a body that is not a tier list', () => {
    expect(() => parseTierList({ scenarios: [] })).toThrow();
    expect(() => parseTierList(null)).toThrow();
  });
});

describe('fetchTierList', () => {
  it('reads the current version, then that version', async () => {
    const fetch = vi.fn((path: string) =>
      Promise.resolve(
        path.endsWith('/current')
          ? json({ card_pool: null, tier_list: rawTierList.version })
          : json(rawTierList),
      ),
    );
    const list = await fetchTierList({ fetch: fetch as typeof globalThis.fetch });
    expect(list?.version).toBe(rawTierList.version);
    expect(fetch.mock.calls.map((c) => c[0])).toEqual([
      '/api/v1/deck-planner/current',
      `/api/v1/deck-planner/tier-list/${rawTierList.version}`,
    ]);
  });

  it('answers null while nothing is published', async () => {
    const fetch = vi.fn(() => Promise.resolve(json({ card_pool: null, tier_list: null })));
    expect(await fetchTierList({ fetch: fetch as typeof globalThis.fetch })).toBeNull();
  });

  it('asks for the current version again once when a publish lands in between', async () => {
    let currents = 0;
    const fetch = vi.fn((path: string) => {
      if (path.endsWith('/current')) {
        currents++;
        return Promise.resolve(json({ tier_list: currents === 1 ? 'old' : rawTierList.version }));
      }
      return Promise.resolve(
        path.endsWith('/old') ? json({ code: 'not_current' }, 404) : json(rawTierList),
      );
    });
    expect((await fetchTierList({ fetch: fetch as typeof globalThis.fetch }))?.version).toBe(
      rawTierList.version,
    );
    expect(currents).toBe(2);
  });
});

describe('tier rows', () => {
  const scenario = parseTierList(rawTierList).scenarios[0]!;
  const cards = rankedCards(scenario, cardPool);

  it('joins cards to the card pool, leaving out any it lacks', () => {
    expect(cards.map((c) => [c.id, c.card.character])).toEqual([
      [30001, 'Example Star'],
      [20001, 'Sample Runner'],
    ]);
  });

  it('puts each card of the type in its tier at the limit break, SSRs first then by score', () => {
    const lb0 = tierRows(cards, 'speed', 0, ['SSR', 'SR', 'R']);
    expect(lb0.map((r) => r.tier)).toEqual(['SS', 'S', 'A', 'B', 'C', 'D']);
    expect(lb0.find((r) => r.tier === 'A')!.cards.map((c) => c.id)).toEqual([30001]);
    expect(tierRows(cards, 'speed', 4, ['SSR'])[0]!.cards.map((c) => c.id)).toEqual([30001]);
    expect(tierRows(cards, 'speed', 4, ['SR']).every((r) => r.cards.length === 0)).toBe(true);

    // All in tier B at LB0: the SSRs first, the higher score first among them.
    const mixed: RankedCard[] = [
      { ...cards[1]!, id: 1, type: 'speed', rarity: 'SR' },
      { ...cards[0]!, id: 2, byLimitBreak: cards[1]!.byLimitBreak },
      withScores({ ...cards[0]!, id: 3, byLimitBreak: cards[1]!.byLimitBreak }, () => 99),
    ];
    expect(tierRows(mixed, 'speed', 0, ['SSR', 'SR'])[3]!.cards.map((c) => c.id)).toEqual([
      3, 2, 1,
    ]);
  });

  it('works out each copy’s gain and the biggest', () => {
    expect(copyGains(cards[0]!).map(Math.round)).toEqual([0, 15, 35, 5, 6]);
    expect(biggestGain(cards[0]!)).toBe(2);
    expect(biggestGain(withScores(cards[0]!, () => 40))).toBeNull();
  });
});

describe('tier view in the address', () => {
  it('round-trips a view and ignores parts it does not know', () => {
    const view = { type: 'wit' as const, scenario: 5, limitBreak: 2 };
    expect(readTierView(tierViewQuery(view))).toEqual(view);
    expect(readTierView('?type=mystery&scenario=-1&lb=7')).toEqual({});
    expect(readTierView('')).toEqual({});
  });
});

describe('Show my cards', () => {
  const cards = rankedCards(parseTierList(rawTierList).scenarios[0]!, cardPool);

  it('counts owned cards, those at A or better, and the duplicate to chase', () => {
    const owned = ownedLimitBreaks({
      cards: [
        { id: 30001, limit_break: 0, level: 30 },
        { id: 20001, limit_break: 4, level: 45 },
      ],
      outfits: [],
    });
    expect(myCardsSummary(cards, 'speed', ['SSR', 'SR', 'R'], owned)).toEqual({
      shown: 1,
      owned: 1,
      good: 1,
      chase: { entry: cards[0], from: 0, fromTier: 'A', toTier: 'SS' },
    });
    // B at every limit break: owned, not good, and nothing to chase.
    expect(myCardsSummary(cards, 'wit', ['SSR', 'SR', 'R'], owned)).toEqual({
      shown: 1,
      owned: 1,
      good: 0,
      chase: null,
    });
  });

  it('chases nothing at MLB and counts only the rarities shown', () => {
    const atMlb = ownedLimitBreaks({
      cards: [{ id: 30001, limit_break: 4, level: 50 }],
      outfits: [],
    });
    expect(myCardsSummary(cards, 'speed', ['SSR'], atMlb).chase).toBeNull();
    expect(myCardsSummary(cards, 'speed', ['SR'], atMlb)).toEqual({
      shown: 0,
      owned: 0,
      good: 0,
      chase: null,
    });
  });
});

describe('movement and new cards', () => {
  const cards = rankedCards(parseTierList(rawTierList).scenarios[0]!, cardPool);
  const wit = cards.find((c) => c.id === 20001)!;

  it('counts tiers moved since the last change, and nothing for a card not ranked then', () => {
    // B now; A, A, B, C and SS before.
    expect([0, 1, 2, 3, 4].map((lb) => movement(wit, lb))).toEqual([-1, -1, 0, 1, -3]);
    expect(
      movement(
        cards.find((c) => c.id === 30001)!,
        4,
      ),
    ).toBeNull();
  });

  it('marks the cards released last, unless every card was released at once', () => {
    expect(newCards(cardPool)).toEqual(new Set([30001]));
    const together = { ...cardPool, cards: cardPool.cards.map((c) => ({ ...c, release: 1 })) };
    expect(newCards(together)).toEqual(new Set());
    expect(newCards({ ...cardPool, cards: [] })).toEqual(new Set());
  });
});
