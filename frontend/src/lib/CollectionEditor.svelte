<!--
  @component
  The Deck Planner collection: the page's title beside its tabs (support cards, trainees,
  veterans), then a sticky glass sidebar (the page's counts and uploader, then search and filters)
  beside a grid of support cards or trainees, or the page's veterans. A card or trainee opens a
  dialog with its details and a − / + stepper; with Quick select on, each tap adds a copy or a
  star instead, then goes back to not owned.
-->

<script lang="ts">
  import type { Snippet } from 'svelte';

  import {
    APTITUDE_GROUPS,
    CARD_TYPES,
    MAX_LIMIT_BREAK,
    RARITIES,
    RUNNING_STYLES,
    cardDisplayName,
    type Aptitude,
    type CardPool,
    type CardType,
    type PoolCard,
    type PoolOutfit,
    type Rarity,
    type RunningStyle,
  } from './card-pool';
  import CardDialog from './CardDialog.svelte';
  import CardFace from './CardFace.svelte';
  import {
    cycleCard,
    cycleOutfit,
    setCardLimitBreak,
    setOutfitStars,
    type Collection,
  } from './collection';
  import { t } from './i18n';
  import TraineeDialog from './TraineeDialog.svelte';
  import type { CollectionTab } from './umadump';

  interface Props {
    pool: CardPool;
    collection: Collection;
    onchange: (collection: Collection) => void;
    /** The page's title, beside the tabs. */
    heading: string;
    /** The tab shown. */
    tab?: CollectionTab;
    /** How many veterans the Veterans tab has. */
    veteranCount: number;
    /** The Veterans tab's panel. */
    veterans?: Snippet;
    /** The top of the sidebar: the page's counts and uploader. */
    top?: Snippet;
    /** The bottom of the sidebar, such as a clear button. */
    bottom?: Snippet;
  }

  let {
    pool,
    collection,
    onchange,
    heading,
    tab = $bindable('cards'),
    veteranCount,
    veterans,
    top,
    bottom,
  }: Props = $props();

  const TABS: CollectionTab[] = ['cards', 'outfits', 'veterans'];
  const tabCounts = $derived({
    cards: collection.cards.length,
    outfits: collection.outfits.length,
    veterans: veteranCount,
  });
  let tabButtons: Record<string, HTMLButtonElement> = {};

  // Arrow keys, Home and End move between the tabs, as in a tab list.
  function tabKey(event: KeyboardEvent) {
    const at = TABS.indexOf(tab);
    const next =
      event.key === 'ArrowRight'
        ? (at + 1) % TABS.length
        : event.key === 'ArrowLeft'
          ? (at + TABS.length - 1) % TABS.length
          : event.key === 'Home'
            ? 0
            : event.key === 'End'
              ? TABS.length - 1
              : null;
    if (next === null) return;
    event.preventDefault();
    tab = TABS[next]!;
    tabButtons[tab]?.focus();
  }

  const PIP_INDEXES = Array.from({ length: MAX_LIMIT_BREAK }, (_, i) => i);
  /** Trainees start at 1 to 3 stars. */
  const STARTING_STARS = [1, 2, 3];
  /** The aptitudes a trainee can be filtered by: track and distance. */
  const APTITUDE_FILTERS = [APTITUDE_GROUPS.track, APTITUDE_GROUPS.distance];

  let query = $state('');
  let ownedOnly = $state(false);
  /** Each tap adds a copy or a star, without opening the details. */
  let quick = $state(false);
  // Card filters, and trainee filters; empty means all.
  let types = $state<CardType[]>([]);
  let rarities = $state<Rarity[]>([]);
  let startingStars = $state<number[]>([]);
  let styles = $state<RunningStyle[]>([]);
  let aptitudes = $state<Aptitude[]>([]);
  // On phones the filters fold behind a button, as the navbar's extra buttons do.
  let filtersOpen = $state(false);
  const filtering = $derived(
    ownedOnly ||
      quick ||
      (tab === 'cards'
        ? types.length > 0 || rarities.length > 0
        : startingStars.length > 0 || styles.length > 0 || aptitudes.length > 0),
  );
  let openCard = $state<PoolCard | null>(null);
  let openOutfit = $state<PoolOutfit | null>(null);

  const limitBreaks = $derived(new Map(collection.cards.map((c) => [c.id, c.limit_break])));
  const stars = $derived(new Map(collection.outfits.map((o) => [o.id, o.stars])));

  const matches = (item: { name: string; title: string; character: string }) => {
    const words = query.trim().toLocaleLowerCase();
    return (
      words === '' ||
      [item.name, item.title, item.character].some((s) => s.toLocaleLowerCase().includes(words))
    );
  };

  const cards = $derived(
    pool.cards
      .filter((c) => types.length === 0 || types.includes(c.type))
      .filter((c) => rarities.length === 0 || rarities.includes(c.rarity))
      .filter(matches)
      .filter((c) => !ownedOnly || limitBreaks.has(c.id))
      .slice()
      .sort((a, b) => RARITIES.indexOf(a.rarity) - RARITIES.indexOf(b.rarity) || b.id - a.id),
  );

  /** Whether she has `aptitude` at A or better at her stars (her starting stars if not owned). */
  function goodAt(outfit: PoolOutfit, aptitude: Aptitude): boolean {
    const grade = outfit.byStars[stars.get(outfit.id) ?? outfit.defaultStars]?.aptitudes[aptitude];
    return grade === 'S' || grade === 'A';
  }

  const outfits = $derived(
    pool.outfits
      .filter((o) => matches(o) && (!ownedOnly || stars.has(o.id)))
      .filter((o) => startingStars.length === 0 || startingStars.includes(o.defaultStars))
      .filter((o) => styles.length === 0 || (o.runningStyle && styles.includes(o.runningStyle)))
      .filter((o) => aptitudes.every((a) => goodAt(o, a)))
      .slice()
      .sort((a, b) => a.character.localeCompare(b.character) || a.id - b.id),
  );

  const toggle = <T,>(list: T[], item: T): T[] =>
    list.includes(item) ? list.filter((x) => x !== item) : [...list, item];

  const limitBreakLabel = (lb: number) =>
    lb === MAX_LIMIT_BREAK ? t('deck.mlb') : t('deck.lb', { n: lb });

  function cardLabel(card: PoolCard): string {
    const lb = limitBreaks.get(card.id);
    const state = lb === undefined ? t('deck.notOwned') : limitBreakLabel(lb);
    return t('deck.card.label', { name: cardDisplayName(card), rarity: card.rarity, state });
  }

  function outfitLabel(outfit: PoolOutfit): string {
    const n = stars.get(outfit.id);
    const state = n === undefined ? t('deck.notOwned') : t('deck.stars', { n });
    return t('deck.outfit.label', { name: `${outfit.character} [${outfit.title}]`, state });
  }

  function tapCard(card: PoolCard) {
    if (quick) onchange(cycleCard(collection, card));
    else openCard = card;
  }

  function tapOutfit(outfit: PoolOutfit) {
    if (quick) onchange(cycleOutfit(collection, outfit));
    else openOutfit = outfit;
  }
</script>

<div class="layout">
  <header class="pagehead">
    <h1>{heading}</h1>
    <div
      class="tabs glass"
      role="tablist"
      aria-label={t('deck.tabs.label')}
      tabindex="-1"
      onkeydown={tabKey}
    >
      {#each TABS as each (each)}
        <button
          type="button"
          role="tab"
          id={`collection-tab-${each}`}
          class="tab"
          aria-selected={tab === each}
          aria-controls="collection-panel"
          tabindex={tab === each ? 0 : -1}
          bind:this={tabButtons[each]}
          onclick={() => (tab = each)}
        >
          <svg
            class="tab-icon"
            viewBox="0 0 24 24"
            width="19"
            height="19"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            {#if each === 'cards'}
              <rect x="7" y="3" width="12" height="16" rx="2" />
              <path d="M5 6.5v12.5a2 2 0 0 0 2 2h9" />
            {:else if each === 'outfits'}
              <circle cx="12" cy="8" r="4" />
              <path d="M4.5 21a7.5 7.5 0 0 1 15 0" />
            {:else}
              <path d="M7 4h10v4a5 5 0 0 1-10 0z" />
              <path
                d="M7 6H4.5a2.5 2.5 0 0 0 2.5 4M17 6h2.5a2.5 2.5 0 0 1-2.5 4M12 13v4M8.5 21h7l-1-4h-5z"
              />
            {/if}
          </svg>
          <span class="tab-label">{t(`deck.tab.${each}`)}</span>
          <span class="tab-count" aria-hidden="true">{tabCounts[each]}</span>
        </button>
      {/each}
    </div>
  </header>

  <aside class="sidebar glass" aria-label={t('deck.editor.label')}>
    {@render top?.()}

    {#if tab !== 'veterans'}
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
            placeholder={t('deck.filter.search')}
            aria-label={t('deck.filter.search')}
            bind:value={query}
          />
        </span>
        <button
          type="button"
          class="fold glass"
          aria-label={t('deck.filter.more')}
          title={t('deck.filter.more')}
          aria-expanded={filtersOpen}
          aria-controls="collection-filters"
          onclick={() => (filtersOpen = !filtersOpen)}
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
          {#if filtering}
            <span class="dot" aria-hidden="true"></span>
          {/if}
        </button>
      </div>

      <div class="extra" id="collection-filters" class:open={filtersOpen}>
        {#if tab === 'cards'}
          <div class="group">
            <h3>{t('deck.filter.rarity')}</h3>
            <div class="toggles" role="group" aria-label={t('deck.filter.rarity')}>
              {#each RARITIES as rarity (rarity)}
                {@const icon = pool.icons.rarity[rarity]}
                <button
                  type="button"
                  class="toggle"
                  aria-pressed={rarities.includes(rarity)}
                  aria-label={rarity}
                  title={rarity}
                  onclick={() => (rarities = toggle(rarities, rarity))}
                >
                  {#if icon}
                    <img src={icon} alt="" width="70" height="70" />
                  {:else}
                    <span class="text">{rarity}</span>
                  {/if}
                </button>
              {/each}
            </div>
          </div>
          <div class="group">
            <h3>{t('deck.filter.type')}</h3>
            <div class="toggles" role="group" aria-label={t('deck.filter.type')}>
              {#each CARD_TYPES as option (option)}
                {@const icon = pool.icons.cardType[option]}
                <button
                  type="button"
                  class="toggle"
                  aria-pressed={types.includes(option)}
                  aria-label={t(`deck.type.${option}`)}
                  title={t(`deck.type.${option}`)}
                  onclick={() => (types = toggle(types, option))}
                >
                  {#if icon}
                    <img src={icon} alt="" width="72" height="72" />
                  {:else}
                    <span class="text">{t(`deck.type.${option}`)}</span>
                  {/if}
                </button>
              {/each}
            </div>
          </div>
        {:else}
          <div class="group">
            <h3>{t('deck.filter.stars')}</h3>
            <div class="toggles" role="group" aria-label={t('deck.filter.stars')}>
              {#each STARTING_STARS as n (n)}
                <button
                  type="button"
                  class="toggle chip"
                  aria-pressed={startingStars.includes(n)}
                  aria-label={t('deck.stars', { n })}
                  onclick={() => (startingStars = toggle(startingStars, n))}
                >
                  <span class="stars" aria-hidden="true">{'★'.repeat(n)}</span>
                </button>
              {/each}
            </div>
          </div>
          <div class="group">
            <h3>{t('deck.filter.style')}</h3>
            <div class="toggles fill" role="group" aria-label={t('deck.filter.style')}>
              {#each RUNNING_STYLES as style (style)}
                <button
                  type="button"
                  class="toggle chip"
                  aria-pressed={styles.includes(style)}
                  title={t(`deck.styleName.${style}`)}
                  onclick={() => (styles = toggle(styles, style))}
                >
                  {t(`deck.aptitude.${style}`)}
                </button>
              {/each}
            </div>
          </div>
          <div class="group">
            <h3>{t('deck.filter.aptitude')}</h3>
            {#each APTITUDE_FILTERS as keys, i (i)}
              <div class="toggles fill" role="group" aria-label={t('deck.filter.aptitude')}>
                {#each keys as key (key)}
                  <button
                    type="button"
                    class="toggle chip"
                    aria-pressed={aptitudes.includes(key)}
                    onclick={() => (aptitudes = toggle(aptitudes, key))}
                  >
                    {t(`deck.aptitude.${key}`)}
                  </button>
                {/each}
              </div>
            {/each}
          </div>
        {/if}

        <div class="pills">
          <button
            type="button"
            class="pill glass"
            role="switch"
            aria-checked={quick}
            title={t('deck.filter.quickAbout')}
            onclick={() => (quick = !quick)}
          >
            <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
              <path d="M9 1.5 3 9h4.5L7 14.5 13 7H8.5z" fill="currentColor" />
            </svg>
            {t('deck.filter.quick')}
          </button>
          <button
            type="button"
            class="pill glass"
            role="switch"
            aria-checked={ownedOnly}
            onclick={() => (ownedOnly = !ownedOnly)}
          >
            <svg
              viewBox="0 0 16 16"
              width="14"
              height="14"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="m3 8.5 3 3 7-7" />
            </svg>
            {t('deck.filter.owned')}
          </button>
        </div>
      </div>
    {/if}

    {@render bottom?.()}
  </aside>

  <div class="main" id="collection-panel" role="tabpanel" aria-labelledby={`collection-tab-${tab}`}>
    {#if tab === 'veterans'}
      {@render veterans?.()}
    {:else if tab === 'cards'}
      {#if cards.length === 0}
        <p class="empty">{t('deck.noMatch')}</p>
      {:else}
        <ul class="grid">
          {#each cards as card (card.id)}
            {@const lb = limitBreaks.get(card.id)}
            <li>
              <button
                type="button"
                class="card-tile"
                class:owned={lb !== undefined}
                aria-label={cardLabel(card)}
                title={cardDisplayName(card)}
                aria-haspopup={quick ? undefined : 'dialog'}
                onclick={() => tapCard(card)}
              >
                <CardFace {card} icons={pool.icons} lazy />
                <span class="state" aria-hidden="true">
                  {#if lb === undefined}
                    {t('deck.notOwned')}
                  {:else}
                    <span class="pips">
                      {#each PIP_INDEXES as i (i)}
                        <span class="pip" class:on={i < lb}></span>
                      {/each}
                    </span>
                    {limitBreakLabel(lb)}
                  {/if}
                </span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {:else if outfits.length === 0}
      <p class="empty">{t('deck.noMatch')}</p>
    {:else}
      <ul class="grid">
        {#each outfits as outfit (outfit.id)}
          {@const n = stars.get(outfit.id)}
          <li>
            <button
              type="button"
              class="tile glass"
              class:owned={n !== undefined}
              aria-label={outfitLabel(outfit)}
              title={`${outfit.character} [${outfit.title}]`}
              aria-haspopup={quick ? undefined : 'dialog'}
              onclick={() => tapOutfit(outfit)}
            >
              {#if outfit.portrait}
                <img src={outfit.portrait} alt="" loading="lazy" width="128" height="128" />
              {:else}
                <span class="placeholder" aria-hidden="true"></span>
              {/if}
              <span class="state" aria-hidden="true">
                {n === undefined ? t('deck.notOwned') : t('deck.stars', { n })}
              </span>
              <span class="name" aria-hidden="true">{outfit.character}</span>
              <span class="title" aria-hidden="true">{outfit.title}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

{#if openCard}
  {@const card = openCard}
  <CardDialog
    {card}
    {pool}
    limitBreak={limitBreaks.get(card.id)}
    onchange={(lb) => onchange(setCardLimitBreak(collection, card, lb))}
    onclose={() => (openCard = null)}
  />
{/if}

{#if openOutfit}
  {@const outfit = openOutfit}
  <TraineeDialog
    {outfit}
    {pool}
    stars={stars.get(outfit.id)}
    onchange={(n) => onchange(setOutfitStars(collection, outfit, n))}
    onclose={() => (openOutfit = null)}
  />
{/if}

<style>
  /* A sticky sidebar beside the grid; on narrow screens the sidebar sits on top. */
  .layout {
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr);
    gap: 28px;
    align-items: start;
  }

  .sidebar {
    position: sticky;
    top: 76px;
    display: flex;
    flex-direction: column;
    gap: 18px;
    max-height: calc(100vh - 96px);
    padding: 18px;
    overflow-y: auto;
    border-radius: 24px;
  }

  @media (max-width: 900px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
    }

    .sidebar {
      position: static;
      max-height: none;
    }
  }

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

  /* The title in its own cell above the sidebar, centred both ways; the tabs span the grid's
     width beside it. */
  .pagehead {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    align-items: center;
  }

  h1 {
    display: grid;
    place-items: center;
    align-self: stretch;
    margin: 0;
    font-size: clamp(1.5rem, 2.4vw, 2rem);
    letter-spacing: -0.02em;
    line-height: 1.15;
    text-align: center;
  }

  .tabs {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 4px;
    padding: 4px;
    border-radius: 16px;
  }

  .tab {
    display: flex;
    gap: 10px;
    align-items: center;
    justify-content: center;
    min-width: 0;
    height: 44px;
    padding: 0 14px;
    color: var(--text-2);
    font-weight: 600;
    background: none;
    border: 1px solid transparent;
    border-radius: 12px;
  }

  .tab:hover {
    background: var(--glass);
  }

  .tab:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .tab-icon {
    flex: none;
    color: var(--muted);
  }

  .tab-label {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .tab-count {
    min-width: 24px;
    padding: 1px 8px;
    color: var(--muted);
    font-size: 0.75rem;
    font-weight: 700;
    background: var(--surface);
    border-radius: 999px;
  }

  .tab[aria-selected='true'] {
    color: var(--text);
    font-weight: 700;
    background:
      linear-gradient(135deg, rgb(212 175 55 / 24%), rgb(212 175 55 / 6%)), var(--glass-strong);
    border-color: var(--accent);
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 3px 12px rgb(212 175 55 / 18%);
  }

  .tab[aria-selected='true'] .tab-icon {
    color: var(--accent);
  }

  .tab[aria-selected='true'] .tab-count {
    color: var(--on-accent);
    background: var(--accent);
  }

  @media (max-width: 900px) {
    .pagehead {
      grid-template-columns: minmax(0, 1fr);
      gap: 10px;
    }
  }

  @media (max-width: 640px) {
    .tab {
      gap: 6px;
      padding: 0 6px;
      font-size: 0.85rem;
    }

    .tab-icon {
      display: none;
    }
  }

  @media (max-width: 480px) {
    .tab-count {
      display: none;
    }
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

  /* Some filter is on, though they're folded away. */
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

  /* Filter buttons: the game's icons, or short text chips. None pressed shows everything. */
  .toggles {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .toggles.fill {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }

  .toggle {
    display: grid;
    place-items: center;
    min-width: 40px;
    height: 40px;
    padding: 4px;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 12px;
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 4px 12px var(--glass-shadow);
  }

  .toggle:hover:not(:disabled) {
    background: var(--glass-strong);
  }

  .toggle img {
    width: 30px;
    height: 30px;
    opacity: 0.55;
    filter: grayscale(0.6);
  }

  .toggle[aria-pressed='true'] {
    background: var(--glass-strong);
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  .toggle[aria-pressed='true'] img {
    opacity: 1;
    filter: none;
  }

  .toggle .text {
    padding: 0 4px;
    font-size: 0.8rem;
    font-weight: 700;
  }

  .toggle.chip {
    height: 34px;
    padding: 0 12px;
    color: var(--text-2);
    font-size: 0.8rem;
    font-weight: 600;
  }

  .toggles.fill .toggle.chip {
    min-width: 0;
    padding: 0 4px;
  }

  .toggle.chip[aria-pressed='true'],
  .pill[aria-checked='true'] {
    color: var(--text);
    background:
      linear-gradient(135deg, rgb(212 175 55 / 22%), rgb(212 175 55 / 6%)), var(--glass-strong);
    border-color: var(--accent);
  }

  .stars {
    color: var(--accent);
    letter-spacing: -1px;
  }

  /* Two toggle pills side by side: the icon and edge light up when on. */
  .pills {
    display: flex;
    gap: 8px;
  }

  .pill {
    display: inline-flex;
    flex: 1 1 0;
    gap: 6px;
    align-items: center;
    justify-content: center;
    min-width: 0;
    height: 38px;
    padding: 0 10px;
    color: var(--text-2);
    font-weight: 600;
    white-space: nowrap;
    border-radius: 999px;
  }

  .pill svg {
    flex: none;
    color: var(--muted);
  }

  .pill[aria-checked='true'] svg {
    color: var(--accent);
  }

  .pill:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .empty {
    color: var(--text-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(150px, 30%), 1fr));
    gap: 16px 12px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .grid > li {
    min-width: 0;
  }

  .tile {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    padding: 8px;
    text-align: center;
    border-radius: 16px;
    opacity: 0.55;
  }

  .tile:hover:not(:disabled) {
    background: var(--glass-strong);
  }

  .tile.owned {
    border-color: var(--accent);
    opacity: 1;
  }

  .tile img,
  .placeholder {
    width: 100%;
    height: auto;
    aspect-ratio: 1;
    border-radius: 10px;
  }

  .placeholder {
    display: block;
    background: var(--surface);
  }

  .state {
    display: flex;
    gap: 6px;
    align-items: center;
    justify-content: center;
    font-size: 0.8rem;
    font-weight: 600;
  }

  .pips {
    display: inline-flex;
    gap: 2px;
  }

  .pip {
    width: 6px;
    height: 6px;
    border: 1px solid var(--accent);
    border-radius: 50%;
  }

  .pip.on {
    background: var(--accent);
  }

  .name,
  .title {
    overflow: hidden;
    font-size: 0.8rem;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .title {
    color: var(--text-2);
    font-size: 0.75rem;
  }

  /* Cards are drawn as the game lists them; ones not owned are faded and grey. */
  .card-tile {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    padding: 0;
    color: inherit;
    background: none;
    border: 0;
    border-radius: var(--radius);
  }

  .card-tile :global(.card) {
    transition:
      filter 0.15s,
      opacity 0.15s,
      transform 0.15s;
  }

  .card-tile:not(.owned) :global(.card) {
    opacity: 0.45;
    filter: grayscale(0.8);
  }

  .card-tile:hover {
    background: none;
  }

  .card-tile:hover :global(.card) {
    transform: translateY(-2px);
  }
</style>
