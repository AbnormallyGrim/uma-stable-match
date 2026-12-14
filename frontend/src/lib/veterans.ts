/**
 * Veterans: the player's trained umas, read from UmaDump's `trained_chara_data.json`. Each keeps
 * only what the Veterans tab shows, and only for this browser session. Also the game's rules for
 * naming a career rank and a stat's grade.
 */

import type { Aptitude, CardPool, Grade, PoolSpark, RunningStyle, Stat } from './card-pool';

/** One uma in a lineage: her outfit and her sparks (spark IDs, which include the star count). */
export interface Ancestor {
  outfitId: number;
  sparks: number[];
}

/** One of a veteran's parents, with that parent's own parents. */
export interface VeteranParent extends Ancestor {
  grandparents: Ancestor[];
}

/** A trained uma, as the Veterans tab keeps her. */
export interface Veteran extends Ancestor {
  /** Her ID in the player's list. */
  id: number;
  /** Her star level, 1 to 5. */
  stars: number;
  /** Her awakening (potential) level, 1 to 5. */
  awakening: number;
  stats: Record<Stat, number>;
  aptitudes: Record<Aptitude, Grade>;
  runningStyle: RunningStyle | null;
  /** Her career rank, counting from 1 (G); see `careerRank`. */
  rank: number;
  rankScore: number;
  scenarioId: number;
  fans: number;
  wins: number;
  /** When she was registered, as the game writes it: `YYYY-MM-DD HH:MM:SS`. */
  trainedAt: string;
  locked: boolean;
  /** Skills learned, with their level (above 1 only for her unique skill). */
  skills: { id: number; level: number }[];
  /** The support cards she trained with, in deck order. */
  deck: { id: number; limitBreak: number }[];
  /** Her parents in slot order; an empty slot is left out. */
  parents: VeteranParent[];
}

/** Where veterans are kept: session storage, dropped when the browser session ends. */
export const VETERANS_KEY = 'uma-stable-match:deck-veterans';

/** Where an older version kept trained umas, in another shape; forgotten on sight. */
export const OLD_TRAINED_KEY = 'uma-stable-match:deck-trained';

/** Keeps the veterans for this browser session only. Returns whether the browser kept them. */
export function saveVeterans(storage: Storage | undefined, veterans: Veteran[]): boolean {
  try {
    storage?.removeItem(OLD_TRAINED_KEY);
    storage?.setItem(VETERANS_KEY, JSON.stringify(veterans));
    return storage !== undefined;
  } catch {
    return false;
  }
}

/** Forgets the veterans kept this session. */
export function clearVeterans(storage: Storage | undefined): void {
  try {
    storage?.removeItem(VETERANS_KEY);
    storage?.removeItem(OLD_TRAINED_KEY);
  } catch {
    // Blocked storage holds nothing to forget.
  }
}

const looksKept = (value: unknown): value is Veteran =>
  value !== null &&
  typeof value === 'object' &&
  typeof (value as Veteran).id === 'number' &&
  typeof (value as Veteran).outfitId === 'number' &&
  typeof (value as Veteran).stats === 'object' &&
  Array.isArray((value as Veteran).sparks) &&
  Array.isArray((value as Veteran).skills) &&
  Array.isArray((value as Veteran).deck) &&
  Array.isArray((value as Veteran).parents);

/** The veterans kept this session, or none. */
export function loadVeterans(storage: Storage | undefined): Veteran[] {
  try {
    const saved = JSON.parse(storage?.getItem(VETERANS_KEY) ?? '[]') as unknown;
    return Array.isArray(saved) ? saved.filter(looksKept) : [];
  } catch {
    return [];
  }
}

/** A veteran as a parent for a deck request: her outfit and sparks, and her parents'. */
export function asParent(veteran: Veteran): {
  parent: { outfit_id: number; sparks: number[] };
  grandparents: { outfit_id: number; sparks: number[] }[];
} {
  const plain = (a: Ancestor) => ({ outfit_id: a.outfitId, sparks: a.sparks });
  return { parent: plain(veteran), grandparents: veteran.parents.map(plain) };
}

const U_LETTERS = ['UG', 'UF', 'UE', 'UD', 'UC', 'UB', 'UA', 'US'];

/** Picks a U letter and its sub-rank from steps past the start of the U ranks. */
function uRank(steps: number, perLetter: number, perSub: number): string {
  const letter = Math.min(Math.floor(steps / perLetter), U_LETTERS.length - 1);
  const sub = Math.floor((steps - letter * perLetter) / perSub);
  return U_LETTERS[letter]! + (sub > 0 ? String(Math.min(sub, 9)) : '');
}

const CAREER_RANKS = [
  'G',
  'G+',
  'F',
  'F+',
  'E',
  'E+',
  'D',
  'D+',
  'C',
  'C+',
  'B',
  'B+',
  'A',
  'A+',
  'S',
  'S+',
  'SS',
  'SS+',
];

/** The letters for a career rank (UmaDump's `rank`): 1 is G … 18 SS+, then UG, UG1 … UG9, UF … */
export function careerRank(rank: number): string {
  if (rank < 1) return CAREER_RANKS[0]!;
  if (rank <= CAREER_RANKS.length) return CAREER_RANKS[rank - 1]!;
  return uRank(rank - CAREER_RANKS.length - 1, 10, 1);
}

/** Where each stat grade below 1200 starts, highest first. */
const STAT_GRADES: [string, number][] = [
  ['SS+', 1150],
  ['SS', 1100],
  ['S+', 1050],
  ['S', 1000],
  ['A+', 900],
  ['A', 800],
  ['B+', 700],
  ['B', 600],
  ['C+', 500],
  ['C', 400],
  ['D+', 350],
  ['D', 300],
  ['E+', 250],
  ['E', 200],
  ['F+', 150],
  ['F', 100],
  ['G+', 51],
];

/** A stat's grade: G up to SS+, then from 1200 a U letter per hundred with a sub-rank per ten. */
export function statGrade(value: number): string {
  if (value >= 1200) return uRank(value - 1200, 100, 10);
  return STAT_GRADES.find(([, from]) => value >= from)?.[0] ?? 'G';
}

/** A rank or grade's colour band, for styling: `u` for the U ranks, else its letter. */
export function rankBand(letters: string): 'u' | 'ss' | 's' | 'a' | 'b' | 'c' | 'low' {
  if (letters.startsWith('U')) return 'u';
  if (letters.startsWith('SS')) return 'ss';
  const first = letters[0]!.toLowerCase();
  return first === 's' || first === 'a' || first === 'b' || first === 'c' ? first : 'low';
}

/** A spark's colour, from its type: blue, pink, green, or white for skills, races and the rest. */
export function sparkColour(spark: PoolSpark | undefined): 'blue' | 'pink' | 'green' | 'white' {
  if (spark?.type === 'stat') return 'blue';
  if (spark?.type === 'aptitude') return 'pink';
  if (spark?.type === 'unique_skill') return 'green';
  return 'white';
}

/** A spark's stars: the card pool's, or the last digit of its ID, which is how the game numbers them. */
export const sparkStars = (id: number, spark: PoolSpark | undefined): number =>
  spark?.stars ?? id % 10;

/** Her first spark of a colour, if any: an uma has one blue, one pink and at most one green. */
export function ownSpark(
  sparks: number[],
  pool: Record<number, PoolSpark>,
  colour: 'blue' | 'pink' | 'green',
): number | undefined {
  return sparks.find((id) => sparkColour(pool[id]) === colour);
}

/**
 * What she brings as a parent: her blue and pink stars added up with her parents', by what each
 * raises, most stars first.
 */
export function parentTotals(
  veteran: Veteran,
  pool: Record<number, PoolSpark>,
): { colour: 'blue' | 'pink'; spark: PoolSpark; stars: number }[] {
  const totals = new Map<string, { colour: 'blue' | 'pink'; spark: PoolSpark; stars: number }>();
  for (const id of [veteran, ...veteran.parents].flatMap((a) => a.sparks)) {
    const spark = pool[id];
    const colour = sparkColour(spark);
    if (!spark || (colour !== 'blue' && colour !== 'pink')) continue;
    const key = `${spark.type}:${spark.key ?? spark.name}`;
    const total = totals.get(key) ?? { colour, spark, stars: 0 };
    total.stars += spark.stars;
    totals.set(key, total);
  }
  return [...totals.values()].sort((a, b) => b.stars - a.stars);
}

/** How the Veterans tab can sort them. */
export const VETERAN_SORTS = ['score', 'newest', 'speed', 'stamina', 'blue'] as const;
export type VeteranSort = (typeof VETERAN_SORTS)[number];

/** The Veterans tab's search, filters and sort. Empty filters show everyone. */
export interface VeteranView {
  query: string;
  /** What her own blue spark raises. */
  blue: Stat[];
  /** What her own pink spark raises. */
  pink: Aptitude[];
  scenarios: number[];
  sort: VeteranSort;
}

/** The view with nothing filtered, best rank score first. */
export const emptyVeteranView = (): VeteranView => ({
  query: '',
  blue: [],
  pink: [],
  scenarios: [],
  sort: 'score',
});

/** The veterans `view` shows, in its order. The search matches her name, title or a skill. */
export function showVeterans(veterans: Veteran[], pool: CardPool, view: VeteranView): Veteran[] {
  const words = view.query.trim().toLocaleLowerCase();
  const outfits = new Map(pool.outfits.map((o) => [o.id, o]));
  const matches = (v: Veteran) => {
    if (words === '') return true;
    const outfit = outfits.get(v.outfitId);
    const names = [outfit?.character ?? '', outfit?.title ?? ''].concat(
      v.skills.map((s) => pool.skillNames[s.id] ?? ''),
    );
    return names.some((n) => n.toLocaleLowerCase().includes(words));
  };
  const own = (v: Veteran, colour: 'blue' | 'pink') => {
    const id = ownSpark(v.sparks, pool.sparks, colour);
    return id === undefined ? undefined : pool.sparks[id];
  };
  const blueStars = (v: Veteran) => own(v, 'blue')?.stars ?? 0;
  const order: Record<VeteranSort, (a: Veteran, b: Veteran) => number> = {
    score: (a, b) => b.rankScore - a.rankScore,
    newest: (a, b) => b.trainedAt.localeCompare(a.trainedAt),
    speed: (a, b) => b.stats.speed - a.stats.speed,
    stamina: (a, b) => b.stats.stamina - a.stats.stamina,
    blue: (a, b) => blueStars(b) - blueStars(a) || b.rankScore - a.rankScore,
  };
  return veterans
    .filter(matches)
    .filter((v) => view.blue.length === 0 || view.blue.includes(own(v, 'blue')?.key as Stat))
    .filter((v) => view.pink.length === 0 || view.pink.includes(own(v, 'pink')?.key as Aptitude))
    .filter((v) => view.scenarios.length === 0 || view.scenarios.includes(v.scenarioId))
    .slice()
    .sort((a, b) => order[view.sort](a, b) || a.id - b.id);
}
