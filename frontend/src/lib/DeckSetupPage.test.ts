// DeckSetupPage tests with a stubbed fetch, a made-up card pool and a made-up CM list.

import { fireEvent, render, screen, within } from '@testing-library/svelte';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { account, refreshAccount } from './account.svelte';
import { COLLECTION_KEY } from './collection';
import { deckPlanner } from './deck-planner.svelte';
import { CMS_PATH, DECK_SETUP_KEY, loadSetup } from './deck-setup';
import DeckSetupPage from './DeckSetupPage.svelte';
import { rawCardPool } from './deck-test-data';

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

function stubServer({ enabled = true, published = true } = {}) {
  const fetch = vi.fn((path: string) => {
    if (path === '/api/v1/features') return Promise.resolve(json({ deck_planner: enabled }));
    if (path === '/api/v1/auth/session') {
      return Promise.resolve(json({ error: 'not signed in' }, 401));
    }
    if (path === '/api/v1/deck-planner/current') {
      return Promise.resolve(
        json({ card_pool: published ? rawCardPool.version : null, tier_list: null }),
      );
    }
    if (path.startsWith('/api/v1/deck-planner/card-pool/'))
      return Promise.resolve(json(rawCardPool));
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
});
