<!--
  @component
  The tier list poster, one card type at a time: type tabs beside scenario, limit break and rarity,
  then a row per tier. Hovering a card shows its score at every limit break; clicking it opens its
  dialog. Each tile is marked NEW if it's from the latest banner, or with how many tiers it moved
  since the last change. The footer names what is shown, so a screenshot explains itself. Given the player's
  cards, it fades the rest, marks each owned card's limit break and tier there, sums them up above
  the poster, and opens the hover and dialog at the player's own limit break.
-->

<script lang="ts">
  import {
    cardDisplayName,
    MAX_LIMIT_BREAK,
    RARITIES,
    type CardPool,
    type CardType,
    type Rarity,
  } from './card-pool';
  import { t } from './i18n';
  import TierLetter from './TierLetter.svelte';
  import TierCardDialog from './TierCardDialog.svelte';
  import {
    biggestGain,
    copyGains,
    formatScore,
    movement,
    myCardsSummary,
    newCards,
    rankedCards,
    TIER_TYPES,
    tierRows,
    type RankedCard,
    type TierList,
    type TierView,
  } from './tier-list';

  interface Props {
    pool: CardPool;
    tiers: TierList;
    /** Where the page lives, for the footer. */
    address: string;
    /** The view to start on, such as from the address's query. */
    initial?: Partial<TierView>;
    /** The player's cards and their limit breaks, to show them ("Show my cards"); `null` for all. */
    owned?: ReadonlyMap<number, number> | null;
    /** Called when the view changes, to keep it in the address. */
    onview?: (view: TierView) => void;
  }

  let { pool, tiers, address, initial = {}, owned = null, onview }: Props = $props();

  const LIMIT_BREAKS = Array.from({ length: MAX_LIMIT_BREAK + 1 }, (_, i) => i);
  const lbLabel = (lb: number) =>
    lb === MAX_LIMIT_BREAK ? t('deck.mlb') : t('deck.lb', { n: lb });

  // svelte-ignore state_referenced_locally
  let type = $state<CardType>(
    initial.type && TIER_TYPES.includes(initial.type) ? initial.type : 'speed',
  );
  // svelte-ignore state_referenced_locally
  let scenarioId = $state(
    tiers.scenarios.some((s) => s.id === initial.scenario)
      ? initial.scenario!
      : (tiers.scenarios[0]?.id ?? 0),
  );
  // svelte-ignore state_referenced_locally
  let limitBreak = $state(
    initial.limitBreak !== undefined && LIMIT_BREAKS.includes(initial.limitBreak)
      ? initial.limitBreak
      : MAX_LIMIT_BREAK,
  );
  let rarities = $state<Rarity[]>([...RARITIES]);
  let selected = $state<RankedCard | null>(null);
  let hover = $state<{ entry: RankedCard; x: number; y: number } | null>(null);

  const scenario = $derived(tiers.scenarios.find((s) => s.id === scenarioId));
  const cards = $derived(scenario ? rankedCards(scenario, pool) : []);
  const rows = $derived(tierRows(cards, type, limitBreak, rarities));
  const typeCounts = $derived(
    new Map(
      TIER_TYPES.map((ty) => [
        ty,
        cards.filter((c) => c.type === ty && rarities.includes(c.rarity)).length,
      ]),
    ),
  );
  /** Cards from the latest banner. */
  const fresh = $derived(newCards(pool));
  const summary = $derived(owned ? myCardsSummary(cards, type, rarities, owned) : null);
  /** All of the type, any rarity: what ranks are out of. */
  const rankedOfType = $derived(cards.filter((c) => c.type === type).length);

  $effect(() => {
    onview?.({ type, scenario: scenarioId, limitBreak });
  });

  function pick(next: CardType) {
    type = next;
  }

  function toggleRarity(rarity: Rarity) {
    if (!rarities.includes(rarity)) rarities = [...rarities, rarity];
    // At least one stays on: an empty poster isn't a view anyone wants.
    else if (rarities.length > 1) rarities = rarities.filter((r) => r !== rarity);
  }

  /** The player's limit break of `entry` while showing their cards, else `null`. */
  const yours = (entry: RankedCard): number | null => owned?.get(entry.id) ?? null;
  /** The limit break the hover and dialog are about: the player's own, or the one viewed. */
  const focus = (entry: RankedCard): number => yours(entry) ?? limitBreak;

  function showHint(entry: RankedCard, event: MouseEvent) {
    hover = { entry, x: event.clientX, y: event.clientY };
  }

  function tileLabel(entry: RankedCard): string {
    const at = entry.byLimitBreak[limitBreak]!;
    const label = t('deck.tiers.tile', {
      name: cardDisplayName(entry.card),
      rarity: entry.rarity,
      tier: at.tier,
      score: formatScore(at.score),
    });
    const parts = [label];
    const moved = movement(entry, limitBreak);
    if (fresh.has(entry.id)) parts.push(t('deck.tiers.newCard'));
    else if (moved)
      parts.push(
        t(moved > 0 ? 'deck.tiers.movedUp' : 'deck.tiers.movedDown', { n: Math.abs(moved) }),
      );
    if (owned) {
      const own = yours(entry);
      parts.push(
        own === null
          ? t('deck.tiers.mine.notOwned')
          : t('deck.tiers.mine.yours', { lb: lbLabel(own), tier: entry.byLimitBreak[own]!.tier }),
      );
    }
    return parts.join('. ');
  }

  function open(entry: RankedCard) {
    hover = null;
    selected = entry;
  }
</script>

<div class="toolbar">
  <div class="types" role="group" aria-label={t('deck.filter.type')}>
    {#each TIER_TYPES as option (option)}
      {@const icon = pool.icons.cardType[option]}
      <button
        type="button"
        class="type glass"
        aria-pressed={type === option}
        title={t('deck.tiers.typeCount', {
          type: t(`deck.type.${option}`),
          n: typeCounts.get(option) ?? 0,
        })}
        onclick={() => pick(option)}
      >
        {#if icon}
          <img src={icon} alt="" width="72" height="72" />
        {/if}
        {t(`deck.type.${option}`)}
        <small>{typeCounts.get(option)}</small>
      </button>
    {/each}
  </div>

  <div class="controls">
    <label class="field">
      <span class="visually-hidden">{t('deck.tiers.scenario')}</span>
      <select class="glass" bind:value={scenarioId} title={t('deck.tiers.scenario')}>
        {#each tiers.scenarios as option (option.id)}
          <option value={option.id}>{option.name}</option>
        {/each}
      </select>
    </label>
    <div class="field">
      <div class="seg glass" role="group" aria-label={t('deck.tiers.limitBreak')}>
        {#each LIMIT_BREAKS as lb (lb)}
          <button type="button" aria-pressed={limitBreak === lb} onclick={() => (limitBreak = lb)}>
            {lbLabel(lb)}
          </button>
        {/each}
      </div>
    </div>
    <div class="field">
      <div class="toggles" role="group" aria-label={t('deck.filter.rarity')}>
        {#each RARITIES as rarity (rarity)}
          {@const icon = pool.icons.rarity[rarity]}
          <button
            type="button"
            class="toggle glass"
            aria-pressed={rarities.includes(rarity)}
            aria-label={rarity}
            title={rarity}
            onclick={() => toggleRarity(rarity)}
          >
            {#if icon}
              <img src={icon} alt="" width="70" height="70" />
            {:else}
              <span>{rarity}</span>
            {/if}
          </button>
        {/each}
      </div>
    </div>
  </div>
</div>

{#if summary}
  <div class="summary glass" role="status">
    <p>
      <b>{summary.owned}</b>
      <span>{t('deck.tiers.mine.owned', { n: summary.shown, type: t(`deck.type.${type}`) })}</span>
    </p>
    <p><b>{summary.good}</b> <span>{t('deck.tiers.mine.good')}</span></p>
    <p>
      <span>{t('deck.tiers.mine.chase')}</span>
      {#if summary.chase}
        <b>{cardDisplayName(summary.chase.entry.card)}</b>
        <span class="path">
          <TierLetter tier={summary.chase.fromTier} />
          {lbLabel(summary.chase.from)} → <TierLetter tier={summary.chase.toTier} />
          {lbLabel(MAX_LIMIT_BREAK)}
        </span>
      {:else}
        <b>{t('deck.tiers.mine.noChase')}</b>
      {/if}
    </p>
  </div>
{/if}

<div class="poster glass" class:mine={owned !== null}>
  {#each rows as row (row.tier)}
    <section class="row" aria-label={t('deck.tiers.row', { tier: row.tier })}>
      <div class="label t-{row.tier.toLowerCase()}" aria-hidden="true"><b>{row.tier}</b></div>
      <div class="body">
        {#if row.cards.length === 0}
          <p class="empty">{t('deck.tiers.empty')}</p>
        {:else}
          <ul class="cards">
            {#each row.cards as entry (entry.id)}
              {@const own = yours(entry)}
              {@const moved = movement(entry, limitBreak)}
              <li class:missing={owned !== null && own === null}>
                <button
                  type="button"
                  class="tile"
                  aria-label={tileLabel(entry)}
                  aria-haspopup="dialog"
                  onclick={() => open(entry)}
                  onmouseenter={(e) => showHint(entry, e)}
                  onmousemove={(e) => showHint(entry, e)}
                  onmouseleave={() => (hover = null)}
                >
                  {#if entry.card.art.tile}
                    <img src={entry.card.art.tile} alt="" loading="lazy" width="256" height="256" />
                  {:else}
                    <span class="placeholder">{entry.rarity}</span>
                  {/if}
                  {#if fresh.has(entry.id)}
                    <span class="flag new" aria-hidden="true">{t('deck.tiers.new')}</span>
                  {:else if moved}
                    <span
                      class="flag"
                      class:up={moved > 0}
                      class:down={moved < 0}
                      aria-hidden="true"
                    >
                      {moved > 0 ? '▲' : '▼'}{Math.abs(moved)}
                    </span>
                  {/if}
                  {#if own !== null}
                    <span class="dots" aria-hidden="true">
                      {#each LIMIT_BREAKS.slice(1) as lb (lb)}
                        <i class:on={own >= lb}></i>
                      {/each}
                    </span>
                    <span class="yours" aria-hidden="true">
                      <TierLetter tier={entry.byLimitBreak[own]!.tier} />
                    </span>
                  {/if}
                  <span class="name" aria-hidden="true">{entry.card.character}</span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    </section>
  {/each}
  <footer class="stamp">
    <span>{address}</span>
    <span>
      {[
        t(`deck.type.${type}`),
        lbLabel(limitBreak),
        scenario?.name,
        tiers.gameVersion ? t('deck.tiers.gameData', { version: tiers.gameVersion }) : null,
      ]
        .filter(Boolean)
        .join(' · ')}
    </span>
  </footer>
</div>

{#if selected}
  <TierCardDialog
    entry={selected}
    {pool}
    limitBreak={focus(selected)}
    yours={yours(selected)}
    typeCount={rankedOfType}
    onclose={() => (selected = null)}
  />
{/if}

{#if hover && !selected}
  {@const entry = hover.entry}
  {@const gains = copyGains(entry)}
  {@const biggest = biggestGain(entry)}
  {@const cur = focus(entry)}
  {@const own = yours(entry)}
  {@const now = entry.byLimitBreak[cur]!}
  {@const next = entry.byLimitBreak[cur + 1]}
  <div
    class="hint"
    aria-hidden="true"
    style:left="{Math.max(8, Math.min(hover.x + 14, window.innerWidth - 400))}px"
    style:top="{hover.y + 16}px"
  >
    <b>{cardDisplayName(entry.card)}</b>
    <span class="muted">{entry.rarity}</span>
    <div class="strip">
      {#each entry.byLimitBreak as at, lb (lb)}
        <div class:cur={lb === cur}>
          <small>{lb === own ? t('deck.tiers.mine.yoursShort') : lbLabel(lb)}</small>
          <TierLetter tier={at.tier} />
          <b>{formatScore(at.score)}</b>
          <em class:big={lb === biggest}>
            {#if lb > 0}{lb === biggest ? '★ ' : ''}{gains[lb]! < 0 ? '−' : '+'}{formatScore(
                Math.abs(gains[lb]!),
              )}{/if}
          </em>
        </div>
      {/each}
    </div>
    <p>
      {#if next}
        {t('deck.tiers.oneMore', {
          gain: `${gains[cur + 1]! < 0 ? '−' : '+'}${formatScore(Math.abs(gains[cur + 1]!))}`,
        })}
        {#if next.tier === now.tier}
          {t('deck.tiers.stays')} <TierLetter tier={now.tier} />
        {:else}
          <TierLetter tier={now.tier} /> → <TierLetter tier={next.tier} />
        {/if}
      {:else}
        <span class="muted">{t('deck.tiers.full')}</span>
      {/if}
    </p>
    <p class="muted">{t('deck.tiers.clickFor')}</p>
  </div>
{/if}

<style>
  /* Type tabs and the other controls share one line, wrapping only when the page is narrow. */
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 16px;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 16px;
  }

  .types {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .type {
    display: flex;
    gap: 5px;
    align-items: center;
    height: 40px;
    padding: 0 10px;
    color: var(--text-2);
    font-weight: 700;
    border-radius: 999px;
  }

  .type img {
    width: 22px;
    height: 22px;
  }

  .type small {
    color: var(--muted);
    font-weight: 500;
  }

  .type[aria-pressed='true'] {
    color: var(--text);
    border-color: var(--accent);
    box-shadow: inset 0 -3px 0 var(--accent);
  }

  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }

  .field {
    display: flex;
  }

  select {
    min-width: 140px;
    height: 40px;
    padding: 0 12px;
    color: var(--text);
    font: inherit;
    font-size: 0.9rem;
    border-radius: 12px;
  }

  .seg {
    display: flex;
    padding: 3px;
    border-radius: 12px;
  }

  .seg button {
    padding: 5px 9px;
    color: var(--text-2);
    font-weight: 700;
    background: none;
    border: 0;
    border-radius: 9px;
  }

  .seg button[aria-pressed='true'] {
    color: var(--on-accent);
    background: var(--accent);
  }

  .toggles {
    display: flex;
    gap: 4px;
  }

  .toggle {
    display: grid;
    place-items: center;
    min-width: 40px;
    height: 40px;
    padding: 4px;
    border-radius: 12px;
  }

  .toggle img {
    width: 30px;
    height: 30px;
  }

  .toggle[aria-pressed='false'] {
    opacity: 0.4;
    filter: grayscale(1);
  }

  .summary {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 24px;
    align-items: center;
    margin-bottom: 16px;
    padding: 12px 16px;
    border-radius: 16px;
  }

  .summary p {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    margin: 0;
  }

  .summary p > b:first-child {
    font-size: 1.15rem;
  }

  .summary span {
    color: var(--text-2);
    font-size: 0.85rem;
  }

  .summary .path {
    display: inline-flex;
    gap: 4px;
    align-items: center;
  }

  .poster {
    overflow: hidden;
    border-radius: 16px;
  }

  /* NEW or how far it moved, over the tile's corner. */
  .flag {
    position: absolute;
    z-index: 1;
    top: -7px;
    left: -4px;
    padding: 0 4px;
    font-size: 0.65rem;
    font-weight: 800;
    line-height: 1.5;
    background: var(--card);
    border-radius: 4px;
    box-shadow: 0 1px 2px var(--glass-shadow);
  }

  .flag.new {
    color: var(--on-accent);
    background: var(--accent);
  }

  .flag.up {
    color: var(--up);
  }

  .flag.down {
    color: var(--down);
  }

  /* Show my cards: the rest fade, owned ones show their limit break and tier there. */
  .mine li.missing {
    opacity: 0.22;
    filter: grayscale(1);
  }

  .dots {
    position: absolute;
    top: 4px;
    right: 0;
    left: 0;
    display: flex;
    gap: 2px;
    justify-content: center;
  }

  .dots i {
    width: 7px;
    height: 7px;
    background: rgb(0 0 0 / 50%);
    border: 1px solid #fff;
    border-radius: 50%;
  }

  .dots i.on {
    background: var(--accent);
  }

  .yours {
    position: absolute;
    top: 52px;
    right: 3px;
    display: flex;
    box-shadow: 0 1px 2px var(--glass-shadow);
  }

  .row {
    display: grid;
    grid-template-columns: 96px minmax(0, 1fr);
    border-bottom: 1px solid var(--border);
  }

  .label {
    display: grid;
    place-items: center;
    color: var(--on-tier);
  }

  .label b {
    font-size: 1.75rem;
    font-weight: 900;
    line-height: 1;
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

  .body {
    min-width: 0;
    min-height: 96px;
    padding: 12px;
  }

  .empty {
    margin: 8px 0;
    color: var(--muted);
    font-size: 0.85rem;
  }

  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tile {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 3px;
    width: 76px;
    padding: 0;
    color: inherit;
    background: none;
    border: 0;
  }

  .tile img,
  .placeholder {
    width: 76px;
    height: 76px;
    border: 2px solid transparent;
    border-radius: 12px;
  }

  .placeholder {
    display: grid;
    place-items: center;
    color: var(--muted);
    font-size: 0.75rem;
    font-weight: 700;
    background: var(--surface);
  }

  .tile:hover img,
  .tile:hover .placeholder {
    border-color: var(--border-strong);
  }

  .name {
    overflow: hidden;
    color: var(--text-2);
    font-size: 0.68rem;
    text-align: center;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .stamp {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    justify-content: space-between;
    padding: 10px 16px;
    color: var(--muted);
    font-size: 0.8rem;
  }

  .hint {
    position: fixed;
    z-index: 20;
    width: 380px;
    padding: 9px 12px;
    font-size: 0.8rem;
    background: var(--card);
    border: 1px solid var(--border-strong);
    border-radius: 12px;
    box-shadow: 0 8px 24px var(--glass-shadow);
    pointer-events: none;
  }

  .hint p {
    margin: 6px 0 0;
  }

  .muted {
    color: var(--muted);
  }

  .strip {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 4px;
    margin-top: 8px;
  }

  .strip div {
    display: flex;
    flex-direction: column;
    gap: 3px;
    align-items: center;
    padding: 6px 2px 5px;
    background: var(--surface);
    border-radius: 8px;
  }

  .strip div.cur {
    outline: 2px solid var(--text);
    outline-offset: -2px;
  }

  .strip small {
    color: var(--muted);
    font-size: 0.65rem;
    font-weight: 700;
  }

  .strip b {
    font-variant-numeric: tabular-nums;
  }

  .strip em {
    min-height: 12px;
    color: var(--up);
    font-size: 0.65rem;
    font-style: normal;
    font-weight: 700;
  }

  .strip em.big {
    color: var(--accent);
  }

  /* The counts give way first, so the tabs and controls stay on one line on laptop screens. */
  @media (max-width: 1340px) {
    .type small {
      display: none;
    }
  }

  @media (hover: none) {
    .hint {
      display: none;
    }
  }

  @media (max-width: 560px) {
    .types {
      flex: 1 1 100%;
      flex-wrap: nowrap;
      margin-inline: calc(-1 * var(--gutter));
      padding: 2px var(--gutter) 6px;
      overflow-x: auto;
    }

    .type {
      flex: none;
    }

    .row {
      grid-template-columns: 48px minmax(0, 1fr);
    }

    .label b {
      font-size: 1.2rem;
    }

    .tile,
    .tile img,
    .placeholder {
      width: 60px;
    }

    .tile img,
    .placeholder {
      height: 60px;
    }

    .yours {
      top: 36px;
    }
  }
</style>
