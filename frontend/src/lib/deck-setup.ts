/**
 * A deck plan's setup: the trainee, what she's training for, the scenario and her parents, kept
 * for this browser session only (`sessionStorage`), like the veterans it's picked from. Built into
 * a deck request with the collection and sent to `/api/v1/deck`; the CMs it can aim at come from
 * `/api/v1/cms`. The site words the deck's reason, assumption and not-modelled codes itself.
 */

import { ApiError, getChecked, postChecked, type RequestOptions } from './api';
import type { RunningStyle, Stat } from './card-pool';
import type { Collection } from './collection';
import { t } from './i18n';
import { describeError, type ErrorMessage } from './states';
import type { Ancestor } from './veterans';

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
export type SetupGap = 'trainee' | 'scenario' | 'cm' | 'runaway-style' | 'team-trials';

/** The deck request for `setup` and the player's collection, or what the setup still needs. */
export function deckRequest(
  setup: DeckSetup,
  collection: Collection,
): { request: DeckRequest } | { missing: SetupGap[] } {
  const missing: SetupGap[] = [];
  if (setup.outfitId === null || setup.stars === null) missing.push('trainee');
  if (setup.scenarioId === null) missing.push('scenario');
  const target = requestTarget(setup.goal, missing);
  if (missing.length > 0 || target === null) return { missing };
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
      collection,
    },
  };
}

function requestTarget(goal: Goal, missing: SetupGap[]): RequestTarget | null {
  switch (goal.kind) {
    case 'cm': {
      if (goal.cmId === null) missing.push('cm');
      if (goal.role === 'runaway' && goal.runningStyle !== 'front') missing.push('runaway-style');
      if (goal.cmId === null || missing.includes('runaway-style')) return null;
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
