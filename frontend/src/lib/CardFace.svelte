<!--
  @component
  A support card drawn as the game lists it: the framed card, its rarity's emblem over the top
  left corner and its type's icon in the top right. Decorative: the caller names the card.
-->

<script lang="ts">
  import type { PoolCard, PoolIcons } from './card-pool';

  interface Props {
    card: PoolCard;
    icons: PoolIcons;
    /** Load the images only when they scroll into view, for long grids. */
    lazy?: boolean;
  }

  let { card, icons, lazy = false }: Props = $props();

  const loading = $derived(lazy ? 'lazy' : 'eager');
  const emblem = $derived(icons.rarity[card.rarity]);
  const typeIcon = $derived(icons.cardType[card.type]);
</script>

<span class="card" aria-hidden="true">
  {#if card.art.card}
    <img class="art" src={card.art.card} alt="" {loading} width="384" height="512" />
  {:else}
    <span class="art blank"></span>
  {/if}
  {#if emblem}
    <img class="emblem" src={emblem} alt="" {loading} width="70" height="70" />
  {:else}
    <span class="emblem text">{card.rarity}</span>
  {/if}
  {#if typeIcon}
    <img class="type-icon" src={typeIcon} alt="" {loading} width="72" height="72" />
  {/if}
</span>

<style>
  .card {
    position: relative;
    display: block;
    width: 100%;
    aspect-ratio: 3 / 4;
  }

  .art {
    display: block;
    width: 100%;
    height: 100%;
  }

  .art.blank {
    background: var(--surface);
    border: 2px solid var(--border-strong);
    border-radius: 10% / 7.5%;
  }

  .emblem {
    position: absolute;
    top: -2%;
    left: 4%;
    width: 24%;
    height: auto;
    filter: drop-shadow(0 1px 2px rgb(0 0 0 / 40%));
  }

  .emblem.text {
    top: 4%;
    width: auto;
    padding: 0 6px;
    color: var(--on-accent);
    font-size: 0.7rem;
    font-weight: 700;
    background: var(--accent);
    border-radius: var(--radius-sm);
  }

  .type-icon {
    position: absolute;
    top: 3.5%;
    right: 6%;
    width: 19%;
    height: auto;
  }
</style>
