/**
 * Reads the files UmaDump saves, in the browser. Only the fields listed in the frontend README are
 * read; everything else in the files (player IDs, race results, titles, memo) is ignored and never
 * kept.
 */

import type { Aptitude, Grade, RunningStyle, Stat } from './card-pool';
import type { OwnedCard, OwnedOutfit } from './collection';
import type { Ancestor, Veteran, VeteranParent } from './veterans';

/** The UmaDump files the import reads. */
export const UMADUMP_FILES = [
  'support_card_data.json',
  'card_data.json',
  'trained_chara_data.json',
] as const;

/** One of the files the import reads. */
export type UmaDumpFile = (typeof UMADUMP_FILES)[number];

/** Where to get UmaDump. */
export const UMADUMP_URL = 'https://werseter.github.io/umadump/';

/** A file that couldn't be read. */
export class UmaDumpError extends Error {
  readonly file: UmaDumpFile;
  readonly reason: 'not-json' | 'not-umadump' | 'incomplete';

  constructor(file: UmaDumpFile, reason: UmaDumpError['reason']) {
    super(`${file}: ${reason}`);
    this.name = 'UmaDumpError';
    this.file = file;
    this.reason = reason;
  }
}

type Row = Record<string, unknown>;

const isRow = (value: unknown): value is Row =>
  value !== null && typeof value === 'object' && !Array.isArray(value);

const isInt = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value);

/** Whether `name` is one of the files the import reads. */
export function isUmaDumpFile(name: string): name is UmaDumpFile {
  return (UMADUMP_FILES as readonly string[]).includes(name);
}

function rows(file: UmaDumpFile, json: string, fields: string[]): Row[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(json);
  } catch {
    throw new UmaDumpError(file, 'not-json');
  }
  if (
    !Array.isArray(parsed) ||
    !parsed.every((r) => isRow(r) && fields.every((f) => isInt(r[f])))
  ) {
    throw new UmaDumpError(file, 'not-umadump');
  }
  return parsed as Row[];
}

/** `support_card_data.json`: every owned card with its limit break and level. */
export function readCards(json: string): OwnedCard[] {
  const file = 'support_card_data.json';
  return rows(file, json, ['support_card_id', 'limit_break_count']).map((row) => {
    const extra = row.extra_data;
    // Every owned card has a level, so a missing one means a broken file.
    if (!isRow(extra) || !isInt(extra.level)) {
      throw new UmaDumpError(file, 'incomplete');
    }
    return {
      id: row.support_card_id as number,
      limit_break: row.limit_break_count as number,
      level: extra.level,
    };
  });
}

/** `card_data.json`: every owned outfit; `rarity` is its star level. */
export function readOutfits(json: string): OwnedOutfit[] {
  return rows('card_data.json', json, ['card_id', 'rarity']).map((row) => ({
    id: row.card_id as number,
    stars: row.rarity as number,
  }));
}

function sparks(value: unknown): number[] {
  if (!Array.isArray(value)) return [];
  return value
    .filter(isRow)
    .map((f) => f.factor_id)
    .filter((id): id is number => isInt(id) && id !== 0);
}

/** UmaDump's aptitude fields, by the aptitude each holds (1 is G … 8 is S). */
const APTITUDE_FIELDS: Record<Aptitude, string> = {
  turf: 'proper_ground_turf',
  dirt: 'proper_ground_dirt',
  short: 'proper_distance_short',
  mile: 'proper_distance_mile',
  medium: 'proper_distance_middle',
  long: 'proper_distance_long',
  front: 'proper_running_style_nige',
  pace: 'proper_running_style_senko',
  late: 'proper_running_style_sashi',
  end: 'proper_running_style_oikomi',
};
const GRADES_FROM_G: Grade[] = ['G', 'F', 'E', 'D', 'C', 'B', 'A', 'S'];

/** UmaDump's stat fields, by stat. */
const STAT_FIELDS: Record<Stat, string> = {
  speed: 'speed',
  stamina: 'stamina',
  power: 'power',
  guts: 'guts',
  wit: 'wiz',
};

/** UmaDump's whole-number fields a veteran needs, past her IDs. */
const VETERAN_FIELDS = [
  'rarity',
  'talent_level',
  'rank',
  'rank_score',
  'scenario_id',
  'running_style',
  'fans',
  'wins',
  ...Object.values(STAT_FIELDS),
  ...Object.values(APTITUDE_FIELDS),
];

/** Her parents (slots 10 and 20) with theirs (11 and 12 under 10, 21 and 22 under 20). */
function parents(value: unknown): VeteranParent[] {
  const slots = new Map<number, Ancestor>();
  for (const slot of Array.isArray(value) ? value.filter(isRow) : []) {
    if (isInt(slot.position_id) && isInt(slot.card_id) && slot.card_id !== 0) {
      slots.set(slot.position_id, {
        outfitId: slot.card_id,
        sparks: sparks(slot.factor_info_array),
      });
    }
  }
  return [10, 20].flatMap((at) => {
    const parent = slots.get(at);
    if (!parent) return [];
    const grandparents = [at + 1, at + 2].flatMap((g) => slots.get(g) ?? []);
    return [{ ...parent, grandparents }];
  });
}

const STYLES_FROM_1: RunningStyle[] = ['front', 'pace', 'late', 'end'];
const TIME = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/;
const list = (value: unknown): Row[] => (Array.isArray(value) ? value.filter(isRow) : []);

/**
 * `trained_chara_data.json`: each veteran, keeping only what the Veterans tab shows. Race
 * results, titles, epithets, memos and player IDs are dropped here, before anything is stored.
 */
export function readVeterans(json: string): Veteran[] {
  const file = 'trained_chara_data.json';
  return rows(file, json, ['trained_chara_id', 'card_id']).map((row) => {
    if (!VETERAN_FIELDS.every((f) => isInt(row[f]))) {
      throw new UmaDumpError(file, 'incomplete');
    }
    const int = (field: string) => row[field] as number;
    const grade = (field: string) =>
      GRADES_FROM_G[Math.min(Math.max(int(field), 1), GRADES_FROM_G.length) - 1]!;
    const time = row.register_time;
    return {
      id: int('trained_chara_id'),
      outfitId: int('card_id'),
      stars: int('rarity'),
      awakening: int('talent_level'),
      stats: Object.fromEntries(
        Object.entries(STAT_FIELDS).map(([stat, field]) => [stat, int(field)]),
      ) as Record<Stat, number>,
      aptitudes: Object.fromEntries(
        Object.entries(APTITUDE_FIELDS).map(([key, field]) => [key, grade(field)]),
      ) as Record<Aptitude, Grade>,
      runningStyle: STYLES_FROM_1[int('running_style') - 1] ?? null,
      rank: int('rank'),
      rankScore: int('rank_score'),
      scenarioId: int('scenario_id'),
      fans: int('fans'),
      wins: int('wins'),
      trainedAt: typeof time === 'string' && TIME.test(time) ? time : '',
      locked: row.is_locked === 1,
      skills: list(row.skill_array).flatMap((s) =>
        isInt(s.skill_id) && s.skill_id !== 0
          ? [{ id: s.skill_id, level: isInt(s.level) ? s.level : 1 }]
          : [],
      ),
      deck: list(row.support_card_list)
        .filter((c) => isInt(c.support_card_id) && c.support_card_id !== 0)
        .sort((a, b) => (isInt(a.position) && isInt(b.position) ? a.position - b.position : 0))
        .map((c) => ({
          id: c.support_card_id as number,
          limitBreak: isInt(c.limit_break_count) ? c.limit_break_count : 0,
        })),
      sparks: sparks(row.factor_info_array),
      parents: parents(row.succession_chara_array),
    };
  });
}

/** The collection page's tabs. */
export type CollectionTab = 'cards' | 'outfits' | 'veterans';

/** The UmaDump file each tab reads; a tab reads no other. */
export const TAB_FILES: Record<CollectionTab, UmaDumpFile> = {
  cards: 'support_card_data.json',
  outfits: 'card_data.json',
  veterans: 'trained_chara_data.json',
};

/**
 * What a tab does with the files dropped on it: reads the one it takes (skipping the rest), or says
 * where a single file belongs, that it isn't used, or that none of several is its file.
 */
export type FileChoice =
  | { kind: 'read'; index: number; skipped: string[] }
  | { kind: 'elsewhere'; name: string; tab: CollectionTab }
  | { kind: 'unused'; name: string }
  | { kind: 'none' };

/** Picks the file `tab` reads among the dropped files' `names`, by name alone. */
export function chooseFile(tab: CollectionTab, names: string[]): FileChoice {
  const index = names.indexOf(TAB_FILES[tab]);
  if (index >= 0) {
    return { kind: 'read', index, skipped: names.filter((_, i) => i !== index) };
  }
  if (names.length !== 1) return { kind: 'none' };
  const name = names[0]!;
  const other = (Object.keys(TAB_FILES) as CollectionTab[]).find((t) => TAB_FILES[t] === name);
  return other ? { kind: 'elsewhere', name, tab: other } : { kind: 'unused', name };
}
