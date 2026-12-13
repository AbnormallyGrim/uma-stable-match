/**
 * Reads the files UmaDump saves, in the browser. Only the fields listed in the frontend README are
 * read; everything else in the files (player ID, dates, race results, memo) is ignored and never
 * kept.
 */

import type { OwnedCard, OwnedOutfit } from './collection';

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

/** One uma in a lineage: its outfit and its sparks, each spark ID with its star count. */
export interface Ancestor {
  outfit_id: number;
  sparks: number[];
}

/** A trained uma the player can pick as a parent, with its own parents. */
export interface TrainedUma {
  /** Its ID in the player's list. */
  id: number;
  lineage: { parent: Ancestor; grandparents: Ancestor[] };
}

/** What a set of UmaDump files held. A part is `null` when its file wasn't given. */
export interface UmaDump {
  cards: OwnedCard[] | null;
  outfits: OwnedOutfit[] | null;
  trained: TrainedUma[] | null;
}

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

/**
 * `trained_chara_data.json`: each trained uma with its sparks, and its own parents in slot order
 * (`position_id` 10, then 20). A parent with `card_id` 0 is an empty slot.
 */
export function readTrained(json: string): TrainedUma[] {
  return rows('trained_chara_data.json', json, ['trained_chara_id', 'card_id']).map((row) => {
    const parents = (Array.isArray(row.succession_chara_array) ? row.succession_chara_array : [])
      .filter(isRow)
      .filter((p) => isInt(p.card_id) && p.card_id !== 0 && isInt(p.position_id))
      .sort((a, b) => (a.position_id as number) - (b.position_id as number));
    return {
      id: row.trained_chara_id as number,
      lineage: {
        parent: { outfit_id: row.card_id as number, sparks: sparks(row.factor_info_array) },
        grandparents: parents.map((p) => ({
          outfit_id: p.card_id as number,
          sparks: sparks(p.factor_info_array),
        })),
      },
    };
  });
}

/**
 * Reads the UmaDump files among `files`, by name. Other files are ignored. Throws `UmaDumpError`
 * for the first file that can't be read.
 */
export function readUmaDump(files: { name: string; text: string }[]): UmaDump {
  const found = new Map(files.filter((f) => isUmaDumpFile(f.name)).map((f) => [f.name, f.text]));
  const read = <T>(name: UmaDumpFile, reader: (json: string) => T): T | null => {
    const text = found.get(name);
    return text === undefined ? null : reader(text);
  };
  return {
    cards: read('support_card_data.json', readCards),
    outfits: read('card_data.json', readOutfits),
    trained: read('trained_chara_data.json', readTrained),
  };
}

/** Where trained umas are kept: session storage, dropped when the browser session ends. */
export const TRAINED_KEY = 'uma-stable-match:deck-trained';

/** Keeps the trained umas for this browser session only. */
export function saveTrained(storage: Storage | undefined, trained: TrainedUma[]): void {
  try {
    storage?.setItem(TRAINED_KEY, JSON.stringify(trained));
  } catch {
    // Without storage, the setup page asks for the file again.
  }
}

/** The trained umas kept this session, or none. */
export function loadTrained(storage: Storage | undefined): TrainedUma[] {
  try {
    const saved = JSON.parse(storage?.getItem(TRAINED_KEY) ?? '[]') as unknown;
    return Array.isArray(saved) ? (saved as TrainedUma[]) : [];
  } catch {
    return [];
  }
}
