// TierListPage tests with a stubbed fetch and a made-up card pool and tier list.

import { fireEvent, render, screen, within } from '@testing-library/svelte';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { deckPlanner } from './deck-planner.svelte';
import { rawCardPool, rawTierList } from './deck-test-data';
import TierListPage from './TierListPage.svelte';

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

function stubServer({ enabled = true, published = true } = {}) {
  const fetch = vi.fn((path: string) => {
    if (path === '/api/v1/features') return Promise.resolve(json({ deck_planner: enabled }));
    if (path === '/api/v1/deck-planner/current') {
      return Promise.resolve(
        json(
          published
            ? { card_pool: rawCardPool.version, tier_list: rawTierList.version }
            : { card_pool: null, tier_list: null },
        ),
      );
    }
    if (path.startsWith('/api/v1/deck-planner/card-pool/'))
      return Promise.resolve(json(rawCardPool));
    if (path.startsWith('/api/v1/deck-planner/tier-list/'))
      return Promise.resolve(json(rawTierList));
    return Promise.resolve(json({ error: 'not found' }, 404));
  });
  vi.stubGlobal('fetch', fetch);
  return fetch;
}

afterEach(() => {
  vi.unstubAllGlobals();
  deckPlanner.enabled = false;
  history.replaceState(null, '', '/');
});

describe('TierListPage', () => {
  it('shows nothing of the Deck Planner while the server has it off', async () => {
    const fetch = stubServer({ enabled: false });
    render(TierListPage);
    expect(await screen.findByText('The Deck Planner isn’t available yet.')).toBeInTheDocument();
    expect(fetch).toHaveBeenCalledTimes(1);
  });

  it('says so while no tier list is published', async () => {
    stubServer({ published: false });
    render(TierListPage);
    expect(await screen.findByText(/The tier list isn’t ready yet/)).toBeInTheDocument();
  });

  it('draws the speed poster at MLB and keeps the view in the address', async () => {
    stubServer();
    history.replaceState(null, '', '/deck-planner/tiers');
    render(TierListPage);
    const ss = await screen.findByRole('region', { name: 'Tier SS' });
    const tile = within(ss).getByRole('button', {
      name: 'Example Star [Made Up Title], SSR: tier SS, score 101',
    });
    expect(tile.querySelector('img')?.getAttribute('src')).toBe(
      'https://art.example/tile/30001.webp',
    );
    expect(window.location.search).toBe('?type=speed&scenario=1&lb=4');
    expect(screen.getByText(/Speed · MLB · Pretend Finale · game data 1/)).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: 'LB0' }));
    expect(
      within(screen.getByRole('region', { name: 'Tier A' })).getByRole('button', {
        name: /Example Star/,
      }),
    ).toBeInTheDocument();
    expect(window.location.search).toBe('?type=speed&scenario=1&lb=0');

    await fireEvent.click(screen.getByRole('button', { name: /Wit/ }));
    expect(
      within(screen.getByRole('region', { name: 'Tier B' })).getByRole('button', {
        name: /Sample Runner/,
      }),
    ).toBeInTheDocument();
    expect(window.location.search).toBe('?type=wit&scenario=1&lb=0');
  });

  it('opens the view the address names', async () => {
    stubServer();
    history.replaceState(null, '', '/deck-planner/tiers?type=wit&scenario=1&lb=2');
    render(TierListPage);
    const b = await screen.findByRole('region', { name: 'Tier B' });
    expect(within(b).getByRole('button', { name: /Sample Runner/ })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'LB2' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('keeps one rarity on', async () => {
    stubServer();
    render(TierListPage);
    await screen.findByRole('region', { name: 'Tier SS' });
    const ssr = screen.getByRole('button', { name: 'SSR' });
    await fireEvent.click(screen.getByRole('button', { name: 'SR' }));
    await fireEvent.click(screen.getByRole('button', { name: 'R' }));
    await fireEvent.click(ssr);
    expect(ssr).toHaveAttribute('aria-pressed', 'true');
  });

  it('opens a card’s dialog with every limit break, and closes it', async () => {
    stubServer();
    render(TierListPage);
    const ss = await screen.findByRole('region', { name: 'Tier SS' });
    await fireEvent.click(within(ss).getByRole('button', { name: /Example Star/ }));

    const dialog = screen.getByRole('dialog', { name: 'Example Star [Made Up Title]' });
    expect(dialog.querySelector('img.art')?.getAttribute('src')).toBe(
      'https://art.example/card/30001.webp',
    );
    expect(within(dialog).getByText('Rank among 1 Speed cards')).toBeInTheDocument();
    expect(within(dialog).getByText('Skills it can hint').nextElementSibling).toHaveTextContent(
      '3',
    );
    expect(within(dialog).getByText('★ +35')).toBeInTheDocument();
    expect(within(dialog).getByText('Friendship Bonus')).toBeInTheDocument();
    expect(within(dialog).getByText('Fully limit broken.')).toBeInTheDocument();

    await fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).toBeNull();

    await fireEvent.click(screen.getByRole('button', { name: 'LB1' }));
    await fireEvent.click(
      within(screen.getByRole('region', { name: 'Tier S' })).getByRole('button', {
        name: /Example Star/,
      }),
    );
    expect(screen.getByText(/\+35 score, from Friendship Bonus \+3\./)).toBeInTheDocument();
  });

  it('has no accessibility problems axe can find', async () => {
    stubServer();
    const { container } = render(TierListPage);
    await fireEvent.click(
      within(await screen.findByRole('region', { name: 'Tier SS' })).getByRole('button', {
        name: /Example Star/,
      }),
    );
    const results = await axe.run(container);
    expect(results.violations).toEqual([]);
  });
});
