// DeckCollectionPage tests with a stubbed fetch and a made-up card pool.

import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { account, refreshAccount } from './account.svelte';
import { COLLECTION_KEY, loadCollection, saveCollection, type Collection } from './collection';
import DeckCollectionPage from './DeckCollectionPage.svelte';
import { deckPlanner } from './deck-planner.svelte';
import { DECK_SETUP_KEY, loadSetup } from './deck-setup';
import { rawCardPool, veteranRow } from './deck-test-data';
import { SAVED_COLLECTION_PATH } from './saved-collection';
import { loadVeterans, OLD_TRAINED_KEY, VETERANS_KEY } from './veterans';

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

/** What the stubbed server holds for a signed-in player, and the saves it was sent. */
interface Saved {
  collection: Collection | null;
  /** Status to answer reads and saves with, instead of 200. */
  readStatus?: number;
  saveStatus?: number;
  saves: Collection[];
  deletes: number;
}

function stubServer({ enabled = true, published = true, saved = null as Saved | null } = {}) {
  const fetch = vi.fn((path: string, init: RequestInit = {}) => {
    if (path === '/api/v1/features') return Promise.resolve(json({ deck_planner: enabled }));
    if (path === '/api/v1/auth/session') {
      return Promise.resolve(
        saved ? json({ discord_id: '100000000000000001' }) : json({ error: 'not signed in' }, 401),
      );
    }
    if (path === SAVED_COLLECTION_PATH && saved) {
      if (init.method === 'PUT') {
        if (saved.saveStatus) return Promise.resolve(json({ error: 'no' }, saved.saveStatus));
        saved.collection = JSON.parse(init.body as string) as Collection;
        saved.saves.push(saved.collection);
        return Promise.resolve(json({ updated_ms: 1_700_000_000_000 }));
      }
      if (init.method === 'DELETE') {
        saved.collection = null;
        saved.deletes += 1;
        return Promise.resolve(new Response(null, { status: 204 }));
      }
      if (saved.readStatus) return Promise.resolve(json({ error: 'no' }, saved.readStatus));
      return Promise.resolve(
        json({ collection: saved.collection, updated_ms: saved.collection ? 1 : null }),
      );
    }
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

afterEach(async () => {
  vi.unstubAllGlobals();
  deckPlanner.enabled = false;
  localStorage.clear();
  sessionStorage.clear();
  document.cookie = 'uma_signed_in=; Path=/; Max-Age=0';
  await refreshAccount();
  account.known = false;
});

/** Signs in a made-up player whose account holds `collection`. */
async function signIn(collection: Collection | null, extra: Partial<Saved> = {}): Promise<Saved> {
  const saved: Saved = { collection, saves: [], deletes: 0, ...extra };
  stubServer({ saved });
  document.cookie = 'uma_signed_in=1794170000; Path=/';
  await refreshAccount();
  return saved;
}

const owned: Collection = {
  cards: [{ id: 30001, limit_break: 2, level: 40 }],
  outfits: [{ id: 100101, stars: 4 }],
};

describe('DeckCollectionPage, saved to the account', () => {
  it('keeps a signed-out collection for the browser session, and offers sign-in', async () => {
    stubServer();
    localStorage.setItem(COLLECTION_KEY, JSON.stringify(owned));
    render(DeckCollectionPage);
    expect(await screen.findByText(/Kept for this browser session only/)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Sign in with Discord to save it.' })).toHaveAttribute(
      'href',
      `/login?next=${encodeURIComponent('/deck-planner/collection')}`,
    );
    // An older version's copy, kept for good, is dropped.
    expect(localStorage.getItem(COLLECTION_KEY)).toBeNull();
    expect(
      screen.getByRole('button', { name: /Example Star.*SSR: Not owned/ }),
    ).toBeInTheDocument();
  });

  it('shows the collection saved to the account', async () => {
    await signIn(owned);
    render(DeckCollectionPage);
    expect(await screen.findByText('Saved to your account.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Example Star.*SSR: LB2/ })).toBeInTheDocument();
    expect(sessionStorage.getItem(COLLECTION_KEY)).toBeNull();
  });

  it('saves a change to the account a moment later', async () => {
    const saved = await signIn(owned);
    render(DeckCollectionPage);
    await screen.findByText('Saved to your account.');
    await fireEvent.click(screen.getByRole('switch', { name: 'Quick select' }));
    await fireEvent.click(screen.getByRole('button', { name: /Example Star.*SSR: LB2/ }));
    expect(screen.getByText('Saving to your account…')).toBeInTheDocument();
    await waitFor(() => expect(saved.saves).toHaveLength(1), { timeout: 2000 });
    expect(saved.collection?.cards).toEqual([{ id: 30001, limit_break: 3, level: 45 }]);
    expect(await screen.findByText('Saved to your account.')).toBeInTheDocument();
    expect(sessionStorage.getItem(COLLECTION_KEY)).toBeNull();
  });

  it('saves the session’s collection when the account has none yet', async () => {
    saveCollection(sessionStorage, owned);
    const saved = await signIn(null);
    render(DeckCollectionPage);
    expect(await screen.findByText('Saved to your account.')).toBeInTheDocument();
    expect(saved.saves).toEqual([owned]);
    expect(sessionStorage.getItem(COLLECTION_KEY)).toBeNull();
  });

  it('uses the account’s collection over the session’s, without merging', async () => {
    saveCollection(sessionStorage, {
      cards: [{ id: 30001, limit_break: 4, level: 50 }],
      outfits: [],
    });
    const saved = await signIn(owned);
    render(DeckCollectionPage);
    await screen.findByText('Saved to your account.');
    expect(screen.getByRole('button', { name: /Example Star.*SSR: LB2/ })).toBeInTheDocument();
    expect(saved.saves).toEqual([]);
    expect(sessionStorage.getItem(COLLECTION_KEY)).toBeNull();
  });

  it('waits to edit until the saved collection can be read', async () => {
    const saved = await signIn(owned, { readStatus: 503 });
    render(DeckCollectionPage);
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'We couldn’t load the collection saved to your account.',
    );
    expect(screen.queryByRole('button', { name: /Example Star/ })).toBeNull();
    saved.readStatus = undefined;
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(await screen.findByText('Saved to your account.')).toBeInTheDocument();
  });

  it('says when a change isn’t saved, and tries again', async () => {
    const saved = await signIn(owned, { saveStatus: 503 });
    render(DeckCollectionPage);
    await screen.findByText('Saved to your account.');
    await fireEvent.click(screen.getByRole('switch', { name: 'Quick select' }));
    await fireEvent.click(screen.getByRole('button', { name: /Example Star.*SSR: LB2/ }));
    expect(
      await screen.findByText('Your latest changes aren’t saved to your account yet.', undefined, {
        timeout: 2000,
      }),
    ).toBeInTheDocument();
    saved.saveStatus = undefined;
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(saved.saves).toHaveLength(1));
    expect(await screen.findByText('Saved to your account.')).toBeInTheDocument();
  });

  it('keeps edits for the browser session when the session ends on the server', async () => {
    await signIn(owned, { saveStatus: 401 });
    render(DeckCollectionPage);
    await screen.findByText('Saved to your account.');
    await fireEvent.click(screen.getByRole('switch', { name: 'Quick select' }));
    await fireEvent.click(screen.getByRole('button', { name: /Example Star.*SSR: LB2/ }));
    expect(
      await screen.findByText(/You were signed out/, undefined, { timeout: 2000 }),
    ).toBeInTheDocument();
    expect(account.current).toBeNull();
    expect(loadCollection(sessionStorage).cards).toEqual([
      { id: 30001, limit_break: 3, level: 45 },
    ]);
  });

  it('clears the account’s collection', async () => {
    const saved = await signIn(owned);
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    render(DeckCollectionPage);
    await screen.findByText('Saved to your account.');
    await fireEvent.click(screen.getByRole('button', { name: 'Clear collection' }));
    expect(window.confirm).toHaveBeenCalledWith(
      'Delete every card and trainee saved to your account?',
    );
    await waitFor(() => expect(saved.deletes).toBe(1));
    expect(
      await screen.findByRole('button', { name: /Example Star.*SSR: Not owned/ }),
    ).toBeInTheDocument();
    vi.restoreAllMocks();
  });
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
    expect(loadCollection(sessionStorage).cards).toEqual([
      { id: 30001, limit_break: 0, level: 30 },
    ]);
    await fireEvent.click(more);
    expect(loadCollection(sessionStorage).cards).toEqual([
      { id: 30001, limit_break: 1, level: 35 },
    ]);
    expect(within(dialog).getByText('LB1 · level 35')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Example Star.*SSR: LB1/ })).toBeInTheDocument();

    for (let i = 0; i < 3; i++) await fireEvent.click(more);
    expect(more).toBeDisabled();
    for (let i = 0; i < 4; i++) await fireEvent.click(less);
    expect(loadCollection(sessionStorage).cards).toEqual([
      { id: 30001, limit_break: 0, level: 30 },
    ]);
    await fireEvent.click(less);
    expect(loadCollection(sessionStorage).cards).toEqual([]);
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

  it('loads each tab’s own UmaDump file, skipping what the card list doesn’t have', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.change(await screen.findByLabelText(/Drop your support_card_data\.json/), {
      target: {
        files: [
          file('support_card_data.json', [
            { support_card_id: 30001, limit_break_count: 4, extra_data: { level: 50 } },
            { support_card_id: 99999, limit_break_count: 0, extra_data: { level: 1 } },
          ]),
          file('card_data.json', [{ card_id: 100101, rarity: 4 }]),
        ],
      },
    });
    expect(await screen.findByText('Loaded 1 support card.')).toBeInTheDocument();
    expect(screen.getByText(/Skipped 1 entry/)).toBeInTheDocument();
    expect(screen.getByText('Skipped card_data.json: not for this tab.')).toBeInTheDocument();
    const listed = within(screen.getByRole('region', { name: 'Upload' }))
      .getAllByRole('listitem')
      .map((item) => item.textContent?.replace(/\s+/g, ' ').trim());
    expect(listed[0]).toMatch(/^support_card_data\.json \d+\.\d KB$/);
    expect(loadCollection(sessionStorage).outfits).toEqual([]);

    await fireEvent.click(screen.getByRole('tab', { name: 'Trainees' }));
    await fireEvent.change(screen.getByLabelText(/Drop your card_data\.json/), {
      target: { files: [file('card_data.json', [{ card_id: 100101, rarity: 4 }])] },
    });
    expect(await screen.findByText('Loaded 1 trainee.')).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('tab', { name: 'Veterans' }));
    expect(screen.getByText('No veterans yet')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /Vote on the wishlist/ })).toHaveAttribute(
      'href',
      '/wishlist',
    );
    await fireEvent.change(screen.getByLabelText(/Drop your trained_chara_data\.json/), {
      target: {
        files: [file('trained_chara_data.json', [veteranRow()])],
      },
    });
    expect(await screen.findByText('Read 1 veteran.')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: 'Veterans' })).toHaveTextContent('1');
    expect(loadCollection(sessionStorage)).toEqual({
      cards: [{ id: 30001, limit_break: 4, level: 50 }],
      outfits: [{ id: 100101, stars: 4 }],
    });
    expect(loadVeterans(sessionStorage)).toHaveLength(1);
    expect(sessionStorage.getItem(COLLECTION_KEY)).not.toContain('trained');
  });

  it('puts a veteran in the deck plan from her dialog, unless she is the trainee’s uma', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.click(await screen.findByRole('tab', { name: 'Veterans' }));
    await fireEvent.change(screen.getByLabelText(/Drop your trained_chara_data\.json/), {
      target: { files: [file('trained_chara_data.json', [veteranRow()])] },
    });
    await fireEvent.click(
      await screen.findByRole('button', { name: /Example Star \[Plain Outfit\], rank/ }),
    );
    await fireEvent.click(screen.getByRole('button', { name: 'Use as a parent' }));
    expect(loadSetup(sessionStorage).parents).toEqual([
      expect.objectContaining({
        parent: expect.objectContaining({ outfitId: 100101 }),
        veteranId: 7,
      }),
    ]);

    sessionStorage.removeItem(DECK_SETUP_KEY);
    sessionStorage.setItem(
      DECK_SETUP_KEY,
      JSON.stringify({ ...loadSetup(sessionStorage), outfitId: 100101, stars: 3 }),
    );
    await fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    await fireEvent.click(
      screen.getByRole('button', { name: /Example Star \[Plain Outfit\], rank/ }),
    );
    expect(screen.getByRole('button', { name: 'Use as a parent' })).toBeDisabled();
    expect(screen.getByText('Same uma as the trainee')).toBeVisible();
  });

  it('shows veterans as tiles that open her dialog, with filters and Clear', async () => {
    stubServer();
    sessionStorage.setItem(OLD_TRAINED_KEY, '[{"id":1}]');
    render(DeckCollectionPage);
    await fireEvent.click(await screen.findByRole('tab', { name: 'Veterans' }));
    expect(sessionStorage.getItem(OLD_TRAINED_KEY)).toBeNull();
    const second = veteranRow({
      trained_chara_id: 8,
      rank: 12,
      rank_score: 9000,
      scenario_id: 1,
      factor_info_array: [{ factor_id: 201 }],
      skill_array: [],
    });
    await fireEvent.change(screen.getByLabelText(/Drop your trained_chara_data\.json/), {
      target: { files: [file('trained_chara_data.json', [second, veteranRow()])] },
    });
    expect(await screen.findByText('Read 2 veterans.')).toBeInTheDocument();
    const stats = screen.getByText('best rank').closest('dl')!;
    expect(stats).toHaveTextContent('2 veterans UG1 best rank 1 3★ blue');

    // Best rank score first.
    const tiles = () =>
      screen.getAllByRole('button', { name: /Example Star \[Plain Outfit\], rank/ });
    expect(tiles().map((b) => b.getAttribute('aria-label'))).toEqual([
      expect.stringContaining('rank UG1: Speed 1241'),
      expect.stringContaining('rank B+'),
    ]);

    // Her own pink spark is Turf; the second veteran has none.
    await fireEvent.click(screen.getByRole('button', { name: 'Turf' }));
    expect(tiles()).toHaveLength(1);
    await fireEvent.click(screen.getByRole('button', { name: 'Turf' }));
    await fireEvent.input(screen.getByRole('searchbox', { name: 'Name or skill' }), {
      target: { value: 'pretend straight' },
    });
    expect(tiles()).toHaveLength(1);
    await fireEvent.input(screen.getByRole('searchbox', { name: 'Name or skill' }), {
      target: { value: '' },
    });

    await fireEvent.click(tiles()[0]!);
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Rank score 15,000');
    expect(dialog).toHaveTextContent('Pretend Series');
    expect(dialog).toHaveTextContent('Pace Chaser');
    expect(dialog).toHaveTextContent('UG4');
    expect(dialog).toHaveTextContent('UF3');
    expect(dialog).toHaveTextContent('Lv 4 Made-Up Unique Sprint');
    expect(dialog).toHaveTextContent('Grandparent 1.1');
    expect(dialog).toHaveTextContent('MLB');
    expect((await axe.run(dialog)).violations).toEqual([]);
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));

    vi.spyOn(window, 'confirm').mockReturnValue(true);
    await fireEvent.click(screen.getByRole('button', { name: 'Clear veterans' }));
    expect(screen.getByText('No veterans yet')).toBeInTheDocument();
    expect(sessionStorage.getItem(VETERANS_KEY)).toBeNull();
  });

  it('turns away a file for another tab, and offers to go there', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.change(await screen.findByLabelText(/Drop your support_card_data\.json/), {
      target: {
        files: [file('trained_chara_data.json', [veteranRow()])],
      },
    });
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'trained_chara_data.json holds your veterans. It goes on the Veterans tab.',
    );
    expect(loadVeterans(sessionStorage)).toEqual([]);
    await fireEvent.click(screen.getByRole('button', { name: 'Go to Veterans' }));
    expect(screen.getByRole('tab', { name: 'Veterans' })).toHaveAttribute('aria-selected', 'true');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('turns away any other file, and explains which one the tab takes', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.change(await screen.findByLabelText(/Drop your support_card_data\.json/), {
      target: { files: [file('event_data.json', [])] },
    });
    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent(
      'event_data.json isn’t used here. This tab takes support_card_data.json from UmaDump’s folder.',
    );
    await fireEvent.click(within(alert).getByRole('button', { name: 'Which file?' }));
    const dialog = screen.getByRole('dialog', { name: 'Which UmaDump file goes here?' });
    expect(within(dialog).getByText('This tab').closest('tr')).toHaveTextContent(
      'support_card_data.json',
    );
    expect(within(dialog).getByText('event_data.json').closest('tr')).toHaveTextContent('Not used');
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Go to Trainees' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.getByRole('tab', { name: 'Trainees' })).toHaveAttribute('aria-selected', 'true');
  });

  it('moves between tabs with the arrow keys, with no line above the grid', async () => {
    stubServer();
    render(DeckCollectionPage);
    const cards = await screen.findByRole('tab', { name: 'Support cards' });
    expect(screen.getByRole('heading', { level: 1, name: 'My Collection' })).toBeInTheDocument();
    expect(screen.queryByText(/Tap a card/)).toBeNull();
    expect(screen.queryByText(/\d+ support cards?$/)).toBeNull();
    cards.focus();
    await fireEvent.keyDown(cards, { key: 'ArrowLeft' });
    const veterans = screen.getByRole('tab', { name: 'Veterans' });
    expect(veterans).toHaveAttribute('aria-selected', 'true');
    expect(veterans).toHaveFocus();
    expect(screen.getByRole('tabpanel')).toHaveAccessibleName('Veterans');
    await fireEvent.keyDown(veterans, { key: 'Home' });
    expect(cards).toHaveAttribute('aria-selected', 'true');
  });

  it('loads nothing from a broken file and says which one', async () => {
    stubServer();
    render(DeckCollectionPage);
    const input = await screen.findByLabelText(/Drop your support_card_data\.json/);
    await fireEvent.change(input, {
      target: { files: [file('support_card_data.json', '{ not json')] },
    });
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'support_card_data.json isn’t a JSON file.',
    );
    expect(loadCollection(sessionStorage).cards).toEqual([]);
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
    await fireEvent.click(await screen.findByRole('tab', { name: 'Trainees' }));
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
    expect(loadCollection(sessionStorage).outfits).toEqual([{ id: 100101, stars: 3 }]);
    await fireEvent.click(more);
    expect(loadCollection(sessionStorage).outfits).toEqual([{ id: 100101, stars: 4 }]);
    expect(within(dialog).getByText('99')).toBeInTheDocument();
    expect(unique).toHaveTextContent('Lv 2');
    const less = within(dialog).getByRole('button', { name: 'One fewer' });
    await fireEvent.click(less);
    await fireEvent.click(less);
    expect(loadCollection(sessionStorage).outfits).toEqual([]);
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

    await fireEvent.click(screen.getByRole('tab', { name: 'Trainees' }));
    const trainee = screen.getByRole('button', { name: /Plain Outfit\]: Not owned/ });
    await fireEvent.click(trainee);
    expect(trainee).toHaveAccessibleName(/3★/);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('filters trainees by starting stars, running style and aptitude', async () => {
    stubServer();
    render(DeckCollectionPage);
    await fireEvent.click(await screen.findByRole('tab', { name: 'Trainees' }));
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
    await fireEvent.click(await screen.findByRole('tab', { name: 'Trainees' }));
    await fireEvent.click(screen.getByRole('button', { name: /Plain Outfit\]/ }));
    expect((await axe.run(document.body, { rules })).violations.map((v) => v.id)).toEqual([]);
  });
});
