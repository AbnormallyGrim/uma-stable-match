/**
 * A deck plan's setup: the trainee, what she's training for, the scenario and her parents, kept
 * for this browser session only (`sessionStorage`), like the veterans it's picked from. Built into
 * a deck request with the collection and sent to `/api/v1/deck`; the CMs it can aim at come from
 * `/api/v1/cms`. The site words the deck's reason, assumption and not-modelled codes itself.
 */

import { ApiError, getChecked, postChecked, type RequestOptions } from './api';
import {
  MAX_STARS,
  RUNNING_STYLES,
  STATS,
  type CardPool,
  type RunningStyle,
  type Stat,
} from './card-pool';
import { checkCollection, type Collection } from './collection';
import { t } from './i18n';
import { describeError, type ErrorMessage } from './states';
import type { Ancestor, Veteran } from './veterans';

/** Where the web app asks for a deck. */
export const DECK_PATH = '/api/v1/deck';

/** Where the web app reads the CMs a deck can aim at. */
export const CMS_PATH = '/api/v1/cms';

/** Where the setup is kept for the browser session. */
export const DECK_SETUP_KEY = 'uma-stable-match:deck-setup';

/** How long to wait for a deck: past the server's own 25 seconds. */
export const DECK_TIMEOUT_MS = 30_000;

/** A CM role besides racing to win. A runaway must be a front runner. */
export type Role = 'runaway' | 'debuffer';

/** A Team Trials race. */
export type TeamTrialsRace = 'sprint' | 'mile' | 'medium' | 'long' | 'dirt';

/** A race distance. */
export type Distance = 'short' | 'mile' | 'medium' | 'long';

/** A race surface. */
export type Surface = 'turf' | 'dirt';

/** What she's training for. Each goal keeps only its own inputs. */
export type Goal =
  | { kind: 'cm'; cmId: string | null; runningStyle: RunningStyle; role: Role | null }
  | { kind: 'team-trials'; race: TeamTrialsRace; runningStyle: RunningStyle }
  | {
      kind: 'own';
      stats: Record<Stat, number>;
      runningStyle: RunningStyle;
      distance: Distance;
      surface: Surface;
    };

/** A parent and her own parents, from a veteran (`veteranId`) or entered by hand. */
export interface Lineage {
  parent: Ancestor;
  /** Up to two. */
  grandparents: Ancestor[];
  veteranId: number | null;
}

/** Everything the setup page asks for. `null` is not picked yet. */
export interface DeckSetup {
  outfitId: number | null;
  stars: number | null;
  scenarioId: number | null;
  goal: Goal;
  /** Up to two. */
  parents: Lineage[];
}

/** A setup with nothing picked. */
export const emptySetup = (): DeckSetup => ({
  outfitId: null,
  stars: null,
  scenarioId: null,
  goal: { kind: 'cm', cmId: null, runningStyle: 'pace', role: null },
  parents: [],
});

/** The setup kept this session, or an empty one when there's none or it can't be read. */
export function loadSetup(storage: Storage | undefined): DeckSetup {
  try {
    const saved = JSON.parse(storage?.getItem(DECK_SETUP_KEY) ?? 'null') as unknown;
    return looksLikeSetup(saved) ? saved : emptySetup();
  } catch {
    return emptySetup();
  }
}

/** Keeps `setup` for this browser session. Returns `false` when storage is full or blocked. */
export function saveSetup(storage: Storage | undefined, setup: DeckSetup): boolean {
  try {
    if (!storage) return false;
    storage.setItem(DECK_SETUP_KEY, JSON.stringify(setup));
    return true;
  } catch {
    return false;
  }
}

/** Forgets the setup kept this session. */
export function clearSetup(storage: Storage | undefined): void {
  try {
    storage?.removeItem(DECK_SETUP_KEY);
  } catch {
    // Blocked storage holds nothing to forget.
  }
}

const isInt = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value);
const intOrNull = (value: unknown) => value === null || isInt(value);
const isAncestor = (value: unknown): value is Ancestor =>
  isRecord(value) &&
  isInt(value.outfitId) &&
  Array.isArray(value.sparks) &&
  value.sparks.every(isInt);

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

// Only a setup this version wrote is used; anything else starts over.
function looksLikeSetup(value: unknown): value is DeckSetup {
  if (!isRecord(value) || !isRecord(value.goal) || !Array.isArray(value.parents)) return false;
  const kind = value.goal.kind;
  return (
    intOrNull(value.outfitId) &&
    intOrNull(value.stars) &&
    intOrNull(value.scenarioId) &&
    (kind === 'cm' || kind === 'team-trials' || kind === 'own') &&
    value.parents.every(
      (l) =>
        isRecord(l) &&
        isAncestor(l.parent) &&
        Array.isArray(l.grandparents) &&
        l.grandparents.every(isAncestor) &&
        intOrNull(l.veteranId),
    )
  );
}

/** One uma in a deck request's lineage. */
export interface RequestAncestor {
  outfit_id: number;
  sparks: number[];
}

/** A deck request's target. */
export type RequestTarget =
  | { mode: 'cm'; cm_id: string; running_style: RunningStyle; role?: Role }
  | {
      mode: 'manual';
      stats: Record<Stat, number>;
      running_style: RunningStyle;
      distance: Distance;
      surface: Surface;
    };

/** The body of a deck request. */
export interface DeckRequest {
  outfit_id: number;
  stars: number;
  scenario_id: number;
  target: RequestTarget;
  parents: { parent: RequestAncestor; grandparents: RequestAncestor[] }[];
  collection: Collection;
}

/** What a setup still needs before a deck can be built. */
export type SetupGap = 'trainee' | 'scenario' | 'cm' | 'team-trials';

/** The highest stat a target may ask for. */
export const MAX_STAT = 2000;

/** Spark types an uma has at most one of. */
const ONE_PER_UMA = ['stat', 'aptitude', 'unique_skill'] as const;

/** Which uma in the lineage: a parent slot, and a grandparent under it. */
export interface Where {
  parent: number;
  grandparent?: number;
}

/**
 * Something in the setup a deck request would be turned away for. The same rules the server
 * checks, so a request known to fail is never sent; the page words each kind.
 */
export type SetupProblem =
  | { kind: 'unknown-trainee' }
  | { kind: 'bad-stars'; min: number }
  | { kind: 'unknown-scenario' }
  | { kind: 'runaway-style' }
  | { kind: 'stat-out-of-range'; stat: Stat }
  | { kind: 'parent-is-trainee'; parent: number }
  | { kind: 'same-parents'; parent: number }
  | { kind: 'unknown-uma'; at: Where }
  | { kind: 'unknown-spark' | 'repeated-spark' | 'not-own-unique'; at: Where; id: number }
  | { kind: 'too-many-sparks'; at: Where; type: (typeof ONE_PER_UMA)[number] };

/**
 * Everything in `setup` the server would refuse, checked against the card pool: the trainee and
 * her stars, the scenario, the goal, and each parent and grandparent with their sparks. Only the
 * first two parents and their first two grandparents count, as only they are sent.
 */
export function setupProblems(setup: DeckSetup, pool: CardPool): SetupProblem[] {
  const problems: SetupProblem[] = [];
  const outfits = new Map(pool.outfits.map((o) => [o.id, o]));
  if (setup.outfitId !== null) {
    const trainee = outfits.get(setup.outfitId);
    if (!trainee) problems.push({ kind: 'unknown-trainee' });
    else if (
      setup.stars !== null &&
      (setup.stars < trainee.defaultStars || setup.stars > MAX_STARS)
    ) {
      problems.push({ kind: 'bad-stars', min: trainee.defaultStars });
    }
  }
  if (setup.scenarioId !== null && !Object.hasOwn(pool.scenarios, setup.scenarioId)) {
    problems.push({ kind: 'unknown-scenario' });
  }
  const goal = setup.goal;
  if (goal.kind === 'cm' && goal.role === 'runaway' && goal.runningStyle !== 'front') {
    problems.push({ kind: 'runaway-style' });
  }
  if (goal.kind === 'own') {
    for (const stat of STATS) {
      const value = goal.stats[stat];
      if (!Number.isSafeInteger(value) || value < 0 || value > MAX_STAT) {
        problems.push({ kind: 'stat-out-of-range', stat });
      }
    }
  }

  const chara = (outfitId: number | null) =>
    outfitId === null ? undefined : outfits.get(outfitId)?.charaId;
  const traineeChara = chara(setup.outfitId);
  const parents = setup.parents.slice(0, 2);
  parents.forEach((lineage, i) => {
    const parentChara = chara(lineage.parent.outfitId);
    if (parentChara !== undefined && parentChara === traineeChara) {
      problems.push({ kind: 'parent-is-trainee', parent: i });
    }
    if (
      parentChara !== undefined &&
      parents.slice(0, i).some((other) => chara(other.parent.outfitId) === parentChara)
    ) {
      problems.push({ kind: 'same-parents', parent: i });
    }
    checkUma(lineage.parent, { parent: i }, pool, problems);
    lineage.grandparents.slice(0, 2).forEach((g, j) => {
      checkUma(g, { parent: i, grandparent: j }, pool, problems);
    });
  });
  return problems;
}

function checkUma(uma: Ancestor, at: Where, pool: CardPool, problems: SetupProblem[]): void {
  if (!pool.outfits.some((o) => o.id === uma.outfitId)) {
    problems.push({ kind: 'unknown-uma', at });
  }
  const perType = new Map<string, number>();
  const groups = new Set<number>();
  for (const id of uma.sparks) {
    const spark = pool.sparks[id];
    if (!spark) {
      problems.push({ kind: 'unknown-spark', at, id });
      continue;
    }
    perType.set(spark.type, (perType.get(spark.type) ?? 0) + 1);
    // An older pool has no groups: the server still checks these two.
    if (spark.group === null) continue;
    if (groups.has(spark.group)) problems.push({ kind: 'repeated-spark', at, id });
    groups.add(spark.group);
    if (spark.type === 'unique_skill' && spark.group !== uma.outfitId) {
      problems.push({ kind: 'not-own-unique', at, id });
    }
  }
  for (const type of ONE_PER_UMA) {
    if ((perType.get(type) ?? 0) > 1) problems.push({ kind: 'too-many-sparks', at, type });
  }
}

/** A veteran as a parent: her outfit and sparks, and her own parents as grandparents. */
export const lineageOf = (veteran: Veteran): Lineage => ({
  parent: { outfitId: veteran.outfitId, sparks: [...veteran.sparks] },
  grandparents: veteran.parents
    .slice(0, 2)
    .map((g) => ({ outfitId: g.outfitId, sparks: [...g.sparks] })),
  veteranId: veteran.id,
});

/**
 * `setup` with `lineage` as parent `slot` (0 or 1). Parents have no gaps, so a pick for the second
 * slot while the first is empty fills the first.
 */
export function withParent(setup: DeckSetup, slot: number, lineage: Lineage): DeckSetup {
  const parents = setup.parents.slice(0, 2);
  parents[Math.min(slot, parents.length)] = lineage;
  return { ...setup, parents };
}

/** `setup` without parent `slot`; the other parent becomes parent 1. */
export const withoutParent = (setup: DeckSetup, slot: number): DeckSetup => ({
  ...setup,
  parents: setup.parents.filter((_, i) => i !== slot),
});

/** The slot "Use as a parent" fills: the first free one, or else the second. */
export const freeParentSlot = (setup: DeckSetup): number => Math.min(setup.parents.length, 1);

/**
 * What picking `lineage` as parent `slot` would get wrong: the setup's problems about that parent
 * and her grandparents, and the two parents being the same uma.
 */
export function pickProblems(
  setup: DeckSetup,
  slot: number,
  lineage: Lineage,
  pool: CardPool,
): SetupProblem[] {
  const at = Math.min(slot, setup.parents.length, 1);
  return setupProblems(withParent(setup, slot, lineage), pool).filter((p) => {
    if (p.kind === 'same-parents') return true;
    if ('parent' in p) return p.parent === at;
    return 'at' in p && p.at.parent === at;
  });
}

/**
 * The deck request for `setup` and the player's collection, or what the setup still needs and
 * what's wrong with it. Collection entries the card pool doesn't accept are left out, as the
 * collection page does.
 */
export function deckRequest(
  setup: DeckSetup,
  collection: Collection,
  pool: CardPool,
): { request: DeckRequest } | { missing: SetupGap[]; problems: SetupProblem[] } {
  const missing: SetupGap[] = [];
  if (setup.outfitId === null || setup.stars === null) missing.push('trainee');
  if (setup.scenarioId === null) missing.push('scenario');
  const target = requestTarget(setup.goal, missing);
  const problems = setupProblems(setup, pool);
  if (missing.length > 0 || problems.length > 0 || target === null) return { missing, problems };
  const plain = (a: Ancestor): RequestAncestor => ({ outfit_id: a.outfitId, sparks: a.sparks });
  return {
    request: {
      outfit_id: setup.outfitId!,
      stars: setup.stars!,
      scenario_id: setup.scenarioId!,
      target,
      parents: setup.parents.slice(0, 2).map((l) => ({
        parent: plain(l.parent),
        grandparents: l.grandparents.slice(0, 2).map(plain),
      })),
      collection: checkCollection(collection, pool).collection,
    },
  };
}

function requestTarget(goal: Goal, missing: SetupGap[]): RequestTarget | null {
  switch (goal.kind) {
    case 'cm': {
      if (goal.cmId === null) {
        missing.push('cm');
        return null;
      }
      const target: RequestTarget = {
        mode: 'cm',
        cm_id: goal.cmId,
        running_style: goal.runningStyle,
      };
      if (goal.role !== null) target.role = goal.role;
      return target;
    }
    case 'team-trials':
      // Deck requests have no Team Trials target yet.
      missing.push('team-trials');
      return null;
    case 'own':
      return {
        mode: 'manual',
        stats: goal.stats,
        running_style: goal.runningStyle,
        distance: goal.distance,
        surface: goal.surface,
      };
  }
}

/** A running style or role a CM has data for. */
export type CmStyle = RunningStyle | Role;

/** A CM a deck can aim at. */
export interface CmChoice {
  cmId: string;
  course: string;
  /** Ground, weather, season and mood, in English as the server sends them. */
  conditions: string;
  /** The day its data was captured up to, `YYYY-MM-DD`. */
  window: string;
  styles: CmStyle[];
}

/** The statline a new "own stats" goal starts from. */
export const DEFAULT_OWN_STATS: Record<Stat, number> = {
  speed: 1200,
  stamina: 800,
  power: 1000,
  guts: 400,
  wit: 800,
};

/** A fresh goal of `kind`, keeping the running style already picked. */
export function newGoal(kind: Goal['kind'], runningStyle: RunningStyle): Goal {
  switch (kind) {
    case 'cm':
      return { kind, cmId: null, runningStyle, role: null };
    case 'team-trials':
      return { kind, race: 'medium', runningStyle };
    case 'own':
      return {
        kind,
        stats: { ...DEFAULT_OWN_STATS },
        runningStyle,
        distance: 'medium',
        surface: 'turf',
      };
  }
}

/**
 * A CM goal fitted to the CMs on offer: an unknown or unpicked CM becomes the newest, and a running
 * style or role the CM has no builds for gives way. Other goals are returned as they are.
 */
export function fitGoal(goal: Goal, cms: CmChoice[]): Goal {
  if (goal.kind !== 'cm') return goal;
  const cm = cms.find((c) => c.cmId === goal.cmId) ?? cms[0];
  if (!cm) return goal;
  const styles = RUNNING_STYLES.filter((s) => cm.styles.includes(s));
  const first = styles[0];
  const runningStyle =
    first === undefined || styles.includes(goal.runningStyle) ? goal.runningStyle : first;
  const role =
    goal.role !== null &&
    cm.styles.includes(goal.role) &&
    (goal.role !== 'runaway' || runningStyle === 'front')
      ? goal.role
      : null;
  return { kind: 'cm', cmId: cm.cmId, runningStyle, role };
}

const CM_STYLES: readonly string[] = ['front', 'pace', 'late', 'end', 'runaway', 'debuffer'];

/**
 * The CMs a deck can aim at, newest first, leaving out any entry it can't read. Throws `ApiError`.
 */
export async function fetchCms(options: RequestOptions = {}): Promise<CmChoice[]> {
  const body = await getChecked<unknown>(CMS_PATH, options);
  const cms = isRecord(body) && Array.isArray(body.cms) ? body.cms : null;
  if (cms === null) {
    throw new ApiError('invalid-response', 'The server sent an unexpected response.');
  }
  return cms.filter(isRecord).flatMap((cm) => {
    const { cm_id, course, conditions, window, styles } = cm;
    if (
      typeof cm_id !== 'string' ||
      typeof course !== 'string' ||
      typeof conditions !== 'string' ||
      typeof window !== 'string' ||
      !Array.isArray(styles)
    ) {
      return [];
    }
    const known = styles.filter((s): s is CmStyle => CM_STYLES.includes(s as string));
    return [{ cmId: cm_id, course, conditions, window, styles: known }];
  });
}

/** Why a card is in the deck: a code and its numbers. The site words each code. */
export type Reason =
  | { code: 'adds_stat'; stat: Stat; amount: number }
  | { code: 'saves_rests'; turns: number }
  | { code: 'rainbows'; share: number }
  | { code: 'cm_skills'; count: number }
  | { code: 'borrowed' };

/** A code the server sent, with whatever numbers it has. Unknown codes get a fallback. */
export interface Coded {
  code: string;
  [field: string]: unknown;
}

/** One card in a built deck. */
export interface DeckPick {
  id: number;
  limit_break: number;
  level: number;
  borrowed: boolean;
  value_added: number;
  adds: Record<Stat, number>;
  rainbow_share: number;
  reasons: (Reason | Coded)[];
}

/** A built deck, as the server answers. */
export interface Deck {
  version: number;
  revision: string;
  deck: DeckPick[];
  plan: {
    trainings: Record<Stat, number>;
    summer: Record<Stat, number>;
    rainbow_turns: Record<Stat, number>;
    rests: number;
    skill_points: number;
  };
  target: Record<Stat, number>;
  final_stats: { name: 'bad' | 'typical' | 'good'; stats: Record<Stat, number> }[];
  hint_skills: number[];
  event_skills: number[];
  cm?: {
    cm_id: string;
    course: string;
    uma_builds: number;
    style_builds: number;
    skills: { id: number; weight: number; chance: number }[];
    skill_value: number;
  };
  value: number;
  assumptions: Coded[];
  not_modelled: Coded[];
}

/**
 * Builds the deck for `request`, through the human check. Throws `ApiError`: a `422` carries the
 * setup's problems (`deckProblems`).
 */
export async function buildDeck(request: DeckRequest, options: RequestOptions = {}): Promise<Deck> {
  const body = await postChecked<unknown>(DECK_PATH, request, {
    timeoutMs: DECK_TIMEOUT_MS,
    ...options,
  });
  if (
    !isRecord(body) ||
    !Array.isArray(body.deck) ||
    !Array.isArray(body.final_stats) ||
    !Array.isArray(body.assumptions) ||
    !Array.isArray(body.not_modelled)
  ) {
    throw new ApiError('invalid-response', 'The server sent an unexpected response.');
  }
  return body as unknown as Deck;
}

/** The setup's problems from a deck request's `422`, in English as the server sends them. */
export function deckProblems(error: unknown): string[] {
  if (!(error instanceof ApiError) || error.status !== 422 || !isRecord(error.body)) return [];
  const problems = error.body.problems;
  return Array.isArray(problems) ? problems.filter((p) => typeof p === 'string') : [];
}

function message(title: () => string, detail: () => string, canRetry: boolean): ErrorMessage {
  return {
    get title() {
      return title();
    },
    get detail() {
      return detail();
    },
    canRetry,
  };
}

/** A friendly message for a failed deck or CM list request. */
export function describeDeckError(error: unknown): ErrorMessage {
  if (!(error instanceof ApiError) || error.kind !== 'http') return describeError(error);
  switch (error.status) {
    case 422:
      return message(
        () => t('deck.build.error.setup.title'),
        () => t('deck.build.error.setup.detail'),
        false,
      );
    case 429:
      return message(
        () => t('deck.build.error.busy.title'),
        () => t('deck.build.error.busy.detail'),
        true,
      );
    case 503:
      return message(
        () => t('deck.build.error.notReady.title'),
        () => t('deck.build.error.notReady.detail'),
        true,
      );
    case 504:
      return message(
        () => t('deck.build.error.timeout.title'),
        () => t('error.generic.detail'),
        true,
      );
    default:
      return message(
        () => t('deck.build.error.unavailable.title'),
        () => t('deck.build.error.unavailable.detail'),
        true,
      );
  }
}
