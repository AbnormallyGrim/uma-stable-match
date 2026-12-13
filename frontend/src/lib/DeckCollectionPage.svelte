<!--
  @component
  The Deck Planner's collection page: load UmaDump's files or enter cards by hand. The collection is
  kept in this browser only, and trained umas for this browser session only. Shown only while the
  server offers the Deck Planner.
-->

<script lang="ts">
  import { onMount } from 'svelte';

  import { fetchCardPool, type CardPool } from './card-pool';
  import CollectionEditor from './CollectionEditor.svelte';
  import {
    checkCollection,
    clearCollection,
    emptyCollection,
    loadCollection,
    saveCollection,
    type Collection,
  } from './collection';
  import { deckPlanner } from './deck-planner.svelte';
  import { applyFeatures } from './features';
  import { t } from './i18n';
  import { language } from './language.svelte';
  import NavBar from './NavBar.svelte';
  import ReleaseNotes from './ReleaseNotes.svelte';
  import { hasUnseenRelease, markReleaseSeen, RELEASES } from './releases';
  import SiteFooter from './SiteFooter.svelte';
  import { readUmaDump, saveTrained, UMADUMP_URL, UmaDumpError } from './umadump';

  const storage = typeof localStorage === 'undefined' ? undefined : localStorage;
  const session = typeof sessionStorage === 'undefined' ? undefined : sessionStorage;

  let readingReleases = $state(false);
  let unseenRelease = $state(hasUnseenRelease(storage));

  function openReleases() {
    readingReleases = true;
    unseenRelease = false;
    markReleaseSeen(storage);
  }

  /** Whether the server has said if the Deck Planner is offered. */
  let featuresKnown = $state(false);
  let pool = $state<
    | { phase: 'loading' }
    | { phase: 'missing' }
    | { phase: 'error' }
    | { phase: 'ready'; pool: CardPool }
  >({ phase: 'loading' });
  let collection = $state<Collection>(emptyCollection());
  let saveFailed = $state(false);
  /** What the last import did, as lines to show, and whether it failed. */
  let report = $state<{ failed: boolean; lines: string[] } | null>(null);
  let dragging = $state(false);

  let loads: AbortController | null = null;

  function loadPool() {
    loads?.abort();
    loads = new AbortController();
    pool = { phase: 'loading' };
    fetchCardPool({ signal: loads.signal }).then(
      (found) => {
        if (!found) {
          pool = { phase: 'missing' };
          return;
        }
        collection = checkCollection(loadCollection(storage), found).collection;
        pool = { phase: 'ready', pool: found };
      },
      (error: unknown) => {
        if (!(error instanceof DOMException && error.name === 'AbortError')) {
          pool = { phase: 'error' };
        }
      },
    );
  }

  function update(next: Collection) {
    collection = next;
    saveFailed = !saveCollection(storage, next);
  }

  function clear() {
    if (!window.confirm(t('deck.clear.confirm'))) return;
    collection = emptyCollection();
    clearCollection(storage);
    saveFailed = false;
    report = null;
  }

  async function importFiles(files: FileList | File[] | null) {
    if (pool.phase !== 'ready' || !files || files.length === 0) return;
    const read = await Promise.all(
      [...files].map(async (file) => ({ name: file.name, text: await file.text() })),
    );
    let dump;
    try {
      dump = readUmaDump(read);
    } catch (error) {
      if (!(error instanceof UmaDumpError)) throw error;
      report = { failed: true, lines: [t(`deck.import.${error.reason}`, { file: error.file })] };
      return;
    }
    if (!dump.cards && !dump.outfits && !dump.trained) {
      report = { failed: true, lines: [t('deck.import.noFiles')] };
      return;
    }
    const checked = checkCollection(
      { cards: dump.cards ?? collection.cards, outfits: dump.outfits ?? collection.outfits },
      pool.pool,
    );
    update(checked.collection);
    const lines: string[] = [];
    if (dump.cards) lines.push(t('deck.import.cards', { n: checked.collection.cards.length }));
    if (dump.outfits)
      lines.push(t('deck.import.outfits', { n: checked.collection.outfits.length }));
    if (dump.trained) {
      saveTrained(session, dump.trained);
      lines.push(t('deck.import.trained', { n: dump.trained.length }));
    }
    if (checked.problems.length > 0) {
      lines.push(t('deck.import.skipped', { n: checked.problems.length }));
    }
    report = { failed: false, lines };
  }

  function ondrop(event: DragEvent) {
    event.preventDefault();
    dragging = false;
    void importFiles(event.dataTransfer?.files ?? null);
  }

  $effect(() => {
    document.documentElement.lang = language.current;
    document.title = t('deck.collection.title');
  });

  onMount(() => {
    const features = new AbortController();
    void applyFeatures({ signal: features.signal }).then(() => {
      featuresKnown = true;
      if (deckPlanner.enabled) loadPool();
    });
    return () => {
      features.abort();
      loads?.abort();
    };
  });
</script>

<NavBar onreleases={openReleases} unseen={unseenRelease} />

<main>
  {#if !featuresKnown}
    <p class="status" role="status">{t('deck.loading')}</p>
  {:else if !deckPlanner.enabled}
    <p class="status">{t('deck.unavailable')}</p>
  {:else}
    <header class="intro">
      <h1>{t('deck.collection.heading')}</h1>
      <p>{t('deck.collection.intro')}</p>
    </header>

    {#if pool.phase === 'loading'}
      <p class="status" role="status">{t('deck.pool.loading')}</p>
    {:else if pool.phase === 'missing'}
      <p class="status">{t('deck.pool.missing')}</p>
    {:else if pool.phase === 'error'}
      <div class="status" role="alert">
        <p>{t('deck.pool.error')}</p>
        <button type="button" onclick={loadPool}>{t('deck.pool.retry')}</button>
      </div>
    {:else}
      <section
        class="import"
        class:dragging
        aria-labelledby="import-heading"
        ondragover={(event) => {
          event.preventDefault();
          dragging = true;
        }}
        ondragleave={() => (dragging = false)}
        {ondrop}
      >
        <h2 id="import-heading">{t('deck.import.heading')}</h2>
        <p>
          {t('deck.import.about')}
          <a href={UMADUMP_URL} target="_blank" rel="noopener noreferrer">{t('deck.import.get')}</a>
        </p>
        <p class="files">{t('deck.import.files')}</p>
        <label class="choose">
          <span>{t('deck.import.choose')}</span>
          <input
            class="visually-hidden"
            type="file"
            accept=".json,application/json"
            multiple
            onchange={(event) => {
              void importFiles(event.currentTarget.files);
              event.currentTarget.value = '';
            }}
          />
        </label>
        {#if report}
          <div
            class="report"
            class:failed={report.failed}
            role={report.failed ? 'alert' : 'status'}
          >
            {#each report.lines as line, i (i)}
              <p>{line}</p>
            {/each}
          </div>
        {/if}
      </section>

      <div class="summary">
        <p>
          {t('deck.summary', {
            cards: collection.cards.length,
            outfits: collection.outfits.length,
          })}
          <span class="kept">{t('deck.kept')}</span>
        </p>
        {#if collection.cards.length > 0 || collection.outfits.length > 0}
          <button type="button" onclick={clear}>{t('deck.clear')}</button>
        {/if}
      </div>
      {#if saveFailed}
        <p class="report failed" role="alert">{t('deck.saveFailed')}</p>
      {/if}

      <CollectionEditor pool={pool.pool} {collection} onchange={update} />
    {/if}
  {/if}
</main>

<SiteFooter />

{#if readingReleases}
  <ReleaseNotes releases={RELEASES} onclose={() => (readingReleases = false)} />
{/if}

<style>
  main {
    max-width: 1100px;
    padding-top: 40px;
  }

  .intro {
    text-align: center;
  }

  h1 {
    margin: 0 0 8px;
    font-size: clamp(1.75rem, 4vw, 2.5rem);
    letter-spacing: -0.02em;
    line-height: 1.15;
  }

  .intro p {
    max-width: 56ch;
    margin: 0 auto;
    color: var(--text-2);
    font-size: 1.05rem;
  }

  .status {
    text-align: center;
    color: var(--text-2);
  }

  .import {
    margin-top: 32px;
    padding: 20px;
    background: var(--card);
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius);
  }

  .import.dragging {
    border-color: var(--accent);
  }

  h2 {
    margin: 0 0 8px;
    font-size: 1.25rem;
  }

  .files {
    color: var(--text-2);
    font-size: 0.9rem;
  }

  .choose {
    display: inline-block;
    padding: 7px 14px;
    color: var(--on-accent);
    font-weight: 600;
    background: var(--accent);
    border-radius: var(--radius-sm);
    cursor: pointer;
  }

  .choose:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .report p {
    margin: 4px 0;
  }

  .report.failed {
    color: var(--down);
  }

  .summary {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    margin-top: 24px;
  }

  .summary p {
    margin: 0;
    font-weight: 600;
  }

  .kept {
    margin-left: 8px;
    color: var(--text-2);
    font-weight: 400;
  }
</style>
