// DeckSetupPage tests with a stubbed fetch, a made-up card pool and a made-up CM list.

import { fireEvent, render, screen, within } from '@testing-library/svelte';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { account, refreshAccount } from './account.svelte';
import { COLLECTION_KEY } from './collection';
import { deckPlanner } from './deck-planner.svelte';
import { CMS_PATH, DECK_PATH, DECK_SETUP_KEY, loadSetup } from './deck-setup';
import DeckSetupPage from './DeckSetupPage.svelte';
import { rawCardPool } from './deck-test-data';
import { saveVeterans, type Veteran } from './veterans';

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

const CMS = {
  cms: [
    {
      cm_id: 'cm2',
      course: 'Made-up Turf 2400m',
      conditions: 'Firm, sunny',
      window: '2026-02-01',
      styles: ['pace', 'late', 'debuffer'],
    },
    {
      cm_id: 'cm1',
      course: 'Pretend Dirt 1600m',
      conditions: 'Soft, rain',
      window: '2026-01-01',
      styles: ['front', 'pace', 'runaway'],
    },
  ],
};

// A second uma, so a parent can differ from the trainee (Example Star, chara 1001).
const pool = {
  ...rawCardPool,
  outfits: [
    ...rawCardPool.outfits,
    {
      ...rawCardPool.outfits[0],
      id: 100201,
      chara_id: 1002,
      character: 'Sample Runner',
      name: '[Test Silks] Sample Runner',
      title: 'Test Silks',
    },
  ],
};

const veteran = (id: number, outfitId: number, extra: Partial<Veteran> = {}): Veteran => ({
  id,
  outfitId,
  sparks: [103],
  stars: 3,
  awakening: 1,
  stats: { speed: 900, stamina: 700, power: 800, guts: 400, wit: 600 },
  aptitudes: {} as Veteran['aptitudes'],
  runningStyle: 'pace',
  rank: 12,
  rankScore: 10000 + id,
  scenarioId: 1,
  fans: 1,
  wins: 1,
  trainedAt: '2026-01-01 00:00:00',
  locked: false,
  skills: [],
  deck: [],
  parents: [],
  ...extra,
});

const stats = (n: number) => ({
  speed: n,
  stamina: n - 300,
  power: n - 200,
  guts: n - 500,
  wit: n - 400,
});

// A made-up deck answer: two cards, a CM with two skills.
const DECK = {
  version: 1,
  revision: 'test',
  deck: [
    {
      id: 30001,
      limit_break: 4,
      level: 50,
      borrowed: false,
      value_added: 10,
      adds: { speed: 120, stamina: 0, power: 40, guts: 0, wit: 0 },
      rainbow_share: 0.5,
      reasons: [
        { code: 'adds_stat', stat: 'speed', amount: 120 },
        { code: 'rainbows', share: 0.5 },
      ],
    },
    {
      id: 20001,
      limit_break: 2,
      level: 40,
      borrowed: true,
      value_added: 5,
      adds: { speed: 0, stamina: 0, power: 0, guts: 0, wit: 90 },
      rainbow_share: 0,
      reasons: [{ code: 'saves_rests', turns: 2 }, { code: 'borrowed' }],
    },
  ],
  plan: {
    trainings: { speed: 20, stamina: 5, power: 8, guts: 0, wit: 12 },
    summer: { speed: 4, stamina: 0, power: 2, guts: 0, wit: 2 },
    rainbow_turns: { speed: 9, stamina: 0, power: 2, guts: 0, wit: 3 },
    rests: 6.4,
    skill_points: 1200,
  },
  target: stats(1100),
  final_stats: [
    { name: 'bad', stats: stats(800) },
    { name: 'typical', stats: stats(900) },
    { name: 'good', stats: stats(1000) },
  ],
  hint_skills: [200011],
  event_skills: [],
  cm: {
    cm_id: 'cm2',
    course: 'Made-up Turf 2400m',
    uma_builds: 0,
    style_builds: 50,
    skills: [
      { id: 200011, weight: 0.8, chance: 0.7 },
      { id: 200021, weight: 0.4, chance: 0 },
    ],
    skill_value: 3,
  },
  value: 100,
  assumptions: [],
  not_modelled: [],
};

function stubServer({ enabled = true, published = true, deck = json(DECK) as Response } = {}) {
  const fetch = vi.fn((path: string) => {
    if (path === DECK_PATH) return Promise.resolve(deck);
    if (path === '/api/v1/features') return Promise.resolve(json({ deck_planner: enabled }));
    if (path === '/api/v1/auth/session') {
      return Promise.resolve(json({ error: 'not signed in' }, 401));
    }
    if (path === '/api/v1/deck-planner/current') {
      return Promise.resolve(
        json({ card_pool: published ? rawCardPool.version : null, tier_list: null }),
      );
    }
    if (path.startsWith('/api/v1/deck-planner/card-pool/')) return Promise.resolve(json(pool));
    if (path === CMS_PATH) return Promise.resolve(json(CMS));
    return Promise.resolve(json({ error: 'not found' }, 404));
  });
  vi.stubGlobal('fetch', fetch);
  return fetch;
}

afterEach(async () => {
  vi.unstubAllGlobals();
  deckPlanner.enabled = false;
  sessionStorage.clear();
  await refreshAccount();
  account.known = false;
});

const status = () => screen.findByRole('region', { name: 'Before building' });

async function pickTrainee(name: RegExp) {
  await fireEvent.click(await screen.findByRole('button', { name: 'Pick a trainee' }));
  const dialog = screen.getByRole('dialog', { name: 'Pick a trainee' });
  await fireEvent.click(within(dialog).getByRole('button', { name }));
}

async function chooseScenario(name: string) {
  await fireEvent.click(screen.getByRole('combobox', { name: 'Scenario' }));
  await fireEvent.click(await screen.findByRole('option', { name }));
}

describe('DeckSetupPage', () => {
  it('shows nothing of the Deck Planner while the server has it off', async () => {
    const fetch = stubServer({ enabled: false });
    render(DeckSetupPage);
    expect(await screen.findByText('The Deck Planner isn’t available yet.')).toBeInTheDocument();
    expect(fetch).toHaveBeenCalledTimes(1);
  });

  it('says so while no card pool is published', async () => {
    stubServer({ published: false });
    render(DeckSetupPage);
    expect(await screen.findByText(/The card list isn’t ready yet/)).toBeInTheDocument();
  });

  it('lists what the setup still needs, with the newest CM picked', async () => {
    stubServer();
    render(DeckSetupPage);
    const box = await status();
    expect(within(box).getByText('Pick a trainee.')).toBeInTheDocument();
    expect(within(box).getByText('Choose a scenario.')).toBeInTheDocument();
    expect(
      await screen.findByRole('button', { name: /Made-up Turf 2400m · Pace Chaser/ }),
    ).toBeInTheDocument();
    expect(within(box).queryByText('Choose a Champions Meeting.')).toBeNull();
  });

  it('picks a trainee at her owned stars, then is ready once a scenario is chosen', async () => {
    sessionStorage.setItem(
      COLLECTION_KEY,
      JSON.stringify({ cards: [], outfits: [{ id: 100101, stars: 4 }] }),
    );
    stubServer();
    render(DeckSetupPage);
    await screen.findByRole('button', { name: /Made-up Turf 2400m/ });
    await pickTrainee(/Example Star \[Plain Outfit\]: 4★/);

    expect(screen.queryByRole('dialog')).toBeNull();
    expect(
      screen.getByRole('button', { name: 'Example Star [Plain Outfit]: change trainee' }),
    ).toBeInTheDocument();
    expect(screen.getByRole('group', { name: 'Her stars' })).toHaveTextContent('4★');

    await chooseScenario('Pretend Series');
    expect(within(await status()).getByText('Ready to build.')).toBeInTheDocument();
    expect(loadSetup(sessionStorage)).toMatchObject({
      outfitId: 100101,
      stars: 4,
      scenarioId: 4,
      goal: { kind: 'cm', cmId: 'cm2', runningStyle: 'pace', role: null },
    });
  });

  async function readySetup(server: Parameters<typeof stubServer>[0] = {}) {
    sessionStorage.setItem(
      COLLECTION_KEY,
      JSON.stringify({ cards: [], outfits: [{ id: 100101, stars: 4 }] }),
    );
    const fetch = stubServer(server);
    render(DeckSetupPage);
    await screen.findByRole('button', { name: /Made-up Turf 2400m/ });
    await pickTrainee(/Example Star \[Plain Outfit\]: 4★/);
    await chooseScenario('Pretend Series');
    return fetch;
  }

  it('builds the deck and shows its cards, stats, plan, reasons and CM skills', async () => {
    const fetch = await readySetup();
    await fireEvent.click(within(await status()).getByRole('button', { name: 'Build deck' }));

    const cards = await screen.findByRole('region', { name: 'Your deck' });
    expect(
      within(cards).getByRole('listitem', { name: '1. Example Star [Made Up Title], MLB' }),
    ).toBeInTheDocument();
    expect(within(cards).getByText('Borrowed')).toBeInTheDocument();
    expect(fetch).toHaveBeenCalledWith(DECK_PATH, expect.objectContaining({ method: 'POST' }));

    const finals = screen.getByRole('region', { name: 'Final stats' });
    expect(
      within(finals).getByRole('listitem', { name: 'Speed: 900 typical, 800 to 1000; aim 1100' }),
    ).toBeInTheDocument();

    const why = screen.getByRole('region', { name: 'Why these cards' });
    expect(
      within(why).getByText('+120 Speed · Friendship training on 50% of its turns'),
    ).toBeInTheDocument();
    expect(within(why).getByText('Saves 2 rest turns')).toBeInTheDocument();

    const skills = screen.getByRole('region', { name: 'Skills to aim for' });
    expect(within(skills).getByText('Pretend Straightaways')).toBeInTheDocument();
    expect(within(skills).getByText('70% hint chance')).toBeInTheDocument();
    expect(within(skills).getByText('No card hints it')).toBeInTheDocument();

    // A fresh deck hides the status panel; changing the setup brings it back to build again.
    expect(screen.queryByRole('region', { name: 'Before building' })).toBeNull();
    const stars = screen.getByRole('group', { name: 'Her stars' });
    await fireEvent.click(within(stars).getByRole('button', { name: 'One more' }));
    const box = await status();
    expect(
      within(box).getByText('The setup changed since this deck was built.'),
    ).toBeInTheDocument();
    expect(within(box).getByRole('button', { name: 'Build again' })).toBeInTheDocument();
  });

  it('says why a deck couldn’t be built, with the server’s problems', async () => {
    await readySetup({ deck: json({ problems: ['Made-up problem.'] }, 422) });
    await fireEvent.click(within(await status()).getByRole('button', { name: 'Build deck' }));
    const alert = await screen.findByRole('alert');
    expect(within(alert).getByText('This setup can’t be used')).toBeInTheDocument();
    expect(within(alert).getByText('Made-up problem.')).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Your deck' })).toBeNull();
  });

  it('has no accessibility problems axe can find in a built deck', async () => {
    await readySetup();
    await fireEvent.click(within(await status()).getByRole('button', { name: 'Build deck' }));
    const result = (await screen.findByRole('region', { name: 'Your deck' })).parentElement!;
    const results = await axe.run(result);
    expect(results.violations).toEqual([]);
  });

  it('starts a trainee not owned at her starting stars and steps them up to 5', async () => {
    stubServer();
    render(DeckSetupPage);
    await pickTrainee(/Example Star \[Plain Outfit\]: Not owned/);
    const stars = screen.getByRole('group', { name: 'Her stars' });
    expect(stars).toHaveTextContent('3★');
    expect(within(stars).getByRole('button', { name: 'One fewer' })).toBeDisabled();
    await fireEvent.click(within(stars).getByRole('button', { name: 'One more' }));
    await fireEvent.click(within(stars).getByRole('button', { name: 'One more' }));
    expect(stars).toHaveTextContent('5★');
    expect(within(stars).getByRole('button', { name: 'One more' })).toBeDisabled();
  });

  it('switches goals in the popover and restores the last inputs of each', async () => {
    stubServer();
    render(DeckSetupPage);
    await fireEvent.click(await screen.findByRole('button', { name: /Made-up Turf 2400m/ }));
    await fireEvent.click(screen.getByRole('button', { name: 'Late Surger' }));
    expect(screen.getByRole('button', { name: 'Front Runner' })).toBeDisabled();

    await fireEvent.click(screen.getByRole('button', { name: 'Team Trials' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Long' }));
    expect(screen.getByRole('button', { name: /^Team Trials · Long · Late Surger/ })).toBeVisible();
    expect(within(await status()).getByText('Team Trials decks can’t be built yet.')).toBeVisible();

    await fireEvent.click(screen.getByRole('button', { name: 'Champions Meeting' }));
    expect(screen.getByRole('button', { name: /^Made-up Turf 2400m · Late Surger/ })).toBeVisible();
    await fireEvent.click(screen.getByRole('button', { name: 'Team Trials' }));
    expect(screen.getByRole('button', { name: 'Long' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('allows a runaway only for a front runner at a CM with runaway builds', async () => {
    stubServer();
    render(DeckSetupPage);
    await fireEvent.click(await screen.findByRole('button', { name: /Made-up Turf 2400m/ }));
    expect(screen.getByRole('button', { name: 'Runaway' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Debuffer' })).toBeEnabled();

    await fireEvent.click(screen.getByRole('combobox', { name: 'Choose a Champions Meeting' }));
    await fireEvent.click(await screen.findByRole('option', { name: 'Pretend Dirt 1600m' }));
    expect(screen.getByRole('button', { name: 'Debuffer' })).toBeDisabled();
    await fireEvent.click(screen.getByRole('button', { name: 'Front Runner' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Runaway' }));
    expect(
      screen.getByRole('button', { name: /^Pretend Dirt 1600m · Front Runner · Runaway/ }),
    ).toBeVisible();

    await fireEvent.click(screen.getByRole('button', { name: 'Pace Chaser' }));
    expect(screen.getByRole('button', { name: 'Ace' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('flags own stats out of range', async () => {
    stubServer();
    render(DeckSetupPage);
    await fireEvent.click(await screen.findByRole('button', { name: /Made-up Turf 2400m/ }));
    await fireEvent.click(screen.getByRole('button', { name: 'My own stats' }));
    await fireEvent.input(screen.getByRole('spinbutton', { name: 'Speed' }), {
      target: { value: '2500' },
    });
    expect(
      within(await status()).getByText('Speed must be a whole number from 0 to 2000.'),
    ).toBeVisible();
  });

  it('keeps the setup for the browser session', async () => {
    sessionStorage.setItem(
      DECK_SETUP_KEY,
      JSON.stringify({
        outfitId: 100101,
        stars: 5,
        scenarioId: 1,
        goal: { kind: 'team-trials', race: 'dirt', runningStyle: 'end' },
        parents: [],
      }),
    );
    stubServer();
    render(DeckSetupPage);
    expect(
      await screen.findByRole('button', { name: /^Team Trials · Dirt · End Closer/ }),
    ).toBeVisible();
    expect(screen.getByRole('group', { name: 'Her stars' })).toHaveTextContent('5★');
    expect(screen.getByRole('combobox', { name: 'Scenario' })).toHaveTextContent('Example Finale');
  });

  it('has no accessibility problems axe can find', async () => {
    stubServer();
    const { container } = render(DeckSetupPage);
    await fireEvent.click(await screen.findByRole('button', { name: /Made-up Turf 2400m/ }));
    const results = await axe.run(container);
    expect(results.violations).toEqual([]);
  });

  it('says where to load veterans when there are none, and fills parent 1 first', async () => {
    stubServer();
    render(DeckSetupPage);
    expect(await screen.findByRole('button', { name: 'Add parent 2' })).toBeDisabled();
    await fireEvent.click(screen.getByRole('button', { name: 'Add parent 1' }));
    const dialog = screen.getByRole('dialog', { name: 'Parent 1' });
    expect(within(dialog).getByText(/No veterans yet/)).toBeVisible();
    expect(within(dialog).getByRole('link', { name: 'Go to My Collection' })).toHaveAttribute(
      'href',
      '/deck-planner/collection',
    );
  });

  it('picks parents from veterans, blocking the trainee’s own uma', async () => {
    saveVeterans(sessionStorage, [
      veteran(1, 100201, { parents: [{ outfitId: 100101, sparks: [201], grandparents: [] }] }),
      veteran(2, 100101),
    ]);
    stubServer();
    render(DeckSetupPage);
    await pickTrainee(/Example Star \[Plain Outfit\]: Not owned/);

    await fireEvent.click(screen.getByRole('button', { name: 'Add parent 1' }));
    const dialog = screen.getByRole('dialog', { name: 'Parent 1' });
    const own = within(dialog).getByRole('button', {
      name: /Example Star.*Same uma as the trainee/,
    });
    expect(own).toBeDisabled();
    await fireEvent.click(within(dialog).getByRole('button', { name: /Sample Runner/ }));

    expect(screen.queryByRole('dialog')).toBeNull();
    expect(
      screen.getByRole('button', { name: 'Parent 1: Sample Runner [Test Silks]. Change' }),
    ).toBeVisible();
    expect(screen.getByRole('img', { name: 'Example Star [Plain Outfit]' })).toBeInTheDocument();
    expect(loadSetup(sessionStorage).parents).toEqual([
      {
        parent: { outfitId: 100201, sparks: [103] },
        grandparents: [{ outfitId: 100101, sparks: [201] }],
        veteranId: 1,
      },
    ]);

    await fireEvent.click(screen.getByRole('button', { name: 'Add parent 2' }));
    const second = screen.getByRole('dialog', { name: 'Parent 2' });
    expect(
      within(second).getByRole('button', { name: /Sample Runner.*Same uma as the other parent/ }),
    ).toBeDisabled();
    await fireEvent.click(within(second).getByRole('button', { name: 'Close' }));

    await fireEvent.click(screen.getByRole('button', { name: 'Remove parent 1' }));
    expect(screen.getByRole('button', { name: 'Add parent 1' })).toBeVisible();
    expect(loadSetup(sessionStorage).parents).toEqual([]);
  });

  it('flags a parent that clashes with a newly picked trainee', async () => {
    saveVeterans(sessionStorage, [veteran(1, 100201)]);
    sessionStorage.setItem(
      DECK_SETUP_KEY,
      JSON.stringify({
        outfitId: 100101,
        stars: 3,
        scenarioId: 1,
        goal: { kind: 'cm', cmId: null, runningStyle: 'pace', role: null },
        parents: [{ parent: { outfitId: 100201, sparks: [103] }, grandparents: [], veteranId: 1 }],
      }),
    );
    stubServer();
    render(DeckSetupPage);
    await fireEvent.click(
      await screen.findByRole('button', { name: /Example Star \[Plain Outfit\]: change trainee/ }),
    );
    await fireEvent.click(
      within(screen.getByRole('dialog')).getByRole('button', { name: /Sample Runner/ }),
    );
    expect(
      within(await status()).getByText('Parent 1 is the same uma as the trainee.'),
    ).toBeVisible();
  });

  it('enters a friend’s parent by hand, and opens her there again to edit', async () => {
    stubServer();
    render(DeckSetupPage);
    await pickTrainee(/Example Star \[Plain Outfit\]: Not owned/);
    await fireEvent.click(screen.getByRole('button', { name: 'Add parent 1' }));
    let dialog = screen.getByRole('dialog', { name: 'Parent 1' });
    await fireEvent.click(within(dialog).getByRole('button', { name: 'A friend’s, by hand' }));
    expect(
      within(dialog).getByRole('button', { name: /Example Star.*Same uma as the trainee/ }),
    ).toBeDisabled();
    const use = within(dialog).getByRole('button', { name: 'Use as parent 1' });
    expect(use).toBeDisabled();
    await fireEvent.click(
      within(dialog).getByRole('button', { name: 'Sample Runner [Test Silks]' }),
    );

    await fireEvent.click(within(dialog).getByRole('combobox', { name: 'Blue spark (one stat)' }));
    await fireEvent.click(await within(dialog).findByRole('option', { name: 'Speed' }));
    expect(
      within(within(dialog).getByRole('group', { name: 'Blue spark stars' })).getByRole('button', {
        name: '3★',
      }),
    ).toHaveAttribute('aria-pressed', 'true');
    await fireEvent.input(
      within(dialog).getByRole('searchbox', { name: 'Add a white spark by name' }),
      { target: { value: 'pretend' } },
    );
    await fireEvent.click(
      within(dialog).getByRole('button', { name: 'Add Pretend Straightaways ★★' }),
    );
    await fireEvent.click(within(dialog).getByRole('button', { name: '+ Grandparent 1' }));
    await fireEvent.click(
      within(dialog).getAllByRole('button', { name: 'Example Star [Plain Outfit]' }).at(-1)!,
    );
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Use as parent 1' }));

    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.getByText('Friend')).toBeVisible();
    expect(loadSetup(sessionStorage).parents).toEqual([
      {
        parent: { outfitId: 100201, sparks: [103, 2000112] },
        grandparents: [{ outfitId: 100101, sparks: [] }],
        veteranId: null,
      },
    ]);

    await fireEvent.click(
      screen.getByRole('button', { name: 'Parent 1: Sample Runner [Test Silks]. Change' }),
    );
    dialog = screen.getByRole('dialog', { name: 'Parent 1' });
    expect(within(dialog).getByRole('button', { name: 'A friend’s, by hand' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    const parent = within(dialog).getByRole('region', { name: 'Parent 1' });
    expect(
      within(parent).getByRole('combobox', { name: 'Blue spark (one stat)' }),
    ).toHaveTextContent('Speed');
    expect(within(dialog).getByText('Pretend Straightaways')).toBeVisible();
  });

  it('has no accessibility problems axe can find in the hand entry', async () => {
    stubServer();
    render(DeckSetupPage);
    await fireEvent.click(await screen.findByRole('button', { name: 'Add parent 1' }));
    const dialog = screen.getByRole('dialog', { name: 'Parent 1' });
    await fireEvent.click(within(dialog).getByRole('button', { name: 'A friend’s, by hand' }));
    await fireEvent.click(
      within(dialog).getByRole('button', { name: 'Sample Runner [Test Silks]' }),
    );
    await fireEvent.click(within(dialog).getByRole('button', { name: '+ Grandparent 1' }));
    const results = await axe.run(dialog);
    expect(results.violations).toEqual([]);
  });
});
