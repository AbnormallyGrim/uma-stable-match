// A made-up Deck Planner card pool for tests: names and IDs are invented.

import type { Aptitude, CardPool, Grade } from './card-pool';

const APTITUDES: Record<Aptitude, Grade> = {
  turf: 'A',
  dirt: 'G',
  short: 'F',
  mile: 'C',
  medium: 'A',
  long: 'B',
  front: 'G',
  pace: 'A',
  late: 'B',
  end: 'C',
};

/** The card pool as the server sends it. */
export const rawCardPool = {
  version: '1-aaaaaaaaaaaa',
  game_version: 1,
  ui: {
    rarity: {
      R: null,
      SR: 'https://art.example/ui/sr.webp',
      SSR: 'https://art.example/ui/ssr.webp',
    },
    card_type: { speed: 'https://art.example/ui/speed.webp', wit: null },
  },
  effect_types: {
    '1': { key: 'friendship_bonus', name: 'Friendship Bonus', description: 'Made-up text.' },
    '8': { key: 'training_bonus', name: 'Training Bonus', description: 'More made-up text.' },
  },
  cards: [
    {
      id: 30001,
      chara_id: 1001,
      character: 'Example Star',
      name: '[Made Up Title] Example Star',
      title: 'Made Up Title',
      type: 'speed',
      rarity: 'SSR',
      release: 2,
      max_level: [30, 35, 40, 45, 50],
      effects: [
        { type: 1, by_limit_break: [20, 22, 25, 25, 30] },
        { type: 8, by_limit_break: [0, 0, 0, 5, 5] },
        { type: 9, by_limit_break: [1, 1, 1, 1, 1, 1] },
      ],
      unique: {
        level: 30,
        unlocks_at_limit_break: 0,
        summary: 'Friendship Bonus and Training Bonus',
        effects: [
          { type: 1, value: 10 },
          { type: 8, value: 5 },
        ],
      },
      art: {
        tile: 'https://art.example/tile/30001.webp',
        card: 'https://art.example/card/30001.webp',
      },
    },
    {
      id: 20001,
      chara_id: 1002,
      character: 'Sample Runner',
      name: '[Test Pattern] Sample Runner',
      title: 'Test Pattern',
      type: 'wit',
      rarity: 'SR',
      release: 1,
      max_level: [25, 30, 35, 40, 45],
      effects: [],
      unique: null,
      art: { tile: null, card: null },
    },
  ],
  outfits: [
    {
      id: 100101,
      chara_id: 1001,
      character: 'Example Star',
      name: '[Plain Outfit] Example Star',
      title: 'Plain Outfit',
      default_stars: 3,
      release: 1,
      portrait: null,
      running_style: 'pace',
      growth: { speed: 10, stamina: 0, power: 0, guts: 0, wit: 20 },
      by_stars: {
        '3': {
          stats: { speed: 90, stamina: 80, power: 85, guts: 70, wit: 95 },
          aptitudes: APTITUDES,
          unique_skill: { id: 100011, level: 1 },
        },
        '4': {
          stats: { speed: 99, stamina: 88, power: 94, guts: 77, wit: 105 },
          aptitudes: { ...APTITUDES, long: 'A' },
          unique_skill: { id: 100011, level: 2 },
        },
        '5': {
          stats: { speed: 109, stamina: 97, power: 103, guts: 85, wit: 115 },
          aptitudes: { ...APTITUDES, long: 'A' },
          unique_skill: { id: 100011, level: 3 },
        },
      },
      skills: [
        { id: 200011, unlocks_at: 0 },
        { id: 200021, unlocks_at: 2 },
      ],
    },
  ],
  skills: {
    '100011': 'Made-Up Unique Sprint',
    '200011': 'Pretend Straightaways',
    '200021': 'Sample Corners',
    '200031': 'Invented Gold Finish',
  },
  skill_kinds: {
    '100011': 'unique',
    '200011': 'white',
    '200021': 'white',
    '200031': 'gold',
    '200041': 'rainbow',
  },
  sparks: {
    '103': { name: 'Speed', type: 'stat', stars: 3, key: 'speed', group: 1 },
    '201': { name: 'Stamina', type: 'stat', stars: 1, key: 'stamina', group: 2 },
    '1102': { name: 'Turf', type: 'aptitude', stars: 2, key: 'turf', group: 11 },
    '10010101': { name: 'Made-Up Unique Sprint', type: 'unique_skill', stars: 1, group: 100101 },
    '2000112': { name: 'Pretend Straightaways', type: 'skill', stars: 2, group: 20001 },
    '3000101': { name: 'Example Cup', type: 'race', stars: 1, group: 30001 },
    '9999': { name: 'Broken', type: 'colour', stars: 1, group: 99 },
  },
  scenarios: { '1': 'Example Finale', '4': 'Pretend Series' },
};

/** The same card pool, as `parseCardPool` reads it. */
export const cardPool: CardPool = {
  version: '1-aaaaaaaaaaaa',
  cards: [
    {
      id: 30001,
      character: 'Example Star',
      name: '[Made Up Title] Example Star',
      title: 'Made Up Title',
      type: 'speed',
      rarity: 'SSR',
      release: 2,
      maxLevel: [30, 35, 40, 45, 50],
      effects: [
        { type: 1, byLimitBreak: [20, 22, 25, 25, 30] },
        { type: 8, byLimitBreak: [0, 0, 0, 5, 5] },
      ],
      unique: {
        level: 30,
        unlocksAt: 0,
        summary: 'Friendship Bonus and Training Bonus',
        effects: [
          { type: 1, value: 10 },
          { type: 8, value: 5 },
        ],
      },
      art: {
        tile: 'https://art.example/tile/30001.webp',
        card: 'https://art.example/card/30001.webp',
      },
    },
    {
      id: 20001,
      character: 'Sample Runner',
      name: '[Test Pattern] Sample Runner',
      title: 'Test Pattern',
      type: 'wit',
      rarity: 'SR',
      release: 1,
      maxLevel: [25, 30, 35, 40, 45],
      effects: [],
      unique: null,
      art: { tile: null, card: null },
    },
  ],
  outfits: [
    {
      id: 100101,
      charaId: 1001,
      character: 'Example Star',
      name: '[Plain Outfit] Example Star',
      title: 'Plain Outfit',
      defaultStars: 3,
      portrait: null,
      runningStyle: 'pace',
      growth: { speed: 10, stamina: 0, power: 0, guts: 0, wit: 20 },
      byStars: {
        3: {
          stats: { speed: 90, stamina: 80, power: 85, guts: 70, wit: 95 },
          aptitudes: APTITUDES,
          uniqueSkill: { id: 100011, level: 1 },
        },
        4: {
          stats: { speed: 99, stamina: 88, power: 94, guts: 77, wit: 105 },
          aptitudes: { ...APTITUDES, long: 'A' },
          uniqueSkill: { id: 100011, level: 2 },
        },
        5: {
          stats: { speed: 109, stamina: 97, power: 103, guts: 85, wit: 115 },
          aptitudes: { ...APTITUDES, long: 'A' },
          uniqueSkill: { id: 100011, level: 3 },
        },
      },
      skills: [
        { id: 200011, unlocksAt: 0 },
        { id: 200021, unlocksAt: 2 },
      ],
    },
  ],
  icons: {
    rarity: {
      R: null,
      SR: 'https://art.example/ui/sr.webp',
      SSR: 'https://art.example/ui/ssr.webp',
    },
    cardType: {
      speed: 'https://art.example/ui/speed.webp',
      stamina: null,
      power: null,
      guts: null,
      wit: null,
      pal: null,
      group: null,
    },
  },
  effectTypes: {
    1: { name: 'Friendship Bonus', description: 'Made-up text.' },
    8: { name: 'Training Bonus', description: 'More made-up text.' },
  },
  skillNames: {
    100011: 'Made-Up Unique Sprint',
    200011: 'Pretend Straightaways',
    200021: 'Sample Corners',
    200031: 'Invented Gold Finish',
  },
  skillKinds: { 100011: 'unique', 200011: 'white', 200021: 'white', 200031: 'gold' },
  sparks: {
    103: { name: 'Speed', type: 'stat', stars: 3, key: 'speed', group: 1 },
    201: { name: 'Stamina', type: 'stat', stars: 1, key: 'stamina', group: 2 },
    1102: { name: 'Turf', type: 'aptitude', stars: 2, key: 'turf', group: 11 },
    10010101: {
      name: 'Made-Up Unique Sprint',
      type: 'unique_skill',
      stars: 1,
      key: null,
      group: 100101,
    },
    2000112: { name: 'Pretend Straightaways', type: 'skill', stars: 2, key: null, group: 20001 },
    3000101: { name: 'Example Cup', type: 'race', stars: 1, key: null, group: 30001 },
  },
  scenarios: { 1: 'Example Finale', 4: 'Pretend Series' },
};

const entry = (score: number, rank: number, tier: string, previous: string | null = null) => ({
  score,
  rank,
  tier,
  previous_tier: previous,
});

/** A tier list as the server sends it, for the card pool above. */
export const rawTierList = {
  version: '1-bbbbbbbbbbbb',
  game_version: 1,
  revision: 'test',
  scenarios: [
    {
      id: 1,
      name: 'Pretend Finale',
      cards: [
        {
          id: 30001,
          type: 'speed',
          rarity: 'SSR',
          hint_skills: 3,
          by_limit_break: [
            entry(40, 2, 'A'),
            entry(55, 1, 'S'),
            entry(90, 1, 'SS'),
            entry(95.4, 1, 'SS'),
            entry(101, 1, 'SS'),
          ],
        },
        {
          id: 20001,
          type: 'wit',
          rarity: 'SR',
          hint_skills: 1,
          by_limit_break: [
            entry(10, 1, 'B', 'A'),
            entry(12, 1, 'B', 'A'),
            entry(14, 1, 'B', 'B'),
            entry(16, 1, 'B', 'C'),
            entry(18, 1, 'B', 'SS'),
          ],
        },
        // Not in the card pool: left out.
        {
          id: 30099,
          type: 'speed',
          rarity: 'SSR',
          hint_skills: 0,
          by_limit_break: [1, 2, 3, 4, 5].map((n) => entry(n, 1, 'D')),
        },
      ],
    },
    { id: 2, name: 'Made-Up Cup', cards: [] },
  ],
};

/** A veteran as UmaDump writes her, with every field the reader needs and some it must drop. */
export const veteranRow = (extra: Record<string, unknown> = {}) => ({
  viewer_id: 98765,
  owner_viewer_id: 456,
  trained_chara_id: 7,
  card_id: 100101,
  memo: 'made up',
  nickname_id: 9,
  nickname_id_array: [9],
  win_saddle_id_array: [1, 2],
  race_result_list: [{ race_instance_id: 1 }],
  rarity: 4,
  talent_level: 3,
  speed: 1241,
  stamina: 700,
  power: 900,
  guts: 400,
  wiz: 1332,
  fans: 123000,
  wins: 12,
  rank: 20,
  rank_score: 15000,
  scenario_id: 4,
  running_style: 2,
  proper_ground_turf: 8,
  proper_ground_dirt: 1,
  proper_distance_short: 2,
  proper_distance_mile: 5,
  proper_distance_middle: 7,
  proper_distance_long: 6,
  proper_running_style_nige: 1,
  proper_running_style_senko: 7,
  proper_running_style_sashi: 6,
  proper_running_style_oikomi: 5,
  register_time: '2026-01-02 03:04:05',
  is_locked: 1,
  skill_array: [
    { skill_id: 200011, level: 1 },
    { skill_id: 100011, level: 4 },
  ],
  support_card_list: [
    { position: 2, support_card_id: 20001, limit_break_count: 2, exp: 1 },
    { position: 1, support_card_id: 30001, limit_break_count: 4, exp: 1 },
  ],
  factor_info_array: [{ factor_id: 103, level: 1 }, { factor_id: 0 }, { factor_id: 1102 }],
  succession_chara_array: [
    { position_id: 21, card_id: 100101, factor_info_array: [{ factor_id: 201 }] },
    {
      position_id: 20,
      card_id: 100801,
      factor_info_array: [{ factor_id: 301 }],
      owner_viewer_id: 5,
    },
    { position_id: 10, card_id: 100901, factor_info_array: [{ factor_id: 202 }] },
    { position_id: 11, card_id: 0, factor_info_array: [] },
    { position_id: 12, card_id: 100201, factor_info_array: [] },
  ],
  ...extra,
});
