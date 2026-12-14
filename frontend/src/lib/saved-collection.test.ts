// Tests for the collection saved to the account, with a stubbed fetch. All values are made up.

import { describe, expect, it, vi } from 'vitest';

import { ApiError } from './api';
import {
  deleteFromAccount,
  fetchSavedCollection,
  SAVED_COLLECTION_PATH,
  saveToAccount,
} from './saved-collection';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });

describe('saved collection', () => {
  it('reads a saved collection, dropping broken entries', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(
        json({
          collection: {
            cards: [{ id: 30001, limit_break: 2, level: 40 }, { id: 'x' }],
            outfits: [{ id: 100101, stars: 4 }, null],
          },
          updated_ms: 1_700_000_000_000,
        }),
      ),
    );
    await expect(fetchSavedCollection({ fetch })).resolves.toEqual({
      collection: {
        cards: [{ id: 30001, limit_break: 2, level: 40 }],
        outfits: [{ id: 100101, stars: 4 }],
      },
      updatedMs: 1_700_000_000_000,
    });
    expect(fetch).toHaveBeenCalledWith(
      SAVED_COLLECTION_PATH,
      expect.objectContaining({ credentials: 'same-origin' }),
    );
  });

  it('reads nothing saved as null', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(json({ collection: null, updated_ms: null })),
    );
    await expect(fetchSavedCollection({ fetch })).resolves.toBeNull();
  });

  it('says when nobody is signed in', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(json({ error: 'sign in with Discord first' }, 401)),
    );
    const error = await fetchSavedCollection({ fetch }).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect((error as ApiError).status).toBe(401);
  });

  it('saves as JSON and deletes', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>((_, init) =>
      Promise.resolve(
        init?.method === 'DELETE'
          ? new Response(null, { status: 204 })
          : json({ updated_ms: 1_700_000_000_000 }),
      ),
    );
    const collection = { cards: [], outfits: [{ id: 100101, stars: 3 }] };
    await expect(saveToAccount(collection, { fetch })).resolves.toBe(1_700_000_000_000);
    const [, init] = fetch.mock.calls[0]!;
    expect(init?.method).toBe('PUT');
    expect(init?.headers).toMatchObject({ 'Content-Type': 'application/json' });
    expect(JSON.parse(init?.body as string)).toEqual(collection);
    await deleteFromAccount({ fetch });
    expect(fetch.mock.calls[1]![1]?.method).toBe('DELETE');
  });
});
