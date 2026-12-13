// DeckCollectionPage tests with a stubbed fetch and a made-up card pool.

import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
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

  it('opens a card’s dialog, steps its copies with − and + and keeps them in the browser', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.click(
      await screen.findByRole('button', { name: /Example Star.*SSR: Not owned/ }),
    );
    const dialog = screen.getByRole('dialog', { name: 'Example Star [Made Up Title]' });
    expect(dialog.querySelector('img.art')?.getAttribute('src')).toBe(
      'https://art.example/card/30001.webp',
    );
    const less = within(dialog).getByRole('button', { name: 'One fewer' });
    const more = within(dialog).getByRole('button', { name: 'One more' });
    expect(less).toBeDisabled();
    expect(within(dialog).getByText('Not owned')).toBeInTheDocument();

    await fireEvent.click(more);
    expect(loadCollection(localStorage).cards).toEqual([{ id: 30001, limit_break: 0, level: 30 }]);
    await fireEvent.click(more);
    expect(loadCollection(localStorage).cards).toEqual([{ id: 30001, limit_break: 1, level: 35 }]);
    expect(within(dialog).getByText('LB1 · level 35')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Example Star.*SSR: LB1/ })).toBeInTheDocument();

    for (let i = 0; i < 3; i++) await fireEvent.click(more);
    expect(more).toBeDisabled();
    for (let i = 0; i < 4; i++) await fireEvent.click(less);
    expect(loadCollection(localStorage).cards).toEqual([{ id: 30001, limit_break: 0, level: 30 }]);
    await fireEvent.click(less);
    expect(loadCollection(localStorage).cards).toEqual([]);
    expect(less).toBeDisabled();
  });

  it('shows the card’s facts and its effects at each limit break, without tier list scores', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.click(await screen.findByRole('button', { name: /Example Star/ }));
    const dialog = screen.getByRole('dialog');
    const rows = within(within(dialog).getByRole('table'))
      .getAllByRole('row')
      .map((row) =>
        [...row.querySelectorAll('th, td')].map((cell) => cell.textContent?.trim()).join(' '),
      );
    expect(rows).toEqual([
      'Effect LB0 LB1 LB2 LB3 MLB',
      'Max level 30 35 40 45 50',
      'Friendship Bonus 20 22 25 25 30',
      'Training Bonus – – – 5 5',
    ]);
    expect(within(dialog).queryByText(/score|tier/i)).toBeNull();
    expect(within(dialog).getByText('Friendship Bonus and Training Bonus')).toBeInTheDocument();
    expect(within(dialog).getByText('From level 30, reached at LB0.')).toBeInTheDocument();

    await fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('draws each card as the game does, with a placeholder until its art is uploaded', async () => {
    stubServer();
    const { container } = render(DeckCollectionPage);
    await screen.findByRole('button', { name: /Sample Runner/ });
    const cards = container.querySelectorAll('.card-tile .card');
    expect(cards).toHaveLength(2);
    // The SSR: framed card, the game's SSR emblem and its type's icon.
    const ssr = cards[0]!;
    expect(ssr.querySelector('img.art')).toHaveAttribute(
      'src',
      'https://art.example/card/30001.webp',
    );
    expect(ssr.querySelector('img.emblem')).toHaveAttribute(
      'src',
      'https://art.example/ui/ssr.webp',
    );
    expect(ssr.querySelector('img.type-icon')).toHaveAttribute(
      'src',
      'https://art.example/ui/speed.webp',
    );
    // The SR: no art or type icon yet, so a placeholder; its emblem is there.
    const sr = cards[1]!;
    expect(sr.querySelector('.art.blank')).not.toBeNull();
    expect(sr.querySelector('img.emblem')).toHaveAttribute('src', 'https://art.example/ui/sr.webp');
    expect(sr.querySelector('.type-icon')).toBeNull();
  });

  it('loads UmaDump files, skipping what the card list doesn’t have', async () => {
    stubServer();
    render(DeckCollectionPage);
    const input = await screen.findByLabelText(/Drag & drop files here/);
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
    const listed = within(screen.getByRole('region', { name: 'Upload your collection' }))
      .getAllByRole('listitem')
      .map((item) => item.textContent?.replace(/\s+/g, ' ').trim());
    expect(listed).toHaveLength(3);
    expect(listed[0]).toMatch(/^support_card_data\.json \d+\.\d KB$/);
    expect(screen.getByText('Loaded 1 trainee.')).toBeInTheDocument();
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
    const input = await screen.findByLabelText(/Drag & drop files here/);
    await fireEvent.change(input, {
      target: { files: [file('support_card_data.json', '{ not json')] },
    });
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'support_card_data.json isn’t a JSON file.',
    );
    expect(loadCollection(localStorage).cards).toEqual([]);
  });

  it('filters cards by rarity and type with icon buttons, all shown when none is pressed', async () => {
    stubServer();
    render(DeckCollectionPage);
    await screen.findByRole('button', { name: /Example Star/ });
    const cardNames = () =>
      screen.queryAllByRole('button', { name: /, (SSR|SR|R): / }).map((b) => b.title);
    const types = screen.getByRole('group', { name: 'Card type' });
    const rarities = screen.getByRole('group', { name: 'Rarity' });
    expect(cardNames()).toHaveLength(2);

    const wit = within(types).getByRole('button', { name: 'Wit' });
    await fireEvent.click(wit);
    expect(wit).toHaveAttribute('aria-pressed', 'true');
    expect(cardNames()).toEqual(['Sample Runner [Test Pattern]']);

    await fireEvent.click(within(types).getByRole('button', { name: 'Speed' }));
    expect(cardNames()).toHaveLength(2);
    await fireEvent.click(within(rarities).getByRole('button', { name: 'SSR' }));
    expect(cardNames()).toEqual(['Example Star [Made Up Title]']);
    expect(
      within(types).getByRole('button', { name: 'Speed' }).querySelector('img'),
    ).toHaveAttribute('src', 'https://art.example/ui/speed.webp');

    await fireEvent.click(wit);
    await fireEvent.click(within(types).getByRole('button', { name: 'Speed' }));
    await fireEvent.click(within(rarities).getByRole('button', { name: 'SSR' }));
    expect(cardNames()).toHaveLength(2);
  });

  it('folds the filters behind a button on phones, marked while one is on', async () => {
    stubServer();
    render(DeckCollectionPage);
    const fold = await screen.findByRole('button', { name: 'Filters' });
    expect(fold).toHaveAttribute('aria-expanded', 'false');
    expect(fold.querySelector('.dot')).toBeNull();
    await fireEvent.click(fold);
    expect(fold).toHaveAttribute('aria-expanded', 'true');
    expect(document.getElementById(fold.getAttribute('aria-controls')!)).toHaveClass('open');
    await fireEvent.click(screen.getByRole('switch', { name: 'Owned only' }));
    expect(fold.querySelector('.dot')).not.toBeNull();
  });

  it('opens a trainee’s dialog with her stats, aptitudes and skills, and steps her stars', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.click(await screen.findByRole('radio', { name: 'Trainees' }));
    await fireEvent.click(
      screen.getByRole('button', { name: /Example Star \[Plain Outfit\]: Not owned/ }),
    );
    const dialog = screen.getByRole('dialog', { name: 'Example Star [Plain Outfit]' });
    expect(within(dialog).getByText('Pace Chaser')).toBeInTheDocument();
    expect(within(dialog).getByText('Speed +10%, Wit +20%')).toBeInTheDocument();
    // Not owned: shown at her starting 3 stars.
    expect(within(dialog).getByText('90')).toBeInTheDocument();
    const unique = within(dialog).getByText('Made-Up Unique Sprint').closest('li');
    expect(unique).toHaveClass('unique');
    expect(unique).toHaveTextContent('Lv 1');
    expect(within(dialog).getByText('Pretend Straightaways')).toBeInTheDocument();
    expect(within(dialog).getByText('Sample Corners').closest('li')).toHaveTextContent('Lv 2');

    const more = within(dialog).getByRole('button', { name: 'One more' });
    await fireEvent.click(more);
    expect(loadCollection(localStorage).outfits).toEqual([{ id: 100101, stars: 3 }]);
    await fireEvent.click(more);
    expect(loadCollection(localStorage).outfits).toEqual([{ id: 100101, stars: 4 }]);
    expect(within(dialog).getByText('99')).toBeInTheDocument();
    expect(unique).toHaveTextContent('Lv 2');
    const less = within(dialog).getByRole('button', { name: 'One fewer' });
    await fireEvent.click(less);
    await fireEvent.click(less);
    expect(loadCollection(localStorage).outfits).toEqual([]);
  });

  it('with Quick select, steps cards and trainees with each tap instead of opening them', async () => {
    stubServer();
    render(DeckCollectionPage);
    const card = await screen.findByRole('button', { name: /Example Star.*SSR: Not owned/ });
    await fireEvent.click(screen.getByRole('switch', { name: 'Quick select' }));
    await fireEvent.click(card);
    await fireEvent.click(card);
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(card).toHaveAccessibleName(/SSR: LB1/);

    await fireEvent.click(screen.getByRole('radio', { name: 'Trainees' }));
    const trainee = screen.getByRole('button', { name: /Plain Outfit\]: Not owned/ });
    await fireEvent.click(trainee);
    expect(trainee).toHaveAccessibleName(/3★/);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('filters trainees by starting stars, running style and aptitude', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.click(await screen.findByRole('radio', { name: 'Trainees' }));
    const shown = () => screen.queryAllByRole('button', { name: /Plain Outfit\]/ }).length;
    expect(shown()).toBe(1);
    const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
    await click('2★');
    expect(shown()).toBe(0);
    await click('3★');
    expect(shown()).toBe(1);
    await click('End');
    expect(shown()).toBe(0);
    await click('Pace');
    expect(shown()).toBe(1);
    // Long is B at her starting stars, A from 4 stars.
    await click('Long');
    expect(shown()).toBe(0);
    await click('Long');
    await click('Medium');
    expect(shown()).toBe(1);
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

  it('has no accessibility violations with a card’s or trainee’s dialog open', async () => {
    stubServer();
    const { unmount } = render(DeckCollectionPage);
    await fireEvent.click(await screen.findByRole('button', { name: /Example Star/ }));
    await fireEvent.click(screen.getByRole('button', { name: 'One more' }));
    const rules = { 'color-contrast': { enabled: false } };
    expect((await axe.run(document.body, { rules })).violations.map((v) => v.id)).toEqual([]);
    unmount();
    render(DeckCollectionPage);
    await fireEvent.click(await screen.findByRole('radio', { name: 'Trainees' }));
    await fireEvent.click(screen.getByRole('button', { name: /Plain Outfit\]/ }));
    expect((await axe.run(document.body, { rules })).violations.map((v) => v.id)).toEqual([]);
  });
});
