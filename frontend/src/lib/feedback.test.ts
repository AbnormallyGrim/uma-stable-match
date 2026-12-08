// Feedback sender tests.

import { describe, expect, it, vi } from 'vitest';

import { ApiError } from './api';
import { sendFeedback } from './feedback.svelte';

describe('sendFeedback', () => {
  it('posts the message, the page path and the check response', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(new Response(null, { status: 204 })),
    );
    await sendFeedback({ category: 'bug', message: 'x' }, 'made-up', { fetch }, '/club/1');
    const [path, init] = fetch.mock.calls[0]!;
    expect(path).toBe('/api/v1/feedback');
    expect(init?.method).toBe('POST');
    expect(JSON.parse(init?.body as string)).toEqual({
      category: 'bug',
      message: 'x',
      page: '/club/1',
      response: 'made-up',
    });
  });

  it('sends only the path, never the query', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(new Response(null, { status: 204 })),
    );
    window.history.pushState({}, '', '/search?trainer_id=000000000000');
    await sendFeedback({ category: 'feedback', message: 'x' }, null, { fetch });
    const body = JSON.parse(fetch.mock.calls[0]![1]?.body as string) as { page: string };
    expect(body.page).toBe('/search');
    window.history.pushState({}, '', '/');
  });

  it('throws the server’s refusal with its wait', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(
        new Response(JSON.stringify({ error: 'too many' }), {
          status: 429,
          headers: { 'Retry-After': '60' },
        }),
      ),
    );
    const sent = sendFeedback({ category: 'bug', message: 'x' }, null, { fetch });
    await expect(sent).rejects.toBeInstanceOf(ApiError);
    await expect(sent).rejects.toMatchObject({ status: 429, retryAfter: 60 });
  });
});
