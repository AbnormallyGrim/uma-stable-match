<!--
  @component
  What she's training for: Champions Meeting, Team Trials or the player's own stats, then that
  goal's inputs. Shown in the setup bar's popover.
-->

<script lang="ts">
  import { RUNNING_STYLES, STATS, type RunningStyle, type Stat } from './card-pool';
  import {
    MAX_STAT,
    type CmChoice,
    type Distance,
    type Goal,
    type Role,
    type Surface,
    type TeamTrialsRace,
  } from './deck-setup';
  import Dropdown from './Dropdown.svelte';
  import { t } from './i18n';

  interface Props {
    goal: Goal;
    /** The CMs on offer, or how loading them is going. */
    cms: { phase: 'loading' } | { phase: 'error' } | { phase: 'ready'; cms: CmChoice[] };
    onchange: (goal: Goal) => void;
    /** Picks another goal kind. */
    onkind: (kind: Goal['kind']) => void;
    onretry: () => void;
  }

  let { goal, cms, onchange, onkind, onretry }: Props = $props();

  const KINDS: Goal['kind'][] = ['cm', 'team-trials', 'own'];
  const RACES: TeamTrialsRace[] = ['sprint', 'mile', 'medium', 'long', 'dirt'];
  const DISTANCES: Distance[] = ['short', 'mile', 'medium', 'long'];
  const SURFACES: Surface[] = ['turf', 'dirt'];
  const ROLES: (Role | null)[] = [null, 'runaway', 'debuffer'];

  const cm = $derived(
    goal.kind === 'cm' && cms.phase === 'ready'
      ? cms.cms.find((c) => c.cmId === goal.cmId)
      : undefined,
  );

  function setStyle(runningStyle: RunningStyle) {
    if (goal.kind === 'cm') {
      onchange({
        ...goal,
        runningStyle,
        role: goal.role === 'runaway' && runningStyle !== 'front' ? null : goal.role,
      });
    } else {
      onchange({ ...goal, runningStyle });
    }
  }

  function setStat(stat: Stat, value: string) {
    if (goal.kind !== 'own') return;
    onchange({ ...goal, stats: { ...goal.stats, [stat]: value === '' ? NaN : Number(value) } });
  }

  function styleBlocked(style: RunningStyle): string | null {
    return cm && !cm.styles.includes(style) ? t('deck.setup.style.noData') : null;
  }

  function roleBlocked(role: Role | null): string | null {
    if (goal.kind !== 'cm' || role === null) return null;
    if (role === 'runaway' && goal.runningStyle !== 'front') return t('deck.setup.role.frontOnly');
    return cm && !cm.styles.includes(role) ? t('deck.setup.role.noData') : null;
  }
</script>

<div class="goal">
  <div class="kinds" role="group" aria-label={t('deck.setup.goalChoice')}>
    {#each KINDS as kind (kind)}
      <button
        type="button"
        class="kind glass"
        aria-pressed={goal.kind === kind}
        onclick={() => onkind(kind)}
      >
        {t(`deck.goal.${kind}`)}
      </button>
    {/each}
  </div>

  {#if goal.kind === 'cm'}
    {#if cms.phase === 'loading'}
      <p class="note" role="status">{t('deck.setup.cm.loading')}</p>
    {:else if cms.phase === 'error'}
      <div class="note" role="alert">
        <p>{t('deck.setup.cm.error')}</p>
        <button type="button" class="chip" onclick={onretry}>{t('deck.pool.retry')}</button>
      </div>
    {:else if cms.cms.length === 0}
      <p class="note">{t('deck.setup.cm.none')}</p>
    {:else}
      <span id="deck-goal-cm" class="visually-hidden">{t('deck.setup.cm.choose')}</span>
      <Dropdown
        id="deck-goal-cm-list"
        labelledby="deck-goal-cm"
        options={cms.cms.map((c) => ({ value: c.cmId, label: c.course }))}
        bind:value={() => goal.cmId ?? '', (cmId) => onchange({ ...goal, cmId } as Goal)}
      />
      {#if cm}
        <p class="note">
          {t('deck.setup.cm.about', { conditions: cm.conditions, window: cm.window })}
        </p>
      {/if}
    {/if}
  {:else if goal.kind === 'team-trials'}
    <div class="field">
      <h2 id="deck-goal-race">{t('deck.setup.race')}</h2>
      <div class="chips five" role="group" aria-labelledby="deck-goal-race">
        {#each RACES as race (race)}
          <button
            type="button"
            class="chip"
            aria-pressed={goal.race === race}
            onclick={() => onchange({ ...goal, race } as Goal)}
          >
            {t(`deck.race.${race}`)}
          </button>
        {/each}
      </div>
    </div>
  {:else}
    <div class="stats">
      <h2>{t('deck.setup.stats')}</h2>
      {#each STATS as stat (stat)}
        <label>
          <span>{t(`deck.type.${stat}`)}</span>
          <input
            type="number"
            min="0"
            max={MAX_STAT}
            step="10"
            value={Number.isNaN(goal.stats[stat]) ? '' : goal.stats[stat]}
            oninput={(event) => setStat(stat, event.currentTarget.value)}
          />
        </label>
      {/each}
    </div>
    <div class="field">
      <h2 id="deck-goal-distance">{t('deck.setup.distance')}</h2>
      <div class="chips four" role="group" aria-labelledby="deck-goal-distance">
        {#each DISTANCES as distance (distance)}
          <button
            type="button"
            class="chip"
            aria-pressed={goal.distance === distance}
            onclick={() => onchange({ ...goal, distance } as Goal)}
          >
            {t(`deck.distance.${distance}`)}
          </button>
        {/each}
      </div>
    </div>
    <div class="field">
      <h2 id="deck-goal-surface">{t('deck.setup.surface')}</h2>
      <div class="chips two" role="group" aria-labelledby="deck-goal-surface">
        {#each SURFACES as surface (surface)}
          <button
            type="button"
            class="chip"
            aria-pressed={goal.surface === surface}
            onclick={() => onchange({ ...goal, surface } as Goal)}
          >
            {t(`deck.surface.${surface}`)}
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <div class="field">
    <h2 id="deck-goal-style">{t('deck.trainee.style')}</h2>
    <div class="chips four" role="group" aria-labelledby="deck-goal-style">
      {#each RUNNING_STYLES as style (style)}
        {@const blocked = styleBlocked(style)}
        <button
          type="button"
          class="chip"
          aria-pressed={goal.runningStyle === style}
          disabled={blocked !== null}
          title={blocked}
          onclick={() => setStyle(style)}
        >
          {t(`deck.styleName.${style}`)}
        </button>
      {/each}
    </div>
  </div>

  {#if goal.kind === 'cm'}
    <div class="field">
      <h2 id="deck-goal-role">
        {t('deck.setup.role')} <span class="optional">{t('deck.setup.optional')}</span>
      </h2>
      <div class="chips three" role="group" aria-labelledby="deck-goal-role">
        {#each ROLES as role (role ?? 'ace')}
          {@const blocked = roleBlocked(role)}
          <button
            type="button"
            class="chip"
            aria-pressed={goal.role === role}
            disabled={blocked !== null}
            title={blocked}
            onclick={() => onchange({ ...goal, role } as Goal)}
          >
            {t(`deck.setup.role.${role ?? 'ace'}`)}
          </button>
        {/each}
      </div>
    </div>
  {:else if goal.kind === 'team-trials'}
    <p class="note">{t('deck.setup.teamTrialsSoon')}</p>
  {/if}
</div>

<style>
  .goal {
    display: grid;
    gap: 12px;
  }

  .kinds {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .kind {
    min-height: 44px;
    padding: 6px 8px;
    color: var(--text);
    font-weight: 700;
    border-radius: 12px;
  }

  .kind[aria-pressed='true'],
  .chip[aria-pressed='true'] {
    color: var(--on-accent);
    background: var(--accent);
    border-color: var(--accent);
  }

  h2 {
    margin: 0 0 6px;
    color: var(--text-2);
    font-size: 0.75rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .optional {
    font-weight: 400;
    text-transform: none;
  }

  .chips {
    display: grid;
    gap: 6px;
  }

  .chips.two {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .chips.three {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .chips.four {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }

  .chips.five {
    grid-template-columns: repeat(5, minmax(0, 1fr));
  }

  .chip {
    min-height: 34px;
    padding: 4px 6px;
    color: var(--text);
    font-size: 0.8rem;
    background: var(--glass);
    border: 1px solid var(--control-border);
    border-radius: 10px;
  }

  .chip:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .note {
    margin: 0;
    color: var(--text-2);
    font-size: 0.85rem;
  }

  .note p {
    margin: 0 0 6px;
  }

  .stats {
    display: grid;
    gap: 6px;
  }

  .stats label {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
  }

  .stats input {
    width: 96px;
    height: 34px;
    padding: 0 10px;
    text-align: right;
    background: var(--glass);
    border: 1px solid var(--control-border);
    border-radius: 10px;
  }
</style>
