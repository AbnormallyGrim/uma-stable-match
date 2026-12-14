/**
 * A friend's parent entered by hand: her uma, then her sparks by colour (one blue, one pink, her
 * own green and any white ones), turned into the spark IDs a lineage keeps. Only sparks the card
 * pool has are offered.
 */

import type { Aptitude, CardPool, PoolSpark, Stat } from './card-pool';
import type { Lineage } from './deck-setup';
import type { Ancestor } from './veterans';

/** One uma entered by hand. `null` and 0 are none. */
export interface HandUma {
  outfitId: number | null;
  blue: { key: Stat; stars: number } | null;
  pink: { key: Aptitude; stars: number } | null;
  /** Her own unique skill spark's stars, 0 for none. */
  green: number;
  /** White spark IDs (skills, races, scenarios, events). */
  white: number[];
}

/** A parent entered by hand, with up to two grandparents. */
export interface HandLineage {
  parent: HandUma;
  grandparents: HandUma[];
}

/** An uma with nothing entered. */
export const emptyHandUma = (outfitId: number | null = null): HandUma => ({
  outfitId,
  blue: null,
  pink: null,
  green: 0,
  white: [],
});

const WHITE_TYPES = new Set<PoolSpark['type']>(['skill', 'race', 'scenario', 'event']);

/** The spark of `type` with `key` (or, for a unique skill spark, `group`) at `stars`, if any. */
function findSpark(
  pool: CardPool,
  match: (spark: PoolSpark) => boolean,
  stars: number,
): number | undefined {
  for (const [id, spark] of Object.entries(pool.sparks)) {
    if (spark.stars === stars && match(spark)) return Number(id);
  }
  return undefined;
}

/** The star counts the pool has for a blue or pink spark raising `key`. */
export function keyStars(pool: CardPool, type: 'stat' | 'aptitude', key: string): number[] {
  return [1, 2, 3].filter(
    (n) => findSpark(pool, (s) => s.type === type && s.key === key, n) !== undefined,
  );
}

/** The star counts the pool has for `outfitId`'s unique skill spark. */
export function greenStars(pool: CardPool, outfitId: number): number[] {
  return [1, 2, 3].filter(
    (n) =>
      findSpark(pool, (s) => s.type === 'unique_skill' && s.group === outfitId, n) !== undefined,
  );
}

/** White sparks whose name contains `query`, at most `limit`, leaving out groups already taken. */
export function whiteMatches(
  pool: CardPool,
  query: string,
  taken: number[],
  limit = 8,
): { id: number; spark: PoolSpark }[] {
  const words = query.trim().toLocaleLowerCase();
  if (words === '') return [];
  const groups = new Set(taken.map((id) => pool.sparks[id]?.group ?? id));
  const found: { id: number; spark: PoolSpark }[] = [];
  for (const [key, spark] of Object.entries(pool.sparks)) {
    if (!WHITE_TYPES.has(spark.type) || groups.has(spark.group ?? Number(key))) continue;
    if (!spark.name.toLocaleLowerCase().includes(words)) continue;
    found.push({ id: Number(key), spark });
    if (found.length >= limit * 3) break;
  }
  return found
    .sort((a, b) => a.spark.name.localeCompare(b.spark.name) || a.spark.stars - b.spark.stars)
    .slice(0, limit);
}

/** `uma` as a lineage's ancestor, or `null` until her uma is picked. */
export function handAncestor(uma: HandUma, pool: CardPool): Ancestor | null {
  if (uma.outfitId === null) return null;
  const outfitId = uma.outfitId;
  const sparks: number[] = [];
  const push = (id: number | undefined) => {
    if (id !== undefined) sparks.push(id);
  };
  const { blue, pink } = uma;
  if (blue) push(findSpark(pool, (s) => s.type === 'stat' && s.key === blue.key, blue.stars));
  if (pink) push(findSpark(pool, (s) => s.type === 'aptitude' && s.key === pink.key, pink.stars));
  if (uma.green > 0) {
    push(findSpark(pool, (s) => s.type === 'unique_skill' && s.group === outfitId, uma.green));
  }
  sparks.push(...uma.white);
  return { outfitId, sparks };
}

/** A hand-entered parent as a lineage, or `null` until the parent's uma is picked. */
export function handLineage(hand: HandLineage, pool: CardPool): Lineage | null {
  const parent = handAncestor(hand.parent, pool);
  if (!parent) return null;
  const grandparents = hand.grandparents
    .slice(0, 2)
    .map((g) => handAncestor(g, pool))
    .filter((g): g is Ancestor => g !== null);
  return { parent, grandparents, veteranId: null };
}

/** An ancestor back as hand entry, to edit a hand-entered parent again. */
export function toHandUma(ancestor: Ancestor, pool: CardPool): HandUma {
  const uma = emptyHandUma(ancestor.outfitId);
  for (const id of ancestor.sparks) {
    const spark = pool.sparks[id];
    if (!spark) continue;
    if (spark.type === 'stat' && spark.key)
      uma.blue = { key: spark.key as Stat, stars: spark.stars };
    else if (spark.type === 'aptitude' && spark.key) {
      uma.pink = { key: spark.key as Aptitude, stars: spark.stars };
    } else if (spark.type === 'unique_skill') uma.green = spark.stars;
    else uma.white.push(id);
  }
  return uma;
}

/** A hand-entered lineage back as hand entry. */
export const toHandLineage = (lineage: Lineage, pool: CardPool): HandLineage => ({
  parent: toHandUma(lineage.parent, pool),
  grandparents: lineage.grandparents.map((g) => toHandUma(g, pool)),
});
