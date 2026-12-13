<!--
  @component
  The Deck Planner's support card tier list: a poster per card type, ranked by the published tier
  list. The view (type, scenario, limit break) is kept in the address so it can be shared. Shown
  only while the server offers the Deck Planner.
-->

<script lang="ts">
  import { onMount } from 'svelte';

  import { fetchCardPool, type CardPool } from './card-pool';
  import { deckPlanner } from './deck-planner.svelte';
  import { applyFeatures } from './features';
  import { t } from './i18n';
  import { language } from './language.svelte';
  import NavBar from './NavBar.svelte';
  import ReleaseNotes from './ReleaseNotes.svelte';
  import { hasUnseenRelease, markReleaseSeen, RELEASES } from './releases';
  import { DECK_TIERS_PATH } from './route';
  import SiteFooter from './SiteFooter.svelte';
  import {
    fetchTierList,
    readTierView,
    tierViewQuery,
    type TierList,
    type TierView,
  } from './tier-list';
  import TierPoster from './TierPoster.svelte';

  const storage = typeof localStorage === 'undefined' ? undefined : localStorage;

  let readingReleases = $state(false);
  let unseenRelease = $state(hasUnseenRelease(storage));

  function openReleases() {
    readingReleases = true;
    unseenRelease = false;
    markReleaseSeen(storage);
  }

  /** Whether the server has said if the Deck Planner is offered. */
  let featuresKnown = $state(false);
  let data = $state<
    | { phase: 'loading' }
    | { phase: 'missing' }
    | { phase: 'error' }
    | { phase: 'ready'; pool: CardPool; tiers: TierList }
  >({ phase: 'loading' });

  const initial = readTierView(window.location.search);
  const address = `${window.location.host}${DECK_TIERS_PATH}`;

  let loads: AbortController | null = null;

  function load() {
    loads?.abort();
    loads = new AbortController();
    const options = { signal: loads.signal };
    data = { phase: 'loading' };
    Promise.all([fetchCardPool(options), fetchTierList(options)]).then(
      ([pool, tiers]) => {
        data =
          pool && tiers && tiers.scenarios.length > 0
            ? { phase: 'ready', pool, tiers }
            : { phase: 'missing' };
      },
      (error: unknown) => {
        if (!(error instanceof DOMException && error.name === 'AbortError')) {
          data = { phase: 'error' };
        }
      },
    );
  }

  function keepView(view: TierView) {
    const query = tierViewQuery(view);
    if (query !== window.location.search) {
      history.replaceState(history.state, '', `${window.location.pathname}${query}`);
    }
  }

  $effect(() => {
    document.documentElement.lang = language.current;
    document.title = t('deck.tiers.title');
  });

  onMount(() => {
    const features = new AbortController();
    void applyFeatures({ signal: features.signal }).then(() => {
      featuresKnown = true;
      if (deckPlanner.enabled) load();
    });
    return () => {
      features.abort();
      loads?.abort();
    };
  });
</script>

<NavBar onreleases={openReleases} unseen={unseenRelease} />

<main>
  {#if !featuresKnown}
    <p class="status" role="status">{t('deck.loading')}</p>
  {:else if !deckPlanner.enabled}
    <p class="status">{t('deck.unavailable')}</p>
  {:else}
    <h1>{t('deck.tiers.heading')}</h1>

    {#if data.phase === 'loading'}
      <p class="status" role="status">{t('deck.tiers.loading')}</p>
    {:else if data.phase === 'missing'}
      <p class="status">{t('deck.tiers.missing')}</p>
    {:else if data.phase === 'error'}
      <div class="status" role="alert">
        <p>{t('deck.tiers.error')}</p>
        <button type="button" onclick={load}>{t('deck.pool.retry')}</button>
      </div>
    {:else}
      <TierPoster pool={data.pool} tiers={data.tiers} {address} {initial} onview={keepView} />
    {/if}
  {/if}
</main>

<SiteFooter />

{#if readingReleases}
  <ReleaseNotes releases={RELEASES} onclose={() => (readingReleases = false)} />
{/if}

<style>
  main {
    max-width: var(--page-max);
    padding-top: 24px;
  }

  h1 {
    margin: 0 0 16px;
    font-size: clamp(1.75rem, 4vw, 2.5rem);
    letter-spacing: -0.02em;
    line-height: 1.15;
  }

  .status {
    text-align: center;
    color: var(--text-2);
  }
</style>
