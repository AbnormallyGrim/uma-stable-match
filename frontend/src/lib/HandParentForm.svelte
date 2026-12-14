<!--
  @component
  A friend's parent entered by hand, with up to two grandparents, for one parent slot. It can only
  be used once the setup's checks accept it there.
-->

<script lang="ts">
  import type { CardPool } from './card-pool';
  import { pickProblems, type DeckSetup, type Lineage } from './deck-setup';
  import { blockText, problemText } from './deck-setup-text';
  import { emptyHandUma, handLineage, type HandLineage, type HandUma } from './hand-parent';
  import HandUmaEditor from './HandUmaEditor.svelte';
  import { t } from './i18n';

  interface Props {
    pool: CardPool;
    setup: DeckSetup;
    /** 0 or 1. */
    slot: number;
    /** What to start from, when editing a parent entered before. */
    initial: HandLineage | null;
    onuse: (lineage: Lineage) => void;
  }

  let { pool, setup, slot, initial, onuse }: Props = $props();

  // Edited here; `initial` only seeds it.
  // svelte-ignore state_referenced_locally
  let hand = $state<HandLineage>(initial ?? { parent: emptyHandUma(), grandparents: [] });

  const lineage = $derived(handLineage(hand, pool));
  const problems = $derived(lineage ? pickProblems(setup, slot, lineage, pool) : []);

  /** Why the parent's uma can't be picked in this slot. */
  const blockedParent = (outfitId: number) =>
    blockText(
      pickProblems(
        setup,
        slot,
        { parent: { outfitId, sparks: [] }, grandparents: [], veteranId: null },
        pool,
      ).filter((p) => p.kind === 'parent-is-trainee' || p.kind === 'same-parents'),
      pool,
    );

  function setGrandparent(i: number, uma: HandUma) {
    const grandparents = [...hand.grandparents];
    grandparents[i] = uma;
    hand = { ...hand, grandparents };
  }
</script>

<div class="form">
  <section aria-labelledby="hand-parent">
    <h3 id="hand-parent">{t('deck.setup.parent.title', { n: slot + 1 })}</h3>
    <HandUmaEditor
      id="hand-parent"
      {pool}
      uma={hand.parent}
      onchange={(parent) => (hand = { ...hand, parent })}
      blocked={blockedParent}
    />
  </section>

  {#if hand.parent.outfitId !== null}
    <section aria-labelledby="hand-grandparents">
      <h3 id="hand-grandparents">
        {t('deck.hand.grandparents')} <span class="muted">{t('deck.hand.grandparentsAbout')}</span>
      </h3>
      {#each [0, 1] as i (i)}
        {@const g = hand.grandparents[i]}
        {#if g}
          <div class="grandparent glass">
            <div class="gp-head">
              <h4 id="hand-gp-{i}">{t('deck.hand.grandparent', { n: i + 1 })}</h4>
              <button
                type="button"
                class="link"
                onclick={() =>
                  (hand = { ...hand, grandparents: hand.grandparents.filter((_, j) => j !== i) })}
              >
                {t('deck.hand.removeGrandparent', { n: i + 1 })}
              </button>
            </div>
            <HandUmaEditor
              id="hand-gp-{i}"
              {pool}
              uma={g}
              onchange={(uma) => setGrandparent(i, uma)}
            />
          </div>
        {:else if i === hand.grandparents.length}
          <button type="button" class="add glass" onclick={() => setGrandparent(i, emptyHandUma())}>
            + {t('deck.hand.grandparent', { n: i + 1 })}
          </button>
        {/if}
      {/each}
    </section>
  {/if}

  {#if problems.length > 0}
    <ul class="problems" role="alert">
      {#each problems as problem, i (i)}<li>{problemText(problem, pool)}</li>{/each}
    </ul>
  {/if}

  <div class="actions">
    <button
      type="button"
      class="use"
      disabled={!lineage || problems.length > 0}
      onclick={() => lineage && onuse(lineage)}
    >
      {t('deck.hand.use', { n: slot + 1 })}
    </button>
  </div>
</div>

<style>
  .form {
    display: grid;
    gap: 18px;
  }

  h3 {
    margin: 0 0 10px;
    font-size: 1rem;
  }

  h4 {
    margin: 0;
    font-size: 0.9rem;
  }

  .muted {
    color: var(--text-2);
    font-size: 0.8rem;
    font-weight: 400;
  }

  .grandparent {
    margin-bottom: 10px;
    padding: 12px;
    border-radius: 16px;
  }

  .gp-head {
    display: flex;
    justify-content: space-between;
    margin-bottom: 8px;
  }

  .add {
    width: 100%;
    min-height: 44px;
    margin-bottom: 8px;
    color: var(--text);
    font-weight: 600;
    border-radius: 14px;
  }

  .link {
    padding: 0;
    color: var(--accent-text, var(--accent));
    font-weight: 600;
    text-decoration: underline;
    background: none;
    border: 0;
  }

  .problems {
    margin: 0;
    padding-left: 20px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
  }

  .use {
    height: 40px;
    padding: 0 20px;
    color: var(--on-accent);
    font-weight: 700;
    background: var(--accent);
    border: 0;
    border-radius: 999px;
  }

  .use:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
