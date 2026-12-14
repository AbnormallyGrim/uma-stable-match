/** Typed client for the Uma Stable Match API. */

/** How a club accepts new members. */
export type JoinStyle = 'open' | 'approval' | 'closed';

/** How evenly a club's members contribute. See the scoring README. */
export interface Balance {
  score: number;
  gini: number;
  passengers: number;
  counted: number;
  bottom_quarter_per_day: number;
  top3_share: number;
}

/** A club's listing details, shared by recommendations and the club page. */
export interface ClubInfo {
  circle_id: number;
  name: string;
  url: string;
  tier: string | null;
  join_style: JoinStyle | null;
  policy: number | null;
  member_count: number | null;
  open_spots: number | null;
  monthly_rank: number | null;
  last_month_rank: number | null;
  comment: string | null;
  /** Whether the description mentions Discord. A best guess. */
  has_discord: boolean;
  /** `'discord'` when players can apply to the club through Discord; left out otherwise. */
  applications?: 'discord';
}

/** One recommended club. Lower `fit` and `score` are better. */
export interface Club extends ClubInfo {
  your_place: number;
  club_size: number;
  ranked_members: number;
  median_per_day: number;
  fit: number;
  score: number;
  balance: Balance | null;
}

/** The trainer's current club, scored as if they were joining it. */
export interface YourClub extends Club {
  /** Where it would sit among the results, from 1. Above the result count, it's below them. */
  result_rank: number;
}

/** Response from `GET /api/v1/recommendations`. */
export interface Recommendations {
  trainer: { trainer_id: number | null; pace_per_day: number };
  options: {
    balance_weight: number | null;
    include_closed: boolean;
    include_full: boolean;
    /** The join styles searched for, or `null` for the default (open and approval). */
    join_styles: JoinStyle[] | null;
    /** The playstyle codes searched for, or `null` for any. */
    playstyles: number[] | null;
    /** Whether only clubs that mention Discord were searched. */
    has_discord: boolean;
    /** Whether only clubs that take applications through Discord were searched. */
    quick_apply: boolean;
    limit: number;
  };
  updated_at: string;
  /** Game month of the club data, `YYYY-MM`. */
  month: string | null;
  /** Clubs compared with the pace, shortlisted, scored, and still loading. */
  coverage: { considered: number; shortlisted: number; scored: number; pending: number };
  total: number;
  clubs: Club[];
  your_club: YourClub | null;
}

/** A current member on the club page. */
export interface ClubMember {
  /** Trainer name, or `null` when unknown. */
  name: string | null;
  /** Daily gain, or `null` for a member too new to rank. */
  pace_per_day: number | null;
  /** Cumulative fans for each day of the month, `0` for days without data. */
  daily_fans: number[];
}

/** The trainer placed on the club page. */
export interface ClubTrainer {
  trainer_id: number;
  pace_per_day: number;
  /** Cumulative fans for each day of the month, or `null` when unknown. */
  daily_fans: number[] | null;
  /** Whether they're in this club. Their own row is then left out of the members. */
  in_club: boolean;
  /** Their place and the club's size once they join, or `null` for clubs too small to score. */
  your_place: number | null;
  club_size: number | null;
}

/** Response from `GET /api/v1/clubs/{id}`. */
export interface ClubDetails {
  club: ClubInfo;
  /** Game month of the members' data, `YYYY-MM`. */
  month: string | null;
  updated_at: string | null;
  median_per_day: number | null;
  /** Current members, fastest first, with members too new to rank last. */
  members: ClubMember[];
  trainer: ClubTrainer | null;
  /** The club's previous month while this month has too few days for a chart, else `null`. */
  previous: PreviousMonth | null;
}

/** Last month's daily fans for the club page chart. */
export interface PreviousMonth {
  /** `YYYY-MM`. */
  month: string;
  /** Each current member's cumulative fans last month, lined up with `members`, or `null`. */
  members: (number[] | null)[];
  /** The trainer's cumulative fans last month, or `null`. */
  trainer: number[] | null;
}

/** Response from `GET /api/v1/clubs/{id}/compare`: the club with each trainer placed among it. */
export interface ClubCompare {
  club: ClubInfo;
  month: string | null;
  updated_at: string | null;
  median_per_day: number | null;
  members: ClubMember[];
  /** In the order asked for, each placed among the members alone. */
  trainers: ClubTrainer[];
  previous: {
    month: string;
    members: (number[] | null)[];
    /** Each trainer's cumulative fans last month, in the same order as `trainers`. */
    trainers: (number[] | null)[];
  } | null;
}

/** Features the server has switched on. */
export interface Features {
  japanese: boolean;
  /** Cloudflare Web Analytics token, or `null` when analytics are off. */
  webAnalytics: string | null;
  /** Whether the feedback form is offered. */
  feedback: boolean;
  /** Whether the Deck Planner is offered. */
  deckPlanner: boolean;
}

/** Look up a trainer's pace, or give it directly in fans per day. */
export type PaceSource = { trainerId: string } | { pace: number };

/** What to ask `/api/v1/recommendations` for. Unset options use the server's defaults. */
export interface RecommendationQuery {
  source: PaceSource;
  balanceWeight?: number | null;
  /** The only join style to search for. Unset or `null` uses the server's default. */
  joinStyle?: JoinStyle | null;
  /** The only playstyle code to search for. Unset or `null` means any. */
  playstyle?: number | null;
  /** Only clubs whose description mentions Discord. */
  hasDiscord?: boolean;
  /** Only clubs people can apply to through the Discord bot. */
  quickApply?: boolean;
  includeFull?: boolean;
  limit?: number;
}

/** Why a request failed. */
export type ApiErrorKind = 'http' | 'network' | 'timeout' | 'invalid-response' | 'human-check';

/**
 * A failed API request. `status`, `retryAfter` (seconds), the server's `code`, when it sent one,
 * and its JSON `body` are set for `http` errors.
 */
export class ApiError extends Error {
  readonly kind: ApiErrorKind;
  readonly status: number | null;
  readonly retryAfter: number | null;
  readonly code: string | null;
  readonly body: unknown;

  constructor(
    kind: ApiErrorKind,
    message: string,
    status: number | null = null,
    retryAfter: number | null = null,
    code: string | null = null,
    body: unknown = null,
  ) {
    super(message);
    this.name = 'ApiError';
    this.kind = kind;
    this.status = status;
    this.retryAfter = retryAfter;
    this.code = code;
    this.body = body;
  }
}

/** Per-request options. `fetch` can be replaced in tests. */
export interface RequestOptions {
  signal?: AbortSignal;
  timeoutMs?: number;
  fetch?: typeof fetch;
  /** Gets the token the API needs when its human check is on. Without it, no token is sent. */
  human?: {
    cached(): string | null;
    verified(): boolean;
    token(): Promise<string | null>;
    invalidate(): void;
  };
}

/** How long a request may take before it fails with a `timeout` error. */
export const DEFAULT_TIMEOUT_MS = 15_000;

/** Query parameters for a recommendations request. */
export function recommendationParams(query: RecommendationQuery): URLSearchParams {
  const params = new URLSearchParams();
  if ('trainerId' in query.source) {
    params.set('trainer_id', query.source.trainerId);
  } else {
    params.set('pace', String(query.source.pace));
  }
  if (query.balanceWeight != null) {
    params.set('balance_weight', String(query.balanceWeight));
  }
  setFilterParams(params, query);
  if (query.limit != null) {
    params.set('limit', String(query.limit));
  }
  return params;
}

/** Adds the join style, playstyle, Discord, quick apply and full-club parameters, leaving out defaults. */
export function setFilterParams(params: URLSearchParams, query: RecommendationQuery): void {
  if (query.joinStyle) {
    params.set('join_style', query.joinStyle);
  }
  if (query.playstyle != null) {
    params.set('playstyle', String(query.playstyle));
  }
  if (query.hasDiscord) {
    params.set('has_discord', 'true');
  }
  if (query.quickApply) {
    params.set('quick_apply', 'true');
  }
  if (query.includeFull) {
    params.set('include_full', 'true');
  }
}

/**
 * Fetches ranked clubs.
 *
 * Throws `ApiError`, or the caller's abort error when `signal` is aborted.
 */
export async function fetchRecommendations(
  query: RecommendationQuery,
  options: RequestOptions = {},
): Promise<Recommendations> {
  return getChecked(`/api/v1/recommendations?${recommendationParams(query)}`, options);
}

/**
 * Fetches a loaded club's members, placing the trainer among them if `trainerId` is given.
 *
 * Throws `ApiError`, or the caller's abort error when `signal` is aborted.
 */
export async function fetchClub(
  circleId: string,
  trainerId: string | null,
  options: RequestOptions = {},
): Promise<ClubDetails> {
  const params = trainerId === null ? '' : `?${new URLSearchParams({ trainer_id: trainerId })}`;
  return getChecked(`/api/v1/clubs/${encodeURIComponent(circleId)}${params}`, options);
}

/**
 * Fetches a loaded club's members with each of `trainerIds` (1 to 5) placed among them alone.
 *
 * Throws `ApiError`, or the caller's abort error when `signal` is aborted.
 */
export async function fetchClubCompare(
  circleId: string,
  trainerIds: string[],
  options: RequestOptions = {},
): Promise<ClubCompare> {
  const params = new URLSearchParams({ trainer_ids: trainerIds.join(',') });
  return getChecked(`/api/v1/clubs/${encodeURIComponent(circleId)}/compare?${params}`, options);
}

/**
 * Fetches a path that needs the human check's token when `options.human` is given. If no check
 * has passed lately, runs one first rather than learning of it from a 401. Otherwise tries with the
 * token in hand, if any, since the browser also sends the token cookie. Throws `ApiError`.
 */
export async function getChecked<T>(path: string, options: RequestOptions): Promise<T> {
  return requestChecked<T>(path, null, options);
}

/**
 * `POST`s `body` as JSON to a path that needs the human check's token when `options.human` is
 * given, and reads the JSON answer. Throws `ApiError`, or the caller's abort error.
 */
export async function postChecked<T>(
  path: string,
  body: unknown,
  options: RequestOptions,
): Promise<T> {
  return requestChecked<T>(path, { body: JSON.stringify(body) }, options);
}

async function requestChecked<T>(
  path: string,
  post: { body: string } | null,
  options: RequestOptions,
): Promise<T> {
  const { human } = options;
  if (human && !human.verified()) {
    return requestJson<T>(path, post, options, await human.token());
  }
  try {
    return await requestJson<T>(path, post, options, human?.cached() ?? null);
  } catch (error) {
    if (!human || !(error instanceof ApiError) || error.status !== 401) {
      throw error;
    }
    // The token or cookie turned out invalid: run the check and try once more.
    human.invalidate();
    return requestJson<T>(path, post, options, await human.token());
  }
}

/**
 * Fetches the switched-on features. Anything missing or unreadable counts as off.
 *
 * Throws `ApiError`, or the caller's abort error when `signal` is aborted.
 */
export async function fetchFeatures(options: RequestOptions = {}): Promise<Features> {
  const body = await getJson<unknown>('/api/v1/features', options, null);
  const fields = (body !== null && typeof body === 'object' ? body : {}) as Record<string, unknown>;
  const japanese = fields.japanese === true;
  const token = fields.web_analytics;
  const webAnalytics = typeof token === 'string' && token !== '' ? token : null;
  return {
    japanese,
    webAnalytics,
    feedback: fields.feedback === true,
    deckPlanner: fields.deck_planner === true,
  };
}

/** `GET`s `path` as JSON, sending `token` as a bearer token when given. Throws `ApiError`. */
export async function getJson<T>(
  path: string,
  options: RequestOptions,
  token: string | null,
): Promise<T> {
  return requestJson<T>(path, null, options, token);
}

// `GET`s, or `POST`s a JSON body, with a time limit, and reads the JSON answer.
async function requestJson<T>(
  path: string,
  post: { body: string } | null,
  options: RequestOptions,
  token: string | null,
): Promise<T> {
  options.signal?.throwIfAborted();
  const fetchFn = options.fetch ?? globalThis.fetch;
  const controller = new AbortController();
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, options.timeoutMs ?? DEFAULT_TIMEOUT_MS);
  const forwardAbort = () => controller.abort();
  options.signal?.addEventListener('abort', forwardAbort, { once: true });

  try {
    let response: Response;
    try {
      const headers: Record<string, string> = { Accept: 'application/json' };
      if (token) headers.Authorization = `Bearer ${token}`;
      if (post) headers['Content-Type'] = 'application/json';
      response = await fetchFn(
        path,
        post
          ? { method: 'POST', headers, body: post.body, signal: controller.signal }
          : { headers, signal: controller.signal },
      );
    } catch (error) {
      if (timedOut) {
        throw new ApiError('timeout', 'The server took too long to respond.');
      }
      if (options.signal?.aborted) {
        throw error;
      }
      throw new ApiError('network', 'Could not reach the server.');
    }

    if (!response.ok) {
      throw await httpError(response);
    }
    try {
      return (await response.json()) as T;
    } catch {
      throw new ApiError('invalid-response', 'The server sent an unexpected response.');
    }
  } finally {
    clearTimeout(timer);
    options.signal?.removeEventListener('abort', forwardAbort);
  }
}

async function httpError(response: Response): Promise<ApiError> {
  const body: unknown = await response.json().catch(() => null);
  const message =
    body !== null && typeof body === 'object' && 'error' in body && typeof body.error === 'string'
      ? body.error
      : `Request failed with status ${response.status}.`;
  const code =
    body !== null && typeof body === 'object' && 'code' in body && typeof body.code === 'string'
      ? body.code
      : null;
  return new ApiError('http', message, response.status, retryAfter(response), code, body);
}

/** The response's `Retry-After` in seconds, or `null` without a whole number of them. */
export function retryAfter(response: Response): number | null {
  const value = response.headers.get('Retry-After');
  if (value === null || !/^\d+$/.test(value.trim())) {
    return null;
  }
  return Number(value.trim());
}
