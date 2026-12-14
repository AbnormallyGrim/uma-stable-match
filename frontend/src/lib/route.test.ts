// Address tests. All IDs are made up.

import { describe, expect, it } from 'vitest';

import {
  isDeckCollectionRoute,
  isDeckSetupRoute,
  isDeckTiersRoute,
  clubPath,
  clubRoute,
  isWishlistRoute,
  APPLICATIONS_PATH,
  applicationsRoute,
  TRAINER_APPLICATIONS_PATH,
  rememberedSearch,
  rememberSearch,
  clubApplicationsPath,
  clubComparePath,
  MAX_COMPARED,
  WISHLIST_PATH,
  isSettingsRoute,
  BOARD_PATH,
  boardPath,
  legacyBoardRedirect,
} from './route';

describe('clubRoute', () => {
  it('reads the club and trainer', () => {
    expect(clubRoute('/club/100000001', '?trainer=123456789012')).toEqual({
      circleId: '100000001',
      trainerId: '123456789012',
    });
    expect(clubRoute('/club/7/', '')).toEqual({ circleId: '7', trainerId: null });
  });

  it('tidies the trainer ID and drops a broken one', () => {
    expect(clubRoute('/club/7', '?trainer=1234%205678%209012')?.trainerId).toBe('123456789012');
    expect(clubRoute('/club/7', '?trainer=me')).toEqual({ circleId: '7', trainerId: null });
  });

  it("reads a trainer's own applications page", () => {
    expect(applicationsRoute('/applications/trainer', '')).toEqual({ page: 'trainer' });
    expect(applicationsRoute('/applications/trainer/', '')).toEqual({ page: 'trainer' });
    expect(TRAINER_APPLICATIONS_PATH).toBe('/applications/trainer');
  });

  it('leaves other pages alone', () => {
    for (const path of [
      '/applications/trainer/7',
      '/',
      '/club',
      '/club/',
      '/club/abc',
      '/club/7/members',
      '/clubs/7',
    ]) {
      expect(clubRoute(path, ''), path).toBeNull();
    }
  });
});

describe('isWishlistRoute', () => {
  it('matches the wishlist page, with or without a trailing slash', () => {
    expect(WISHLIST_PATH).toBe('/wishlist');
    expect(isWishlistRoute('/wishlist')).toBe(true);
    expect(isWishlistRoute('/wishlist/')).toBe(true);
  });

  it('leaves other pages alone', () => {
    for (const path of ['/', '/wishlists', '/wishlist/1', '/club/7']) {
      expect(isWishlistRoute(path), path).toBe(false);
    }
  });
});

describe('clubPath', () => {
  it('builds the address back', () => {
    expect(clubPath(7)).toBe('/club/7');
    expect(clubPath('7', '123456789012')).toBe('/club/7?trainer=123456789012');
    const path = clubPath(7, '123456789012');
    expect(clubRoute(path.split('?')[0]!, `?${path.split('?')[1]}`)).toEqual({
      circleId: '7',
      trainerId: '123456789012',
    });
  });
});

describe('rememberSearch', () => {
  it('keeps the search address for the club page', () => {
    rememberSearch(sessionStorage, 'http://localhost:3000/?trainer_id=123456789012');
    expect(rememberedSearch(sessionStorage)).toBe('http://localhost:3000/?trainer_id=123456789012');
    sessionStorage.clear();
    expect(rememberedSearch(sessionStorage)).toBeNull();
  });

  it('copes without storage', () => {
    const broken = {
      getItem: () => {
        throw new Error('blocked');
      },
      setItem: () => {
        throw new Error('blocked');
      },
    } as unknown as Storage;
    expect(() => rememberSearch(broken, '/')).not.toThrow();
    expect(rememberedSearch(broken)).toBeNull();
    expect(rememberedSearch(undefined)).toBeNull();
  });
});

describe('applicationsRoute', () => {
  it('reads the applications page and the failure it was sent back with', () => {
    expect(applicationsRoute('/applications', '')).toEqual({ page: 'home', error: null });
    expect(applicationsRoute('/applications/', '?error=wrong_server')).toEqual({
      page: 'home',
      error: 'wrong_server',
    });
  });

  it('drops an error that is not a short label', () => {
    for (const error of ['<b>x</b>', 'a'.repeat(40), 'Wrong-Server', '']) {
      expect(
        applicationsRoute('/applications', `?error=${encodeURIComponent(error)}`),
        error,
      ).toEqual({
        page: 'home',
        error: null,
      });
    }
  });

  it("reads a club's settings page and whether it was just linked", () => {
    expect(applicationsRoute('/applications/club/100000001', '')).toEqual({
      page: 'club',
      clubId: '100000001',
      linked: false,
    });
    expect(applicationsRoute('/applications/club/7/', '?linked=1')).toEqual({
      page: 'club',
      clubId: '7',
      linked: true,
    });
  });

  it("reads the leader's page without a club", () => {
    expect(applicationsRoute('/applications/club', '')).toEqual({
      page: 'club',
      clubId: null,
      linked: false,
    });
    expect(applicationsRoute('/applications/club/', '')).toMatchObject({ clubId: null });
    expect(applicationsRoute('/applications/club/abc', '')).toBeNull();
  });

  it('leaves other pages alone', () => {
    for (const path of [
      '/',
      '/applications/club/abc',
      '/applications/club/7/members',
      '/applications/other',
      '/leader',
    ]) {
      expect(applicationsRoute(path, ''), path).toBeNull();
    }
  });

  it('builds the settings address', () => {
    expect(APPLICATIONS_PATH).toBe('/applications');
    expect(clubApplicationsPath(7)).toBe('/applications/club/7');
    expect(clubApplicationsPath('7', true)).toBe('/applications/club/7?linked=1');
  });
});

describe('isSettingsRoute', () => {
  it('matches the settings page with or without a trailing slash', () => {
    expect(isSettingsRoute('/settings')).toBe(true);
    expect(isSettingsRoute('/settings/')).toBe(true);
    expect(isSettingsRoute('/settings/other')).toBe(false);
    expect(isSettingsRoute('/applications')).toBe(false);
  });
});

describe('compare route', () => {
  it('reads the club and its trainers in order', () => {
    expect(
      applicationsRoute('/applications/club/7/compare', '?trainers=100000000011,1000-0000-0022'),
    ).toEqual({
      page: 'compare',
      clubId: '7',
      trainerIds: ['100000000011', '100000000022'],
      requirement: null,
    });
  });

  it('drops broken and repeated IDs and keeps at most five', () => {
    const many = Array.from({ length: 8 }, (_, i) => `10000000001${i}`).join(',');
    expect(
      applicationsRoute('/applications/club/7/compare/', '?trainers=me,100000000011,100000000011'),
    ).toEqual({ page: 'compare', clubId: '7', trainerIds: ['100000000011'], requirement: null });
    const route = applicationsRoute('/applications/club/7/compare', `?trainers=${many}`);
    expect(route?.page === 'compare' && route.trainerIds).toHaveLength(MAX_COMPARED);
  });

  it('shows no trainers without any, and leaves the leader page alone', () => {
    expect(applicationsRoute('/applications/club/7/compare', '')).toEqual({
      page: 'compare',
      clubId: '7',
      trainerIds: [],
      requirement: null,
    });
    expect(applicationsRoute('/applications/club/7', '')).toEqual({
      page: 'club',
      clubId: '7',
      linked: false,
    });
  });

  it('reads a requirement, and keeps it in the address', () => {
    const requirement = { fans: 8_000_000, per: 'week' as const };
    expect(applicationsRoute('/applications/club/7/compare', '?need=8000000&per=week')).toEqual({
      page: 'compare',
      clubId: '7',
      trainerIds: [],
      requirement,
    });
    expect(clubComparePath(7, ['100000000011'], requirement)).toBe(
      '/applications/club/7/compare?trainers=100000000011&need=8000000&per=week',
    );
    expect(clubComparePath(7, [], requirement)).toBe(
      '/applications/club/7/compare?need=8000000&per=week',
    );
  });

  it('builds the address', () => {
    expect(clubComparePath(7)).toBe('/applications/club/7/compare');
    expect(clubComparePath('7', ['100000000011', '100000000022'])).toBe(
      '/applications/club/7/compare?trainers=100000000011%2C100000000022',
    );
  });
});

describe('board routes', () => {
  it('reads the board, and whether to open the trainer’s listing', () => {
    expect(applicationsRoute(BOARD_PATH, '')).toEqual({ page: 'board', post: false });
    expect(applicationsRoute(`${BOARD_PATH}/`, '?post=1')).toEqual({ page: 'board', post: true });
    expect(applicationsRoute(BOARD_PATH, '?post=yes')).toEqual({ page: 'board', post: false });
  });

  it('builds the addresses back', () => {
    expect(boardPath()).toBe('/recruitment-board');
    expect(boardPath(true)).toBe('/recruitment-board?post=1');
    expect(applicationsRoute('/recruitment-board', '?post=1')).toEqual({
      page: 'board',
      post: true,
    });
  });

  it('leaves similar addresses alone', () => {
    expect(applicationsRoute('/recruitment-board/more', '')).toBeNull();
    expect(applicationsRoute('/applications/club/12/board', '')).toBeNull();
    expect(applicationsRoute('/recruitment_board', '')).toBeNull();
  });

  it('sends the old address on to the board, keeping the query', () => {
    expect(legacyBoardRedirect('/applications/ads', '')).toBe('/recruitment-board');
    expect(legacyBoardRedirect('/applications/ads/', '?post=1')).toBe('/recruitment-board?post=1');
    expect(legacyBoardRedirect('/applications/ads/more', '')).toBeNull();
    expect(legacyBoardRedirect('/applications', '')).toBeNull();
    expect(legacyBoardRedirect('/recruitment-board', '')).toBeNull();
  });
});

describe('isDeckCollectionRoute', () => {
  it('matches the collection page, with or without a trailing slash', () => {
    expect(isDeckCollectionRoute('/deck-planner/collection')).toBe(true);
    expect(isDeckCollectionRoute('/deck-planner/collection/')).toBe(true);
    expect(isDeckCollectionRoute('/deck-planner')).toBe(false);
  });
});

describe('isDeckTiersRoute', () => {
  it('matches the tier list page, with or without a trailing slash', () => {
    expect(isDeckTiersRoute('/deck-planner/tiers')).toBe(true);
    expect(isDeckTiersRoute('/deck-planner/tiers/')).toBe(true);
    expect(isDeckTiersRoute('/deck-planner/tiers/x')).toBe(false);
  });
});

describe('isDeckSetupRoute', () => {
  it('matches the setup page, with or without a trailing slash', () => {
    expect(isDeckSetupRoute('/deck-planner/setup')).toBe(true);
    expect(isDeckSetupRoute('/deck-planner/setup/')).toBe(true);
    expect(isDeckSetupRoute('/deck-planner/setup/x')).toBe(false);
  });
});
