<!--
  @component
  One veteran in a dialog: her rank, then her facts, stats with their grades, aptitudes, skills
  learned, what she brings as a parent, her sparks with her parents' and grandparents', and the
  deck she trained with.
-->

<script lang="ts">
  import {
    APTITUDE_GROUPS,
    MAX_LIMIT_BREAK,
    MAX_STARS,
    STATS,
    type CardPool,
    type SkillKind,
  } from './card-pool';
  import CardFace from './CardFace.svelte';
  import { t } from './i18n';
  import { language } from './language.svelte';
  import Modal from './Modal.svelte';
  import RankBadge from './RankBadge.svelte';
  import SparkChip from './SparkChip.svelte';
  import { parentTotals, rankBand, statGrade, type Ancestor, type Veteran } from './veterans';

  interface Props {
    veteran: Veteran;
    pool: CardPool;
    /** Offers "Use as a parent". */
    onparent?: () => void;
    /** Why she can't be used as a parent, or `null` if she can. */
    parentBlocked?: string | null;
    onclose: () => void;
  }

  let { veteran, pool, onparent, parentBlocked = null, onclose }: Props = $props();

  /** A stat bar is full at this value; 1200 is marked on it. */
  const BAR_MAX = 1600;
  const KIND_ORDER: SkillKind[] = ['unique', 'evolved', 'gold', 'white'];
  const PIPS = Array.from({ length: MAX_LIMIT_BREAK }, (_, i) => i);

  const outfits = $derived(new Map(pool.outfits.map((o) => [o.id, o])));
  const cards = $derived(new Map(pool.cards.map((c) => [c.id, c])));
  const outfit = $derived(outfits.get(veteran.outfitId));
  const name = $derived(nameOf(veteran));
  const starting = $derived(outfit?.byStars[veteran.stars]?.aptitudes);
  const skills = $derived(
    veteran.skills
      .map((s) => ({ ...s, kind: pool.skillKinds[s.id] ?? 'white' }))
      .sort((a, b) => KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind)),
  );
  const totals = $derived(parentTotals(veteran, pool.sparks));
  const lineage = $derived([
    { label: t('deck.veteran.her'), who: veteran as Ancestor, me: true, nested: false },
    ...veteran.parents.flatMap((p, i) => [
      {
        label: t('deck.veteran.parent', { n: i + 1 }),
        who: p as Ancestor,
        me: false,
        nested: false,
      },
      ...p.grandparents.map((g, j) => ({
        label: t('deck.veteran.grandparent', { n: `${i + 1}.${j + 1}` }),
        who: g,
        me: false,
        nested: true,
      })),
    ]),
  ]);

  function nameOf(a: Ancestor): string {
    const o = outfits.get(a.outfitId);
    return o
      ? `${o.character} [${o.title}]`
      : t('deck.veteran.unknown', { id: String(a.outfitId) });
  }

  const skillName = (id: number) =>
    pool.skillNames[id] ?? t('deck.trainee.skill', { id: String(id) });
  const number = (n: number) => n.toLocaleString(language.current === 'ja' ? 'ja-JP' : 'en-US');

  /** The day she was registered, in the page's language. */
  function day(at: string): string {
    if (!at) return '–';
    const date = new Date(`${at.replace(' ', 'T')}Z`);
    return date.toLocaleDateString(language.current === 'ja' ? 'ja-JP' : 'en-GB', {
      day: 'numeric',
      month: 'short',
      year: 'numeric',
      timeZone: 'UTC',
    });
  }

  const limitBreakLabel = (lb: number) =>
    lb === MAX_LIMIT_BREAK ? t('deck.mlb') : t('deck.lb', { n: lb });
</script>

<Modal id="veteran-dialog" title={name} wide {onclose}>
  {#snippet heading()}
    <span class="head">
      <RankBadge rank={veteran.rank} big />
      <span>
        {name}
        <small>
          {t('deck.veteran.score', { score: number(veteran.rankScore) })}
          {#if veteran.locked}· {t('deck.veteran.locked')}{/if}
        </small>
      </span>
    </span>
  {/snippet}

  <div class="top">
    <div class="portrait">
      {#if outfit?.portrait}
        <img src={outfit.portrait} alt="" width="512" height="512" />
      {/if}
    </div>
    <dl class="facts">
      <div>
        <dt>{t('deck.veteran.scenario')}</dt>
        <dd>
          {pool.scenarios[veteran.scenarioId] ??
            t('deck.veteran.scenarioId', { id: String(veteran.scenarioId) })}
        </dd>
      </div>
      <div>
        <dt>{t('deck.trainee.style')}</dt>
        <dd>{veteran.runningStyle ? t(`deck.styleName.${veteran.runningStyle}`) : '–'}</dd>
      </div>
      <div>
        <dt>{t('deck.veteran.fans')}</dt>
        <dd>{number(veteran.fans)}</dd>
      </div>
      <div>
        <dt>{t('deck.veteran.wins')}</dt>
        <dd>{veteran.wins}</dd>
      </div>
      <div>
        <dt>{t('deck.veteran.trained')}</dt>
        <dd>{day(veteran.trainedAt)}</dd>
      </div>
      <div>
        <dt>{t('deck.veteran.starsAwakening')}</dt>
        <dd>
          <span class="stars" role="img" aria-label={t('deck.stars', { n: veteran.stars })}>
            <span aria-hidden="true">{'★'.repeat(veteran.stars)}</span><span
              class="off"
              aria-hidden="true"
            >
              {'★'.repeat(Math.max(0, MAX_STARS - veteran.stars))}
            </span>
          </span>
          · {t('deck.trainee.level', { n: veteran.awakening })}
        </dd>
      </div>
    </dl>
  </div>

  {#if onparent}
    <div class="use">
      <button
        type="button"
        class="use-parent"
        disabled={parentBlocked !== null}
        title={parentBlocked ?? t('deck.veteran.useAsParentAbout')}
        aria-describedby="veteran-parent-note"
        onclick={onparent}
      >
        {t('deck.veteran.useAsParent')}
      </button>
      <span id="veteran-parent-note" class="muted">
        {parentBlocked ?? t('deck.veteran.useAsParentAbout')}
      </span>
    </div>
  {/if}

  <h3>{t('deck.veteran.stats')}</h3>
  <ul class="stats">
    {#each STATS as stat (stat)}
      {@const value = veteran.stats[stat]}
      {@const grade = statGrade(value)}
      {@const icon = pool.icons.cardType[stat]}
      <li>
        <span class="label">
          {#if icon}<img src={icon} alt="" width="72" height="72" />{/if}
          {t(`deck.type.${stat}`)}
        </span>
        <span class="grade band-{rankBand(grade)}">{grade}</span>
        <b>{value}</b>
        <span class="bar" aria-hidden="true">
          <span style:width="{Math.min(100, (value / BAR_MAX) * 100)}%"></span>
          <i style:left="{(1200 / BAR_MAX) * 100}%"></i>
        </span>
      </li>
    {/each}
  </ul>

  <h3>{t('deck.trainee.aptitudes')}</h3>
  <div class="aptitude-block">
    {#each Object.entries(APTITUDE_GROUPS) as [group, keys] (group)}
      <div class="aptitudes">
        <span class="muted">{t(`deck.aptitude.${group as keyof typeof APTITUDE_GROUPS}`)}</span>
        {#each keys as key (key)}
          {@const grade = veteran.aptitudes[key]}
          {@const raised = starting !== undefined && starting[key] !== grade}
          <span class="aptitude" class:raised>
            <small>{t(`deck.aptitude.${key}`)}</small>
            <b class="grade-{grade}">{grade}</b>
          </span>
        {/each}
      </div>
    {/each}
    {#if starting}<p class="muted note">{t('deck.veteran.raised')}</p>{/if}
  </div>

  <h3>{t('deck.veteran.skills')} <span class="count">{skills.length}</span></h3>
  {#if skills.length === 0}
    <p class="muted">{t('deck.veteran.noSkills')}</p>
  {:else}
    <ul class="skills">
      {#each skills as skill (skill.id)}
        <li class="kind-{skill.kind}">
          {#if skill.kind === 'unique'}
            <span class="level">{t('deck.trainee.level', { n: skill.level })}</span>
          {/if}
          {skillName(skill.id)}
        </li>
      {/each}
    </ul>
  {/if}

  <h3>
    {t('deck.veteran.asParent')} <span class="count">{t('deck.veteran.asParentNote')}</span>
  </h3>
  {#if totals.length === 0}
    <p class="muted">{t('deck.veteran.noTotals')}</p>
  {:else}
    <ul class="chips">
      {#each totals as total (`${total.spark.type}:${total.spark.key ?? total.spark.name}`)}
        <li class="total {total.colour}">
          {total.spark.name} <b>{total.stars}★</b>
        </li>
      {/each}
    </ul>
  {/if}

  <h3>{t('deck.veteran.sparks')}</h3>
  <ul class="lineage">
    {#each lineage as row, i (i)}
      {@const o = outfits.get(row.who.outfitId)}
      <li class:me={row.me} class:nested={row.nested}>
        <span class="who">
          {#if o?.portrait}
            <img src={o.portrait} alt="" width="512" height="512" loading="lazy" />
          {:else}
            <span class="blank" aria-hidden="true"></span>
          {/if}
          <span>
            <b>{row.label}</b>
            <small>{o?.character ?? nameOf(row.who)}</small>
          </span>
        </span>
        {#if row.who.sparks.length === 0}
          <span class="muted">{t('deck.veteran.noSparks')}</span>
        {:else}
          <ul class="chips">
            {#each row.who.sparks as id, j (j)}
              <li><SparkChip {id} spark={pool.sparks[id]} /></li>
            {/each}
          </ul>
        {/if}
      </li>
    {/each}
  </ul>

  <h3>{t('deck.veteran.deck')}</h3>
  {#if veteran.deck.length === 0}
    <p class="muted">{t('deck.veteran.noDeck')}</p>
  {:else}
    <ul class="deck">
      {#each veteran.deck as entry, i (i)}
        {@const card = cards.get(entry.id)}
        <li title={card ? `${card.character} [${card.title}]` : undefined}>
          {#if card}
            <CardFace {card} icons={pool.icons} lazy />
          {:else}
            <span class="blank card" aria-hidden="true"></span>
          {/if}
          <span class="state">
            <span class="pips" aria-hidden="true">
              {#each PIPS as p (p)}<span class="pip" class:on={p < entry.limitBreak}></span>{/each}
            </span>
            <span class="sr">
              {card
                ? `${card.character} [${card.title}]`
                : t('deck.veteran.card', { id: String(entry.id) })}:
            </span>
            {limitBreakLabel(entry.limitBreak)}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</Modal>

<style>
  .use {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 12px;
    align-items: center;
    margin-top: 14px;
  }

  .use-parent {
    height: 38px;
    padding: 0 18px;
    color: var(--on-accent);
    font-weight: 700;
    background: var(--accent);
    border: 0;
    border-radius: 999px;
  }

  .use-parent:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .head {
    display: flex;
    gap: 12px;
    align-items: center;
  }

  .head > span {
    display: flex;
    flex-direction: column;
  }

  .head small {
    color: var(--text-2);
    font-size: 0.8rem;
    font-weight: 500;
  }

  .top {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    gap: 20px;
    align-items: center;
  }

  .portrait {
    aspect-ratio: 1;
    overflow: hidden;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 16px;
  }

  .portrait img {
    display: block;
    width: 100%;
    height: 100%;
  }

  .facts {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin: 0;
  }

  .facts div {
    display: flex;
    gap: 12px;
    justify-content: space-between;
    padding: 9px 14px;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 12px;
  }

  .facts dt {
    color: var(--text-2);
  }

  .facts dd {
    margin: 0;
    font-weight: 700;
    text-align: right;
  }

  .stars {
    color: var(--accent);
    letter-spacing: -1px;
  }

  .stars .off {
    color: var(--border-strong);
  }

  h3 {
    margin: 20px 0 8px;
    color: var(--muted);
    font-size: 0.7rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .count {
    color: var(--text-2);
    letter-spacing: 0;
    text-transform: none;
  }

  .muted {
    margin: 0;
    color: var(--text-2);
  }

  .note {
    margin-top: 4px;
    font-size: 0.8rem;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .stats {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
  }

  .stats li {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 8px;
    align-items: baseline;
    padding: 10px 12px;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 14px;
  }

  .stats .label {
    display: flex;
    grid-column: 1 / -1;
    gap: 5px;
    align-items: center;
    color: var(--text-2);
    font-size: 0.8rem;
  }

  .stats img {
    width: 18px;
    height: 18px;
  }

  .stats .grade {
    font-size: 0.95rem;
    font-weight: 900;
  }

  .stats b {
    font-size: 1.35rem;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .bar {
    position: relative;
    display: block;
    grid-column: 1 / -1;
    height: 5px;
    overflow: hidden;
    background: var(--surface);
    border-radius: 3px;
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }

  .bar i {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--text);
    opacity: 0.5;
  }

  .band-u {
    color: light-dark(#a21caf, #e879f9);
  }

  .band-ss,
  .band-s {
    color: light-dark(#b45309, #fbbf24);
  }

  .band-a {
    color: light-dark(#be123c, #fb7185);
  }

  .band-b,
  .band-c {
    color: light-dark(#1d4ed8, #93c5fd);
  }

  .band-low {
    color: var(--text-2);
  }

  .aptitude-block {
    max-width: 560px;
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

  .aptitude.raised b {
    text-decoration: underline 2px;
    text-underline-offset: 3px;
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
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 6px;
  }

  .skills li {
    display: flex;
    gap: 8px;
    align-items: center;
    min-height: 38px;
    padding: 7px 12px;
    font-size: 0.8rem;
    font-weight: 600;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 12px;
  }

  .skills .kind-gold,
  .skills .kind-evolved {
    background: linear-gradient(135deg, rgb(212 175 55 / 22%), transparent 70%), var(--glass);
    border-color: color-mix(in srgb, var(--accent) 60%, transparent);
  }

  .skills .kind-unique {
    grid-column: span 2;
    background:
      linear-gradient(135deg, rgb(212 175 55 / 30%), transparent 70%), var(--glass-strong);
    border-color: var(--accent);
  }

  .level {
    flex: none;
    padding: 1px 7px;
    color: var(--on-accent);
    font-size: 0.7rem;
    background: var(--accent);
    border-radius: 999px;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .total {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    padding: 3px 10px;
    font-size: 0.85rem;
    font-weight: 600;
    border: 1px solid;
    border-radius: 999px;
  }

  .total.blue {
    color: var(--spark-blue);
    background: color-mix(in srgb, var(--spark-blue) 10%, transparent);
    border-color: color-mix(in srgb, var(--spark-blue) 45%, transparent);
  }

  .total.pink {
    color: var(--spark-pink);
    background: color-mix(in srgb, var(--spark-pink) 10%, transparent);
    border-color: color-mix(in srgb, var(--spark-pink) 45%, transparent);
  }

  .lineage > li {
    display: grid;
    grid-template-columns: 170px 1fr;
    gap: 12px;
    align-items: center;
    padding: 8px 0;
    border-top: 1px solid var(--border);
  }

  .lineage > li:first-child {
    border-top: 0;
  }

  .lineage > li.nested {
    padding-left: 28px;
    border-top-style: dashed;
  }

  .who {
    display: flex;
    gap: 8px;
    align-items: center;
    min-width: 0;
  }

  .who img,
  .who .blank {
    flex: none;
    width: 38px;
    height: 38px;
    background: var(--surface);
    border-radius: 10px;
  }

  .nested .who img,
  .nested .who .blank {
    width: 30px;
    height: 30px;
  }

  .who > span {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: 0.8rem;
  }

  .who small {
    overflow: hidden;
    color: var(--muted);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .me .who b {
    color: var(--accent);
  }

  .deck {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 10px;
  }

  .deck li {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .blank.card {
    display: block;
    aspect-ratio: 3 / 4;
    background: var(--surface);
    border-radius: 10px;
  }

  .state {
    display: flex;
    gap: 6px;
    align-items: center;
    justify-content: center;
    font-size: 0.8rem;
    font-weight: 600;
  }

  .pips {
    display: inline-flex;
    gap: 2px;
  }

  .pip {
    width: 6px;
    height: 6px;
    border: 1px solid var(--accent);
    border-radius: 50%;
  }

  .pip.on {
    background: var(--accent);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  @media (max-width: 720px) {
    .stats {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }

    .deck {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }

    .lineage > li {
      grid-template-columns: 1fr;
    }

    .facts {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 560px) {
    .top {
      grid-template-columns: 120px minmax(0, 1fr);
      gap: 12px;
    }

    .stats {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .skills .kind-unique {
      grid-column: auto;
    }
  }
</style>
