<!--
  @component
  A tier list card in a dialog, laid out like the collection's card dialog: the framed card beside
  its rarity, type, tier at each limit break and unique effect, then a table with a column per
  limit break: score, the gain from that copy, rank within the type, then the effects behind them.
  With the player's cards shown, their own limit break is the one viewed, marked "Yours".
-->

<script lang="ts">
  import { cardDisplayName, MAX_LIMIT_BREAK, type CardPool } from './card-pool';
  import CardFace from './CardFace.svelte';
  import { t } from './i18n';
  import Modal from './Modal.svelte';
  import TierLetter from './TierLetter.svelte';
  import { biggestGain, copyGains, formatScore, type RankedCard } from './tier-list';

  interface Props {
    entry: RankedCard;
    pool: CardPool;
    /** The limit break being viewed, highlighted. */
    limitBreak: number;
    /** The player's limit break of the card, while showing their cards. */
    yours?: number | null;
    /** How many cards of its type the scenario ranks. */
    typeCount: number;
    onclose: () => void;
  }

  let { entry, pool, limitBreak, yours = null, typeCount, onclose }: Props = $props();

  const LIMIT_BREAKS = Array.from({ length: MAX_LIMIT_BREAK + 1 }, (_, i) => i);
  const lbLabel = (lb: number) =>
    lb === MAX_LIMIT_BREAK ? t('deck.mlb') : t('deck.lb', { n: lb });
  const effectName = (type: number) =>
    pool.effectTypes[type]?.name ?? t('deck.dialog.effectCode', { id: String(type) });
  const formatGain = (gain: number) =>
    gain < 0 ? `−${formatScore(-gain)}` : `+${formatScore(gain)}`;

  const card = $derived(entry.card);
  const gains = $derived(copyGains(entry));
  const biggest = $derived(biggestGain(entry));
  /** What the next copy improves, as "Effect +n". */
  const nextEffects = $derived(
    limitBreak < MAX_LIMIT_BREAK
      ? card.effects
          .filter((e) => e.byLimitBreak[limitBreak + 1]! > e.byLimitBreak[limitBreak]!)
          .map(
            (e) =>
              `${effectName(e.type)} +${e.byLimitBreak[limitBreak + 1]! - e.byLimitBreak[limitBreak]!}`,
          )
      : [],
  );
</script>

<Modal id="tier-card-dialog" title={cardDisplayName(card)} wide {onclose}>
  <div class="top">
    <div class="face">
      <CardFace {card} icons={pool.icons} />
    </div>
    <div class="facts">
      <p class="fact"><span>{t('deck.dialog.rarity')}</span><b>{card.rarity}</b></p>
      <p class="fact"><span>{t('deck.dialog.type')}</span><b>{t(`deck.type.${card.type}`)}</b></p>
      <div class="fact">
        <span>{t('deck.tiers.path')}</span>
        <ol class="path">
          {#each entry.byLimitBreak as at, lb (lb)}
            <li title={lbLabel(lb)}>
              <span class="visually-hidden">{lbLabel(lb)}:</span>
              <TierLetter tier={at.tier} current={lb === limitBreak} />
            </li>
          {/each}
        </ol>
      </div>
      <p class="fact"><span>{t('deck.tiers.hintable')}</span><b>{entry.hintSkills}</b></p>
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

  <div class="scroll">
    <table>
      <caption class="visually-hidden">{t('deck.tiers.caption')}</caption>
      <thead>
        <tr>
          <th scope="col">{t('deck.dialog.effect')}</th>
          {#each LIMIT_BREAKS as lb (lb)}
            <th scope="col" class:viewed={lb === limitBreak}>
              {lbLabel(lb)}
              {#if lb === yours}<span class="you">{t('deck.tiers.mine.yoursShort')}</span>{/if}
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        <tr class="score">
          <th scope="row">{t('deck.tiers.score')}</th>
          {#each entry.byLimitBreak as at, lb (lb)}
            <td class:viewed={lb === limitBreak}>
              <span class="value"><TierLetter tier={at.tier} />{formatScore(at.score)}</span>
            </td>
          {/each}
        </tr>
        <tr>
          <th scope="row">{t('deck.tiers.gain')}</th>
          {#each gains as gain, lb (lb)}
            <td
              class:viewed={lb === limitBreak}
              class:gain={lb > 0}
              class:big={lb === biggest}
              title={lb === biggest ? t('deck.tiers.biggest') : undefined}
            >
              {#if lb === 0}–{:else}{lb === biggest ? '★ ' : ''}{formatGain(gain)}{/if}
            </td>
          {/each}
        </tr>
        <tr>
          <th scope="row">
            {t('deck.tiers.rankAmong', { n: typeCount, type: t(`deck.type.${card.type}`) })}
          </th>
          {#each entry.byLimitBreak as at, lb (lb)}
            <td class:viewed={lb === limitBreak}>#{at.rank}</td>
          {/each}
        </tr>
        <tr>
          <th scope="row">{t('deck.dialog.level')}</th>
          {#each LIMIT_BREAKS as lb (lb)}
            <td class:viewed={lb === limitBreak}>{card.maxLevel[lb]}</td>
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
                class:viewed={lb === limitBreak}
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

  <p class="next">
    {#if limitBreak < MAX_LIMIT_BREAK}
      <b>{t('deck.tiers.nextCopy', { from: lbLabel(limitBreak), to: lbLabel(limitBreak + 1) })}</b>
      {nextEffects.length > 0
        ? t('deck.tiers.nextFrom', {
            gain: formatGain(gains[limitBreak + 1]!),
            effects: nextEffects.join(', '),
          })
        : t('deck.tiers.nextGain', { gain: formatGain(gains[limitBreak + 1]!) })}
    {:else}
      <b>{t('deck.tiers.full')}</b>
    {/if}
  </p>
</Modal>

<style>
  /* Laid out and styled like the collection's CardDialog, so the two read as one. */
  .top {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    gap: 20px;
    align-items: center;
    margin-bottom: 16px;
  }

  .facts {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .fact {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    margin: 0;
    padding: 9px 14px;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 12px;
  }

  .fact > span {
    color: var(--text-2);
  }

  .path {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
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

  .you {
    display: block;
    color: var(--accent);
    font-size: 0.65rem;
  }

  th:first-child {
    text-align: left;
  }

  tbody th {
    color: var(--text-2);
    font-weight: 500;
  }

  .viewed {
    background: var(--surface);
  }

  .score th {
    color: var(--text);
    font-weight: 600;
  }

  .value {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-weight: 800;
  }

  td.gain {
    color: var(--up);
    font-weight: 700;
  }

  td.big {
    color: var(--accent);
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

  .next {
    margin: 12px 0 0;
    color: var(--text-2);
    font-size: 0.85rem;
  }

  .next b {
    color: var(--accent);
  }

  @media (max-width: 640px) {
    .top {
      grid-template-columns: 120px minmax(0, 1fr);
      gap: 12px;
    }

    .fact {
      flex-wrap: wrap;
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
