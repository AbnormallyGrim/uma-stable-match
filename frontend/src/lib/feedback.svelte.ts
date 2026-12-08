/** The feedback form: whether it's offered, and sending a message to the team. */

import type { RequestOptions } from './api';
import { send } from './applications';

/** Longest message, in characters. Matches the server. */
export const FEEDBACK_MAX = 1500;

/** What kind of feedback it is. */
export type FeedbackCategory = 'bug' | 'idea' | 'feedback';

/** A rating of the site, from 1 (very dissatisfied) to 5 (very satisfied). */
export type FeedbackRating = 1 | 2 | 3 | 4 | 5;

/** Whether the server takes feedback. */
export const feedbackForm = $state({ enabled: false });

/**
 * A message to send. `rating` goes only with `feedback`, which may then leave `message` empty.
 * `website` is the hidden field only bots fill in.
 */
export interface FeedbackMessage {
  category: FeedbackCategory;
  message: string;
  rating?: FeedbackRating;
  website?: string;
}

/**
 * Sends `feedback` with a fresh human check `response` (`null` when the check is off) and the
 * current page's path, never its query. Throws `ApiError`.
 */
export async function sendFeedback(
  feedback: FeedbackMessage,
  response: string | null,
  options: RequestOptions = {},
  page: string = window.location.pathname,
): Promise<void> {
  await send<null>(
    '/api/v1/feedback',
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ ...feedback, page, response }),
    },
    options,
  );
}
