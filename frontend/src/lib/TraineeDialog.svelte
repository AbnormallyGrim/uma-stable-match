<!--
  @component
  One trainee in a dialog: her portrait beside her running style and growth bonuses, a − / +
  stepper for her stars, then her base stats, aptitudes and skills at those stars (her starting
  stars if you don't have her).
-->

<script lang="ts">
  import { APTITUDE_GROUPS, MAX_STARS, STATS, type CardPool, type PoolOutfit } from './card-pool';
  import { t } from './i18n';
  import Modal from './Modal.svelte';
  import Stepper from './Stepper.svelte';

  interface Props {
    outfit: PoolOutfit;
    pool: CardPool;
    /** The stars you have her at, or `undefined` if you don't. */
    stars: number | undefined;
    /** Called with the new stars, or `null` for not owned. */
    onchange: (stars: number | null) => void;
    onclose: () => void;
  }

  let { outfit, pool, stars, onchange, onclose }: Props = $props();

  const shown = $derived(stars ?? outfit.defaultStars);
  const at = $derived(outfit.byStars[shown]);
  /** The bars' full width: her best stat at 5★, so the bars grow with her stars. */
  const top = $derived(
    Math.max(1, ...STATS.map((s) => (outfit.byStars[MAX_STARS] ?? at)?.stats[s] ?? 0)),
  );
  const growth = $derived(STATS.filter((s) => outfit.growth[s] > 0));
  const skillName = (id: number) =>
    pool.skillNames[id] ?? t('deck.trainee.skill', { id: String(id) });
  const innate = $derived(outfit.skills.filter((s) => s.unlocksAt === 0));
  const potential = $derived(outfit.skills.filter((s) => s.unlocksAt > 0));
</script>

<Modal id="trainee-dialog" title={`${outfit.character} [${outfit.title}]`} wide {onclose}>
  <div class="top">
    <div class="portrait" class:owned={stars !== undefined}>
      {#if outfit.portrait}
        <img src={outfit.portrait} alt="" width="512" height="512" />
      {/if}
    </div>
    <div class="facts">
      {#if outfit.runningStyle}
        <p class="fact">
          <span>{t('deck.trainee.style')}</span>
          <b>{t(`deck.styleName.${outfit.runningStyle}`)}</b>
        </p>
      {/if}
      <p class="fact">
        <span>{t('deck.trainee.startsAt')}</span><b>
          {t('deck.stars', { n: outfit.defaultStars })}
        </b>
      </p>
      <p class="fact">
        <span>{t('deck.trainee.growth')}</span>
        <b>
          {#if growth.length === 0}
            {t('deck.trainee.noGrowth')}
          {:else}
            {growth
              .map((s) =>
                t('deck.trainee.growthValue', { stat: t(`deck.type.${s}`), n: outfit.growth[s] }),
              )
              .join(', ')}
          {/if}
        </b>
      </p>
    </div>
  </div>

  <Stepper
    label={t('deck.trainee.starsLabel')}
    lessLabel={t('deck.step.less')}
    moreLabel={t('deck.step.more')}
    canLess={stars !== undefined}
    canMore={stars !== MAX_STARS}
    onless={() => {
      if (stars !== undefined) onchange(stars <= outfit.defaultStars ? null : stars - 1);
    }}
    onmore={() => onchange(stars === undefined ? outfit.defaultStars : stars + 1)}
  >
    {#if stars === undefined}
      {t('deck.notOwned')}
    {:else}
      <span class="stars" aria-label={t('deck.stars', { n: stars })}>
        <span aria-hidden="true">{'★'.repeat(stars)}</span><span class="off" aria-hidden="true">
          {'★'.repeat(MAX_STARS - stars)}
        </span>
      </span>
    {/if}
  </Stepper>

  {#if !at}
    <p class="muted">{t('deck.trainee.noDetails')}</p>
  {:else}
    <div class="cols">
      <section>
        <h3>{t('deck.trainee.stats')}</h3>
        <ul class="stats">
          {#each STATS as stat (stat)}
            {@const icon = pool.icons.cardType[stat]}
            <li>
              {#if icon}<img src={icon} alt="" width="72" height="72" />{:else}<span></span>{/if}
              <span>{t(`deck.type.${stat}`)}</span>
              <span class="bar" aria-hidden="true">
                <span style:width="{(at.stats[stat] / top) * 100}%"></span>
              </span>
              <b>{at.stats[stat]}</b>
              <em>{outfit.growth[stat] > 0 ? `+${outfit.growth[stat]}%` : ''}</em>
            </li>
          {/each}
        </ul>
        {#if growth.length > 0}<p class="muted note">{t('deck.trainee.growthNote')}</p>{/if}
      </section>
      <section>
        <h3>{t('deck.trainee.aptitudes')}</h3>
        {#each Object.entries(APTITUDE_GROUPS) as [group, keys] (group)}
          <div class="aptitudes">
            <span class="muted">{t(`deck.aptitude.${group as keyof typeof APTITUDE_GROUPS}`)}</span>
            {#each keys as key (key)}
              <span class="aptitude">
                <small>{t(`deck.aptitude.${key}`)}</small>
                <b class="grade-{at.aptitudes[key]}">{at.aptitudes[key]}</b>
              </span>
            {/each}
          </div>
        {/each}
      </section>
    </div>

    <div class="cols">
      <section>
        <h3>{t('deck.trainee.unique')}</h3>
        {#if at.uniqueSkill}
          <ul class="skills">
            <li class="unique">
              <span class="level">{t('deck.trainee.level', { n: at.uniqueSkill.level })}</span>
              {skillName(at.uniqueSkill.id)}
            </li>
          </ul>
        {/if}
        {#if innate.length > 0}
          <h3>{t('deck.trainee.innate')}</h3>
          <ul class="skills">
            {#each innate as skill (skill.id)}<li>{skillName(skill.id)}</li>{/each}
          </ul>
        {/if}
      </section>
      {#if potential.length > 0}
        <section>
          <h3>{t('deck.trainee.potential')}</h3>
          <ul class="skills">
            {#each potential as skill (skill.id)}
              <li>
                <span class="level">{t('deck.trainee.level', { n: skill.unlocksAt })}</span>
                {skillName(skill.id)}
              </li>
            {/each}
          </ul>
        </section>
      {/if}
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

  .portrait {
    aspect-ratio: 1;
    overflow: hidden;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 16px;
  }

  .portrait:not(.owned) {
    opacity: 0.6;
    filter: grayscale(0.8);
  }

  .portrait img {
    display: block;
    width: 100%;
    height: 100%;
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

  .fact b {
    text-align: right;
  }

  .stars {
    color: var(--accent);
    font-size: 1.15rem;
    letter-spacing: 1px;
  }

  .stars .off {
    color: var(--border-strong);
  }

  .muted {
    color: var(--text-2);
  }

  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 24px;
    margin-top: 12px;
  }

  h3 {
    margin: 10px 0 8px;
    color: var(--muted);
    font-size: 0.7rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .stats,
  .skills {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .stats li {
    display: grid;
    grid-template-columns: 22px 64px 1fr 36px 44px;
    gap: 8px;
    align-items: center;
    margin: 6px 0;
    font-size: 0.85rem;
  }

  .stats img {
    width: 22px;
    height: 22px;
  }

  .bar {
    height: 6px;
    overflow: hidden;
    background: var(--surface);
    border-radius: 3px;
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }

  .stats b {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .stats em {
    color: var(--up);
    font-size: 0.8rem;
    font-style: normal;
    font-weight: 600;
  }

  .note {
    font-size: 0.8rem;
  }

  .aptitudes {
    display: grid;
    grid-template-columns: 64px repeat(4, minmax(0, 1fr));
    gap: 6px;
    align-items: center;
    margin: 6px 0;
    font-size: 0.85rem;
  }

  .aptitude {
    display: flex;
    justify-content: space-between;
    padding: 4px 8px;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 10px;
  }

  .aptitude small {
    color: var(--text-2);
  }

  .aptitude b {
    font-weight: 800;
  }

  .grade-S,
  .grade-A {
    color: light-dark(#b45309, #fbbf24);
  }

  .grade-B,
  .grade-C {
    color: light-dark(#be185d, #f472b6);
  }

  .grade-D,
  .grade-E,
  .grade-F {
    color: light-dark(#1d4ed8, #93c5fd);
  }

  .grade-G {
    color: var(--muted);
  }

  .skills {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .skills li {
    display: flex;
    gap: 10px;
    align-items: center;
    min-height: 46px;
    padding: 10px 14px;
    font-size: 0.85rem;
    font-weight: 600;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 14px;
  }

  /* Her unique skill stands out: a gold wash and edge. */
  .skills li.unique {
    min-height: 52px;
    background:
      linear-gradient(135deg, rgb(212 175 55 / 28%), transparent 70%), var(--glass-strong);
    border-color: var(--accent);
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 4px 14px rgb(212 175 55 / 25%);
  }

  .level {
    flex: none;
    padding: 1px 8px;
    color: var(--on-accent);
    font-size: 0.7rem;
    background: var(--accent);
    border-radius: 999px;
  }

  @media (max-width: 640px) {
    .top {
      grid-template-columns: 120px minmax(0, 1fr);
      gap: 12px;
    }

    .cols {
      grid-template-columns: 1fr;
      gap: 0;
    }
  }
</style>
