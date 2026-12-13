<!--
  @component
  One support card in a dialog: the framed card beside its rarity, type and unique effect, a − / +
  stepper for how many copies you own, and its effects at each limit break side by side.
-->

<script lang="ts">
  import { cardDisplayName, MAX_LIMIT_BREAK, type CardPool, type PoolCard } from './card-pool';
  import CardFace from './CardFace.svelte';
  import { t } from './i18n';
  import Modal from './Modal.svelte';
  import Stepper from './Stepper.svelte';

  interface Props {
    card: PoolCard;
    pool: CardPool;
    /** The limit break you own it at, or `undefined` if you don't. */
    limitBreak: number | undefined;
    /** Called with the new limit break, or `null` for not owned. */
    onchange: (limitBreak: number | null) => void;
    onclose: () => void;
  }

  let { card, pool, limitBreak, onchange, onclose }: Props = $props();

  const LIMIT_BREAKS = Array.from({ length: MAX_LIMIT_BREAK + 1 }, (_, i) => i);
  const PIP_INDEXES = LIMIT_BREAKS.slice(1);

  const lbLabel = (lb: number) =>
    lb === MAX_LIMIT_BREAK ? t('deck.mlb') : t('deck.lb', { n: lb });
  const effectName = (type: number) =>
    pool.effectTypes[type]?.name ?? t('deck.dialog.effectCode', { id: String(type) });
  const owned = $derived(limitBreak !== undefined);
</script>

<Modal id="card-dialog" title={cardDisplayName(card)} wide {onclose}>
  <div class="top">
    <div class="face" class:owned>
      <CardFace {card} icons={pool.icons} />
    </div>
    <div class="facts">
      <p class="fact"><span>{t('deck.dialog.rarity')}</span><b>{card.rarity}</b></p>
      <p class="fact"><span>{t('deck.dialog.type')}</span><b>{t(`deck.type.${card.type}`)}</b></p>
      {#if card.unique}
        <div class="unique">
          <span class="label">{t('deck.dialog.unique')}</span>
          <b>{card.unique.summary}</b>
          <span class="muted">
            {t('deck.dialog.uniqueFrom', {
              level: card.unique.level,
              lb: lbLabel(card.unique.unlocksAt),
            })}
          </span>
        </div>
      {/if}
    </div>
  </div>

  <Stepper
    label={t('deck.dialog.copies')}
    lessLabel={t('deck.step.less')}
    moreLabel={t('deck.step.more')}
    canLess={limitBreak !== undefined}
    canMore={limitBreak !== MAX_LIMIT_BREAK}
    onless={() => {
      if (limitBreak !== undefined) onchange(limitBreak === 0 ? null : limitBreak - 1);
    }}
    onmore={() => onchange(limitBreak === undefined ? 0 : limitBreak + 1)}
  >
    {#if limitBreak === undefined}
      {t('deck.notOwned')}
    {:else}
      <span class="pips" aria-hidden="true">
        {#each PIP_INDEXES as i (i)}
          <span class="pip" class:on={i <= limitBreak}></span>
        {/each}
      </span>
      {t('deck.dialog.owned', { lb: lbLabel(limitBreak), level: card.maxLevel[limitBreak]! })}
    {/if}
  </Stepper>

  {#if card.effects.length === 0}
    <p class="muted">{t('deck.dialog.noEffects')}</p>
  {:else}
    <div class="scroll">
      <table>
        <caption class="visually-hidden">{t('deck.dialog.caption')}</caption>
        <thead>
          <tr>
            <th scope="col">{t('deck.dialog.effect')}</th>
            {#each LIMIT_BREAKS as lb (lb)}
              <th scope="col" class:yours={lb === limitBreak}>{lbLabel(lb)}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          <tr>
            <th scope="row">{t('deck.dialog.level')}</th>
            {#each LIMIT_BREAKS as lb (lb)}
              <td class:yours={lb === limitBreak}>{card.maxLevel[lb]}</td>
            {/each}
          </tr>
          {#each card.effects as effect (effect.type)}
            <tr>
              <th scope="row" title={pool.effectTypes[effect.type]?.description}>
                {effectName(effect.type)}
              </th>
              {#each effect.byLimitBreak as value, lb (lb)}
                {@const before = lb === 0 ? value : effect.byLimitBreak[lb - 1]!}
                <td
                  class:yours={lb === limitBreak}
                  class:same={lb > 0 && value === before}
                  class:up={value > before}
                >
                  {value === 0 ? '–' : value}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</Modal>

<style>
  .top {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    gap: 20px;
    align-items: center;
    margin-bottom: 16px;
  }

  .face:not(.owned) {
    opacity: 0.6;
    filter: grayscale(0.8);
  }

  .facts {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .fact {
    display: flex;
    gap: 12px;
    justify-content: space-between;
    margin: 0;
    padding: 9px 14px;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 12px;
  }

  .fact span {
    color: var(--text-2);
  }

  /* The unique effect stands out, like a rare item. */
  .unique {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px 14px;
    background: linear-gradient(135deg, rgb(212 175 55 / 22%), rgb(212 175 55 / 6%));
    border: 1px solid var(--accent);
    border-radius: 12px;
  }

  .unique .label {
    color: var(--accent);
    font-size: 0.7rem;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .unique .muted {
    font-size: 0.8rem;
  }

  .muted {
    color: var(--text-2);
  }

  .pips {
    display: inline-flex;
    gap: 3px;
  }

  .pip {
    width: 8px;
    height: 8px;
    border: 1px solid var(--accent);
    border-radius: 50%;
  }

  .pip.on {
    background: var(--accent);
  }

  .scroll {
    margin-top: 14px;
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    padding: 6px 10px;
    text-align: right;
    white-space: nowrap;
    border-top: 1px solid var(--border);
  }

  thead th {
    color: var(--text-2);
    font-size: 0.75rem;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    border-top: 0;
  }

  th:first-child {
    text-align: left;
  }

  tbody th {
    color: var(--text-2);
    font-weight: 500;
  }

  .yours {
    background: var(--surface);
  }

  td.same {
    color: var(--text-2);
  }

  td.up {
    font-weight: 700;
  }

  td.up::after {
    content: ' ▲';
    color: var(--up);
    font-size: 0.6rem;
  }

  @media (max-width: 640px) {
    .top {
      grid-template-columns: 120px minmax(0, 1fr);
      gap: 12px;
    }

    th,
    td {
      padding: 6px 4px;
      font-size: 0.8rem;
    }

    tbody th {
      white-space: normal;
    }

    td.up::after {
      content: none;
    }
  }
</style>
