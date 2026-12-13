// A made-up Deck Planner card pool for tests: names and IDs are invented.

import type { CardPool } from './card-pool';

/** The card pool as the server sends it. */
export const rawCardPool = {
  version: '1-aaaaaaaaaaaa',
  game_version: 1,
  effect_types: {},
  cards: [
    {
      id: 30001,
      chara_id: 1001,
      character: 'Example Star',
      name: '[Made Up Title] Example Star',
      title: 'Made Up Title',
      type: 'speed',
      rarity: 'SSR',
      release: 1,
      max_level: [30, 35, 40, 45, 50],
      effects: [],
      unique: null,
      art: { tile: 'https://art.example/tile/30001.webp', full: null },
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
      art: { tile: null, full: null },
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
    },
  ],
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
      maxLevel: [30, 35, 40, 45, 50],
      art: { tile: 'https://art.example/tile/30001.webp', full: null },
    },
    {
      id: 20001,
      character: 'Sample Runner',
      name: '[Test Pattern] Sample Runner',
      title: 'Test Pattern',
      type: 'wit',
      rarity: 'SR',
      maxLevel: [25, 30, 35, 40, 45],
      art: { tile: null, full: null },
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
    },
  ],
};
