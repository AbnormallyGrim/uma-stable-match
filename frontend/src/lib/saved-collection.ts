/**
 * The Deck Planner collection saved to the signed-in player's account. The server checks it against
 * the card pool and keeps it under a hash of their Discord ID.
 */

import { loadAccount } from './account.svelte';
import { ApiError, type RequestOptions } from './api';
import { send } from './applications';
import type { CardPool } from './card-pool';
import {
  checkCollection,
  emptyCollection,
  loadCollection,
  sessionStorageOrNone,
  type Collection,
} from './collection';

/** Where the signed-in player's collection is read, saved and deleted. */
export const SAVED_COLLECTION_PATH = '/api/v1/deck-planner/collection';

const JSON_HEADERS = { 'Content-Type': 'application/json' };

/** A collection saved to the account, and when (Unix milliseconds). */
export interface SavedCollection {
  collection: Collection;
  updatedMs: number;
}

const isInt = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value);

function collectionFrom(value: unknown): Collection | null {
  if (value === null || typeof value !== 'object') return null;
  const { cards, outfits } = value as Record<string, unknown>;
  if (!Array.isArray(cards) || !Array.isArray(outfits)) return null;
  const kept = emptyCollection();
  for (const c of cards as Record<string, unknown>[]) {
    if (isInt(c?.id) && isInt(c.limit_break) && isInt(c.level)) {
      kept.cards.push({ id: c.id, limit_break: c.limit_break, level: c.level });
    }
  }
  for (const o of outfits as Record<string, unknown>[]) {
    if (isInt(o?.id) && isInt(o.stars)) kept.outfits.push({ id: o.id, stars: o.stars });
  }
  return kept;
}

/**
 * The signed-in player's saved collection, or `null` when nothing is saved. Throws an `ApiError`
 * with status 401 when nobody is signed in.
 */
export async function fetchSavedCollection(
  options: RequestOptions = {},
): Promise<SavedCollection | null> {
  const body = await send<{ collection: unknown; updated_ms: unknown }>(
    SAVED_COLLECTION_PATH,
    {},
    options,
  );
  const collection = collectionFrom(body?.collection);
  if (collection === null) return null;
  return { collection, updatedMs: isInt(body.updated_ms) ? body.updated_ms : 0 };
}

/** Saves `collection` to the account, replacing what was saved. Returns when it was saved. */
export async function saveToAccount(
  collection: Collection,
  options: RequestOptions = {},
): Promise<number> {
  const body = await send<{ updated_ms: number }>(
    SAVED_COLLECTION_PATH,
    { method: 'PUT', headers: JSON_HEADERS, body: JSON.stringify(collection) },
    options,
  );
  return body.updated_ms;
}

/** Deletes the collection saved to the account. */
export async function deleteFromAccount(options: RequestOptions = {}): Promise<void> {
  await send<null>(SAVED_COLLECTION_PATH, { method: 'DELETE' }, options);
}

/**
 * The player's collection for a page that only reads it: the account's when signed in and saved
 * there, otherwise the one kept for this browser session, checked against `pool`. Empty if it
 * can't be read, so the page works without it.
 */
export async function readPlayerCollection(
  pool: CardPool,
  signal: AbortSignal,
): Promise<Collection> {
  const session = () => checkCollection(loadCollection(sessionStorageOrNone()), pool).collection;
  try {
    if (await loadAccount()) {
      const saved = await fetchSavedCollection({ signal });
      // Nothing saved yet: My Collection saves the session's copy on the next visit.
      return saved ? checkCollection(saved.collection, pool).collection : session();
    }
    return session();
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) return session();
    return emptyCollection();
  }
}
