<!--
  @component
  A built deck: the six cards, final stats against the aim, the turn plan, why each card is in it
  and the skills it can hint.
-->

<script lang="ts">
  import {
    cardDisplayName,
    MAX_LIMIT_BREAK,
    STATS,
    type CardPool,
    type PoolCard,
    type Stat,
  } from './card-pool';
  import CardFace from './CardFace.svelte';
  import { reasonsLine } from './deck-result-text';
  import type { Deck, Goal } from './deck-setup';
  import { formatPercent } from './format';
  import { t } from './i18n';

  interface Props {
    deck: Deck;
    pool: CardPool;
    /** The goal the deck was built for. */
    goal: Goal['kind'];
  }

  let { deck, pool, goal }: Props = $props();

  /** Cards in a full deck. */
  const DECK_SIZE = 6;
  /** CM skills shown before "Show all". */
  const TOP_SKILLS = 12;
  let allSkills = $state(false);

  const cardOf = (id: number): PoolCard | undefined => pool.cards.find((c) => c.id === id);
  const nameOf = (id: number) => {
    const card = cardOf(id);
    return card ? cardDisplayName(card) : `#${id}`;
  };
  const lbLabel = (lb: number) =>
    lb === MAX_LIMIT_BREAK ? t('deck.mlb') : t('deck.lb', { n: lb });
  const statName = (stat: Stat) => t(`deck.type.${stat}`);
  const skillName = (id: number) => pool.skillNames[id] ?? `#${id}`;

  const caseStats = (name: 'bad' | 'typical' | 'good') =>
    (deck.final_stats.find((c) => c.name === name) ?? deck.final_stats[0])?.stats;
  const typical = $derived(caseStats('typical'));
  const bad = $derived(caseStats('bad') ?? typical);
  const good = $derived(caseStats('good') ?? typical);
  const scale = $derived(
    Math.max(1, ...STATS.map((s) => Math.max(deck.target[s], good?.[s] ?? 0))) * 1.08,
  );
  const at = (n: number) => `${Math.min(100, (n / scale) * 100)}%`;

  const mostTurns = $derived(Math.max(1, ...STATS.map((s) => deck.plan.trainings[s])));
  const friendshipTurns = $derived(STATS.reduce((n, s) => n + deck.plan.rainbow_turns[s], 0));

  const cmSkills = $derived(deck.cm ? [...deck.cm.skills].sort((a, b) => b.weight - a.weight) : []);
  const shownSkills = $derived(allSkills ? cmSkills : cmSkills.slice(0, TOP_SKILLS));
  const covered = $derived(cmSkills.filter((s) => s.chance > 0).length);
  const hints = $derived([...new Set([...deck.hint_skills, ...deck.event_skills])]);
</script>

<div class="result">
  <section class="panel glass" aria-labelledby="deck-result-cards">
    <h2 id="deck-result-cards">{t('deck.result.deck')}</h2>
    <ol class="cards">
      {#each deck.deck as pick, i (pick.id)}
        {@const card = cardOf(pick.id)}
        <li
          aria-label={t('deck.result.card', {
            n: i + 1,
            name: nameOf(pick.id),
            lb: lbLabel(pick.limit_break),
          })}
          title={nameOf(pick.id)}
        >
          {#if card}
            <CardFace {card} icons={pool.icons} />
          {:else}
            <span class="blank" aria-hidden="true"></span>
          {/if}
          <span class="lb" aria-hidden="true">{lbLabel(pick.limit_break)}</span>
          {#if pick.borrowed}
            <span class="borrowed">{t('deck.result.borrowed')}</span>
          {/if}
        </li>
      {/each}
      {#each { length: Math.max(0, DECK_SIZE - deck.deck.length) }, i (i)}
        <li class="empty" aria-hidden="true"><span class="blank"></span></li>
      {/each}
    </ol>
  </section>

  <div class="grid">
    <div class="stack">
      {#if typical && bad && good}
        <section class="panel glass" aria-labelledby="deck-result-stats">
          <h2 id="deck-result-stats">{t('deck.result.stats')}</h2>
          <ul class="svt">
            {#each STATS as stat (stat)}
              <li
                aria-label={t('deck.result.statRow', {
                  stat: statName(stat),
                  typical: typical[stat],
                  bad: bad[stat],
                  good: good[stat],
                  aim: deck.target[stat],
                })}
              >
                <span class="h" aria-hidden="true">
                  {#if pool.icons.cardType[stat]}
                    <img src={pool.icons.cardType[stat]} alt="" width="20" height="20" />
                  {/if}
                  {statName(stat)}
                </span>
                <span class="track" aria-hidden="true">
                  <i
                    class="range"
                    style:left={at(bad[stat])}
                    style:width="calc({at(good[stat])} - {at(bad[stat])})"
                  ></i>
                  <i class="typ" style:width={at(typical[stat])}></i>
                  <i class="aim" style:left={at(deck.target[stat])}></i>
                </span>
                <span class="nums" aria-hidden="true">
                  <b class:short={typical[stat] < deck.target[stat]}>{typical[stat]}</b>
                  <span class="muted"> / {deck.target[stat]}</span>
                </span>
              </li>
            {/each}
          </ul>
          <p class="legend">
            <span><i class="lg typ"></i>{t('deck.result.legend.typical')}</span>
            <span><i class="lg range"></i>{t('deck.result.legend.range')}</span>
            <span>
              <i class="lg aim"></i>{goal === 'cm'
                ? t('deck.result.legend.aim.cm')
                : t('deck.result.legend.aim.own')}
            </span>
          </p>
        </section>
      {/if}

      <section class="panel glass" aria-labelledby="deck-result-plan">
        <h2 id="deck-result-plan">{t('deck.result.plan')}</h2>
        <div class="plan">
          <ul class="bars">
            {#each STATS as stat (stat)}
              <li
                aria-label={t('deck.result.plan.row', {
                  stat: statName(stat),
                  turns: deck.plan.trainings[stat],
                  rainbow: deck.plan.rainbow_turns[stat],
                })}
              >
                <span class="pbar" aria-hidden="true">
                  <i style:height="{(deck.plan.trainings[stat] / mostTurns) * 100}%"></i>
                  <i class="rb" style:height="{(deck.plan.rainbow_turns[stat] / mostTurns) * 100}%"
                  ></i>
                </span>
                <b aria-hidden="true">{deck.plan.trainings[stat]}</b>
                {#if pool.icons.cardType[stat]}
                  <img
                    src={pool.icons.cardType[stat]}
                    alt=""
                    width="20"
                    height="20"
                    title={statName(stat)}
                  />
                {:else}
                  <span class="muted small" aria-hidden="true">{statName(stat)}</span>
                {/if}
              </li>
            {/each}
          </ul>
          <dl class="facts">
            <div>
              <dt>{t('deck.result.plan.rests')}</dt>
              <dd>{deck.plan.rests.toFixed(1)}</dd>
            </div>
            <div>
              <dt>{t('deck.result.plan.skillPoints')}</dt>
              <dd>{deck.plan.skill_points}</dd>
            </div>
            <div>
              <dt>{t('deck.result.plan.friendship')}</dt>
              <dd>{friendshipTurns}</dd>
            </div>
          </dl>
        </div>
        <p class="legend">
          <span><i class="lg typ"></i>{t('deck.result.plan.turns')}</span>
          <span><i class="lg rb"></i>{t('deck.result.plan.rainbow')}</span>
        </p>
      </section>
    </div>

    <section class="panel glass" aria-labelledby="deck-result-why">
      <h2 id="deck-result-why">{t('deck.result.why')}</h2>
      <ol class="why">
        {#each deck.deck as pick (pick.id)}
          {@const card = cardOf(pick.id)}
          <li>
            <span class="mini" aria-hidden="true">
              {#if card?.art.tile}
                <img src={card.art.tile} alt="" width="48" height="48" />
              {/if}
            </span>
            <div>
              <b>{card?.character ?? nameOf(pick.id)}</b>
              <span class="muted">
                {card?.title ?? ''} · {lbLabel(pick.limit_break)}{pick.borrowed
                  ? ` · ${t('deck.result.borrowed')}`
                  : ''}
              </span>
              <p>{reasonsLine(pick)}</p>
            </div>
          </li>
        {/each}
      </ol>
    </section>
  </div>

  <section class="panel glass" aria-labelledby="deck-result-skills">
    {#if deck.cm}
      <h2 id="deck-result-skills">{t('deck.result.skills.cm')}</h2>
      <p class="muted">
        {t('deck.result.skills.cmAbout', {
          builds: deck.cm.uma_builds + deck.cm.style_builds,
          course: deck.cm.course,
          covered,
          total: cmSkills.length,
        })}
      </p>
      <ul class="cmskills">
        {#each shownSkills as skill (skill.id)}
          <li class:none={skill.chance === 0}>
            <span class="nm">{skillName(skill.id)}</span>
            <span
              class="w"
              title={t('deck.result.skills.weight', { share: formatPercent(skill.weight) })}
            >
              <i style:width={formatPercent(skill.weight)}></i>
            </span>
            <span class="wn">{formatPercent(skill.weight)}</span>
            <span
              class="ch"
              class:hi={skill.chance >= 0.6}
              class:mid={skill.chance > 0 && skill.chance < 0.6}
            >
              {skill.chance === 0
                ? t('deck.result.skills.noHint')
                : t('deck.result.skills.chance', { share: formatPercent(skill.chance) })}
            </span>
          </li>
        {/each}
      </ul>
      {#if cmSkills.length > TOP_SKILLS}
        <button type="button" class="more" onclick={() => (allSkills = !allSkills)}>
          {allSkills
            ? t('deck.result.skills.top', { n: TOP_SKILLS })
            : t('deck.result.skills.all', { n: cmSkills.length })}
        </button>
      {/if}
    {:else}
      <h2 id="deck-result-skills">{t('deck.result.skills.hints')}</h2>
      {#if hints.length === 0}
        <p class="muted">{t('deck.result.skills.none')}</p>
      {:else}
        <ul class="chips">
          {#each hints as id (id)}
            <li>{skillName(id)}</li>
          {/each}
        </ul>
      {/if}
    {/if}
  </section>
</div>

<style>
  .result {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .panel {
    padding: 18px;
    border-radius: 20px;
  }

  h2 {
    margin: 0 0 12px;
    font-size: 1.1rem;
  }

  p {
    margin: 0;
  }

  .muted {
    color: var(--text-2);
  }

  .small {
    font-size: 0.75rem;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 12px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .cards li {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: center;
  }

  .cards .blank {
    width: 100%;
    aspect-ratio: 3 / 4;
    background: var(--surface);
    border-radius: 10% / 7.5%;
  }

  .cards .empty .blank {
    opacity: 0.6;
    border: 2px dashed var(--border);
  }

  .lb {
    font-size: 0.8rem;
    font-weight: 700;
  }

  .borrowed {
    position: absolute;
    top: 38%;
    padding: 2px 8px;
    color: var(--on-accent);
    font-size: 0.7rem;
    font-weight: 700;
    background: var(--accent);
    border-radius: 999px;
  }

  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 18px;
    align-items: start;
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .svt {
    display: grid;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .svt li {
    display: grid;
    grid-template-columns: 96px minmax(0, 1fr) 92px;
    gap: 10px;
    align-items: center;
  }

  .h {
    display: flex;
    gap: 6px;
    align-items: center;
    font-weight: 600;
  }

  .track {
    position: relative;
    height: 14px;
    background: var(--surface);
    border-radius: 999px;
  }

  .track i {
    position: absolute;
    top: 0;
    height: 100%;
    border-radius: 999px;
  }

  .range,
  .lg.range {
    background: rgb(212 175 55 / 25%);
  }

  .track .typ {
    left: 0;
    height: 6px;
    margin-top: 4px;
  }

  .typ,
  .lg.typ {
    background: var(--accent);
  }

  .track .aim {
    width: 3px;
    margin-left: -1px;
    border-radius: 0;
  }

  .aim,
  .lg.aim {
    background: var(--text);
  }

  .nums {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .short {
    color: var(--down);
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    margin-top: 12px;
    color: var(--text-2);
    font-size: 0.75rem;
  }

  .legend span {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }

  .lg {
    display: inline-block;
    width: 14px;
    height: 8px;
    border-radius: 999px;
  }

  .lg.aim {
    width: 3px;
    height: 12px;
    border-radius: 0;
  }

  .plan {
    display: flex;
    gap: 24px;
    align-items: end;
  }

  .bars {
    display: flex;
    flex: 1;
    gap: 14px;
    justify-content: space-around;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .bars li {
    display: flex;
    flex-direction: column;
    gap: 4px;
    align-items: center;
  }

  .pbar {
    position: relative;
    width: 22px;
    height: 110px;
    background: var(--surface);
    border-radius: 6px;
  }

  .pbar i {
    position: absolute;
    bottom: 0;
    left: 0;
    width: 100%;
    background: var(--accent);
    border-radius: 6px;
  }

  .pbar i.rb,
  .lg.rb {
    background: linear-gradient(180deg, #ff7eb3, #7ab8ff);
  }

  .facts {
    display: grid;
    gap: 8px;
    margin: 0;
  }

  .facts dt {
    color: var(--text-2);
    font-size: 0.75rem;
  }

  .facts dd {
    margin: 0;
    font-size: 1.1rem;
    font-weight: 700;
  }

  .why {
    display: grid;
    gap: 14px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .why li {
    display: grid;
    grid-template-columns: 48px minmax(0, 1fr);
    gap: 12px;
    align-items: start;
  }

  .mini {
    width: 48px;
    height: 48px;
    overflow: hidden;
    background: var(--surface);
    border-radius: 10px;
  }

  .mini img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .why p {
    margin-top: 2px;
  }

  .cmskills {
    display: grid;
    gap: 6px;
    margin: 12px 0 0;
    padding: 0;
    list-style: none;
  }

  .cmskills li {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(60px, 1fr) 44px minmax(0, 1.2fr);
    gap: 10px;
    align-items: center;
  }

  .cmskills li.none .nm {
    color: var(--text-2);
  }

  .w {
    height: 8px;
    overflow: hidden;
    background: var(--surface);
    border-radius: 999px;
  }

  .w i {
    display: block;
    height: 100%;
    background: var(--accent);
  }

  .wn {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .ch {
    color: var(--text-2);
    font-size: 0.85rem;
  }

  .ch.mid {
    color: var(--text);
  }

  .ch.hi {
    color: var(--accent);
    font-weight: 700;
  }

  .more {
    margin-top: 10px;
    padding: 0;
    color: var(--accent);
    background: none;
    border: 0;
    text-decoration: underline;
    cursor: pointer;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .chips li {
    padding: 3px 10px;
    font-size: 0.85rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 999px;
  }

  @media (max-width: 1100px) {
    .grid {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 640px) {
    .cards {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }

    .cmskills li {
      grid-template-columns: minmax(0, 1fr) 44px;
    }

    .cmskills .w {
      display: none;
    }

    .cmskills .ch {
      grid-column: 1 / -1;
      margin-top: -4px;
    }
  }
</style>
