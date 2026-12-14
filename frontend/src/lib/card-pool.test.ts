import { afterEach, describe, expect, it, vi } from 'vitest';

import { cardDisplayName, fetchCardPool, parseCardPool } from './card-pool';
import { cardPool, rawCardPool } from './deck-test-data';

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('parseCardPool', () => {
  it('reads the cards and outfits the pages use', () => {
    expect(parseCardPool(rawCardPool)).toEqual(cardPool);
  });

  it('leaves out entries it cannot use, and image URLs that are not https', () => {
    const pool = parseCardPool({
      ...rawCardPool,
      cards: [
        { ...rawCardPool.cards[0], art: { tile: 'http://plain.example/a.webp', card: null } },
        { ...rawCardPool.cards[1], type: 'mystery' },
        { ...rawCardPool.cards[1], id: 20002, max_level: [1, 2] },
      ],
      outfits: [{ ...rawCardPool.outfits[0], default_stars: 0 }],
    });
    expect(pool.cards.map((c) => c.id)).toEqual([30001]);
    expect(pool.cards[0]!.art.tile).toBeNull();
    expect(pool.outfits).toEqual([]);
  });

  it('takes http image URLs only from this machine', () => {
    const tile = (url: string) =>
      parseCardPool({
        ...rawCardPool,
        cards: [{ ...rawCardPool.cards[0], art: { tile: url, card: null } }],
      }).cards[0]!.art.tile;
    expect(tile('http://127.0.0.1:8080/art/a.webp')).toBe('http://127.0.0.1:8080/art/a.webp');
    expect(tile('http://localhost/art/a.webp')).toBe('http://localhost/art/a.webp');
    expect(tile('http://localhost.example/a.webp')).toBeNull();
  });

  it('reads the UI icons, with null for any missing', () => {
    const pool = parseCardPool({ ...rawCardPool, ui: { rarity: { SSR: 'nope' } } });
    expect(pool.icons.rarity).toEqual({ R: null, SR: null, SSR: null });
    expect(parseCardPool({ ...rawCardPool, ui: undefined }).icons.cardType.wit).toBeNull();
  });

  it('loads an older pool with no skill kinds, sparks or scenarios', () => {
    const { skill_kinds, sparks, scenarios, ...older } = rawCardPool;
    expect([skill_kinds, sparks, scenarios].every(Boolean)).toBe(true);
    const pool = parseCardPool(older);
    expect(pool.skillKinds).toEqual({});
    expect(pool.sparks).toEqual({});
    expect(pool.scenarios).toEqual({});
    expect(pool.cards).toHaveLength(2);
  });

  it('refuses a body that is not a card pool', () => {
    expect(() => parseCardPool({ cards: [] })).toThrow();
    expect(() => parseCardPool(null)).toThrow();
  });
});

describe('fetchCardPool', () => {
  it('reads the current version, then that version', async () => {
    const fetch = vi.fn((path: string) =>
      Promise.resolve(
        path.endsWith('/current')
          ? json({ card_pool: rawCardPool.version, tier_list: null })
          : json(rawCardPool),
      ),
    );
    expect(await fetchCardPool({ fetch: fetch as typeof globalThis.fetch })).toEqual(cardPool);
    expect(fetch.mock.calls.map((c) => c[0])).toEqual([
      '/api/v1/deck-planner/current',
      `/api/v1/deck-planner/card-pool/${rawCardPool.version}`,
    ]);
  });

  it('answers null while nothing is published', async () => {
    const fetch = vi.fn(() => Promise.resolve(json({ card_pool: null, tier_list: null })));
    expect(await fetchCardPool({ fetch: fetch as typeof globalThis.fetch })).toBeNull();
  });

  it('asks for the current version again once when a publish lands in between', async () => {
    let currents = 0;
    const fetch = vi.fn((path: string) => {
      if (path.endsWith('/current')) {
        currents++;
        return Promise.resolve(json({ card_pool: currents === 1 ? 'old' : rawCardPool.version }));
      }
      return Promise.resolve(
        path.endsWith('/old') ? json({ code: 'not_current' }, 404) : json(rawCardPool),
      );
    });
    expect(await fetchCardPool({ fetch: fetch as typeof globalThis.fetch })).toEqual(cardPool);
    expect(currents).toBe(2);
  });
});

describe('cardDisplayName', () => {
  it('puts the character first and the title in brackets after it', () => {
    expect(cardDisplayName(cardPool.cards[0]!)).toBe('Example Star [Made Up Title]');
  });

  it('falls back to the published name without a title', () => {
    expect(cardDisplayName({ ...cardPool.cards[0]!, title: '' })).toBe(
      '[Made Up Title] Example Star',
    );
  });
});
