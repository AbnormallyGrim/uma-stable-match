<!--
  @component
  Manual entry for the Deck Planner collection: a grid of support cards and one of umas. Each tap
  steps a card through its limit breaks, or an uma through its star levels, then back to not owned.
-->

<script lang="ts">
  import {
    CARD_TYPES,
    MAX_LIMIT_BREAK,
    RARITIES,
    type CardPool,
    type CardType,
    type PoolCard,
    type PoolOutfit,
  } from './card-pool';
  import { cycleCard, cycleOutfit, type Collection } from './collection';
  import { t } from './i18n';

  interface Props {
    pool: CardPool;
    collection: Collection;
    onchange: (collection: Collection) => void;
  }

  let { pool, collection, onchange }: Props = $props();

  const PIP_INDEXES = Array.from({ length: MAX_LIMIT_BREAK }, (_, i) => i);

  let tab = $state<'cards' | 'outfits'>('cards');
  let type = $state<CardType | 'all'>('all');
  let query = $state('');
  let ownedOnly = $state(false);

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
      .filter((c) => (type === 'all' || c.type === type) && matches(c))
      .filter((c) => !ownedOnly || limitBreaks.has(c.id))
      .slice()
      .sort((a, b) => RARITIES.indexOf(a.rarity) - RARITIES.indexOf(b.rarity) || b.id - a.id),
  );

  const outfits = $derived(
    pool.outfits
      .filter((o) => matches(o) && (!ownedOnly || stars.has(o.id)))
      .slice()
      .sort((a, b) => a.character.localeCompare(b.character) || a.id - b.id),
  );

  const limitBreakLabel = (lb: number) =>
    lb === MAX_LIMIT_BREAK ? t('deck.mlb') : t('deck.lb', { n: lb });

  function cardLabel(card: PoolCard): string {
    const lb = limitBreaks.get(card.id);
    const state = lb === undefined ? t('deck.notOwned') : limitBreakLabel(lb);
    return t('deck.card.label', { name: card.name, rarity: card.rarity, state });
  }

  function outfitLabel(outfit: PoolOutfit): string {
    const n = stars.get(outfit.id);
    const state = n === undefined ? t('deck.notOwned') : t('deck.stars', { n });
    return t('deck.outfit.label', { name: outfit.name, state });
  }
</script>

<section class="editor" aria-labelledby="editor-heading">
  <h2 id="editor-heading">{t('deck.editor.heading')}</h2>

  <div class="segmented" role="radiogroup" aria-label={t('deck.editor.heading')}>
    <label>
      <input type="radio" name="collection-tab" value="cards" bind:group={tab} />
      {t('deck.tab.cards')}
    </label>
    <label>
      <input type="radio" name="collection-tab" value="outfits" bind:group={tab} />
      {t('deck.tab.outfits')}
    </label>
  </div>

  <p class="hint">{tab === 'cards' ? t('deck.cards.hint') : t('deck.outfits.hint')}</p>

  <div class="filters">
    <input
      type="search"
      placeholder={t('deck.filter.search')}
      aria-label={t('deck.filter.search')}
      bind:value={query}
    />
    {#if tab === 'cards'}
      <select aria-label={t('deck.filter.type')} bind:value={type}>
        <option value="all">{t('deck.filter.allTypes')}</option>
        {#each CARD_TYPES as option (option)}
          <option value={option}>{t(`deck.type.${option}`)}</option>
        {/each}
      </select>
    {/if}
    <label class="switch">
      <input type="checkbox" role="switch" bind:checked={ownedOnly} />
      <span class="track" aria-hidden="true"></span>
      {t('deck.filter.owned')}
    </label>
  </div>

  {#if tab === 'cards'}
    {#if cards.length === 0}
      <p class="empty">{t('deck.noMatch')}</p>
    {:else}
      <ul class="grid">
        {#each cards as card (card.id)}
          {@const lb = limitBreaks.get(card.id)}
          <li>
            <button
              type="button"
              class="tile"
              class:owned={lb !== undefined}
              aria-label={cardLabel(card)}
              onclick={() => onchange(cycleCard(collection, card))}
            >
              {#if card.art.tile}
                <img src={card.art.tile} alt="" loading="lazy" width="128" height="128" />
              {:else}
                <span class="placeholder" aria-hidden="true"></span>
              {/if}
              <span class="rarity" aria-hidden="true">{card.rarity}</span>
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
              <span class="name" aria-hidden="true">{card.character}</span>
              <span class="title" aria-hidden="true">{card.title}</span>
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
            class="tile"
            class:owned={n !== undefined}
            aria-label={outfitLabel(outfit)}
            onclick={() => onchange(cycleOutfit(collection, outfit))}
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
</section>

<style>
  .editor {
    margin-top: 32px;
  }

  h2 {
    margin: 0 0 12px;
    font-size: 1.25rem;
  }

  .hint,
  .empty {
    color: var(--text-2);
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
    margin-bottom: 16px;
  }

  .filters input[type='search'] {
    flex: 1 1 220px;
  }

  select {
    padding: 7px 10px;
    color: var(--text);
    font: inherit;
    background: var(--card);
    border: 1px solid var(--control-border);
    border-radius: var(--radius-sm);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tile {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    padding: 6px;
    text-align: center;
    border-radius: var(--radius-sm);
    opacity: 0.55;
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
    border-radius: var(--radius-sm);
  }

  .placeholder {
    display: block;
    background: var(--surface);
  }

  .rarity {
    position: absolute;
    top: 10px;
    left: 10px;
    padding: 0 6px;
    color: var(--on-accent);
    font-size: 0.7rem;
    font-weight: 700;
    background: var(--accent);
    border-radius: var(--radius-sm);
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
</style>
