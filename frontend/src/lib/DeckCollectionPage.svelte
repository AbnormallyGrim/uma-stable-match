<!--
  @component
  The Deck Planner's collection page: load UmaDump's files or enter cards by hand. Signed in, the
  collection is saved to the account a moment after each change; signed out, it's kept for this
  browser session only, like trained umas. Shown only while the server offers the Deck Planner.
-->

<script lang="ts">
  import { onMount } from 'svelte';

  import { account, loadAccount } from './account.svelte';
  import { ApiError } from './api';
  import { fetchCardPool, MAX_LIMIT_BREAK, type CardPool } from './card-pool';
  import CollectionEditor from './CollectionEditor.svelte';
  import FileDrop from './FileDrop.svelte';
  import {
    checkCollection,
    clearCollection,
    emptyCollection,
    loadCollection,
    saveCollection,
    sessionStorageOrNone,
    type Collection,
  } from './collection';
  import { deckPlanner } from './deck-planner.svelte';
  import { applyFeatures } from './features';
  import { t } from './i18n';
  import { language } from './language.svelte';
  import NavBar from './NavBar.svelte';
  import ReleaseNotes from './ReleaseNotes.svelte';
  import { hasUnseenRelease, markReleaseSeen, RELEASES } from './releases';
  import { DECK_COLLECTION_PATH, LOGIN_PATH } from './route';
  import {
    deleteFromAccount,
    fetchSavedCollection,
    SAVED_COLLECTION_PATH,
    saveToAccount,
  } from './saved-collection';
  import SiteFooter from './SiteFooter.svelte';
  import { readUmaDump, saveTrained, UMADUMP_URL, UmaDumpError } from './umadump';

  const storage = typeof localStorage === 'undefined' ? undefined : localStorage;
  const session = sessionStorageOrNone();

  /** How long after a change the collection is saved to the account, in milliseconds. */
  const SAVE_DELAY_MS = 800;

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
  /** This browser session didn't keep the collection: storage is full or blocked. */
  let saveFailed = $state(false);
  /**
   * Where the collection lives, and how saving it to the account is going. `unreadable` means the
   * saved collection couldn't be read, so editing waits until it can.
   */
  let sync = $state<
    | { place: 'session'; signedOut: boolean }
    | { place: 'account'; phase: 'loading' | 'unreadable' | 'saving' | 'saved' | 'failed' }
  >({ place: 'session', signedOut: false });
  /** Saved entries the card list no longer accepts, dropped when the collection was read. */
  let dropped = $state(0);
  /** What the last import did, as lines to show, and whether it failed. */
  let report = $state<{ failed: boolean; lines: string[] } | null>(null);

  let loads: AbortController | null = null;

  const aborted = (error: unknown) => error instanceof DOMException && error.name === 'AbortError';
  const signedOut = (error: unknown) => error instanceof ApiError && error.status === 401;
  const isEmpty = (c: Collection) => c.cards.length === 0 && c.outfits.length === 0;

  function loadPool() {
    loads?.abort();
    const controller = new AbortController();
    loads = controller;
    pool = { phase: 'loading' };
    Promise.all([fetchCardPool({ signal: controller.signal }), loadAccount()]).then(
      async ([found, signedIn]) => {
        if (!found) {
          pool = { phase: 'missing' };
          return;
        }
        pool = { phase: 'ready', pool: found };
        if (signedIn) {
          await readAccount(found, controller.signal);
        } else {
          useSession(found, false);
        }
      },
      (error: unknown) => {
        if (!aborted(error)) pool = { phase: 'error' };
      },
    );
  }

  /** Keeps the collection for this browser session, as when signed out. */
  function useSession(found: CardPool, wasSignedOut: boolean) {
    const checked = checkCollection(loadCollection(session), found);
    collection = checked.collection;
    dropped = checked.problems.length;
    sync = { place: 'session', signedOut: wasSignedOut };
  }

  /**
   * Reads the collection saved to the account. With nothing saved yet, the one kept for this
   * browser session (built before signing in) is saved instead. Either way the session's copy goes.
   */
  async function readAccount(found: CardPool, signal: AbortSignal) {
    sync = { place: 'account', phase: 'loading' };
    try {
      const saved = await fetchSavedCollection({ signal });
      const here = checkCollection(saved?.collection ?? loadCollection(session), found);
      collection = here.collection;
      dropped = here.problems.length;
      if (!saved && !isEmpty(here.collection)) {
        await saveToAccount(here.collection, { signal });
      }
      clearCollection(session);
      sync = { place: 'account', phase: 'saved' };
    } catch (error) {
      if (aborted(error)) return;
      if (signedOut(error)) {
        endSession(found);
      } else {
        sync = { place: 'account', phase: 'unreadable' };
      }
    }
  }

  /** The session ended on the server: carry on for this browser session only. */
  function endSession(found: CardPool) {
    cancelSave();
    account.current = null;
    account.known = true;
    if (sync.place === 'account' && sync.phase !== 'loading' && sync.phase !== 'unreadable') {
      // Keep the edits made while signed in, for this browser session.
      saveFailed = !saveCollection(session, collection);
      sync = { place: 'session', signedOut: true };
    } else {
      useSession(found, true);
    }
  }

  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let saving: Promise<void> | null = null;
  /** Whether a change is waiting to be saved to the account. */
  let unsaved = false;

  function cancelSave() {
    if (saveTimer !== null) clearTimeout(saveTimer);
    saveTimer = null;
    unsaved = false;
  }

  function scheduleSave() {
    unsaved = true;
    if (saveTimer !== null) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      void saveNow();
    }, SAVE_DELAY_MS);
  }

  /** Saves the latest collection to the account, one save at a time. */
  async function saveNow() {
    if (saving) {
      await saving;
      if (!unsaved) return;
    }
    if (sync.place !== 'account' || pool.phase !== 'ready') return;
    const found = pool.pool;
    unsaved = false;
    sync = { place: 'account', phase: 'saving' };
    saving = saveToAccount($state.snapshot(collection)).then(
      () => {
        if (sync.place === 'account')
          sync = { place: 'account', phase: unsaved ? 'saving' : 'saved' };
      },
      (error: unknown) => {
        if (signedOut(error)) {
          endSession(found);
        } else if (sync.place === 'account') {
          unsaved = true;
          sync = { place: 'account', phase: 'failed' };
        }
      },
    );
    await saving;
    saving = null;
  }

  // Leaving with a change not yet saved: send it anyway. Best effort; a large one may not fit.
  function flush() {
    if (!unsaved || sync.place !== 'account') return;
    cancelSave();
    try {
      void fetch(SAVED_COLLECTION_PATH, {
        method: 'PUT',
        keepalive: true,
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify($state.snapshot(collection)),
      }).catch(() => {});
    } catch {
      // Too large to send while leaving.
    }
  }

  function update(next: Collection) {
    collection = next;
    if (sync.place === 'account') {
      sync = { place: 'account', phase: 'saving' };
      scheduleSave();
    } else {
      saveFailed = !saveCollection(session, next);
    }
  }

  async function clear() {
    const onAccount = sync.place === 'account';
    if (!window.confirm(t(onAccount ? 'deck.clear.confirmAccount' : 'deck.clear.confirm'))) return;
    report = null;
    if (!onAccount) {
      collection = emptyCollection();
      clearCollection(session);
      saveFailed = false;
      return;
    }
    cancelSave();
    const found = pool.phase === 'ready' ? pool.pool : null;
    try {
      await saving;
      await deleteFromAccount();
      collection = emptyCollection();
      sync = { place: 'account', phase: 'saved' };
    } catch (error) {
      if (signedOut(error) && found) {
        endSession(found);
      } else {
        sync = { place: 'account', phase: 'failed' };
      }
    }
  }

  function retryRead() {
    if (pool.phase !== 'ready' || !loads) return;
    void readAccount(pool.pool, loads.signal);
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

  $effect(() => {
    document.documentElement.lang = language.current;
    document.title = t('deck.collection.title');
  });

  onMount(() => {
    // A collection an older version kept in this browser for good: now only sessions keep one.
    clearCollection(storage);
    const features = new AbortController();
    void applyFeatures({ signal: features.signal }).then(() => {
      featuresKnown = true;
      if (deckPlanner.enabled) loadPool();
    });
    window.addEventListener('pagehide', flush);
    return () => {
      flush();
      window.removeEventListener('pagehide', flush);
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
    {#if pool.phase !== 'ready'}
      <header class="intro">
        <h1>{t('deck.collection.heading')}</h1>
        <p>{t('deck.collection.intro')}</p>
      </header>
    {/if}

    {#if pool.phase === 'loading'}
      <p class="status" role="status">{t('deck.pool.loading')}</p>
    {:else if pool.phase === 'missing'}
      <p class="status">{t('deck.pool.missing')}</p>
    {:else if pool.phase === 'error'}
      <div class="status" role="alert">
        <p>{t('deck.pool.error')}</p>
        <button type="button" onclick={loadPool}>{t('deck.pool.retry')}</button>
      </div>
    {:else if sync.place === 'account' && sync.phase === 'loading'}
      <p class="status" role="status">{t('deck.account.loading')}</p>
    {:else if sync.place === 'account' && sync.phase === 'unreadable'}
      <div class="status" role="alert">
        <p>{t('deck.account.unreadable')}</p>
        <button type="button" onclick={retryRead}>{t('deck.pool.retry')}</button>
      </div>
    {:else}
      <CollectionEditor pool={pool.pool} {collection} onchange={update}>
        {#snippet top()}
          <header class="side-intro">
            <h1>{t('deck.collection.heading')}</h1>
            <p>{t('deck.collection.intro')}</p>
          </header>
          <dl class="counts">
            <div>
              <dd>{collection.cards.length}</dd>
              <dt>{t('deck.count.cards')}</dt>
            </div>
            <div>
              <dd>{collection.cards.filter((c) => c.limit_break === MAX_LIMIT_BREAK).length}</dd>
              <dt>{t('deck.count.mlb')}</dt>
            </div>
            <div>
              <dd>{collection.outfits.length}</dd>
              <dt>{t('deck.count.outfits')}</dt>
            </div>
          </dl>
          <FileDrop
            id="import-heading"
            heading={t('deck.import.heading')}
            accept=".json,application/json"
            compact
            link={{ href: UMADUMP_URL, label: t('deck.import.get') }}
            onfiles={(files) => void importFiles(files)}
          >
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
          </FileDrop>
          {#if sync.place === 'account'}
            {#if sync.phase === 'failed'}
              <div class="report failed sync" role="alert">
                <p>{t('deck.account.failed')}</p>
                <button type="button" onclick={() => void saveNow()}>{t('deck.pool.retry')}</button>
              </div>
            {:else}
              <p class="report sync" role="status">
                {t(sync.phase === 'saving' ? 'deck.account.saving' : 'deck.account.saved')}
              </p>
            {/if}
          {:else}
            <p class="report sync" class:failed={sync.signedOut} role="status">
              {t(sync.signedOut ? 'deck.session.signedOut' : 'deck.session.kept')}
              <a href={`${LOGIN_PATH}?next=${encodeURIComponent(DECK_COLLECTION_PATH)}`}>
                {t('deck.session.signIn')}
              </a>
            </p>
          {/if}
          {#if dropped > 0}
            <p class="report" role="status">{t('deck.dropped', { n: dropped })}</p>
          {/if}
          {#if saveFailed}
            <p class="report failed" role="alert">{t('deck.saveFailed')}</p>
          {/if}
        {/snippet}
        {#snippet bottom()}
          {#if collection.cards.length > 0 || collection.outfits.length > 0}
            <button type="button" class="clear glass" onclick={() => void clear()}>
              {t('deck.clear')}
            </button>
          {/if}
        {/snippet}
      </CollectionEditor>
    {/if}
  {/if}
</main>

<SiteFooter />

{#if readingReleases}
  <ReleaseNotes releases={RELEASES} onclose={() => (readingReleases = false)} />
{/if}

<style>
  main {
    max-width: var(--page-max);
    padding-top: 24px;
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

  .side-intro h1 {
    margin-bottom: 4px;
    font-size: 1.5rem;
  }

  .side-intro p {
    margin: 0;
    color: var(--text-2);
    font-size: 0.9rem;
  }

  .counts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    margin: 0;
    text-align: center;
  }

  .counts div {
    display: flex;
    flex-direction: column-reverse;
    padding: 8px 4px;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 14px;
  }

  .counts dd {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 700;
  }

  .counts dt {
    color: var(--muted);
    font-size: 0.75rem;
  }

  .status {
    text-align: center;
    color: var(--text-2);
  }

  .report p {
    margin: 4px 0;
  }

  .report.failed {
    color: var(--down);
  }

  .report {
    margin: 8px 4px 0;
    font-size: 0.9rem;
  }

  .sync button {
    margin-top: 4px;
  }

  .clear {
    align-self: flex-end;
    padding: 7px 16px;
    font-weight: 600;
    border-radius: 999px;
  }

  .clear:hover {
    background: var(--glass-strong);
    border-color: var(--down);
    color: var(--down);
  }
</style>
