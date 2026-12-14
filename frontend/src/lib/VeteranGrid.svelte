<!--
  @component
  The Veterans tab's grid: a tile per veteran (portrait with her rank and lock, name, five stats,
  and her blue, pink and green sparks), each opening her dialog, or with `onpick`, picking her.
-->

<script lang="ts">
  import { STATS, type CardPool } from './card-pool';
  import { t } from './i18n';
  import RankBadge from './RankBadge.svelte';
  import VeteranDialog from './VeteranDialog.svelte';
  import { careerRank, ownSpark, sparkStars, type Veteran } from './veterans';

  interface Props {
    pool: CardPool;
    /** The veterans to show, in order. */
    veterans: Veteran[];
    /** Picks a veteran instead of opening her dialog. */
    onpick?: (veteran: Veteran) => void;
    /** Why a veteran can't be picked, or `null` if she can. */
    blocked?: (veteran: Veteran) => string | null;
    /** Offers "Use as a parent" in her dialog. */
    onparent?: (veteran: Veteran) => void;
    /** Why a veteran can't be used as a parent, or `null` if she can. */
    parentBlocked?: (veteran: Veteran) => string | null;
  }

  let { pool, veterans, onpick, blocked, onparent, parentBlocked }: Props = $props();

  const COLOURS = ['blue', 'pink', 'green'] as const;

  const outfits = $derived(new Map(pool.outfits.map((o) => [o.id, o])));
  let open = $state<Veteran | null>(null);

  function label(v: Veteran): string {
    const o = outfits.get(v.outfitId);
    const name = o
      ? `${o.character} [${o.title}]`
      : t('deck.veteran.unknown', { id: String(v.outfitId) });
    return t('deck.veteran.label', {
      name,
      rank: careerRank(v.rank),
      stats: STATS.map((s) => `${t(`deck.type.${s}`)} ${v.stats[s]}`).join(', '),
    });
  }
</script>

{#if veterans.length === 0}
  <p class="empty">{t('deck.noMatch')}</p>
{:else}
  <ul class="grid">
    {#each veterans as v (v.id)}
      {@const o = outfits.get(v.outfitId)}
      {@const why = onpick ? (blocked?.(v) ?? null) : null}
      <li>
        <button
          type="button"
          class="vet glass"
          class:blocked={why !== null}
          aria-label={why ? `${label(v)}: ${why}` : label(v)}
          aria-haspopup={onpick ? undefined : 'dialog'}
          disabled={why !== null}
          title={why ?? undefined}
          onclick={() => (onpick ? onpick(v) : (open = v))}
        >
          <span class="pic">
            {#if o?.portrait}
              <img src={o.portrait} alt="" loading="lazy" width="512" height="512" />
            {:else}
              <span class="placeholder" aria-hidden="true"></span>
            {/if}
            <span class="corner rank"><RankBadge rank={v.rank} /></span>
            {#if v.locked}
              <span class="corner lock" title={t('deck.veteran.locked')}>
                <svg
                  viewBox="0 0 16 16"
                  width="12"
                  height="12"
                  fill="currentColor"
                  aria-hidden="true"
                >
                  <path
                    d="M4.5 7V5a3.5 3.5 0 0 1 7 0v2h.5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1zm1.5 0h4V5a2 2 0 0 0-4 0z"
                  />
                </svg>
              </span>
            {/if}
          </span>
          <span class="name" aria-hidden="true">{o?.character ?? v.outfitId}</span>
          <span class="title" aria-hidden="true">{o?.title ?? ''}</span>
          <span class="mini" aria-hidden="true">
            {#each STATS as stat (stat)}
              {@const icon = pool.icons.cardType[stat]}
              <i title={t(`deck.type.${stat}`)}>
                {#if icon}<img src={icon} alt="" width="72" height="72" />{/if}
                {v.stats[stat]}
              </i>
            {/each}
          </span>
          <span class="dots" aria-hidden="true">
            {#each COLOURS as colour (colour)}
              {@const id = ownSpark(v.sparks, pool.sparks, colour)}
              {#if id !== undefined}
                {@const spark = pool.sparks[id]}
                <span class="dot {colour}" title={spark?.name}>
                  {colour === 'green' ? t('deck.veteran.unique') : (spark?.name ?? id)}
                  <b>{sparkStars(id, spark)}</b>
                </span>
              {/if}
            {/each}
          </span>
          {#if why}<span class="why" aria-hidden="true">{why}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
{/if}

{#if open}
  {@const veteran = open}
  <VeteranDialog
    {veteran}
    {pool}
    onparent={onparent ? () => onparent(veteran) : undefined}
    parentBlocked={parentBlocked?.(veteran) ?? null}
    onclose={() => (open = null)}
  />
{/if}

<style>
  .empty {
    color: var(--text-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(170px, 45%), 1fr));
    gap: 14px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .grid > li {
    min-width: 0;
  }

  .vet {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    padding: 8px 8px 10px;
    text-align: center;
    border-radius: 18px;
  }

  .vet.blocked {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .why {
    color: var(--text-2);
    font-size: 0.75rem;
  }

  .vet:hover:not(:disabled) {
    background: var(--glass-strong);
    border-color: var(--accent);
  }

  .pic {
    position: relative;
    display: block;
  }

  .pic img,
  .placeholder {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 1;
    background: var(--surface);
    border-radius: 12px;
  }

  .corner {
    position: absolute;
    top: 6px;
  }

  .corner.rank {
    left: 6px;
  }

  .corner.lock {
    right: 6px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    color: #fff;
    background: rgb(0 0 0 / 55%);
    border-radius: 50%;
  }

  .name,
  .title {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .name {
    font-size: 0.8rem;
    font-weight: 700;
  }

  .title {
    margin-top: -3px;
    color: var(--muted);
    font-size: 0.72rem;
  }

  .mini {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 2px;
    font-size: 0.66rem;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }

  .mini i {
    display: flex;
    flex-direction: column;
    align-items: center;
    font-style: normal;
  }

  .mini img {
    width: 16px;
    height: 16px;
  }

  .dots {
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
    justify-content: center;
  }

  .dot {
    max-width: 100%;
    padding: 1px 6px;
    overflow: hidden;
    font-size: 0.66rem;
    font-weight: 600;
    white-space: nowrap;
    text-overflow: ellipsis;
    border: 1px solid;
    border-radius: 999px;
  }

  .dot b {
    font-weight: 800;
  }

  .dot.blue {
    color: var(--spark-blue);
    background: color-mix(in srgb, var(--spark-blue) 10%, transparent);
    border-color: color-mix(in srgb, var(--spark-blue) 45%, transparent);
  }

  .dot.pink {
    color: var(--spark-pink);
    background: color-mix(in srgb, var(--spark-pink) 10%, transparent);
    border-color: color-mix(in srgb, var(--spark-pink) 45%, transparent);
  }

  .dot.green {
    color: var(--spark-green);
    background: color-mix(in srgb, var(--spark-green) 10%, transparent);
    border-color: color-mix(in srgb, var(--spark-green) 45%, transparent);
  }
</style>
