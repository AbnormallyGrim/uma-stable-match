/**
 * The Deck Planner's general tier list, as published to the server: every released card's score,
 * rank and tier at each limit break, per scenario. Read once per visit, like the card pool.
 */

import { ApiError, getJson, type RequestOptions } from './api';
import type { Collection } from './collection';
import {
  CARD_TYPES,
  MAX_LIMIT_BREAK,
  RARITIES,
  type CardPool,
  type CardType,
  type PoolCard,
  type Rarity,
} from './card-pool';

/** The tiers from the best. Each is a share of the card type at one limit break. */
export const TIERS = ['SS', 'S', 'A', 'B', 'C', 'D'] as const;
export type Tier = (typeof TIERS)[number];

/** A card's place at one limit break. */
export interface TierEntry {
  /** What the card adds to an average deck. */
  score: number;
  /** 1 for the best of its type at this limit break; equal scores share a rank. */
  rank: number;
  tier: Tier;
  /** Its tier before the last change of tiers, or `null` if it wasn't ranked then. */
  previousTier: Tier | null;
}

/** One card in a scenario's tier list. */
export interface TierCard {
  id: number;
  type: CardType;
  rarity: Rarity;
  /** How many skills it can hint. */
  hintSkills: number;
  /** LB0 to MLB. */
  byLimitBreak: [TierEntry, TierEntry, TierEntry, TierEntry, TierEntry];
}

/** One scenario's tier list. */
export interface ScenarioTiers {
  id: number;
  name: string;
  cards: TierCard[];
}

/** The tier lists of one published version. */
export interface TierList {
  version: string;
  /** The game data version it was ranked from. */
  gameVersion: number | null;
  scenarios: ScenarioTiers[];
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === 'object' && !Array.isArray(value);

const isId = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value > 0;

function entry(value: unknown): TierEntry | null {
  if (
    !isRecord(value) ||
    typeof value.score !== 'number' ||
    !Number.isFinite(value.score) ||
    !isId(value.rank) ||
    !TIERS.includes(value.tier as Tier)
  ) {
    return null;
  }
  const previous = value.previous_tier as Tier;
  return {
    score: value.score,
    rank: value.rank,
    tier: value.tier as Tier,
    previousTier: TIERS.includes(previous) ? previous : null,
  };
}

function card(value: unknown): TierCard | null {
  if (!isRecord(value) || !isId(value.id)) return null;
  const type = value.type as CardType;
  const rarity = value.rarity as Rarity;
  const entries = Array.isArray(value.by_limit_break) ? value.by_limit_break.map(entry) : [];
  if (
    !CARD_TYPES.includes(type) ||
    !RARITIES.includes(rarity) ||
    entries.length !== MAX_LIMIT_BREAK + 1 ||
    entries.some((e) => e === null)
  ) {
    return null;
  }
  const hints = value.hint_skills;
  return {
    id: value.id,
    type,
    rarity,
    hintSkills: typeof hints === 'number' && Number.isSafeInteger(hints) && hints >= 0 ? hints : 0,
    byLimitBreak: entries as TierCard['byLimitBreak'],
  };
}

function scenario(value: unknown): ScenarioTiers | null {
  if (!isRecord(value) || !isId(value.id) || !Array.isArray(value.cards)) return null;
  return {
    id: value.id,
    name: typeof value.name === 'string' && value.name ? value.name : `#${value.id}`,
    cards: value.cards.map(card).filter((c) => c !== null),
  };
}

/**
 * Reads a published tier list. Cards and scenarios the page can't use are left out rather than
 * failing the whole list; a body that isn't a tier list throws.
 */
export function parseTierList(body: unknown): TierList {
  if (!isRecord(body) || typeof body.version !== 'string' || !Array.isArray(body.scenarios)) {
    throw new ApiError('invalid-response', 'The tier list is not in the expected format.');
  }
  return {
    version: body.version,
    gameVersion: isId(body.game_version) ? body.game_version : null,
    scenarios: body.scenarios.map(scenario).filter((s) => s !== null),
  };
}

/** The tier list can be as large as the card pool. */
const TIER_LIST_TIMEOUT_MS = 30_000;

/**
 * Fetches the current tier list, or `null` while none is published. Throws `ApiError`, such as
 * `503 not_loaded` while the server is starting.
 */
export async function fetchTierList(options: RequestOptions = {}): Promise<TierList | null> {
  for (let attempt = 0; ; attempt++) {
    const current = await getJson<unknown>('/api/v1/deck-planner/current', options, null);
    const version = isRecord(current) ? current.tier_list : null;
    if (typeof version !== 'string') return null;
    try {
      const body = await getJson<unknown>(
        `/api/v1/deck-planner/tier-list/${encodeURIComponent(version)}`,
        { timeoutMs: TIER_LIST_TIMEOUT_MS, ...options },
        null,
      );
      return parseTierList(body);
    } catch (error) {
      // A publish landed between the two requests: ask for the new version once.
      if (attempt === 0 && error instanceof ApiError && error.code === 'not_current') continue;
      throw error;
    }
  }
}

/** What the tier list page shows: a card type in a scenario, at a limit break. */
export interface TierView {
  type: CardType;
  scenario: number;
  limitBreak: number;
}

/** Reads a view from the address's query (`type`, `scenario`, `lb`); missing parts are left out. */
export function readTierView(search: string): Partial<TierView> {
  const query = new URLSearchParams(search);
  const view: Partial<TierView> = {};
  const type = query.get('type') as CardType | null;
  if (type && CARD_TYPES.includes(type)) view.type = type;
  const scenario = Number(query.get('scenario'));
  if (isId(scenario)) view.scenario = scenario;
  const lb = query.get('lb');
  if (lb !== null && /^[0-4]$/.test(lb)) view.limitBreak = Number(lb);
  return view;
}

/** The query for a view, as `readTierView` reads it. */
export const tierViewQuery = (view: TierView): string =>
  `?${new URLSearchParams({ type: view.type, scenario: String(view.scenario), lb: String(view.limitBreak) })}`;

/** A tier list card with its card pool details. */
export interface RankedCard extends TierCard {
  card: PoolCard;
}

/** The card types the tier list has tabs for, in the pages' order. */
export const TIER_TYPES: CardType[] = CARD_TYPES;

/** Joins a scenario's cards to the card pool, leaving out any the pool doesn't have. */
export function rankedCards(scenario: ScenarioTiers, pool: CardPool): RankedCard[] {
  const byId = new Map(pool.cards.map((c) => [c.id, c]));
  return scenario.cards.flatMap((c) => {
    const found = byId.get(c.id);
    return found ? [{ ...c, card: found }] : [];
  });
}

/**
 * The poster's rows: each tier's cards of `type` and `rarities` at `limitBreak`, SSRs first, then
 * by score.
 */
export function tierRows(
  cards: RankedCard[],
  type: CardType,
  limitBreak: number,
  rarities: readonly Rarity[],
): { tier: Tier; cards: RankedCard[] }[] {
  const shown = cards.filter((c) => c.type === type && rarities.includes(c.rarity));
  return TIERS.map((tier) => ({
    tier,
    cards: shown
      .filter((c) => c.byLimitBreak[limitBreak]!.tier === tier)
      .sort(
        (a, b) =>
          RARITIES.indexOf(a.rarity) - RARITIES.indexOf(b.rarity) ||
          b.byLimitBreak[limitBreak]!.score - a.byLimitBreak[limitBreak]!.score,
      ),
  }));
}

/** What each copy adds to the score: 0 at LB0, then the gain over the copy before. */
export function copyGains(card: TierCard): number[] {
  return card.byLimitBreak.map((e, lb) =>
    lb === 0 ? 0 : e.score - card.byLimitBreak[lb - 1]!.score,
  );
}

/** The limit break whose copy adds the most, or `null` if none adds anything. */
export function biggestGain(card: TierCard): number | null {
  const gains = copyGains(card);
  let best: number | null = null;
  for (let lb = 1; lb < gains.length; lb++) {
    if (gains[lb]! > 0 && (best === null || gains[lb]! > gains[best]!)) best = lb;
  }
  return best;
}

/** A score as the page shows it: whole points. */
export const formatScore = (score: number): string => Math.round(score).toLocaleString();

/** Each owned card's limit break, by card ID. */
export const ownedLimitBreaks = (collection: Collection): Map<number, number> =>
  new Map(collection.cards.map((c) => [c.id, c.limit_break]));

/** Tiers that count as good: A or better. */
const GOOD_TIERS: readonly Tier[] = ['SS', 'S', 'A'];

/** The owned card whose copies to MLB would raise its tier the most. */
export interface Chase {
  entry: RankedCard;
  /** The player's limit break, and the card's tier there. */
  from: number;
  fromTier: Tier;
  /** The tier at MLB. */
  toTier: Tier;
}

/** What "Show my cards" sums up for the cards on the poster. */
export interface MyCardsSummary {
  /** Cards on the poster, and how many of them are owned. */
  shown: number;
  owned: number;
  /** Owned cards at A or better at the player's limit break. */
  good: number;
  chase: Chase | null;
}

/**
 * The summary for `type` and `rarities`. The duplicate to chase is the owned card below MLB whose
 * tier rises the most by MLB, then the one whose score rises the most; `null` if none rises.
 */
export function myCardsSummary(
  cards: RankedCard[],
  type: CardType,
  rarities: readonly Rarity[],
  owned: ReadonlyMap<number, number>,
): MyCardsSummary {
  const shown = cards.filter((c) => c.type === type && rarities.includes(c.rarity));
  let good = 0;
  let ownedCount = 0;
  let chase: (Chase & { jump: number; gain: number }) | null = null;
  for (const entry of shown) {
    const from = owned.get(entry.id);
    if (from === undefined) continue;
    ownedCount += 1;
    const at = entry.byLimitBreak[from]!;
    if (GOOD_TIERS.includes(at.tier)) good += 1;
    const top = entry.byLimitBreak[MAX_LIMIT_BREAK]!;
    const jump = TIERS.indexOf(at.tier) - TIERS.indexOf(top.tier);
    const gain = top.score - at.score;
    if (
      jump > 0 &&
      (chase === null || jump > chase.jump || (jump === chase.jump && gain > chase.gain))
    ) {
      chase = { entry, from, fromTier: at.tier, toTier: top.tier, jump, gain };
    }
  }
  return {
    shown: shown.length,
    owned: ownedCount,
    good,
    chase: chase && {
      entry: chase.entry,
      from: chase.from,
      fromTier: chase.fromTier,
      toTier: chase.toTier,
    },
  };
}

/**
 * How many tiers the card moved up (positive) or down (negative) at `limitBreak` since the last
 * change of tiers, or `null` if it wasn't ranked then.
 */
export function movement(card: TierCard, limitBreak: number): number | null {
  const at = card.byLimitBreak[limitBreak]!;
  return at.previousTier === null ? null : TIERS.indexOf(at.previousTier) - TIERS.indexOf(at.tier);
}

/**
 * The cards from the latest banner: those released last. None while every card was released at
 * once, as before any banner since the first publish.
 */
export function newCards(pool: CardPool): Set<number> {
  const releases = pool.cards.map((c) => c.release).filter((r) => r !== null);
  if (releases.length === 0) return new Set();
  const newest = Math.max(...releases);
  if (releases.every((r) => r === newest)) return new Set();
  return new Set(pool.cards.filter((c) => c.release === newest).map((c) => c.id));
}
