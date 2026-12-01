/** Search form state: validation, page URL parameters and the remembered trainer ID. */

import { setFilterParams } from './api';
import type { JoinStyle, RecommendationQuery } from './api';
import { PLAYSTYLE_CODES } from './format';
import { t } from './i18n';

/** Whether the visitor searches by trainer ID or by entering their pace. */
export type SearchMode = 'trainer' | 'pace';

/** The form's fields, as typed. `paceMillions` is in millions of fans per day. */
export interface SearchState {
  mode: SearchMode;
  trainerId: string;
  paceMillions: string;
  balance: boolean;
  balanceWeight: number;
  /** The only join style to search for, or `null` for the default. */
  joinStyle: JoinStyle | null;
  /** The only playstyle code to search for, or `null` for any. */
  playstyle: number | null;
  /** Only clubs whose description mentions Discord. */
  hasDiscord: boolean;
  /** Only clubs people can apply to through the Discord bot. */
  quickApply: boolean;
  includeFull: boolean;
}

/** Validation messages by field. */
export interface SearchErrors {
  trainerId?: string;
  pace?: string;
}

/** A query ready to send, or the fields to fix. */
export type Validation =
  { ok: true; query: RecommendationQuery } | { ok: false; errors: SearchErrors };

/** Balance strength a new search starts with. The API's own default for `balance=true` is 0.5. */
export const DEFAULT_BALANCE_WEIGHT = 0.75;

/** An empty trainer ID search with balance scoring on. */
export const DEFAULT_SEARCH: SearchState = {
  mode: 'trainer',
  trainerId: '',
  paceMillions: '',
  balance: true,
  balanceWeight: DEFAULT_BALANCE_WEIGHT,
  joinStyle: null,
  playstyle: null,
  hasDiscord: false,
  quickApply: false,
  includeFull: false,
};

/** The join styles a search can pick from, in display order. */
export const JOIN_STYLES: JoinStyle[] = ['open', 'approval', 'closed'];

/** Says why the Discord filter is only a best guess. */
export function discordNote(): string {
  return t('form.discordNote');
}

/** Whether a join style or playstyle is picked, which leaves fewer clubs near the visitor's pace. */
export function narrowsSearch(joinStyle: JoinStyle | null, playstyle: number | null): boolean {
  return joinStyle !== null || playstyle !== null;
}

const REMEMBER_KEY = 'uma-stable-match:trainer-id';

/** Removes spaces and dashes, so `1234 5678 9012` becomes `123456789012`. */
export function normaliseTrainerId(value: string): string {
  return value.replace(/[\s-]/g, '');
}

/** Whether the value is 9 to 12 digits once spaces and dashes are removed. */
export function isTrainerId(value: string): boolean {
  return /^\d{9,12}$/.test(normaliseTrainerId(value));
}

/** Converts a pace in millions, such as `7.6` or `7,6`, to fans per day. `null` if it isn't a positive number. */
export function parsePaceMillions(value: string): number | null {
  const text = value.trim().replace(',', '.');
  if (!/^\d+(\.\d+)?$/.test(text)) {
    return null;
  }
  const millions = Number(text);
  return millions > 0 ? Math.round(millions * 1_000_000) : null;
}

/** Checks the field for the current mode and builds the API query. */
export function validate(state: SearchState): Validation {
  const options = {
    balanceWeight: state.balance ? clampWeight(state.balanceWeight) : null,
    joinStyle: state.joinStyle,
    playstyle: state.playstyle,
    hasDiscord: state.hasDiscord,
    quickApply: state.quickApply,
    includeFull: state.includeFull,
  };
  if (state.mode === 'trainer') {
    if (!isTrainerId(state.trainerId)) {
      return { ok: false, errors: { trainerId: t('form.trainerIdError') } };
    }
    return {
      ok: true,
      query: { source: { trainerId: normaliseTrainerId(state.trainerId) }, ...options },
    };
  }
  const pace = parsePaceMillions(state.paceMillions);
  if (pace === null) {
    return { ok: false, errors: { pace: t('form.paceError') } };
  }
  return { ok: true, query: { source: { pace }, ...options } };
}

/** Page URL parameters for a search, named like the API's. Balance turned off is `balance=false`. */
export function toUrlParams(query: RecommendationQuery): URLSearchParams {
  const params = new URLSearchParams();
  if ('trainerId' in query.source) {
    params.set('trainer_id', query.source.trainerId);
  } else {
    params.set('pace', String(query.source.pace));
  }
  if (query.balanceWeight != null) {
    params.set('balance_weight', String(query.balanceWeight));
  } else {
    params.set('balance', 'false');
  }
  setFilterParams(params, query);
  return params;
}

/** Restores a search from page URL parameters. `null` if there's no valid search. Balance is on unless `balance=false`. */
export function fromUrlParams(params: URLSearchParams): SearchState | null {
  const trainerId = params.get('trainer_id');
  const pace = params.get('pace');
  const weight = params.get('balance_weight');
  const parsedWeight = weight === null ? NaN : Number(weight);
  const shared = {
    balance: params.get('balance') !== 'false',
    balanceWeight: Number.isFinite(parsedWeight)
      ? clampWeight(parsedWeight)
      : DEFAULT_BALANCE_WEIGHT,
    joinStyle: JOIN_STYLES.find((style) => style === params.get('join_style')) ?? null,
    playstyle: playstyleFrom(params.get('playstyle')),
    hasDiscord: params.get('has_discord') === 'true',
    quickApply: params.get('quick_apply') === 'true',
    includeFull: params.get('include_full') === 'true',
  };
  if (trainerId !== null && isTrainerId(trainerId)) {
    return {
      ...DEFAULT_SEARCH,
      ...shared,
      mode: 'trainer',
      trainerId: normaliseTrainerId(trainerId),
    };
  }
  const paceNumber = pace === null ? NaN : Number(pace);
  if (Number.isFinite(paceNumber) && paceNumber > 0) {
    return {
      ...DEFAULT_SEARCH,
      ...shared,
      mode: 'pace',
      paceMillions: String(paceNumber / 1_000_000),
    };
  }
  return null;
}

/** The trainer ID saved with "remember me", if any. Storage errors count as none. */
export function loadRememberedTrainerId(storage: Storage | undefined): string | null {
  try {
    const value = storage?.getItem(REMEMBER_KEY) ?? null;
    return value !== null && isTrainerId(value) ? value : null;
  } catch {
    return null;
  }
}

/** Saves the trainer ID, or forgets it when `trainerId` is `null`. Storage errors are ignored. */
export function saveRememberedTrainerId(storage: Storage | undefined, trainerId: string | null) {
  try {
    if (trainerId === null) {
      storage?.removeItem(REMEMBER_KEY);
    } else {
      storage?.setItem(REMEMBER_KEY, normaliseTrainerId(trainerId));
    }
  } catch {
    return;
  }
}

function clampWeight(weight: number): number {
  return Math.min(1, Math.max(0, weight));
}

function playstyleFrom(value: string | null): number | null {
  const code = Number(value);
  return value !== null && PLAYSTYLE_CODES.includes(code) ? code : null;
}
