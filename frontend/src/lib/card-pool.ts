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

/** What one kind of card effect is called, from the game's text. */
export interface EffectType {
  name: string;
  description: string;
}

/** One of a card's effects: its value at each limit break's max level, LB0 to MLB. */
export interface CardEffect {
  type: number;
  byLimitBreak: [number, number, number, number, number];
}

/** A card's unique effect, which it gains from a level. */
export interface UniqueEffect {
  level: number;
  /** The lowest limit break whose max level reaches `level`. */
  unlocksAt: number;
  /** The game's one-line summary. */
  summary: string;
  effects: { type: number; value: number }[];
}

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
  /** When it was released (Unix seconds), or `null` if not published. */
  release: number | null;
  /** The highest level at each limit break, LB0 to MLB. */
  maxLevel: [number, number, number, number, number];
  effects: CardEffect[];
  unique: UniqueEffect | null;
  /**
   * Square 256 px tile, and the card as the game lists it (384×512, in its rarity's frame), each
   * `null` until the image is uploaded.
   */
  art: { tile: string | null; card: string | null };
}

/** How pages name a card: the character, then its title, such as "Kitasan Black [Fire at My Heels]". */
export const cardDisplayName = (card: PoolCard): string =>
  card.character && card.title ? `${card.character} [${card.title}]` : card.name;

/** The five stats, in the game's order. */
export const STATS = ['speed', 'stamina', 'power', 'guts', 'wit'] as const;
export type Stat = (typeof STATS)[number];

/** Running styles, from the front. */
export const RUNNING_STYLES = ['front', 'pace', 'late', 'end'] as const;
export type RunningStyle = (typeof RUNNING_STYLES)[number];

/** Aptitudes by group: track, distance, then running style. */
export const APTITUDE_GROUPS = {
  track: ['turf', 'dirt'],
  distance: ['short', 'mile', 'medium', 'long'],
  style: [...RUNNING_STYLES],
} as const;
export type Aptitude = (typeof APTITUDE_GROUPS)[keyof typeof APTITUDE_GROUPS][number];
const APTITUDES = Object.values(APTITUDE_GROUPS).flat() as Aptitude[];

/** An aptitude grade, `S` (best) to `G`. */
export type Grade = 'S' | 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G';
const GRADES: Grade[] = ['S', 'A', 'B', 'C', 'D', 'E', 'F', 'G'];

/** A trainee at one star level. */
export interface AtStars {
  stats: Record<Stat, number>;
  aptitudes: Record<Aptitude, Grade>;
  /** Her unique skill and its level, or `null` if not published. */
  uniqueSkill: { id: number; level: number } | null;
}

/** A released uma outfit: a trainee. */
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
  /** Her running style, or `null` if not published. */
  runningStyle: RunningStyle | null;
  /** Growth bonuses in training, % by stat (0 for none). */
  growth: Record<Stat, number>;
  /** Her stats, aptitudes and unique skill at each star level from `defaultStars` up. */
  byStars: Partial<Record<number, AtStars>>;
  /** Innate skills (`unlocksAt` 0) and potential skills, with the level each unlocks at. */
  skills: { id: number; unlocksAt: number }[];
}

/** The game's UI icons: each rarity's emblem and each card type's icon, or `null` if missing. */
export interface PoolIcons {
  rarity: Record<Rarity, string | null>;
  cardType: Record<CardType, string | null>;
}

/** A skill's kind: white, gold, an outfit's unique skill, or an evolved skill. */
export type SkillKind = 'white' | 'gold' | 'unique' | 'evolved';
const SKILL_KINDS: SkillKind[] = ['white', 'gold', 'unique', 'evolved'];

/** What a spark is: blue (`stat`), pink (`aptitude`), green (`unique_skill`), or a white one. */
export type SparkType =
  'stat' | 'aptitude' | 'unique_skill' | 'skill' | 'race' | 'scenario' | 'event';
const SPARK_TYPES: SparkType[] = [
  'stat',
  'aptitude',
  'unique_skill',
  'skill',
  'race',
  'scenario',
  'event',
];

/** A spark, by its ID (which includes its star count). */
export interface PoolSpark {
  name: string;
  type: SparkType;
  stars: number;
  /** The stat a blue spark or the aptitude a pink spark raises; `null` for the others. */
  key: Stat | Aptitude | null;
  /**
   * Shared by the same spark at every star count; a unique skill spark's is its outfit's ID.
   * `null` from a pool published before groups were.
   */
  group: number | null;
}

/** The released cards and outfits of one published version. */
export interface CardPool {
  version: string;
  cards: PoolCard[];
  outfits: PoolOutfit[];
  icons: PoolIcons;
  /** Effect names by type code. */
  effectTypes: Record<number, EffectType>;
  /** Every skill's name, by skill ID. */
  skillNames: Record<number, string>;
  /** Every skill's kind, by skill ID. */
  skillKinds: Record<number, SkillKind>;
  /** Every spark, by spark ID. */
  sparks: Record<number, PoolSpark>;
  /** Each released scenario's name, by scenario ID. */
  scenarios: Record<number, string>;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === 'object' && !Array.isArray(value);

const isId = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value > 0;

const text = (value: unknown): string => (typeof value === 'string' ? value : '');

const isCount = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value >= 0;

function effect(value: unknown): CardEffect | null {
  if (!isRecord(value) || !isId(value.type)) return null;
  const values = value.by_limit_break;
  if (
    !Array.isArray(values) ||
    values.length !== MAX_LIMIT_BREAK + 1 ||
    !values.every((v) => typeof v === 'number' && Number.isFinite(v))
  ) {
    return null;
  }
  return { type: value.type, byLimitBreak: values as CardEffect['byLimitBreak'] };
}

function unique(value: unknown): UniqueEffect | null {
  if (!isRecord(value) || !isId(value.level) || !isCount(value.unlocks_at_limit_break)) {
    return null;
  }
  const effects = Array.isArray(value.effects) ? value.effects : [];
  return {
    level: value.level,
    unlocksAt: value.unlocks_at_limit_break,
    summary: text(value.summary),
    effects: effects.flatMap((e) =>
      isRecord(e) && isId(e.type) && typeof e.value === 'number' && Number.isFinite(e.value)
        ? [{ type: e.type, value: e.value }]
        : [],
    ),
  };
}

function effectTypes(value: unknown): Record<number, EffectType> {
  const types: Record<number, EffectType> = {};
  if (!isRecord(value)) return types;
  for (const [code, entry] of Object.entries(value)) {
    const id = Number(code);
    if (isId(id) && isRecord(entry) && typeof entry.name === 'string') {
      types[id] = { name: entry.name, description: text(entry.description) };
    }
  }
  return types;
}

/** An image URL: `https`, or `http` on this machine for trying the pages locally. */
const url = (value: unknown): string | null =>
  typeof value === 'string' &&
  /^(https:\/\/|http:\/\/(localhost|127\.0\.0\.1)(:\d+)?\/)/.test(value)
    ? value
    : null;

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
    release:
      typeof value.release === 'number' && Number.isSafeInteger(value.release)
        ? value.release
        : null,
    maxLevel: maxLevel as PoolCard['maxLevel'],
    effects: Array.isArray(value.effects)
      ? value.effects.map(effect).filter((e) => e !== null)
      : [],
    unique: unique(value.unique),
    art: { tile: url(art.tile), card: url(art.card) },
  };
}

const numbers = <K extends string>(
  value: unknown,
  keys: readonly K[],
): Record<K, number> | null => {
  if (!isRecord(value)) return null;
  const out = {} as Record<K, number>;
  for (const key of keys) {
    const n = value[key];
    if (typeof n !== 'number' || !Number.isFinite(n)) return null;
    out[key] = n;
  }
  return out;
};

function atStars(value: unknown): AtStars | null {
  if (!isRecord(value)) return null;
  const stats = numbers(value.stats, STATS);
  const aptitudes = isRecord(value.aptitudes) ? value.aptitudes : null;
  if (!stats || !aptitudes || !APTITUDES.every((a) => GRADES.includes(aptitudes[a] as Grade))) {
    return null;
  }
  const unique = value.unique_skill;
  return {
    stats,
    aptitudes: aptitudes as Record<Aptitude, Grade>,
    uniqueSkill:
      isRecord(unique) && isId(unique.id) && isId(unique.level)
        ? { id: unique.id, level: unique.level }
        : null,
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
    runningStyle: RUNNING_STYLES.includes(value.running_style as RunningStyle)
      ? (value.running_style as RunningStyle)
      : null,
    growth: numbers(value.growth, STATS) ?? { speed: 0, stamina: 0, power: 0, guts: 0, wit: 0 },
    byStars: Object.fromEntries(
      Object.entries(isRecord(value.by_stars) ? value.by_stars : {}).flatMap(([n, at]) => {
        const read = atStars(at);
        return read && Number.isInteger(Number(n)) ? [[Number(n), read]] : [];
      }),
    ),
    skills: (Array.isArray(value.skills) ? value.skills : []).flatMap((skill) =>
      isRecord(skill) && isId(skill.id) && isCount(skill.unlocks_at)
        ? [{ id: skill.id, unlocksAt: skill.unlocks_at }]
        : [],
    ),
  };
}

/** The entries of an object keyed by ID that `read` accepts; anything else is left out. */
function byId<T>(value: unknown, read: (entry: unknown) => T | null): Record<number, T> {
  const out: Record<number, T> = {};
  if (!isRecord(value)) return out;
  for (const [id, entry] of Object.entries(value)) {
    const found = read(entry);
    if (isId(Number(id)) && found !== null) out[Number(id)] = found;
  }
  return out;
}

const KEYS: readonly string[] = [...STATS, ...APTITUDES];

function spark(value: unknown): PoolSpark | null {
  if (!isRecord(value) || typeof value.name !== 'string' || !isCount(value.stars)) return null;
  const type = value.type as SparkType;
  if (!SPARK_TYPES.includes(type)) return null;
  const key = KEYS.includes(value.key as string) ? (value.key as Stat | Aptitude) : null;
  const group = isId(value.group) ? value.group : null;
  return { name: value.name, type, stars: value.stars, key, group };
}

function icons(value: unknown): PoolIcons {
  const ui = isRecord(value) ? value : {};
  const rarity = isRecord(ui.rarity) ? ui.rarity : {};
  const cardType = isRecord(ui.card_type) ? ui.card_type : {};
  return {
    rarity: Object.fromEntries(RARITIES.map((r) => [r, url(rarity[r])])) as PoolIcons['rarity'],
    cardType: Object.fromEntries(
      CARD_TYPES.map((t) => [t, url(cardType[t])]),
    ) as PoolIcons['cardType'],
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
    icons: icons(body.ui),
    effectTypes: effectTypes(body.effect_types),
    skillNames: byId(body.skills, (name) => (typeof name === 'string' ? name : null)),
    // Pools published before veterans were shown have no kinds, sparks or scenarios.
    skillKinds: byId(body.skill_kinds, (kind) =>
      SKILL_KINDS.includes(kind as SkillKind) ? (kind as SkillKind) : null,
    ),
    sparks: byId(body.sparks, spark),
    scenarios: byId(body.scenarios, (name) => (typeof name === 'string' ? name : null)),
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
