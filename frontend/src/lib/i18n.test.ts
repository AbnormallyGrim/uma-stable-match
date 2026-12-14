// Message lookup tests.

import { afterEach, describe, expect, it } from 'vitest';

import { hasMessage, locale, t } from './i18n';
import { language } from './language.svelte';
import { en } from './messages/en';
import { ja } from './messages/ja';

afterEach(() => {
  language.choose('en');
  language.japaneseEnabled = false;
});

describe('t', () => {
  it('returns a plain message', () => {
    expect(t('form.find')).toBe('Find clubs');
  });

  it('fills in values and handles plurals', () => {
    expect(t('club.openSpots', { n: 1 })).toBe('1 open spot');
    expect(t('club.openSpots', { n: 5 })).toBe('5 open spots');
    expect(t('format.place', { place: 8, size: 30 })).toBe('8 of 30');
  });

  it('shows Japanese once chosen and enabled, and English while it is off', () => {
    language.choose('ja');
    expect(t('form.find')).toBe('Find clubs');
    language.japaneseEnabled = true;
    expect(t('form.find')).toBe('サークルを探す');
    expect(t('format.place', { place: 8, size: 30 })).toBe('30人中8位');
    expect(locale()).toBe('ja');
  });
});

describe('hasMessage', () => {
  it('knows which keys exist', () => {
    expect(hasMessage('playstyle.5')).toBe(true);
    expect(hasMessage('playstyle.99')).toBe(false);
    expect(hasMessage('toString')).toBe(false);
  });
});

describe('the English catalog', () => {
  it('has a name for every playstyle code', () => {
    for (let code = 1; code <= 17; code++) {
      expect(en).toHaveProperty(`playstyle.${code}`);
    }
  });
});

// Values for every message that takes them.
const SAMPLE = {
  n: 2,
  lb: 'LB2',
  stat: 'Speed',
  level: 35,
  total: 3,
  shown: 1,
  place: 4,
  size: 30,
  percent: 46,
  year: '2026',
  month: 2,
  value: '0.50',
  wait: '5',
  rank: 3,
  tier: 'A',
  score: 'x',
  name: 'Example',
  href: 'https://example.com',
  id: '7',
  problem: 'made-up problem',
  own: '6.0M/day',
  pace: '7.6M/day',
  balanced: true,
  rankings: 'https://example.com',
  build: '1.0.0',
  updated: '3 hours ago',
  low: '4.0M/day',
  high: '8.0M/day',
  gap: '+1.2M/day',
  date: 'October 24, 2026',
  max: 5,
  min: 'C',
  page: 2,
  pages: 3,
  club: 'Example',
  minutes: 30,
  file: 'example.json',
  files: 'other.json',
  wanted: 'example.json',
  holds: 'support cards',
  tab: 'Trainees',
  cards: 2,
  outfits: 1,
  rarity: 'SSR',
  state: 'LB2',
  version: 1,
  gain: '+12',
  effects: 'Friendship Bonus +5',
  from: 'LB1',
  to: 'LB2',
  type: 'Speed',
  stats: 'Speed 1200',
  conditions: 'Firm, sunny',
  window: '2026-01-01',
  who: 'Parent 1',
  spark: 'Speed',
  stars: '★★',
  g: 2,
  typical: 900,
  bad: 800,
  good: 1000,
  aim: 1100,
  turns: 2,
  rainbow: 3,
  amount: 120,
  share: '50%',
  count: 2,
  builds: 50,
  course: 'Made-up Turf 2400m',
  covered: 1,
} as never;

function text(message: unknown): string {
  return typeof message === 'function' ? message(SAMPLE) : String(message);
}

// The words a visitor would read, with any markup parsed away rather than pattern-matched out.
function visibleText(message: unknown): string {
  return new DOMParser().parseFromString(text(message), 'text/html').body.textContent ?? '';
}

describe('the Japanese catalog', () => {
  it('has exactly the English messages', () => {
    expect(Object.keys(ja).sort()).toEqual(Object.keys(en).sort());
  });

  it('uses the Japanese term for a club, not the English word', () => {
    for (const [key, message] of Object.entries(ja)) {
      expect(visibleText(message), key).not.toMatch(/club/i);
    }
  });

  it('produces text for every message that takes values', () => {
    for (const [key, message] of Object.entries(ja)) {
      expect(text(message), key).not.toBe('');
      expect(text(message), key).not.toContain('undefined');
    }
  });
});
