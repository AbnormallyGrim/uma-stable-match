/** How the setup page words what a deck setup still needs and what's wrong with it. */

import type { CardPool } from './card-pool';
import type { SetupGap, SetupProblem, Where } from './deck-setup';
import { t } from './i18n';

/** What `gap` asks the player to do. */
export const gapText = (gap: SetupGap): string => t(`deck.setup.gap.${gap}`);

/** Which uma in the lineage `at` names, such as "Parent 1" or "Parent 1's grandparent 2". */
export const whoText = (at: Where): string =>
  at.grandparent === undefined
    ? t('deck.setup.who.parent', { n: at.parent + 1 })
    : t('deck.setup.who.grandparent', { n: at.parent + 1, g: at.grandparent + 1 });

/** `problem` in words, naming sparks from `pool`. */
export function problemText(problem: SetupProblem, pool: CardPool): string {
  const spark = (id: number) => pool.sparks[id]?.name ?? String(id);
  switch (problem.kind) {
    case 'unknown-trainee':
    case 'unknown-scenario':
    case 'runaway-style':
      return t(`deck.setup.problem.${problem.kind}`);
    case 'bad-stars':
      return t('deck.setup.problem.bad-stars', { min: problem.min });
    case 'stat-out-of-range':
      return t('deck.setup.problem.stat-out-of-range', { stat: t(`deck.type.${problem.stat}`) });
    case 'parent-is-trainee':
    case 'same-parents':
      return t(`deck.setup.problem.${problem.kind}`, {
        who: whoText({ parent: problem.parent }),
      });
    case 'unknown-uma':
    case 'unknown-spark':
      return t(`deck.setup.problem.${problem.kind}`, { who: whoText(problem.at) });
    case 'repeated-spark':
    case 'not-own-unique':
      return t(`deck.setup.problem.${problem.kind}`, {
        who: whoText(problem.at),
        spark: spark(problem.id),
      });
    case 'too-many-sparks':
      return t(`deck.setup.problem.too-many.${problem.type}`, { who: whoText(problem.at) });
  }
}

/** Why a parent can't be picked, in a few words, or `null` if she can. */
export function blockText(problems: SetupProblem[], pool: CardPool): string | null {
  const first = problems[0];
  if (!first) return null;
  if (first.kind === 'parent-is-trainee') return t('deck.setup.blocked.trainee');
  if (first.kind === 'same-parents') return t('deck.setup.blocked.other');
  return problemText(first, pool);
}
