<!--
  @component
  A Deck Planner tier (SS to D) as a small coloured badge. The letter is the text, so screen
  readers read it as it is.
-->

<script lang="ts">
  import type { Tier } from './tier-list';

  interface Props {
    tier: Tier;
    /** Outlined, for the limit break being viewed. */
    current?: boolean;
  }

  let { tier, current = false }: Props = $props();
</script>

<span class="tier t-{tier.toLowerCase()}" class:current>{tier}</span>

<style>
  .tier {
    display: inline-grid;
    place-items: center;
    min-width: 26px;
    height: 20px;
    padding: 0 4px;
    color: var(--on-tier);
    font-size: 0.7rem;
    font-weight: 800;
    line-height: 1;
    border-radius: 5px;
  }

  .current {
    outline: 2px solid var(--text);
    outline-offset: 1px;
  }

  .t-ss {
    background: var(--tier-ss);
  }

  .t-s {
    background: var(--tier-s);
  }

  .t-a {
    background: var(--tier-a);
  }

  .t-b {
    background: var(--tier-b);
  }

  .t-c {
    background: var(--tier-c);
  }

  .t-d {
    background: var(--tier-d);
  }
</style>
