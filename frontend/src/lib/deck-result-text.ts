/** How the deck page words a built deck: each card's reasons, sent by the service as codes. */

import { STATS, type Stat } from './card-pool';
import type { Coded, DeckPick, Reason } from './deck-setup';
import { formatPercent } from './format';
import { t } from './i18n';

const isStat = (value: unknown): value is Stat => STATS.includes(value as Stat);
const isNumber = (value: unknown): value is number =>
  typeof value === 'number' && Number.isFinite(value);

/** One reason in words, or `null` for a code this site doesn't know or numbers it can't read. */
export function reasonText(reason: Reason | Coded): string | null {
  const r = reason as Coded;
  switch (r.code) {
    case 'adds_stat':
      return isStat(r.stat) && isNumber(r.amount)
        ? t('deck.result.reason.adds_stat', { amount: r.amount, stat: t(`deck.type.${r.stat}`) })
        : null;
    case 'saves_rests':
      return isNumber(r.turns) ? t('deck.result.reason.saves_rests', { turns: r.turns }) : null;
    case 'rainbows':
      return isNumber(r.share)
        ? t('deck.result.reason.rainbows', { share: formatPercent(r.share) })
        : null;
    case 'cm_skills':
      return isNumber(r.count) ? t('deck.result.reason.cm_skills', { count: r.count }) : null;
    case 'borrowed':
      return t('deck.result.borrowed');
    default:
      return null;
  }
}

/**
 * A card's reasons as one line, such as "+120 Speed, +40 Power · Saves 2 rest turns". The stats it
 * adds come first, joined by commas; codes this site doesn't know are left out. The borrowed tag
 * is shown elsewhere, so it's left out too.
 */
export function reasonsLine(pick: DeckPick): string {
  const stats: string[] = [];
  const rest: string[] = [];
  for (const reason of pick.reasons) {
    if (reason.code === 'borrowed') continue;
    const text = reasonText(reason);
    if (text === null) continue;
    (reason.code === 'adds_stat' ? stats : rest).push(text);
  }
  return [stats.join(', '), ...rest].filter((s) => s !== '').join(' · ');
}
