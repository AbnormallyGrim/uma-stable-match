// Tests for the deck setup, its request and the deck and CM calls, with a stubbed fetch. All
// values are made up.

import { describe, expect, it, vi } from 'vitest';

import { ApiError } from './api';
import { emptyCollection } from './collection';
import {
  buildDeck,
  CMS_PATH,
  clearSetup,
  DECK_PATH,
  DECK_SETUP_KEY,
  DECK_TIMEOUT_MS,
  deckProblems,
  deckRequest,
  describeDeckError,
  emptySetup,
  fetchCms,
  loadSetup,
  saveSetup,
  type DeckSetup,
} from './deck-setup';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });

function memoryStorage(): Storage {
  const items = new Map<string, string>();
  return {
    get length() {
      return items.size;
    },
    clear: () => items.clear(),
    getItem: (key) => items.get(key) ?? null,
    key: (i) => [...items.keys()][i] ?? null,
    removeItem: (key) => void items.delete(key),
    setItem: (key, value) => void items.set(key, value),
  };
}

const ready = (): DeckSetup => ({
  outfitId: 100101,
  stars: 3,
  scenarioId: 1,
  goal: { kind: 'cm', cmId: 'cm99', runningStyle: 'pace', role: null },
  parents: [
    {
      parent: { outfitId: 100201, sparks: [103, 2102] },
      grandparents: [
        { outfitId: 100301, sparks: [202] },
        { outfitId: 100401, sparks: [] },
        { outfitId: 100501, sparks: [301] },
      ],
      veteranId: 7,
    },
  ],
});

const human = (token: string | null = 'made-up-token') => ({
  cached: vi.fn(() => token),
  verified: vi.fn(() => true),
  token: vi.fn(() => Promise.resolve('fresh-made-up-token')),
  invalidate: vi.fn(),
});

const deck = {
  version: 1,
  revision: 'test',
  deck: [
    {
      id: 30001,
      limit_break: 4,
      level: 50,
      borrowed: false,
      value_added: 120,
      adds: { speed: 200, stamina: 0, power: 50, guts: 0, wit: 0 },
      rainbow_share: 0.4,
      reasons: [
        { code: 'adds_stat', stat: 'speed', amount: 200 },
        { code: 'rainbows', share: 0.4 },
      ],
    },
  ],
  plan: {},
  target: {},
  final_stats: [],
  hint_skills: [],
  event_skills: [],
  value: 100,
  assumptions: [{ code: 'soft_cap', above: 1200 }],
  not_modelled: [{ code: 'failure_rates' }],
};

describe('deck setup storage', () => {
  it('keeps a setup for the session and forgets it', () => {
    const storage = memoryStorage();
    expect(loadSetup(storage)).toEqual(emptySetup());
    expect(saveSetup(storage, ready())).toBe(true);
    expect(loadSetup(storage)).toEqual(ready());
    clearSetup(storage);
    expect(storage.getItem(DECK_SETUP_KEY)).toBeNull();
  });

  it('starts over from a setup it can’t read', () => {
    const storage = memoryStorage();
    for (const bad of ['{', '[]', '{"goal":{"kind":"x"},"parents":[]}', '{"outfitId":"1"}']) {
      storage.setItem(DECK_SETUP_KEY, bad);
      expect(loadSetup(storage)).toEqual(emptySetup());
    }
    const broken = { ...ready(), parents: [{ parent: { outfitId: 1 }, grandparents: [] }] };
    storage.setItem(DECK_SETUP_KEY, JSON.stringify(broken));
    expect(loadSetup(storage)).toEqual(emptySetup());
  });

  it('says when the browser can’t keep it', () => {
    expect(saveSetup(undefined, ready())).toBe(false);
    const full = {
      ...memoryStorage(),
      setItem: () => {
        throw new Error('full');
      },
    };
    expect(saveSetup(full as Storage, ready())).toBe(false);
  });
});

describe('deck request', () => {
  const collection = { cards: [{ id: 30001, limit_break: 4, level: 50 }], outfits: [] };

  it('builds the deck request, keeping two grandparents', () => {
    expect(deckRequest(ready(), collection)).toEqual({
      request: {
        outfit_id: 100101,
        stars: 3,
        scenario_id: 1,
        target: { mode: 'cm', cm_id: 'cm99', running_style: 'pace' },
        parents: [
          {
            parent: { outfit_id: 100201, sparks: [103, 2102] },
            grandparents: [
              { outfit_id: 100301, sparks: [202] },
              { outfit_id: 100401, sparks: [] },
            ],
          },
        ],
        collection,
      },
    });
  });

  it('sends a role, and a manual target for her own stats', () => {
    const runaway = ready();
    runaway.goal = { kind: 'cm', cmId: 'cm99', runningStyle: 'front', role: 'runaway' };
    expect(deckRequest(runaway, collection)).toMatchObject({
      request: { target: { mode: 'cm', running_style: 'front', role: 'runaway' } },
    });
    const own = ready();
    const stats = { speed: 1100, stamina: 700, power: 900, guts: 300, wit: 500 };
    own.goal = { kind: 'own', stats, runningStyle: 'late', distance: 'mile', surface: 'dirt' };
    expect(deckRequest(own, emptyCollection())).toMatchObject({
      request: {
        target: {
          mode: 'manual',
          stats,
          running_style: 'late',
          distance: 'mile',
          surface: 'dirt',
        },
      },
    });
  });

  it('lists what the setup still needs', () => {
    expect(deckRequest(emptySetup(), collection)).toEqual({
      missing: ['trainee', 'scenario', 'cm'],
    });
    const runaway = ready();
    runaway.goal = { kind: 'cm', cmId: 'cm99', runningStyle: 'pace', role: 'runaway' };
    expect(deckRequest(runaway, collection)).toEqual({ missing: ['runaway-style'] });
    const trials = ready();
    trials.goal = { kind: 'team-trials', race: 'mile', runningStyle: 'pace' };
    expect(deckRequest(trials, collection)).toEqual({ missing: ['team-trials'] });
  });
});

describe('CM list', () => {
  it('reads the CMs, leaving out what it can’t', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(
        json({
          cms: [
            {
              cm_id: 'cm99',
              course: 'Made-up course',
              conditions: 'Firm',
              window: '2026-01-01',
              styles: ['pace', 'debuffer', 'flying'],
            },
            { cm_id: 98 },
          ],
        }),
      ),
    );
    const check = human();
    await expect(fetchCms({ fetch, human: check })).resolves.toEqual([
      {
        cmId: 'cm99',
        course: 'Made-up course',
        conditions: 'Firm',
        window: '2026-01-01',
        styles: ['pace', 'debuffer'],
      },
    ]);
    const [path, init] = fetch.mock.calls[0]!;
    expect(path).toBe(CMS_PATH);
    expect(init?.headers).toMatchObject({ Authorization: 'Bearer made-up-token' });
  });

  it('turns away an answer without a list', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(json({})));
    await expect(fetchCms({ fetch })).rejects.toMatchObject({ kind: 'invalid-response' });
  });
});

describe('building a deck', () => {
  const request = () => {
    const built = deckRequest(ready(), emptyCollection());
    if (!('request' in built)) throw new Error('not ready');
    return built.request;
  };

  it('posts the setup through the human check and reads the deck', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(json(deck)));
    const result = await buildDeck(request(), { fetch, human: human() });
    expect(result.deck[0]!.reasons[0]).toEqual({ code: 'adds_stat', stat: 'speed', amount: 200 });
    const [path, init] = fetch.mock.calls[0]!;
    expect(path).toBe(DECK_PATH);
    expect(init?.method).toBe('POST');
    expect(init?.headers).toMatchObject({
      'Content-Type': 'application/json',
      Authorization: 'Bearer made-up-token',
    });
    expect(JSON.parse(init?.body as string)).toEqual(request());
  });

  it('runs the check again once when the token is turned away', async () => {
    const fetch = vi
      .fn<typeof globalThis.fetch>()
      .mockResolvedValueOnce(json({ error: 'human check needed' }, 401))
      .mockResolvedValueOnce(json(deck));
    const check = human();
    await buildDeck(request(), { fetch, human: check });
    expect(check.invalidate).toHaveBeenCalledOnce();
    expect(fetch.mock.calls[1]![1]?.headers).toMatchObject({
      Authorization: 'Bearer fresh-made-up-token',
    });
  });

  it('waits longer than other requests', async () => {
    vi.useFakeTimers();
    try {
      const fetch = vi.fn<typeof globalThis.fetch>(
        (_, init) =>
          new Promise((_resolve, reject) =>
            init?.signal?.addEventListener('abort', () => reject(new Error('aborted'))),
          ),
      );
      const built = buildDeck(request(), { fetch }).catch((e: unknown) => e);
      await vi.advanceTimersByTimeAsync(DECK_TIMEOUT_MS - 1);
      expect(fetch.mock.calls[0]![1]?.signal?.aborted).toBe(false);
      await vi.advanceTimersByTimeAsync(1);
      expect(await built).toMatchObject({ kind: 'timeout' });
    } finally {
      vi.useRealTimers();
    }
  });

  it('turns away an answer that isn’t a deck', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(json({ deck: [] })));
    await expect(buildDeck(request(), { fetch })).rejects.toMatchObject({
      kind: 'invalid-response',
    });
  });

  it('gives the setup’s problems from a 422', async () => {
    const problems = ['parents[0]: unknown spark 9'];
    const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(json({ problems }, 422)));
    const error = await buildDeck(request(), { fetch }).catch((e: unknown) => e);
    expect(deckProblems(error)).toEqual(problems);
    expect(describeDeckError(error)).toMatchObject({ canRetry: false });
    expect(deckProblems(new ApiError('http', 'no', 503))).toEqual([]);
  });
});

describe('deck errors', () => {
  const http = (status: number, code: string | null = null) =>
    new ApiError('http', 'made-up', status, null, code);

  it('words each failure for the deck page', () => {
    expect(describeDeckError(http(422)).title).toBe('This setup can’t be used');
    expect(describeDeckError(http(429))).toMatchObject({
      title: 'Too many decks at once',
      canRetry: true,
    });
    expect(describeDeckError(http(503, 'deck_planner_not_ready')).title).toBe(
      'The Deck Planner isn’t ready yet',
    );
    expect(describeDeckError(http(504, 'deck_planner_timeout')).title).toBe(
      'Building the deck took too long',
    );
    for (const status of [400, 404, 502]) {
      expect(describeDeckError(http(status)).title).toBe('The Deck Planner isn’t available');
    }
    expect(describeDeckError(new ApiError('network', 'made-up')).title).toBe(
      "Couldn't reach the server",
    );
  });
});
