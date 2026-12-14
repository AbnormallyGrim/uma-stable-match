<!--
  @component
  A veteran's career rank as the game names it (C+, SS, UG3 …), coloured by band.
-->

<script lang="ts">
  import { careerRank, rankBand } from './veterans';

  interface Props {
    /** UmaDump's `rank`, counting from 1. */
    rank: number;
    /** The dialog's larger size. */
    big?: boolean;
  }

  let { rank, big = false }: Props = $props();

  const letters = $derived(careerRank(rank));
</script>

<span class="rank band-{rankBand(letters)}" class:big>{letters}</span>

<style>
  .rank {
    display: inline-grid;
    place-items: center;
    min-width: 34px;
    height: 22px;
    padding: 0 6px;
    color: var(--on-tier);
    font-size: 0.75rem;
    font-weight: 900;
    letter-spacing: -0.02em;
    border-radius: 7px;
    box-shadow: 0 2px 6px rgb(0 0 0 / 25%);
  }

  .rank.big {
    min-width: 52px;
    height: 40px;
    font-size: 1.25rem;
    border-radius: 10px;
  }

  .band-u {
    background: var(--rank-u);
  }

  .band-ss {
    background: var(--rank-ss);
  }

  .band-s {
    background: var(--rank-s);
  }

  .band-a {
    background: var(--rank-a);
  }

  .band-b,
  .band-c {
    background: var(--rank-b);
  }

  .band-low {
    background: var(--rank-low);
  }
</style>
