/**
 * The Deck Planner's card pool: the released support cards and uma outfits, as published to the
 * server. Read once per visit; each version is cached by the browser for good.
 */

import { ApiError, getJson, type RequestOptions } from './api';

/** A support card's type. `pal` cards are friend cards and `group` cards are group cards. */
export type CardType = 'speed' | 'stamina' | 'power' | 'guts' | 'wit' | 'pal' | 'group';

/** The card types in the order pages list them. */
export const CARD_TYPES: CardType[] = ['speed', 'stamina', 'power', 'guts', 'wit', 'pal', 'group'];

/** A support card's rarity. */
export type Rarity = 'SSR' | 'SR' | 'R';

/** The rarities from the highest. */
export const RARITIES: Rarity[] = ['SSR', 'SR', 'R'];

/** The highest limit break: four copies on top of the first, "MLB". */
export const MAX_LIMIT_BREAK = 4;

/** The highest star level an outfit can reach. */
export const MAX_STARS = 5;

/** A released support card. */
export interface PoolCard {
  id: number;
  /** The character's name, such as "Kitasan Black". */
  character: string;
  /** The card's name, such as "[Fire at My Heels] Kitasan Black". */
  name: string;
  title: string;
  type: CardType;
  rarity: Rarity;
  /** The highest level at each limit break, LB0 to MLB. */
  maxLevel: [number, number, number, number, number];
  /** Square 256 px tile and the full art, or `null` until the image is uploaded. */
  art: { tile: string | null; full: string | null };
}

/** A released uma outfit. */
export interface PoolOutfit {
  id: number;
  charaId: number;
  character: string;
  name: string;
  title: string;
  /** The star level it starts at, 1 to 3. */
  defaultStars: number;
  /** A 512 px portrait, or `null` until the image is uploaded. */
  portrait: string | null;
}

/** The released cards and outfits of one published version. */
export interface CardPool {
  version: string;
  cards: PoolCard[];
  outfits: PoolOutfit[];
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === 'object' && !Array.isArray(value);

const isId = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value > 0;

const text = (value: unknown): string => (typeof value === 'string' ? value : '');

const url = (value: unknown): string | null =>
  typeof value === 'string' && /^https:\/\//.test(value) ? value : null;

function card(value: unknown): PoolCard | null {
  if (!isRecord(value) || !isId(value.id)) return null;
  const type = value.type as CardType;
  const rarity = value.rarity as Rarity;
  const maxLevel = value.max_level;
  if (
    !CARD_TYPES.includes(type) ||
    !RARITIES.includes(rarity) ||
    !Array.isArray(maxLevel) ||
    maxLevel.length !== MAX_LIMIT_BREAK + 1 ||
    !maxLevel.every(isId)
  ) {
    return null;
  }
  const art = isRecord(value.art) ? value.art : {};
  return {
    id: value.id,
    character: text(value.character),
    name: text(value.name),
    title: text(value.title),
    type,
    rarity,
    maxLevel: maxLevel as PoolCard['maxLevel'],
    art: { tile: url(art.tile), full: url(art.full) },
  };
}

function outfit(value: unknown): PoolOutfit | null {
  if (!isRecord(value) || !isId(value.id) || !isId(value.chara_id)) return null;
  const stars = value.default_stars;
  if (typeof stars !== 'number' || !Number.isInteger(stars) || stars < 1 || stars > MAX_STARS) {
    return null;
  }
  return {
    id: value.id,
    charaId: value.chara_id,
    character: text(value.character),
    name: text(value.name),
    title: text(value.title),
    defaultStars: stars,
    portrait: url(value.portrait),
  };
}

/**
 * Reads a published card pool. Entries the page can't use are left out rather than failing the
 * whole pool; a body that isn't a card pool throws.
 */
export function parseCardPool(body: unknown): CardPool {
  if (
    !isRecord(body) ||
    typeof body.version !== 'string' ||
    !Array.isArray(body.cards) ||
    !Array.isArray(body.outfits)
  ) {
    throw new ApiError('invalid-response', 'The card pool is not in the expected format.');
  }
  return {
    version: body.version,
    cards: body.cards.map(card).filter((c) => c !== null),
    outfits: body.outfits.map(outfit).filter((o) => o !== null),
  };
}

/** The card pool can take longer than other requests: it holds every released card. */
const CARD_POOL_TIMEOUT_MS = 30_000;

/**
 * Fetches the current card pool, or `null` while none is published. Throws `ApiError`, such as
 * `503 not_loaded` while the server is starting.
 */
export async function fetchCardPool(options: RequestOptions = {}): Promise<CardPool | null> {
  for (let attempt = 0; ; attempt++) {
    const current = await getJson<unknown>('/api/v1/deck-planner/current', options, null);
    const version = isRecord(current) ? current.card_pool : null;
    if (typeof version !== 'string') return null;
    try {
      const body = await getJson<unknown>(
        `/api/v1/deck-planner/card-pool/${encodeURIComponent(version)}`,
        { timeoutMs: CARD_POOL_TIMEOUT_MS, ...options },
        null,
      );
      return parseCardPool(body);
    } catch (error) {
      // A publish landed between the two requests: ask for the new version once.
      if (attempt === 0 && error instanceof ApiError && error.code === 'not_current') continue;
      throw error;
    }
  }
}
