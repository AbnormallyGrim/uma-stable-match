<!--
  @component
  The Deck Planner's setup and deck page: the trainee (and, later, her parents) as a family tree in
  a sticky sidebar, and what she's training for and the scenario in a bar over the results. The
  setup is kept for this browser session only. Shown only while the server offers the Deck Planner.
-->

<script lang="ts">
  import { onMount } from 'svelte';

  import { fetchCardPool, MAX_STARS, type CardPool, type PoolOutfit } from './card-pool';
  import { emptyCollection, sessionStorageOrNone, type Collection } from './collection';
  import DeckGoal from './DeckGoal.svelte';
  import { deckPlanner } from './deck-planner.svelte';
  import DeckResult from './DeckResult.svelte';
  import {
    buildDeck,
    deckProblems,
    deckRequest,
    describeDeckError,
    fetchCms,
    fitGoal,
    loadSetup,
    newGoal,
    saveSetup,
    withoutParent,
    withParent,
    type CmChoice,
    type Deck,
    type Goal,
    type Lineage,
  } from './deck-setup';
  import { gapText, problemText } from './deck-setup-text';
  import Dropdown from './Dropdown.svelte';
  import { toHandLineage } from './hand-parent';
  import ParentPicker from './ParentPicker.svelte';
  import RankBadge from './RankBadge.svelte';
  import { applyFeatures } from './features';
  import { HumanCheck } from './human';
  import type { ErrorMessage } from './states';
  import { t } from './i18n';
  import { language } from './language.svelte';
  import NavBar from './NavBar.svelte';
  import ReleaseNotes from './ReleaseNotes.svelte';
  import { hasUnseenRelease, markReleaseSeen, RELEASES } from './releases';
  import { readPlayerCollection } from './saved-collection';
  import SiteFooter from './SiteFooter.svelte';
  import Stepper from './Stepper.svelte';
  import TraineePicker from './TraineePicker.svelte';
  import { loadVeterans } from './veterans';

  const storage = typeof localStorage === 'undefined' ? undefined : localStorage;
  const session = sessionStorageOrNone();

  let readingReleases = $state(false);
  let unseenRelease = $state(hasUnseenRelease(storage));

  function openReleases() {
    readingReleases = true;
    unseenRelease = false;
    markReleaseSeen(storage);
  }

  /** Whether the server has said if the Deck Planner is offered. */
  let featuresKnown = $state(false);
  let data = $state<
    | { phase: 'loading' }
    | { phase: 'missing' }
    | { phase: 'error' }
    | { phase: 'ready'; pool: CardPool }
  >({ phase: 'loading' });
  let cms = $state<{ phase: 'loading' } | { phase: 'error' } | { phase: 'ready'; cms: CmChoice[] }>(
    { phase: 'loading' },
  );
  let collection = $state<Collection>(emptyCollection());
  let setup = $state(loadSetup(session));
  let picking = $state(false);
  /** The parent slot being picked, if any. */
  let pickingParent = $state<number | null>(null);
  const veterans = loadVeterans(session);
  let goalOpen = $state(false);
  let goalBox: HTMLElement | undefined = $state();

  /** Each goal kind's last inputs, so switching back restores them. */
  const remembered: Partial<Record<Goal['kind'], Goal>> = {};

  const owned = $derived(new Map(collection.outfits.map((o) => [o.id, o.stars])));
  const trainee = $derived(
    data.phase === 'ready' && setup.outfitId !== null
      ? data.pool.outfits.find((o) => o.id === setup.outfitId)
      : undefined,
  );
  const check = $derived(data.phase === 'ready' ? deckRequest(setup, collection, data.pool) : null);
  /** The request as sent, to tell whether the setup changed since the deck was built. */
  const requestKey = $derived(check && 'request' in check ? JSON.stringify(check.request) : null);

  /** The last deck built, with the request and goal it was built for. */
  let result = $state<{ deck: Deck; key: string; goal: Goal['kind'] } | null>(null);
  let building = $state(false);
  let buildError = $state<{ message: ErrorMessage; problems: string[] } | null>(null);
  const stale = $derived(result !== null && result.key !== requestKey);

  const scenarioOptions = $derived(
    data.phase === 'ready'
      ? [
          { value: null as number | null, label: t('deck.setup.scenario.pick') },
          ...Object.entries(data.pool.scenarios)
            .map(([id, name]) => ({ value: Number(id) as number | null, label: name }))
            .sort((a, b) => (a.value ?? 0) - (b.value ?? 0)),
        ]
      : [],
  );
  const goalLabel = $derived.by(() => {
    const goal = setup.goal;
    const style = t(`deck.styleName.${goal.runningStyle}`);
    if (goal.kind === 'cm') {
      const cm = cms.phase === 'ready' ? cms.cms.find((c) => c.cmId === goal.cmId) : undefined;
      const role = goal.role ? ` · ${t(`deck.setup.role.${goal.role}`)}` : '';
      return `${cm?.course ?? t('deck.goal.cm')} · ${style}${role}`;
    }
    if (goal.kind === 'team-trials') {
      return `${t('deck.goal.team-trials')} · ${t(`deck.race.${goal.race}`)} · ${style}`;
    }
    return `${t('deck.goal.own')} · ${t(`deck.distance.${goal.distance}`)} · ${style}`;
  });

  const human = new HumanCheck();
  let loads: AbortController | null = null;
  let cmLoads: AbortController | null = null;
  let builds: AbortController | null = null;

  const aborted = (error: unknown) => error instanceof DOMException && error.name === 'AbortError';

  function load() {
    loads?.abort();
    const controller = new AbortController();
    loads = controller;
    data = { phase: 'loading' };
    fetchCardPool({ signal: controller.signal }).then(
      (pool) => {
        if (!pool) {
          data = { phase: 'missing' };
          return;
        }
        data = { phase: 'ready', pool };
        void readPlayerCollection(pool, controller.signal).then((found) => {
          collection = found;
        });
        loadCms();
      },
      (error: unknown) => {
        if (!aborted(error)) data = { phase: 'error' };
      },
    );
  }

  function loadCms() {
    cmLoads?.abort();
    const controller = new AbortController();
    cmLoads = controller;
    cms = { phase: 'loading' };
    fetchCms({ signal: controller.signal, human }).then(
      (list) => {
        cms = { phase: 'ready', cms: list };
        setup.goal = fitGoal(setup.goal, list);
      },
      (error: unknown) => {
        if (!aborted(error)) cms = { phase: 'error' };
      },
    );
  }

  function build() {
    if (!check || !('request' in check) || requestKey === null) return;
    builds?.abort();
    const controller = new AbortController();
    builds = controller;
    const key = requestKey;
    const goal = setup.goal.kind;
    building = true;
    buildError = null;
    buildDeck(check.request, { signal: controller.signal, human }).then(
      (deck) => {
        result = { deck, key, goal };
        building = false;
      },
      (error: unknown) => {
        if (aborted(error)) return;
        buildError = { message: describeDeckError(error), problems: deckProblems(error) };
        building = false;
      },
    );
  }

  const outfitOf = (id: number) =>
    data.phase === 'ready' ? data.pool.outfits.find((o) => o.id === id) : undefined;

  function nameOf(id: number): string {
    const o = outfitOf(id);
    return o ? `${o.character} [${o.title}]` : t('deck.veteran.unknown', { id: String(id) });
  }

  function pickParent(lineage: Lineage) {
    if (pickingParent === null) return;
    setup = withParent(setup, pickingParent, lineage);
    pickingParent = null;
  }

  function removeParent(slot: number) {
    setup = withoutParent(setup, slot);
  }

  function pickTrainee(outfit: PoolOutfit) {
    setup.outfitId = outfit.id;
    setup.stars = owned.get(outfit.id) ?? outfit.defaultStars;
    picking = false;
  }

  function changeGoal(goal: Goal) {
    setup.goal = cms.phase === 'ready' ? fitGoal(goal, cms.cms) : goal;
  }

  function chooseKind(kind: Goal['kind']) {
    if (kind === setup.goal.kind) return;
    remembered[setup.goal.kind] = $state.snapshot(setup.goal);
    changeGoal(remembered[kind] ?? newGoal(kind, setup.goal.runningStyle));
  }

  function onwindowclick(event: MouseEvent) {
    if (goalOpen && goalBox && !goalBox.contains(event.target as Node)) goalOpen = false;
  }

  function onwindowkeydown(event: KeyboardEvent) {
    if (
      goalOpen &&
      !picking &&
      pickingParent === null &&
      event.key === 'Escape' &&
      !event.defaultPrevented
    ) {
      goalOpen = false;
    }
  }

  $effect(() => {
    saveSetup(session, $state.snapshot(setup));
  });

  $effect(() => {
    document.documentElement.lang = language.current;
    document.title = t('deck.setup.title');
  });

  onMount(() => {
    const features = new AbortController();
    void applyFeatures({ signal: features.signal }).then(() => {
      featuresKnown = true;
      if (deckPlanner.enabled) load();
    });
    return () => {
      features.abort();
      loads?.abort();
      cmLoads?.abort();
      builds?.abort();
    };
  });
</script>

<svelte:window onclick={onwindowclick} onkeydown={onwindowkeydown} />

<NavBar onreleases={openReleases} unseen={unseenRelease} />

<main>
  {#if !featuresKnown}
    <p class="status" role="status">{t('deck.loading')}</p>
  {:else if !deckPlanner.enabled}
    <p class="status">{t('deck.unavailable')}</p>
  {:else if data.phase === 'loading'}
    <p class="status" role="status">{t('deck.pool.loading')}</p>
  {:else if data.phase === 'missing'}
    <p class="status">{t('deck.pool.missing')}</p>
  {:else if data.phase === 'error'}
    <div class="status" role="alert">
      <p>{t('deck.pool.error')}</p>
      <button type="button" onclick={load}>{t('deck.pool.retry')}</button>
    </div>
  {:else}
    <div class="layout">
      <aside class="sidebar glass" aria-label={t('deck.setup.lineage')}>
        <h1>{t('deck.setup.heading')}</h1>
        <div class="tree">
          <div class="gen four">
            {#each [0, 1, 2, 3] as i (i)}
              {@const g = setup.parents[Math.floor(i / 2)]?.grandparents[i % 2]}
              {@const o = g ? outfitOf(g.outfitId) : undefined}
              {#if g}
                <span class="ft gp" title={nameOf(g.outfitId)}>
                  {#if o?.portrait}
                    <img src={o.portrait} alt={nameOf(g.outfitId)} width="70" height="70" />
                  {:else}
                    <span class="initial small" role="img" aria-label={nameOf(g.outfitId)}>
                      {(o?.character ?? '?').slice(0, 1)}
                    </span>
                  {/if}
                </span>
              {:else}
                <span class="ft gp none" aria-hidden="true"></span>
              {/if}
            {/each}
          </div>
          <svg class="links" viewBox="0 0 100 20" preserveAspectRatio="none" aria-hidden="true">
            <path d="M12.5 0 V10 H37.5 M25 10 V20 M62.5 0 V10 H87.5 M75 10 V20" />
          </svg>
          <div class="gen two">
            {#each [0, 1] as slot (slot)}
              {@const lineage = setup.parents[slot]}
              {#if lineage}
                {@const o = outfitOf(lineage.parent.outfitId)}
                {@const vet = veterans.find((v) => v.id === lineage.veteranId)}
                <span class="ft par filled">
                  <button
                    type="button"
                    class="pic"
                    aria-haspopup="dialog"
                    aria-label={t('deck.setup.parent.change', {
                      n: slot + 1,
                      name: nameOf(lineage.parent.outfitId),
                    })}
                    title={nameOf(lineage.parent.outfitId)}
                    onclick={() => (pickingParent = slot)}
                  >
                    {#if o?.portrait}
                      <img src={o.portrait} alt="" width="142" height="142" />
                    {:else}
                      <span class="initial" aria-hidden="true">
                        {(o?.character ?? '?').slice(0, 1)}
                      </span>
                    {/if}
                  </button>
                  {#if vet}
                    <span class="badge"><RankBadge rank={vet.rank} /></span>
                  {:else if lineage.veteranId === null}
                    <span class="badge friend">{t('deck.hand.friend')}</span>
                  {/if}
                  <button
                    type="button"
                    class="x"
                    aria-label={t('deck.setup.parent.remove', { n: slot + 1 })}
                    title={t('deck.setup.parent.remove', { n: slot + 1 })}
                    onclick={() => removeParent(slot)}
                  >
                    ✕
                  </button>
                </span>
              {:else}
                <button
                  type="button"
                  class="ft par empty"
                  aria-haspopup="dialog"
                  aria-label={t('deck.setup.parent.add', { n: slot + 1 })}
                  title={t('deck.setup.parent.add', { n: slot + 1 })}
                  disabled={slot > setup.parents.length}
                  onclick={() => (pickingParent = slot)}
                >
                  <span class="plus" aria-hidden="true">+</span>
                </button>
              {/if}
            {/each}
          </div>
          <svg class="links" viewBox="0 0 100 20" preserveAspectRatio="none" aria-hidden="true">
            <path d="M25 0 V10 H75 M50 10 V20" />
          </svg>
          <div class="gen one">
            <button
              type="button"
              class="ft kid"
              class:empty={!trainee}
              aria-haspopup="dialog"
              aria-label={trainee
                ? t('deck.setup.trainee.change', {
                    name: `${trainee.character} [${trainee.title}]`,
                  })
                : t('deck.setup.trainee.pick')}
              title={trainee ? `${trainee.character} [${trainee.title}]` : undefined}
              onclick={() => (picking = true)}
            >
              {#if trainee?.portrait}
                <img src={trainee.portrait} alt="" width="210" height="210" />
              {:else if trainee}
                <span class="initial" aria-hidden="true">{trainee.character.slice(0, 1)}</span>
              {:else}
                <span class="plus" aria-hidden="true">+</span>
              {/if}
            </button>
            {#if trainee}
              {@const stars = setup.stars ?? trainee.defaultStars}
              <Stepper
                label={t('deck.trainee.starsLabel')}
                lessLabel={t('deck.step.less')}
                moreLabel={t('deck.step.more')}
                canLess={stars > trainee.defaultStars}
                canMore={stars < MAX_STARS}
                onless={() => (setup.stars = stars - 1)}
                onmore={() => (setup.stars = stars + 1)}
              >
                {t('deck.stars', { n: stars })}
              </Stepper>
            {/if}
          </div>
        </div>
      </aside>

      <section class="results">
        <div class="bar glass" aria-label={t('deck.setup.bar')} role="group">
          <span class="lbl">{t('deck.setup.trainingFor')}</span>
          <span class="pop" bind:this={goalBox}>
            <button
              type="button"
              class="goal-button"
              aria-expanded={goalOpen}
              aria-controls="deck-goal"
              onclick={() => (goalOpen = !goalOpen)}
            >
              {goalLabel} ▾
            </button>
            {#if goalOpen}
              <div id="deck-goal" class="popover glass">
                <DeckGoal
                  goal={setup.goal}
                  {cms}
                  onchange={changeGoal}
                  onkind={chooseKind}
                  onretry={loadCms}
                />
              </div>
            {/if}
          </span>
          <span class="lbl" id="deck-scenario">{t('deck.setup.scenario')}</span>
          <span class="scenario">
            <Dropdown
              id="deck-scenario-list"
              labelledby="deck-scenario"
              options={scenarioOptions}
              bind:value={setup.scenarioId}
            />
          </span>
        </div>

        {#if check && (!('request' in check) || result === null || stale || buildError)}
          <div class="panel glass" aria-labelledby="deck-status" aria-busy={building} role="region">
            <h2 id="deck-status">{t('deck.setup.status')}</h2>
            {#if 'request' in check}
              <div class="ready">
                <p>{stale ? t('deck.build.stale') : t('deck.setup.ready')}</p>
                <button type="button" class="build" disabled={building} onclick={build}>
                  {building
                    ? t('deck.build.building')
                    : result
                      ? t('deck.build.again')
                      : t('deck.build.button')}
                </button>
              </div>
              {#if buildError}
                <div class="error" role="alert">
                  <p><strong>{buildError.message.title}</strong></p>
                  <p class="muted">{buildError.message.detail}</p>
                  {#if buildError.problems.length > 0}
                    <ul class="needs">
                      {#each buildError.problems as problem, i (i)}
                        <li>{problem}</li>
                      {/each}
                    </ul>
                  {/if}
                </div>
              {/if}
            {:else}
              <ul class="needs">
                {#each check.missing as gap (gap)}
                  <li>{gapText(gap)}</li>
                {/each}
                {#each check.problems as problem, i (i)}
                  <li>{problemText(problem, data.pool)}</li>
                {/each}
              </ul>
            {/if}
          </div>
        {/if}

        {#if result}
          <div class="built" class:stale>
            <DeckResult deck={result.deck} pool={data.pool} goal={result.goal} />
          </div>
        {/if}
      </section>
    </div>
  {/if}
</main>

<SiteFooter />

{#if picking && data.phase === 'ready'}
  <TraineePicker
    pool={data.pool}
    {owned}
    picked={setup.outfitId}
    onpick={pickTrainee}
    onclose={() => (picking = false)}
  />
{/if}

{#if pickingParent !== null && data.phase === 'ready'}
  <ParentPicker
    pool={data.pool}
    {veterans}
    {setup}
    slot={pickingParent}
    hand={setup.parents[pickingParent]?.veteranId === null
      ? toHandLineage(setup.parents[pickingParent]!, data.pool)
      : null}
    onpick={pickParent}
    onclose={() => (pickingParent = null)}
  />
{/if}

{#if readingReleases}
  <ReleaseNotes releases={RELEASES} onclose={() => (readingReleases = false)} />
{/if}

<style>
  main {
    max-width: 1500px;
    padding-top: 24px;
  }

  .layout {
    display: grid;
    grid-template-columns: 340px minmax(0, 1fr);
    gap: 28px;
  }

  .sidebar {
    position: sticky;
    top: 76px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    align-self: start;
    height: calc(100vh - 100px);
    min-height: 520px;
    padding: 18px;
    overflow: auto;
    border-radius: 24px;
  }

  h1 {
    margin: 0;
    font-size: 1.5rem;
  }

  .tree {
    display: grid;
    flex: 1;
    align-content: center;
  }

  .gen {
    display: flex;
    justify-content: space-around;
  }

  .gen.one {
    flex-direction: column;
    gap: 10px;
    align-items: center;
  }

  .ft {
    display: grid;
    place-items: center;
    overflow: hidden;
    background: var(--surface);
    border: 2px dashed var(--border);
    border-radius: 50%;
  }

  .ft.gp {
    width: clamp(52px, 7.2vh, 70px);
    height: clamp(52px, 7.2vh, 70px);
  }

  .ft.par {
    width: clamp(104px, 15vh, 142px);
    height: clamp(104px, 15vh, 142px);
  }

  .ft.kid {
    width: clamp(130px, 22vh, 210px);
    height: clamp(130px, 22vh, 210px);
    padding: 0;
    color: var(--text-2);
    border: 3px solid var(--accent);
    cursor: pointer;
  }

  .ft.kid.empty {
    border-style: dashed;
  }

  .ft.kid:hover,
  .ft.kid:focus-visible {
    box-shadow: 0 0 0 4px rgb(212 175 55 / 30%);
  }

  .ft.gp.none {
    opacity: 0.6;
  }

  .ft.par.empty {
    padding: 0;
    color: var(--text-2);
    cursor: pointer;
  }

  .ft.par.empty:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .ft.par.filled {
    position: relative;
    overflow: visible;
    border: 2px solid var(--accent);
  }

  .ft .pic {
    width: 100%;
    height: 100%;
    padding: 0;
    overflow: hidden;
    background: none;
    border: 0;
    border-radius: 50%;
    cursor: pointer;
  }

  .ft .pic img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .badge {
    position: absolute;
    bottom: -6px;
    left: 50%;
    translate: -50% 0;
  }

  .badge.friend {
    padding: 2px 8px;
    color: var(--on-accent);
    font-size: 0.7rem;
    font-weight: 700;
    white-space: nowrap;
    background: var(--accent);
    border-radius: 999px;
  }

  .x {
    position: absolute;
    top: 0;
    right: 0;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    color: var(--text);
    font-size: 0.8rem;
    background: var(--card);
    border: 1px solid var(--control-border);
    border-radius: 50%;
  }

  .initial.small {
    font-size: 1.4rem;
  }

  .ft img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .plus,
  .initial {
    font-size: 2.5rem;
    font-weight: 700;
  }

  .links {
    width: 100%;
    height: clamp(18px, 4.5vh, 48px);
    fill: none;
    stroke: var(--border);
    stroke-width: 1.5;
    vector-effect: non-scaling-stroke;
  }

  .links path {
    vector-effect: non-scaling-stroke;
  }

  .results {
    display: flex;
    flex-direction: column;
    gap: 18px;
    min-width: 0;
  }

  /* Under the site's nav (z-index 20), so it doesn't scroll over it. */
  .bar {
    position: relative;
    z-index: 10;
    display: flex;
    flex-wrap: wrap;
    gap: 10px 14px;
    align-items: center;
    padding: 10px 14px;
    border-radius: 20px;
  }

  .lbl {
    color: var(--text-2);
    font-size: 0.7rem;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .pop {
    position: relative;
  }

  .goal-button {
    height: 38px;
    padding: 0 14px;
    color: var(--text);
    font-weight: 600;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 12px;
  }

  .goal-button[aria-expanded='true'] {
    border-color: var(--accent);
  }

  .popover {
    position: absolute;
    z-index: 30;
    top: 46px;
    left: 0;
    width: min(380px, 85vw);
    padding: 14px;
    background: var(--card);
    border-radius: 18px;
  }

  .scenario {
    min-width: 190px;
  }

  .panel {
    padding: 18px;
    border-radius: 20px;
  }

  .panel h2 {
    margin: 0 0 8px;
    font-size: 1.1rem;
  }

  .panel p {
    margin: 0;
  }

  .muted {
    color: var(--text-2);
  }

  .ready {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
  }

  .build {
    height: 40px;
    padding: 0 20px;
    color: var(--on-accent);
    font-weight: 700;
    background: var(--accent);
    border: 0;
    border-radius: 12px;
    cursor: pointer;
  }

  .build:disabled {
    opacity: 0.7;
    cursor: progress;
  }

  .error {
    margin-top: 12px;
  }

  .built.stale {
    opacity: 0.55;
  }

  .needs {
    margin: 0;
    padding-left: 20px;
  }

  .status {
    text-align: center;
    color: var(--text-2);
  }

  @media (max-width: 900px) {
    .layout {
      grid-template-columns: 1fr;
    }

    .sidebar {
      position: static;
      height: auto;
      min-height: 0;
    }
  }
</style>
