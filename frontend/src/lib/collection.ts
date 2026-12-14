/**
 * The player's Deck Planner collection: owned support cards and uma outfits. Signed out, it's kept
 * for this browser session only (`sessionStorage`); signed in, it's saved to the account
 * (`saved-collection.ts`). Its fields match the `collection` a deck request sends.
 */

import {
  MAX_LIMIT_BREAK,
  MAX_STARS,
  type CardPool,
  type PoolCard,
  type PoolOutfit,
} from './card-pool';
import { localStorageOrNone } from './session';
import { clearSetup } from './deck-setup';
import { clearVeterans } from './veterans';

/** An owned support card. */
export interface OwnedCard {
  id: number;
  /** 0 to 4. */
  limit_break: number;
  /** 1 to the card's highest level at that limit break. */
  level: number;
}

/** An owned uma outfit at its star level. */
export interface OwnedOutfit {
  id: number;
  stars: number;
}

/** Owned cards and outfits. */
export interface Collection {
  cards: OwnedCard[];
  outfits: OwnedOutfit[];
}

/** Why an entry was left out of a collection. */
export type Problem =
  | { kind: 'unknown-card' | 'repeated-card' | 'bad-limit-break' | 'bad-level'; id: number }
  | { kind: 'unknown-outfit' | 'repeated-outfit' | 'bad-stars'; id: number };

/** Where the collection is kept for the browser session. */
export const COLLECTION_KEY = 'uma-stable-match:deck-collection';

/** An empty collection. */
export const emptyCollection = (): Collection => ({ cards: [], outfits: [] });

const isInt = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value);

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

/** The saved collection, or an empty one when there's none or it can't be read. */
export function loadCollection(storage: Storage | undefined): Collection {
  try {
    const saved = JSON.parse(storage?.getItem(COLLECTION_KEY) ?? 'null') as unknown;
    if (!isRecord(saved) || !Array.isArray(saved.cards) || !Array.isArray(saved.outfits)) {
      return emptyCollection();
    }
    return {
      cards: saved.cards
        .filter(isRecord)
        .filter((c) => isInt(c.id) && isInt(c.limit_break) && isInt(c.level))
        .map((c) => ({ id: c.id, limit_break: c.limit_break, level: c.level }) as OwnedCard),
      outfits: saved.outfits
        .filter(isRecord)
        .filter((o) => isInt(o.id) && isInt(o.stars))
        .map((o) => ({ id: o.id, stars: o.stars }) as OwnedOutfit),
    };
  } catch {
    return emptyCollection();
  }
}

/** Keeps `collection` in this browser. Returns `false` when storage is full or blocked. */
export function saveCollection(storage: Storage | undefined, collection: Collection): boolean {
  try {
    if (!storage) return false;
    storage.setItem(COLLECTION_KEY, JSON.stringify(collection));
    return true;
  } catch {
    return false;
  }
}

/** Forgets the collection kept in this browser. */
export function clearCollection(storage: Storage | undefined): void {
  try {
    storage?.removeItem(COLLECTION_KEY);
  } catch {
    // Blocked storage holds nothing to forget.
  }
}

/**
 * Forgets everything the Deck Planner keeps in the browser, the collection, veterans and deck setup, as
 * when the player signs out. Also drops a collection an older version kept in `localStorage`.
 */
export function forgetDeckPlannerSession(): void {
  for (const storage of [sessionStorageOrNone(), localStorageOrNone()]) {
    try {
      storage?.removeItem(COLLECTION_KEY);
    } catch {
      // Blocked storage holds nothing to forget.
    }
    clearVeterans(storage);
    clearSetup(storage);
  }
}

/** Session storage, or `undefined` where it isn't available. */
export function sessionStorageOrNone(): Storage | undefined {
  try {
    return typeof sessionStorage === 'undefined' ? undefined : sessionStorage;
  } catch {
    return undefined;
  }
}

/**
 * The entries of `collection` the card pool accepts, and why each other one was left out. The
 * rules match the checks a deck request gets: known cards and outfits, each once, limit break 0
 * to 4, level 1 to the card's highest at that limit break, stars from the outfit's default to 5.
 */
export function checkCollection(
  collection: Collection,
  pool: CardPool,
): { collection: Collection; problems: Problem[] } {
  const cards = new Map(pool.cards.map((c) => [c.id, c]));
  const outfits = new Map(pool.outfits.map((o) => [o.id, o]));
  const problems: Problem[] = [];
  const kept = emptyCollection();

  const seenCards = new Set<number>();
  for (const owned of collection.cards) {
    const card = cards.get(owned.id);
    const problem: Problem['kind'] | null = !card
      ? 'unknown-card'
      : seenCards.has(owned.id)
        ? 'repeated-card'
        : owned.limit_break < 0 || owned.limit_break > MAX_LIMIT_BREAK
          ? 'bad-limit-break'
          : owned.level < 1 || owned.level > card.maxLevel[owned.limit_break]!
            ? 'bad-level'
            : null;
    if (problem) {
      problems.push({ kind: problem, id: owned.id } as Problem);
    } else {
      seenCards.add(owned.id);
      kept.cards.push(owned);
    }
  }

  const seenOutfits = new Set<number>();
  for (const owned of collection.outfits) {
    const outfit = outfits.get(owned.id);
    const problem: Problem['kind'] | null = !outfit
      ? 'unknown-outfit'
      : seenOutfits.has(owned.id)
        ? 'repeated-outfit'
        : owned.stars < outfit.defaultStars || owned.stars > MAX_STARS
          ? 'bad-stars'
          : null;
    if (problem) {
      problems.push({ kind: problem, id: owned.id } as Problem);
    } else {
      seenOutfits.add(owned.id);
      kept.outfits.push(owned);
    }
  }

  return { collection: kept, problems };
}

/**
 * The collection with `card` at limit break `limitBreak` (clamped to LB0 to MLB), or not owned
 * for `null`. A card entered by hand gets the highest level for its limit break.
 */
export function setCardLimitBreak(
  collection: Collection,
  card: PoolCard,
  limitBreak: number | null,
): Collection {
  const owned = collection.cards.find((c) => c.id === card.id);
  const others = collection.cards.filter((c) => c.id !== card.id);
  if (limitBreak === null) {
    return { ...collection, cards: others };
  }
  const lb = Math.min(Math.max(Math.trunc(limitBreak), 0), MAX_LIMIT_BREAK);
  const updated = { id: card.id, limit_break: lb, level: card.maxLevel[lb]! };
  return {
    ...collection,
    cards: owned ? replace(collection.cards, updated) : [...others, updated],
  };
}

/** The collection after one Quick select tap on `card`: not owned, LB0 up to MLB, then not owned. */
export function cycleCard(collection: Collection, card: PoolCard): Collection {
  const lb = collection.cards.find((c) => c.id === card.id)?.limit_break;
  const next = lb === undefined ? 0 : lb >= MAX_LIMIT_BREAK ? null : lb + 1;
  return setCardLimitBreak(collection, card, next);
}

/**
 * The collection with `outfit` at `stars` (clamped to its default stars to 5), or not owned for
 * `null`.
 */
export function setOutfitStars(
  collection: Collection,
  outfit: PoolOutfit,
  stars: number | null,
): Collection {
  const owned = collection.outfits.find((o) => o.id === outfit.id);
  const others = collection.outfits.filter((o) => o.id !== outfit.id);
  if (stars === null) {
    return { ...collection, outfits: others };
  }
  const updated = {
    id: outfit.id,
    stars: Math.min(Math.max(Math.trunc(stars), outfit.defaultStars), MAX_STARS),
  };
  return {
    ...collection,
    outfits: owned ? replace(collection.outfits, updated) : [...others, updated],
  };
}

/**
 * The collection after one tap on `outfit`: not owned, then its default stars up to 5, then not
 * owned again.
 */
export function cycleOutfit(collection: Collection, outfit: PoolOutfit): Collection {
  const owned = collection.outfits.find((o) => o.id === outfit.id);
  const others = collection.outfits.filter((o) => o.id !== outfit.id);
  const next = owned ? owned.stars + 1 : outfit.defaultStars;
  if (next > MAX_STARS) {
    return { ...collection, outfits: others };
  }
  const updated = { id: outfit.id, stars: Math.max(next, outfit.defaultStars) };
  return {
    ...collection,
    outfits: owned ? replace(collection.outfits, updated) : [...others, updated],
  };
}

function replace<T extends { id: number }>(list: T[], item: T): T[] {
  return list.map((entry) => (entry.id === item.id ? item : entry));
}
