<!--
  @component
  A − value + control on a glass pill, for stepping a card's limit break or a trainee's stars.
-->

<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /** What the value is, for screen readers, such as "Limit break". */
    label: string;
    /** The value as shown between the buttons. */
    children: Snippet;
    lessLabel: string;
    moreLabel: string;
    canLess: boolean;
    canMore: boolean;
    onless: () => void;
    onmore: () => void;
  }

  let { label, children, lessLabel, moreLabel, canLess, canMore, onless, onmore }: Props = $props();
</script>

<div class="stepper glass" role="group" aria-label={label}>
  <button type="button" class="step" aria-label={lessLabel} disabled={!canLess} onclick={onless}>
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      <path d="M3 8h10" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
    </svg>
  </button>
  <span class="value" aria-live="polite">{@render children()}</span>
  <button
    type="button"
    class="step more"
    aria-label={moreLabel}
    disabled={!canMore}
    onclick={onmore}
  >
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      <path d="M3 8h10M8 3v10" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
    </svg>
  </button>
</div>

<style>
  .stepper {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
    padding: 4px;
    border-radius: 999px;
  }

  .step {
    display: grid;
    flex: none;
    place-items: center;
    width: 40px;
    height: 40px;
    padding: 0;
    color: var(--text);
    background: var(--glass-strong);
    border: 1px solid var(--glass-edge);
    border-radius: 999px;
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 2px 8px var(--glass-shadow);
  }

  .step.more {
    color: var(--on-accent);
    background: var(--accent);
    border-color: var(--accent);
  }

  .step:hover:not(:disabled) {
    background: var(--glass-strong);
    filter: brightness(1.05);
  }

  .step.more:hover:not(:disabled) {
    background: var(--accent);
  }

  .step:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .value {
    display: flex;
    gap: 8px;
    align-items: center;
    font-weight: 700;
  }
</style>
