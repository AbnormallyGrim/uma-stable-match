<!--
  @component
  The Veterans tab's sidebar: search by name or skill, filters for her own blue and pink sparks
  and the scenario she trained in, and the sort.
-->

<script lang="ts">
  import { APTITUDE_GROUPS, STATS, type Aptitude, type CardPool, type Stat } from './card-pool';
  import { t } from './i18n';
  import { VETERAN_SORTS, type Veteran, type VeteranView } from './veterans';

  interface Props {
    pool: CardPool;
    /** Every veteran kept, for the scenarios they trained in. */
    veterans: Veteran[];
    view: VeteranView;
  }

  let { pool, veterans, view = $bindable() }: Props = $props();

  const PINK: Aptitude[] = Object.values(APTITUDE_GROUPS).flat() as Aptitude[];
  const scenarios = $derived([...new Set(veterans.map((v) => v.scenarioId))].sort((a, b) => a - b));

  // On phones the filters fold behind a button beside the search, as on the other tabs.
  let open = $state(false);
  const filtering = $derived(
    view.blue.length > 0 ||
      view.pink.length > 0 ||
      view.scenarios.length > 0 ||
      view.sort !== 'score',
  );

  const toggle = <T,>(list: T[], item: T): T[] =>
    list.includes(item) ? list.filter((x) => x !== item) : [...list, item];
</script>

<div class="search-row">
  <span class="search">
    <svg
      viewBox="0 0 16 16"
      width="16"
      height="16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      aria-hidden="true"
    >
      <circle cx="7" cy="7" r="4.5" />
      <path d="m10.5 10.5 3 3" />
    </svg>
    <input
      type="search"
      placeholder={t('deck.veteran.search')}
      aria-label={t('deck.veteran.search')}
      bind:value={view.query}
    />
  </span>
  <button
    type="button"
    class="fold glass"
    aria-label={t('deck.filter.more')}
    title={t('deck.filter.more')}
    aria-expanded={open}
    aria-controls="veteran-filters"
    onclick={() => (open = !open)}
  >
    <svg
      viewBox="0 0 16 16"
      width="16"
      height="16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M2 4.5h7M12 4.5h2M2 11.5h2M7 11.5h7" />
      <circle cx="10.5" cy="4.5" r="1.5" />
      <circle cx="5.5" cy="11.5" r="1.5" />
    </svg>
    {#if filtering}<span class="dot" aria-hidden="true"></span>{/if}
  </button>
</div>

<div class="extra" id="veteran-filters" class:open>
  <div class="group">
    <h3>{t('deck.veteran.blue')}</h3>
    <div class="toggles five" role="group" aria-label={t('deck.veteran.blue')}>
      {#each STATS as stat (stat)}
        {@const icon = pool.icons.cardType[stat]}
        <button
          type="button"
          class="toggle"
          class:icon
          aria-pressed={view.blue.includes(stat)}
          aria-label={t(`deck.type.${stat}`)}
          title={t(`deck.type.${stat}`)}
          onclick={() => (view.blue = toggle<Stat>(view.blue, stat))}
        >
          {#if icon}
            <img src={icon} alt="" width="72" height="72" />
          {:else}
            {t(`deck.type.${stat}`)}
          {/if}
        </button>
      {/each}
    </div>
  </div>

  <div class="group">
    <h3>{t('deck.veteran.pink')}</h3>
    <div class="toggles" role="group" aria-label={t('deck.veteran.pink')}>
      {#each PINK as key (key)}
        <button
          type="button"
          class="toggle"
          aria-pressed={view.pink.includes(key)}
          onclick={() => (view.pink = toggle(view.pink, key))}
        >
          {t(`deck.aptitude.${key}`)}
        </button>
      {/each}
    </div>
  </div>

  {#if scenarios.length > 1}
    <div class="group">
      <h3>{t('deck.veteran.scenario')}</h3>
      <div class="toggles wrap" role="group" aria-label={t('deck.veteran.scenario')}>
        {#each scenarios as id (id)}
          <button
            type="button"
            class="toggle"
            aria-pressed={view.scenarios.includes(id)}
            onclick={() => (view.scenarios = toggle(view.scenarios, id))}
          >
            {pool.scenarios[id] ?? t('deck.veteran.scenarioId', { id: String(id) })}
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <label class="group">
    <h3>{t('deck.veteran.sort')}</h3>
    <select class="glass" bind:value={view.sort}>
      {#each VETERAN_SORTS as sort (sort)}
        <option value={sort}>{t(`deck.veteran.sort.${sort}`)}</option>
      {/each}
    </select>
  </label>
</div>

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  h3 {
    margin: 0;
    color: var(--muted);
    font-size: 0.7rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .search-row {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .search {
    position: relative;
    display: flex;
    flex: 1;
    min-width: 0;
  }

  .extra {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .fold {
    position: relative;
    display: none;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    padding: 0;
    color: var(--text-2);
    border-radius: 999px;
  }

  .fold[aria-expanded='true'] {
    color: var(--accent);
  }

  .dot {
    position: absolute;
    top: 1px;
    right: 1px;
    width: 9px;
    height: 9px;
    background: var(--accent);
    border: 2px solid var(--bg);
    border-radius: 50%;
    box-sizing: content-box;
  }

  @media (max-width: 560px) {
    .fold {
      display: inline-flex;
    }

    .extra:not(.open) {
      display: none;
    }
  }

  .search svg {
    position: absolute;
    z-index: 1;
    top: 50%;
    left: 14px;
    color: var(--text-2);
    translate: 0 -50%;
    pointer-events: none;
  }

  .search input {
    flex: 1;
    min-width: 0;
    height: 40px;
    padding: 0 16px 0 38px;
    background: var(--glass);
    border-radius: 999px;
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 4px 16px var(--glass-shadow);
  }

  .search input:focus {
    background: var(--glass-strong);
    border-color: var(--accent);
    outline: none;
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 0 0 3px rgb(212 175 55 / 25%);
  }

  .toggles {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 4px;
  }

  .toggles.five {
    grid-template-columns: repeat(5, minmax(0, 1fr));
  }

  .toggles.wrap {
    display: flex;
    flex-wrap: wrap;
  }

  .toggle {
    min-width: 0;
    height: 34px;
    padding: 0 6px;
    overflow: hidden;
    color: var(--text-2);
    font-size: 0.75rem;
    font-weight: 600;
    white-space: nowrap;
    text-overflow: ellipsis;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 12px;
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 4px 12px var(--glass-shadow);
  }

  .toggle.icon {
    display: grid;
    place-items: center;
    height: 40px;
  }

  .toggle img {
    width: 26px;
    height: 26px;
    opacity: 0.55;
    filter: grayscale(0.6);
  }

  .toggle[aria-pressed='true'] img {
    opacity: 1;
    filter: none;
  }

  .wrap .toggle {
    padding: 0 12px;
  }

  .toggle:hover {
    background: var(--glass-strong);
  }

  .toggle[aria-pressed='true'] {
    color: var(--text);
    background:
      linear-gradient(135deg, rgb(212 175 55 / 22%), rgb(212 175 55 / 6%)), var(--glass-strong);
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  select {
    height: 38px;
    padding: 0 12px;
    border-radius: 12px;
  }
</style>
