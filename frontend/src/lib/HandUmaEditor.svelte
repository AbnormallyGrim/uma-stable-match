<!--
  @component
  One uma entered by hand: first her uma from a searchable grid, then her sparks by colour (one
  blue, one pink, her own green, and white ones found by name). Only sparks the card pool has are
  offered.
-->

<script lang="ts">
  import { APTITUDE_GROUPS, STATS, type Aptitude, type CardPool, type Stat } from './card-pool';
  import Dropdown from './Dropdown.svelte';
  import { greenStars, keyStars, whiteMatches, type HandUma } from './hand-parent';
  import { t } from './i18n';
  import SparkChip from './SparkChip.svelte';

  interface Props {
    /** Prefix for element IDs, unique on the page. */
    id: string;
    pool: CardPool;
    uma: HandUma;
    onchange: (uma: HandUma) => void;
    /** Why an uma can't be picked here, or `null` if she can. */
    blocked?: (outfitId: number) => string | null;
  }

  let { id, pool, uma, onchange, blocked = () => null }: Props = $props();

  const APTITUDES = Object.values(APTITUDE_GROUPS).flat() as Aptitude[];
  const STAR_COUNTS = [1, 2, 3];

  let query = $state('');
  let whiteQuery = $state('');

  const outfit = $derived(
    uma.outfitId === null ? undefined : pool.outfits.find((o) => o.id === uma.outfitId),
  );
  const outfits = $derived.by(() => {
    const q = query.trim().toLocaleLowerCase();
    return pool.outfits.filter(
      (o) => !q || `${o.character} ${o.title}`.toLocaleLowerCase().includes(q),
    );
  });
  const blueStars = $derived(uma.blue ? keyStars(pool, 'stat', uma.blue.key) : []);
  const pinkStars = $derived(uma.pink ? keyStars(pool, 'aptitude', uma.pink.key) : []);
  const green = $derived(uma.outfitId === null ? [] : greenStars(pool, uma.outfitId));
  const found = $derived(whiteMatches(pool, whiteQuery, uma.white));

  const nameOf = (o: { character: string; title: string }) => `${o.character} [${o.title}]`;
  const starsLabel = (n: number) => '★'.repeat(n);

  function setBlue(key: Stat | null) {
    onchange({ ...uma, blue: key ? { key, stars: uma.blue?.stars ?? 3 } : null });
  }

  function setPink(key: Aptitude | null) {
    onchange({ ...uma, pink: key ? { key, stars: uma.pink?.stars ?? 3 } : null });
  }
</script>

{#if !outfit}
  <input
    class="search"
    type="search"
    placeholder={t('deck.filter.search')}
    aria-label={t('deck.hand.findUma')}
    bind:value={query}
  />
  {#if outfits.length === 0}
    <p class="muted">{t('deck.noMatch')}</p>
  {:else}
    <ul class="umas">
      {#each outfits as o (o.id)}
        {@const why = blocked(o.id)}
        <li>
          <button
            type="button"
            class="uma glass"
            disabled={why !== null}
            title={why ?? nameOf(o)}
            aria-label={why ? `${nameOf(o)}: ${why}` : nameOf(o)}
            onclick={() => onchange({ ...uma, outfitId: o.id, green: 0 })}
          >
            {#if o.portrait}
              <img src={o.portrait} alt="" loading="lazy" width="96" height="96" />
            {:else}
              <span class="placeholder" aria-hidden="true"></span>
            {/if}
            <span class="name" aria-hidden="true">{o.character}</span>
            <span class="title" aria-hidden="true">{o.title}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
{:else}
  <div class="head">
    {#if outfit.portrait}<img src={outfit.portrait} alt="" width="56" height="56" />{/if}
    <span><b>{outfit.character}</b><small>{outfit.title}</small></span>
    <button
      type="button"
      class="link"
      onclick={() => onchange({ ...uma, outfitId: null, green: 0 })}
    >
      {t('deck.hand.changeUma')}
    </button>
  </div>

  <div class="colours">
    <div class="colour">
      <h3 id="{id}-blue" class="spark-head blue">{t('deck.hand.blue')}</h3>
      <Dropdown
        id="{id}-blue-list"
        labelledby="{id}-blue"
        options={[
          { value: null as Stat | null, label: t('deck.hand.none') },
          ...STATS.map((s) => ({ value: s as Stat | null, label: t(`deck.type.${s}`) })),
        ]}
        bind:value={() => uma.blue?.key ?? null, setBlue}
      />
      {#if uma.blue}
        {@const blue = uma.blue}
        <div class="stars" role="group" aria-label={t('deck.hand.blueStars')}>
          {#each STAR_COUNTS as n (n)}
            <button
              type="button"
              class="chip"
              aria-pressed={blue.stars === n}
              aria-label={t('deck.stars', { n })}
              disabled={!blueStars.includes(n)}
              onclick={() => onchange({ ...uma, blue: { ...blue, stars: n } })}
            >
              {starsLabel(n)}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="colour">
      <h3 id="{id}-pink" class="spark-head pink">{t('deck.hand.pink')}</h3>
      <Dropdown
        id="{id}-pink-list"
        labelledby="{id}-pink"
        options={[
          { value: null as Aptitude | null, label: t('deck.hand.none') },
          ...APTITUDES.map((a) => ({
            value: a as Aptitude | null,
            label: t(`deck.aptitude.${a}`),
          })),
        ]}
        bind:value={() => uma.pink?.key ?? null, setPink}
      />
      {#if uma.pink}
        {@const pink = uma.pink}
        <div class="stars" role="group" aria-label={t('deck.hand.pinkStars')}>
          {#each STAR_COUNTS as n (n)}
            <button
              type="button"
              class="chip"
              aria-pressed={pink.stars === n}
              aria-label={t('deck.stars', { n })}
              disabled={!pinkStars.includes(n)}
              onclick={() => onchange({ ...uma, pink: { ...pink, stars: n } })}
            >
              {starsLabel(n)}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="colour">
      <h3 id="{id}-green" class="spark-head green">{t('deck.hand.green')}</h3>
      <div class="stars four" role="group" aria-labelledby="{id}-green">
        <button
          type="button"
          class="chip"
          aria-pressed={uma.green === 0}
          onclick={() => onchange({ ...uma, green: 0 })}
        >
          {t('deck.hand.none')}
        </button>
        {#each STAR_COUNTS as n (n)}
          <button
            type="button"
            class="chip"
            aria-pressed={uma.green === n}
            aria-label={t('deck.stars', { n })}
            disabled={!green.includes(n)}
            onclick={() => onchange({ ...uma, green: n })}
          >
            {starsLabel(n)}
          </button>
        {/each}
      </div>
    </div>

    <div class="colour wide">
      <h3 id="{id}-white" class="spark-head white">{t('deck.hand.white')}</h3>
      {#if uma.white.length > 0}
        <ul class="chips">
          {#each uma.white as sparkId (sparkId)}
            {@const spark = pool.sparks[sparkId]}
            <li>
              <SparkChip id={sparkId} {spark} />
              <button
                type="button"
                class="remove"
                aria-label={t('deck.hand.removeSpark', {
                  name: spark?.name ?? String(sparkId),
                })}
                onclick={() => onchange({ ...uma, white: uma.white.filter((w) => w !== sparkId) })}
              >
                ✕
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <input
        class="search"
        type="search"
        placeholder={t('deck.hand.findWhite')}
        aria-label={t('deck.hand.findWhite')}
        bind:value={whiteQuery}
      />
      {#if found.length > 0}
        <ul class="found">
          {#each found as f (f.id)}
            <li>
              <button
                type="button"
                class="chip add"
                onclick={() => {
                  onchange({ ...uma, white: [...uma.white, f.id] });
                  whiteQuery = '';
                }}
              >
                {t('deck.hand.addSpark', { name: f.spark.name, stars: starsLabel(f.spark.stars) })}
              </button>
            </li>
          {/each}
        </ul>
      {:else if whiteQuery.trim() !== ''}
        <p class="muted">{t('deck.noMatch')}</p>
      {/if}
    </div>
  </div>
{/if}

<style>
  .search {
    width: 100%;
    height: 38px;
    margin-bottom: 10px;
    padding: 0 14px;
    background: var(--glass);
    border: 1px solid var(--control-border);
    border-radius: 999px;
  }

  .search:focus {
    border-color: var(--accent);
    outline: none;
    box-shadow: 0 0 0 3px rgb(212 175 55 / 25%);
  }

  .muted {
    margin: 0;
    color: var(--text-2);
  }

  .umas {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
    max-height: 340px;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }

  .uma {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 100%;
    padding: 6px;
    color: inherit;
    text-align: center;
    border-radius: 12px;
  }

  .uma:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .uma img,
  .placeholder {
    width: 100%;
    height: auto;
    aspect-ratio: 1;
    border-radius: 8px;
  }

  .placeholder {
    display: block;
    background: var(--surface);
  }

  .name,
  .title {
    overflow: hidden;
    font-size: 0.75rem;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .title {
    color: var(--text-2);
  }

  .head {
    display: flex;
    gap: 10px;
    align-items: center;
    margin-bottom: 12px;
  }

  .head img {
    border-radius: 50%;
  }

  .head span {
    display: flex;
    flex: 1;
    flex-direction: column;
  }

  .head small {
    color: var(--text-2);
  }

  .link {
    padding: 0;
    color: var(--accent-text, var(--accent));
    font-weight: 600;
    text-decoration: underline;
    background: none;
    border: 0;
  }

  .colours {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 14px;
  }

  .colour.wide {
    grid-column: 1 / -1;
  }

  .spark-head {
    margin: 0 0 6px;
    font-size: 0.8rem;
  }

  .spark-head.blue {
    color: var(--spark-blue);
  }

  .spark-head.pink {
    color: var(--spark-pink);
  }

  .spark-head.green {
    color: var(--spark-green);
  }

  .spark-head.white {
    color: var(--text-2);
  }

  .stars {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
    margin-top: 6px;
  }

  .stars.four {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }

  .chip {
    min-height: 32px;
    padding: 4px 8px;
    color: var(--text);
    font-size: 0.8rem;
    background: var(--glass);
    border: 1px solid var(--control-border);
    border-radius: 10px;
  }

  .chip[aria-pressed='true'] {
    color: var(--on-accent);
    background: var(--accent);
    border-color: var(--accent);
  }

  .chip:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .chips,
  .found {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0 0 8px;
    padding: 0;
    list-style: none;
  }

  .chips li {
    display: inline-flex;
    gap: 2px;
    align-items: center;
  }

  .remove {
    width: 24px;
    height: 24px;
    padding: 0;
    color: var(--text-2);
    background: none;
    border: 0;
  }
</style>
