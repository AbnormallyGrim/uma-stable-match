<!--
  @component
  Picks the trainee for a deck plan: a searchable grid of every outfit, the player's own first at
  their stars.
-->

<script lang="ts">
  import type { CardPool, PoolOutfit } from './card-pool';
  import { t } from './i18n';
  import Modal from './Modal.svelte';

  interface Props {
    pool: CardPool;
    /** The player's outfits and their stars. */
    owned: Map<number, number>;
    /** The trainee picked now, if any. */
    picked: number | null;
    onpick: (outfit: PoolOutfit) => void;
    onclose: () => void;
  }

  let { pool, owned, picked, onpick, onclose }: Props = $props();

  let query = $state('');

  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const matches = pool.outfits.filter(
      (o) => !q || `${o.character} ${o.title}`.toLowerCase().includes(q),
    );
    return [...matches.filter((o) => owned.has(o.id)), ...matches.filter((o) => !owned.has(o.id))];
  });

  function label(outfit: PoolOutfit): string {
    const n = owned.get(outfit.id);
    const state = n === undefined ? t('deck.notOwned') : t('deck.stars', { n });
    return t('deck.outfit.label', { name: `${outfit.character} [${outfit.title}]`, state });
  }
</script>

<Modal id="trainee-picker" title={t('deck.setup.trainee.pick')} wide {onclose}>
  <p class="about">{t('deck.setup.picker.about')}</p>
  <input
    class="search"
    type="search"
    placeholder={t('deck.filter.search')}
    aria-label={t('deck.filter.search')}
    bind:value={query}
  />
  {#if shown.length === 0}
    <p class="about">{t('deck.noMatch')}</p>
  {:else}
    <ul class="grid">
      {#each shown as outfit (outfit.id)}
        {@const n = owned.get(outfit.id)}
        <li>
          <button
            type="button"
            class="tile glass"
            class:owned={n !== undefined}
            class:picked={outfit.id === picked}
            aria-label={label(outfit)}
            aria-pressed={outfit.id === picked}
            title={`${outfit.character} [${outfit.title}]`}
            onclick={() => onpick(outfit)}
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
</Modal>

<style>
  .about {
    margin: 0 0 12px;
    color: var(--text-2);
  }

  .search {
    width: 100%;
    height: 40px;
    margin-bottom: 16px;
    padding: 0 16px;
    background: var(--glass);
    border: 1px solid var(--control-border);
    border-radius: 999px;
  }

  .search:focus {
    border-color: var(--accent);
    outline: none;
    box-shadow: 0 0 0 3px rgb(212 175 55 / 25%);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(120px, 30%), 1fr));
    gap: 12px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .grid > li {
    min-width: 0;
  }

  .tile {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    padding: 8px;
    color: inherit;
    text-align: center;
    border-radius: 16px;
    opacity: 0.6;
  }

  .tile:hover {
    background: var(--glass-strong);
  }

  .tile.owned {
    opacity: 1;
  }

  .tile.picked {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent);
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
    font-size: 0.8rem;
    font-weight: 600;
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
</style>
