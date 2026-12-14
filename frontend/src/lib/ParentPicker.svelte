<!--
  @component
  Picks a parent for a deck plan from the player's veterans, best rank score first. A veteran the
  setup's checks would refuse in that slot is shown but can't be picked, with the reason.
-->

<script lang="ts">
  import type { CardPool } from './card-pool';
  import { lineageOf, pickProblems, type DeckSetup, type Lineage } from './deck-setup';
  import { blockText } from './deck-setup-text';
  import { t } from './i18n';
  import Modal from './Modal.svelte';
  import { DECK_COLLECTION_PATH } from './route';
  import VeteranGrid from './VeteranGrid.svelte';
  import { emptyVeteranView, showVeterans, type Veteran } from './veterans';

  interface Props {
    pool: CardPool;
    veterans: Veteran[];
    setup: DeckSetup;
    /** 0 or 1. */
    slot: number;
    onpick: (lineage: Lineage) => void;
    onclose: () => void;
  }

  let { pool, veterans, setup, slot, onpick, onclose }: Props = $props();

  let query = $state('');

  const shown = $derived(showVeterans(veterans, pool, { ...emptyVeteranView(), query }));

  const blocked = (v: Veteran) => blockText(pickProblems(setup, slot, lineageOf(v), pool), pool);
</script>

<Modal id="parent-picker" title={t('deck.setup.parent.title', { n: slot + 1 })} wide {onclose}>
  <p class="about">{t('deck.setup.parent.about')}</p>
  {#if veterans.length === 0}
    <p class="about">{t('deck.setup.parent.none')}</p>
    <a class="go" href={DECK_COLLECTION_PATH}>{t('deck.setup.parent.toCollection')}</a>
  {:else}
    <input
      class="search"
      type="search"
      placeholder={t('deck.veteran.search')}
      aria-label={t('deck.veteran.search')}
      bind:value={query}
    />
    <VeteranGrid {pool} veterans={shown} onpick={(v) => onpick(lineageOf(v))} {blocked} />
  {/if}
</Modal>

<style>
  .about {
    margin: 0 0 12px;
    color: var(--text-2);
  }

  .go {
    font-weight: 700;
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
</style>
