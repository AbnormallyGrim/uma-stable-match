// Feature switch tests with a stubbed fetch. All tokens are made up.

import { afterEach, describe, expect, it, vi } from 'vitest';

import { BEACON_SRC } from './analytics';
import { applyFeatures } from './features';
import { deckPlanner } from './deck-planner.svelte';
import { feedbackForm } from './feedback.svelte';
import { language } from './language.svelte';

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

const beacon = () => document.head.querySelector(`script[src="${BEACON_SRC}"]`);

afterEach(() => {
  sessionStorage.clear();
  language.japaneseEnabled = false;
  feedbackForm.enabled = false;
  deckPlanner.enabled = false;
  beacon()?.remove();
});

describe('applyFeatures', () => {
  it('switches on what the server has on', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(json({ japanese: true, web_analytics: 'madeuptoken123' })),
    );
    await applyFeatures({ fetch });
    expect(fetch).toHaveBeenCalledWith('/api/v1/features', expect.anything());
    expect(language.japaneseEnabled).toBe(true);
    expect(beacon()).not.toBeNull();
  });

  it('leaves them all off when the request fails', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(json({ error: 'down' }, 500)),
    );
    await expect(applyFeatures({ fetch })).resolves.toBeUndefined();
    expect(language.japaneseEnabled).toBe(false);
    expect(beacon()).toBeNull();
  });

  it('asks the server once per session', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(json({ japanese: true, web_analytics: null })),
    );
    await applyFeatures({ fetch });
    language.japaneseEnabled = false;
    await applyFeatures({ fetch });
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(language.japaneseEnabled).toBe(true);
  });

  it('asks again after a failed request', async () => {
    const fetch = vi
      .fn<typeof globalThis.fetch>()
      .mockResolvedValueOnce(json({ error: 'down' }, 500))
      .mockResolvedValueOnce(json({ japanese: true }));
    await applyFeatures({ fetch });
    await applyFeatures({ fetch });
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(language.japaneseEnabled).toBe(true);
  });

  it('ignores an unreadable saved answer', async () => {
    sessionStorage.setItem('uma-stable-match:features', '{"japanese":"yes"}');
    const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(json({ japanese: true })));
    await applyFeatures({ fetch });
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(language.japaneseEnabled).toBe(true);
  });

  it('asks every time without storage', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(json({ japanese: true })));
    await applyFeatures({ fetch }, null);
    await applyFeatures({ fetch }, null);
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it('offers the feedback form when the server takes feedback', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(json({ japanese: false, feedback: true })),
    );
    await applyFeatures({ fetch });
    expect(feedbackForm.enabled).toBe(true);
  });

  it('asks again when a saved answer predates the feedback form', async () => {
    sessionStorage.setItem('uma-stable-match:features', '{"japanese":true,"webAnalytics":null}');
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(json({ japanese: true, feedback: true })),
    );
    await applyFeatures({ fetch });
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(feedbackForm.enabled).toBe(true);
  });

  it('offers the Deck Planner only when the server has it on', async () => {
    const off = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(json({ japanese: false })));
    await applyFeatures({ fetch: off });
    expect(deckPlanner.enabled).toBe(false);
    sessionStorage.clear();
    const on = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(json({ deck_planner: true })));
    await applyFeatures({ fetch: on });
    expect(deckPlanner.enabled).toBe(true);
  });

  it('asks again when the saved answer predates the Deck Planner flag', async () => {
    sessionStorage.setItem(
      'uma-stable-match:features',
      '{"japanese":false,"webAnalytics":null,"feedback":false}',
    );
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
      Promise.resolve(json({ deck_planner: true })),
    );
    await applyFeatures({ fetch });
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(deckPlanner.enabled).toBe(true);
  });
});
