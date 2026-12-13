// DeckCollectionPage tests with a stubbed fetch and a made-up card pool.

import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { COLLECTION_KEY, loadCollection } from './collection';
import DeckCollectionPage from './DeckCollectionPage.svelte';
import { deckPlanner } from './deck-planner.svelte';
import { rawCardPool } from './deck-test-data';
import { loadTrained } from './umadump';

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

function stubServer({ enabled = true, published = true } = {}) {
  const fetch = vi.fn((path: string) => {
    if (path === '/api/v1/features') return Promise.resolve(json({ deck_planner: enabled }));
    if (path === '/api/v1/deck-planner/current') {
      return Promise.resolve(json({ card_pool: published ? rawCardPool.version : null }));
    }
    if (path.startsWith('/api/v1/deck-planner/card-pool/')) {
      return Promise.resolve(json(rawCardPool));
    }
    return Promise.resolve(json({ error: 'not found' }, 404));
  });
  vi.stubGlobal('fetch', fetch);
  return fetch;
}

const file = (name: string, body: unknown) =>
  new File([typeof body === 'string' ? body : JSON.stringify(body)], name, {
    type: 'application/json',
  });

afterEach(() => {
  vi.unstubAllGlobals();
  deckPlanner.enabled = false;
  localStorage.clear();
});

describe('DeckCollectionPage', () => {
  it('shows nothing of the Deck Planner while the server has it off', async () => {
    const fetch = stubServer({ enabled: false });
    render(DeckCollectionPage);
    expect(await screen.findByText('The Deck Planner isn’t available yet.')).toBeInTheDocument();
    expect(fetch).toHaveBeenCalledTimes(1);
  });

  it('says so while no card list is published', async () => {
    stubServer({ published: false });
    render(DeckCollectionPage);
    expect(await screen.findByText(/The card list isn’t ready yet/)).toBeInTheDocument();
  });

  it('steps a card through its limit breaks with each tap and keeps it in the browser', async () => {
    stubServer();
    render(DeckCollectionPage);
    const card = await screen.findByRole('button', { name: /Example Star.*SSR: Not owned/ });
    await fireEvent.click(card);
    await fireEvent.click(screen.getByRole('button', { name: /Example Star.*SSR: LB0/ }));
    expect(screen.getByRole('button', { name: /Example Star.*SSR: LB1/ })).toBeInTheDocument();
    expect(loadCollection(localStorage).cards).toEqual([{ id: 30001, limit_break: 1, level: 35 }]);
    expect(screen.getByText('1 support card and 0 umas')).toBeInTheDocument();
  });

  it('shows a placeholder for a card whose art isn’t uploaded yet', async () => {
    stubServer();
    const { container } = render(DeckCollectionPage);
    await screen.findByRole('button', { name: /Sample Runner/ });
    expect(container.querySelectorAll('.tile img')).toHaveLength(1);
    expect(container.querySelectorAll('.tile .placeholder')).toHaveLength(1);
  });

  it('loads UmaDump files, skipping what the card list doesn’t have', async () => {
    stubServer();
    render(DeckCollectionPage);
    const input = await screen.findByLabelText('Choose files');
    await fireEvent.change(input, {
      target: {
        files: [
          file('support_card_data.json', [
            { support_card_id: 30001, limit_break_count: 4, extra_data: { level: 50 } },
            { support_card_id: 99999, limit_break_count: 0, extra_data: { level: 1 } },
          ]),
          file('card_data.json', [{ card_id: 100101, rarity: 4 }]),
          file('trained_chara_data.json', [{ trained_chara_id: 7, card_id: 100101 }]),
        ],
      },
    });
    expect(await screen.findByText('Loaded 1 support card.')).toBeInTheDocument();
    expect(screen.getByText('Loaded 1 uma.')).toBeInTheDocument();
    expect(screen.getByText(/Kept 1 trained uma for this browser session/)).toBeInTheDocument();
    expect(screen.getByText(/Skipped 1 entry/)).toBeInTheDocument();
    expect(loadCollection(localStorage)).toEqual({
      cards: [{ id: 30001, limit_break: 4, level: 50 }],
      outfits: [{ id: 100101, stars: 4 }],
    });
    expect(loadTrained(sessionStorage)).toHaveLength(1);
    expect(localStorage.getItem(COLLECTION_KEY)).not.toContain('trained');
  });

  it('loads nothing from a broken file and says which one', async () => {
    stubServer();
    render(DeckCollectionPage);
    const input = await screen.findByLabelText('Choose files');
    await fireEvent.change(input, {
      target: { files: [file('support_card_data.json', '{ not json')] },
    });
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'support_card_data.json isn’t a JSON file.',
    );
    expect(loadCollection(localStorage).cards).toEqual([]);
  });

  it('has no accessibility violations', async () => {
    stubServer();
    const { container } = render(DeckCollectionPage);
    await screen.findByRole('button', { name: /Example Star/ });
    await waitFor(async () => {
      const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
      expect(result.violations.map((v) => v.id)).toEqual([]);
    });
  });
});
