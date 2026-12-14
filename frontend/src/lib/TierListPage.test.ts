// TierListPage tests with a stubbed fetch and a made-up card pool and tier list.

import { fireEvent, render, screen, within } from '@testing-library/svelte';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { account, refreshAccount } from './account.svelte';
import { COLLECTION_KEY, type Collection } from './collection';
import { deckPlanner } from './deck-planner.svelte';
import { rawCardPool, rawTierList } from './deck-test-data';
import { SAVED_COLLECTION_PATH } from './saved-collection';
import TierListPage from './TierListPage.svelte';

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

function stubServer({
  enabled = true,
  published = true,
  saved = undefined as Collection | null | undefined,
} = {}) {
  const fetch = vi.fn((path: string, init: RequestInit = {}) => {
    if (path === '/api/v1/features') return Promise.resolve(json({ deck_planner: enabled }));
    if (path === '/api/v1/auth/session') {
      return Promise.resolve(
        saved !== undefined
          ? json({ discord_id: '100000000000000001' })
          : json({ error: 'not signed in' }, 401),
      );
    }
    if (path === SAVED_COLLECTION_PATH && saved !== undefined && !init.method) {
      return Promise.resolve(json({ collection: saved, updated_ms: saved ? 1 : null }));
    }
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

afterEach(async () => {
  vi.unstubAllGlobals();
  deckPlanner.enabled = false;
  history.replaceState(null, '', '/');
  sessionStorage.clear();
  document.cookie = 'uma_signed_in=; Path=/; Max-Age=0';
  await refreshAccount();
  account.known = false;
});

/** Owns the speed SSR at LB1 (tier S there, SS at MLB) and nothing else. */
const owned: Collection = {
  cards: [{ id: 30001, limit_break: 1, level: 35 }],
  outfits: [],
};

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
      name: 'Example Star [Made Up Title], SSR: tier SS, score 101. New: from the latest banner',
    });
    expect(tile.querySelector('img')?.getAttribute('src')).toBe(
      'https://art.example/tile/30001.webp',
    );
    expect(tile.querySelector('.flag')).toHaveTextContent('NEW');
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
    // Down from A at LB0 since the last change.
    const runner = within(screen.getByRole('region', { name: 'Tier B' })).getByRole('button', {
      name: /Sample Runner/,
    });
    expect(runner).toHaveAccessibleName(
      'Sample Runner [Test Pattern], SR: tier B, score 10. Down 1 tier since the last change',
    );
    expect(runner.querySelector('.flag.down')).toHaveTextContent('▼1');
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

  it('has no Show my cards without a collection', async () => {
    stubServer();
    render(TierListPage);
    await screen.findByRole('region', { name: 'Tier SS' });
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.queryByRole('button', { name: 'Show my cards' })).toBeNull();
  });

  it('shows the cards kept for this browser session, at the player’s own limit break', async () => {
    sessionStorage.setItem(COLLECTION_KEY, JSON.stringify(owned));
    stubServer();
    history.replaceState(null, '', '/deck-planner/tiers?type=speed&scenario=1&lb=4');
    render(TierListPage);
    const toggle = await screen.findByRole('button', { name: 'Show my cards' });
    expect(toggle).toHaveAttribute('aria-pressed', 'false');
    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-pressed', 'true');

    const summary = screen.getByRole('status');
    expect(summary).toHaveTextContent('1 of 1 Speed cards owned');
    expect(summary).toHaveTextContent('1 are A or better at your limit break');
    expect(summary).toHaveTextContent(
      'Best duplicate to chase: Example Star [Made Up Title] S LB1 → SS MLB',
    );

    const tile = within(screen.getByRole('region', { name: 'Tier SS' })).getByRole('button', {
      name: /Example Star/,
    });
    expect(tile).toHaveAccessibleName(
      'Example Star [Made Up Title], SSR: tier SS, score 101. New: from the latest banner. Yours at LB1: tier S',
    );
    expect(tile.querySelectorAll('.dots i.on')).toHaveLength(1);

    // The dialog opens at the player's LB1, not the MLB being viewed.
    await fireEvent.click(tile);
    const dialog = screen.getByRole('dialog', { name: 'Example Star [Made Up Title]' });
    expect(within(dialog).getByText('Yours').closest('th')).toHaveClass('viewed');
    expect(within(dialog).getByText(/\+35 score, from Friendship Bonus \+3\./)).toBeInTheDocument();

    // The poster still works the same way with the player's cards hidden again.
    await fireEvent.keyDown(dialog, { key: 'Escape' });
    await fireEvent.click(toggle);
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('reads a signed-in player’s collection from their account', async () => {
    const fetch = stubServer({ saved: owned });
    document.cookie = 'uma_signed_in=1794170000; Path=/';
    await refreshAccount();
    render(TierListPage);
    await fireEvent.click(await screen.findByRole('button', { name: 'Show my cards' }));
    expect(screen.getByRole('status')).toHaveTextContent('1 of 1 Speed cards owned');
    // Only read: the tier list never saves the collection.
    expect(fetch.mock.calls.filter(([, init]) => init?.method)).toEqual([]);
  });
});
