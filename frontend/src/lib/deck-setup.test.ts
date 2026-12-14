// Tests for the deck setup, its request and the deck and CM calls, with a stubbed fetch. All
// values are made up.

import { describe, expect, it, vi } from 'vitest';

import { ApiError } from './api';
import type { CardPool, PoolOutfit } from './card-pool';
import { emptyCollection } from './collection';
import { cardPool } from './deck-test-data';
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
  fitGoal,
  freeParentSlot,
  lineageOf,
  loadSetup,
  newGoal,
  pickProblems,
  saveSetup,
  setupProblems,
  withoutParent,
  withParent,
  type CmChoice,
  type DeckSetup,
  type Lineage,
} from './deck-setup';
import type { Veteran } from './veterans';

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

const outfit = (id: number, charaId: number, defaultStars = 1): PoolOutfit => ({
  ...cardPool.outfits[0]!,
  id,
  charaId,
  defaultStars,
});

// Outfits 100101 and 100102 are the same uma.
const pool: CardPool = {
  ...cardPool,
  outfits: [
    outfit(100101, 1001, 3),
    outfit(100102, 1001),
    outfit(100201, 1002),
    outfit(100301, 1003),
    outfit(100401, 1004),
    outfit(100501, 1005),
  ],
  sparks: {
    ...cardPool.sparks,
    102: { name: 'Speed', type: 'stat', stars: 2, key: 'speed', group: 1 },
    10020101: { name: 'Made-Up Unique', type: 'unique_skill', stars: 1, key: null, group: 100201 },
    4000102: { name: 'Pretend Event', type: 'event', stars: 1, key: null, group: 40002 },
    4000103: { name: 'Sample Event', type: 'event', stars: 1, key: null, group: 40003 },
  },
};

const ready = (): DeckSetup => ({
  outfitId: 100101,
  stars: 3,
  scenarioId: 1,
  goal: { kind: 'cm', cmId: 'cm99', runningStyle: 'pace', role: null },
  parents: [
    {
      parent: { outfitId: 100201, sparks: [103, 1102, 10020101, 4000102, 4000103] },
      grandparents: [
        { outfitId: 100301, sparks: [201] },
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
    expect(deckRequest(ready(), collection, pool)).toEqual({
      request: {
        outfit_id: 100101,
        stars: 3,
        scenario_id: 1,
        target: { mode: 'cm', cm_id: 'cm99', running_style: 'pace' },
        parents: [
          {
            parent: { outfit_id: 100201, sparks: [103, 1102, 10020101, 4000102, 4000103] },
            grandparents: [
              { outfit_id: 100301, sparks: [201] },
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
    expect(deckRequest(runaway, collection, pool)).toMatchObject({
      request: { target: { mode: 'cm', running_style: 'front', role: 'runaway' } },
    });
    const own = ready();
    const stats = { speed: 1100, stamina: 700, power: 900, guts: 300, wit: 2000 };
    own.goal = { kind: 'own', stats, runningStyle: 'late', distance: 'mile', surface: 'dirt' };
    expect(deckRequest(own, emptyCollection(), pool)).toMatchObject({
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

  it('leaves out collection entries the card pool doesn’t accept', () => {
    const mixed = {
      cards: [...collection.cards, { id: 99999, limit_break: 0, level: 1 }],
      outfits: [{ id: 100101, stars: 1 }],
    };
    expect(deckRequest(ready(), mixed, pool)).toMatchObject({ request: { collection } });
  });

  it('lists what the setup still needs, and sends nothing', () => {
    expect(deckRequest(emptySetup(), collection, pool)).toEqual({
      missing: ['trainee', 'scenario', 'cm'],
      problems: [],
    });
    const trials = ready();
    trials.goal = { kind: 'team-trials', race: 'mile', runningStyle: 'pace' };
    expect(deckRequest(trials, collection, pool)).toEqual({
      missing: ['team-trials'],
      problems: [],
    });
  });

  it('sends nothing the server would turn away', () => {
    const parentIsTrainee = ready();
    parentIsTrainee.parents[0]!.parent = { outfitId: 100102, sparks: [] };
    expect(deckRequest(parentIsTrainee, collection, pool)).toEqual({
      missing: [],
      problems: [{ kind: 'parent-is-trainee', parent: 0 }],
    });
  });
});

describe('setup problems', () => {
  it('finds none in a good setup, or an empty one', () => {
    expect(setupProblems(ready(), pool)).toEqual([]);
    expect(setupProblems(emptySetup(), pool)).toEqual([]);
  });

  it('checks the trainee, stars, scenario and goal', () => {
    const setup = ready();
    setup.stars = 2;
    setup.scenarioId = 9;
    setup.goal = { kind: 'cm', cmId: 'cm99', runningStyle: 'pace', role: 'runaway' };
    expect(setupProblems(setup, pool)).toEqual([
      { kind: 'bad-stars', min: 3 },
      { kind: 'unknown-scenario' },
      { kind: 'runaway-style' },
    ]);
    setup.outfitId = 999999;
    setup.goal = {
      kind: 'own',
      stats: { speed: 2001, stamina: -1, power: 0, guts: 1.5, wit: 2000 },
      runningStyle: 'late',
      distance: 'mile',
      surface: 'turf',
    };
    expect(setupProblems(setup, pool)).toEqual([
      { kind: 'unknown-trainee' },
      { kind: 'unknown-scenario' },
      { kind: 'stat-out-of-range', stat: 'speed' },
      { kind: 'stat-out-of-range', stat: 'stamina' },
      { kind: 'stat-out-of-range', stat: 'guts' },
    ]);
  });

  it('keeps the trainee and the two parents different umas', () => {
    const setup = ready();
    setup.parents = [
      { parent: { outfitId: 100102, sparks: [] }, grandparents: [], veteranId: null },
      { parent: { outfitId: 100201, sparks: [] }, grandparents: [], veteranId: null },
      { parent: { outfitId: 100201, sparks: [] }, grandparents: [], veteranId: null },
    ];
    // Only two parents are sent, so only two count.
    expect(setupProblems(setup, pool)).toEqual([{ kind: 'parent-is-trainee', parent: 0 }]);
    setup.parents[0]!.parent.outfitId = 100201;
    expect(setupProblems(setup, pool)).toEqual([{ kind: 'same-parents', parent: 1 }]);
    // A grandparent may be anyone, the trainee's uma included.
    setup.parents = [ready().parents[0]!];
    setup.parents[0]!.grandparents[0]!.outfitId = 100102;
    expect(setupProblems(setup, pool)).toEqual([]);
  });

  it('checks each uma’s sparks by their groups', () => {
    const setup = ready();
    const at = { parent: 0, grandparent: 1 };
    setup.parents[0]!.grandparents[1] = {
      outfitId: 100401,
      sparks: [102, 103, 201, 9, 10010101],
    };
    setup.parents[0]!.grandparents.push({ outfitId: 777777, sparks: [9] });
    expect(setupProblems(setup, pool)).toEqual([
      { kind: 'repeated-spark', at, id: 103 },
      { kind: 'unknown-spark', at, id: 9 },
      { kind: 'not-own-unique', at, id: 10010101 },
      { kind: 'too-many-sparks', at, type: 'stat' },
    ]);
    setup.parents[0]!.grandparents[0]!.outfitId = 777777;
    expect(setupProblems(setup, pool)).toContainEqual({
      kind: 'unknown-uma',
      at: { parent: 0, grandparent: 0 },
    });
  });

  it('leaves the group rules to the server with an older pool', () => {
    const older: CardPool = {
      ...pool,
      sparks: Object.fromEntries(
        Object.entries(pool.sparks).map(([id, spark]) => [id, { ...spark, group: null }]),
      ),
    };
    const setup = ready();
    setup.parents[0]!.parent.sparks = [102, 10010101];
    expect(setupProblems(setup, older)).toEqual([]);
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
    const built = deckRequest(ready(), emptyCollection(), pool);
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

describe('goals', () => {
  it('starts each goal kind fresh, keeping the running style', () => {
    expect(newGoal('cm', 'late')).toEqual({
      kind: 'cm',
      cmId: null,
      runningStyle: 'late',
      role: null,
    });
    expect(newGoal('team-trials', 'end')).toEqual({
      kind: 'team-trials',
      race: 'medium',
      runningStyle: 'end',
    });
    expect(newGoal('own', 'front')).toMatchObject({
      kind: 'own',
      runningStyle: 'front',
      distance: 'medium',
      surface: 'turf',
    });
  });

  const cms: CmChoice[] = [
    {
      cmId: 'cm2',
      course: 'Newer course',
      conditions: 'Firm',
      window: '2026-02-01',
      styles: ['pace', 'late', 'debuffer'],
    },
    {
      cmId: 'cm1',
      course: 'Older course',
      conditions: 'Soft',
      window: '2026-01-01',
      styles: ['front', 'pace', 'runaway'],
    },
  ];

  it('picks the newest CM when none is picked or the picked one is gone', () => {
    expect(fitGoal(newGoal('cm', 'pace'), cms)).toMatchObject({ cmId: 'cm2' });
    expect(fitGoal({ ...newGoal('cm', 'pace'), cmId: 'gone' } as never, cms)).toMatchObject({
      cmId: 'cm2',
    });
  });

  it('drops a running style or role the CM has no builds for', () => {
    expect(
      fitGoal({ kind: 'cm', cmId: 'cm2', runningStyle: 'front', role: 'runaway' }, cms),
    ).toEqual({ kind: 'cm', cmId: 'cm2', runningStyle: 'pace', role: null });
    expect(
      fitGoal({ kind: 'cm', cmId: 'cm1', runningStyle: 'front', role: 'runaway' }, cms),
    ).toEqual({ kind: 'cm', cmId: 'cm1', runningStyle: 'front', role: 'runaway' });
    expect(
      fitGoal({ kind: 'cm', cmId: 'cm2', runningStyle: 'late', role: 'debuffer' }, cms),
    ).toEqual({ kind: 'cm', cmId: 'cm2', runningStyle: 'late', role: 'debuffer' });
  });

  it('leaves other goals and an empty CM list alone', () => {
    const own = newGoal('own', 'pace');
    expect(fitGoal(own, cms)).toBe(own);
    const cm = newGoal('cm', 'pace');
    expect(fitGoal(cm, [])).toBe(cm);
  });
});

describe('parents', () => {
  const lineage = (outfitId: number, veteranId: number | null = null): Lineage => ({
    parent: { outfitId, sparks: [] },
    grandparents: [],
    veteranId,
  });

  it('makes a lineage from a veteran, with her first two parents as grandparents', () => {
    const veteran = {
      id: 9,
      outfitId: 100201,
      sparks: [103],
      parents: [
        { outfitId: 100301, sparks: [201], grandparents: [] },
        { outfitId: 100401, sparks: [], grandparents: [] },
      ],
    } as unknown as Veteran;
    expect(lineageOf(veteran)).toEqual({
      parent: { outfitId: 100201, sparks: [103] },
      grandparents: [
        { outfitId: 100301, sparks: [201] },
        { outfitId: 100401, sparks: [] },
      ],
      veteranId: 9,
    });
  });

  it('fills slots without gaps and removes a parent', () => {
    const none = emptySetup();
    expect(withParent(none, 1, lineage(100201)).parents).toEqual([lineage(100201)]);
    const one = withParent(none, 0, lineage(100201));
    const two = withParent(one, 1, lineage(100301));
    expect(two.parents.map((l) => l.parent.outfitId)).toEqual([100201, 100301]);
    expect(withParent(two, 0, lineage(100401)).parents.map((l) => l.parent.outfitId)).toEqual([
      100401, 100301,
    ]);
    expect(withoutParent(two, 0).parents.map((l) => l.parent.outfitId)).toEqual([100301]);
    expect(none.parents).toEqual([]);
  });

  it('uses the first free slot, or else the second', () => {
    const none = emptySetup();
    expect(freeParentSlot(none)).toBe(0);
    const one = withParent(none, 0, lineage(100201));
    expect(freeParentSlot(one)).toBe(1);
    expect(freeParentSlot(withParent(one, 1, lineage(100301)))).toBe(1);
  });

  it('finds what a pick would get wrong in its slot', () => {
    const setup = { ...emptySetup(), outfitId: 100101, stars: 3 };
    expect(pickProblems(setup, 0, lineage(100102), pool)).toEqual([
      { kind: 'parent-is-trainee', parent: 0 },
    ]);
    const one = withParent(setup, 0, lineage(100201));
    expect(pickProblems(one, 1, lineage(100201), pool)).toEqual([
      { kind: 'same-parents', parent: 1 },
    ]);
    expect(pickProblems(one, 0, lineage(100201), pool)).toEqual([]);
    expect(pickProblems(one, 1, lineage(100301), pool)).toEqual([]);
    const sparks: Lineage = {
      ...lineage(100301),
      parent: { outfitId: 100301, sparks: [103, 102] },
    };
    expect(pickProblems(one, 1, sparks, pool)).toEqual([
      { kind: 'repeated-spark', at: { parent: 1 }, id: 102 },
      { kind: 'too-many-sparks', at: { parent: 1 }, type: 'stat' },
    ]);
  });
});
