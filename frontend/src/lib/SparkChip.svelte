<!--
  @component
  One spark as a chip in its colour: its name and stars, with a small tag for race and scenario
  sparks. A spark the card pool doesn't name shows its ID.
-->

<script lang="ts">
  import type { PoolSpark } from './card-pool';
  import { t } from './i18n';
  import { sparkColour, sparkStars } from './veterans';

  interface Props {
    id: number;
    spark: PoolSpark | undefined;
  }

  let { id, spark }: Props = $props();

  const STARS = 3;
  const stars = $derived(Math.min(sparkStars(id, spark), STARS));
  const name = $derived(spark?.name ?? t('deck.veteran.spark', { id: String(id) }));
  const tag = $derived(
    spark?.type === 'race' || spark?.type === 'scenario' ? t(`deck.veteran.tag.${spark.type}`) : '',
  );
</script>

<span class="spark {sparkColour(spark)}" title={t('deck.veteran.sparkTitle', { name, n: stars })}>
  {#if tag}<small>{tag}</small>{/if}
  {name}
  <span class="stars" role="img" aria-label={t('deck.stars', { n: stars })}>
    <span aria-hidden="true">{'★'.repeat(stars)}</span><span class="off" aria-hidden="true">
      {'★'.repeat(STARS - stars)}
    </span>
  </span>
</span>

<style>
  .spark {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    padding: 3px 9px;
    font-size: 0.8rem;
    font-weight: 600;
    border: 1px solid;
    border-radius: 999px;
  }

  .spark small {
    font-size: 0.6rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    opacity: 0.8;
  }

  .stars {
    color: var(--accent);
    letter-spacing: -1px;
  }

  .stars .off {
    color: var(--border-strong);
  }

  .blue {
    color: var(--spark-blue);
    background: color-mix(in srgb, var(--spark-blue) 10%, transparent);
    border-color: color-mix(in srgb, var(--spark-blue) 45%, transparent);
  }

  .pink {
    color: var(--spark-pink);
    background: color-mix(in srgb, var(--spark-pink) 10%, transparent);
    border-color: color-mix(in srgb, var(--spark-pink) 45%, transparent);
  }

  .green {
    color: var(--spark-green);
    background: color-mix(in srgb, var(--spark-green) 10%, transparent);
    border-color: color-mix(in srgb, var(--spark-green) 45%, transparent);
  }

  .white {
    color: var(--text-2);
    background: var(--glass);
    border-color: var(--border-strong);
  }
</style>
