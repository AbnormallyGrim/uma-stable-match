<!--
  @component
  The Deck Planner's "My Collection" page: support cards, trainees and veterans, each tab loading
  its own UmaDump file (cards and trainees can also be entered by hand). Signed in, cards and
  trainees are saved to the account a moment after each change; signed out, they're kept for this
  browser session only. Veterans are always kept for this browser session only. Shown only while
  the server offers the Deck Planner.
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
  import {
    freeParentSlot,
    lineageOf,
    loadSetup,
    pickProblems,
    saveSetup,
    withParent,
  } from './deck-setup';
  import { blockText } from './deck-setup-text';
  import { applyFeatures } from './features';
  import { t } from './i18n';
  import { language } from './language.svelte';
  import NavBar from './NavBar.svelte';
  import ReleaseNotes from './ReleaseNotes.svelte';
  import { hasUnseenRelease, markReleaseSeen, RELEASES } from './releases';
  import { DECK_COLLECTION_PATH, DECK_SETUP_PATH, LOGIN_PATH, WISHLIST_PATH } from './route';
  import {
    deleteFromAccount,
    fetchSavedCollection,
    SAVED_COLLECTION_PATH,
    saveToAccount,
  } from './saved-collection';
  import SiteFooter from './SiteFooter.svelte';
  import {
    chooseFile,
    readCards,
    readOutfits,
    readVeterans,
    TAB_FILES,
    UMADUMP_URL,
    UmaDumpError,
    type CollectionTab,
  } from './umadump';
  import UmaDumpFilesDialog from './UmaDumpFilesDialog.svelte';
  import VeteranFilters from './VeteranFilters.svelte';
  import VeteranGrid from './VeteranGrid.svelte';
  import {
    careerRank,
    clearVeterans,
    emptyVeteranView,
    loadVeterans,
    OLD_TRAINED_KEY,
    ownSpark,
    saveVeterans,
    showVeterans,
    type Veteran,
  } from './veterans';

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
  let tab = $state<CollectionTab>('cards');
  /** The veterans this browser session keeps. */
  let veteranList = $state<Veteran[]>(loadVeterans(session));
  /** This browser session didn't keep the veterans just read. */
  let veteransNotKept = $state(false);
  let veteranView = $state(emptyVeteranView());
  /** Her career rank number at its best, and how many have a 3★ blue spark of their own. */
  const veteranStats = $derived.by(() => {
    if (pool.phase !== 'ready' || veteranList.length === 0) return null;
    const sparks = pool.pool.sparks;
    return {
      best: Math.max(...veteranList.map((v) => v.rank)),
      blue3: veteranList.filter((v) => {
        const id = ownSpark(v.sparks, sparks, 'blue');
        return id !== undefined && sparks[id]?.stars === 3;
      }).length,
    };
  });
  /** Whether the "Which file?" dialog is open. */
  let whichOpen = $state(false);
  /**
   * What the last import on a tab did, as lines to show, whether it failed, and a button to offer:
   * the tab the file belongs on, or "Which file?".
   */
  let report = $state<{
    tab: CollectionTab;
    failed: boolean;
    lines: string[];
    offer?: CollectionTab | 'which';
  } | null>(null);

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

  /** Puts `veteran` in the deck plan's first free parent slot (or the second) and opens it. */
  function useAsParent(veteran: Veteran) {
    const setup = loadSetup(session);
    saveSetup(session, withParent(setup, freeParentSlot(setup), lineageOf(veteran)));
    window.location.assign(DECK_SETUP_PATH);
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

  function clearVeteranList() {
    if (!window.confirm(t('deck.veterans.clearConfirm'))) return;
    clearVeterans(session);
    veteranList = [];
    veteransNotKept = false;
    veteranView = emptyVeteranView();
    report = null;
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

  /** Reads the file this tab takes among `files`, or says why there's none. */
  async function importFiles(on: CollectionTab, files: File[]) {
    if (pool.phase !== 'ready' || files.length === 0) return;
    const found = pool.pool;
    const choice = chooseFile(
      on,
      files.map((f) => f.name),
    );
    const wanted = TAB_FILES[on];
    if (choice.kind === 'elsewhere') {
      const lines = [
        t('deck.import.elsewhere', {
          file: choice.name,
          holds: t(`deck.import.noun.${choice.tab}`),
          tab: t(`deck.tab.${choice.tab}`),
        }),
      ];
      report = { tab: on, failed: true, lines, offer: choice.tab };
      return;
    }
    if (choice.kind !== 'read') {
      const line =
        choice.kind === 'unused'
          ? t('deck.import.unused', { file: choice.name, wanted })
          : t('deck.import.noneHere', { wanted });
      report = { tab: on, failed: true, lines: [line], offer: 'which' };
      return;
    }
    const text = await files[choice.index]!.text();
    const lines: string[] = [];
    try {
      if (on === 'veterans') {
        const read = readVeterans(text);
        veteransNotKept = !saveVeterans(session, read);
        veteranList = read;
        veteranView = emptyVeteranView();
        lines.push(t('deck.import.trained', { n: read.length }));
      } else {
        const checked = checkCollection(
          on === 'cards'
            ? { cards: readCards(text), outfits: collection.outfits }
            : { cards: collection.cards, outfits: readOutfits(text) },
          found,
        );
        update(checked.collection);
        lines.push(
          on === 'cards'
            ? t('deck.import.cards', { n: checked.collection.cards.length })
            : t('deck.import.outfits', { n: checked.collection.outfits.length }),
        );
        if (checked.problems.length > 0) {
          lines.push(t('deck.import.skipped', { n: checked.problems.length }));
        }
      }
    } catch (error) {
      if (!(error instanceof UmaDumpError)) throw error;
      report = {
        tab: on,
        failed: true,
        lines: [t(`deck.import.${error.reason}`, { file: error.file })],
      };
      return;
    }
    if (choice.skipped.length > 0) {
      lines.push(t('deck.import.skippedFiles', { files: choice.skipped.join(', ') }));
    }
    report = { tab: on, failed: false, lines };
  }

  /** Switches tab, from a report's button or the "Which file?" dialog. */
  function goTo(next: CollectionTab) {
    tab = next;
    whichOpen = false;
    report = null;
  }

  $effect(() => {
    document.documentElement.lang = language.current;
    document.title = t('deck.collection.title');
  });

  onMount(() => {
    // A collection an older version kept in this browser for good: now only sessions keep one.
    clearCollection(storage);
    // Trained umas an older version kept in another shape: they're read again from the file.
    try {
      session?.removeItem(OLD_TRAINED_KEY);
    } catch {
      // Blocked storage holds nothing to forget.
    }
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
      <CollectionEditor
        pool={pool.pool}
        {collection}
        onchange={update}
        heading={t('deck.collection.heading')}
        bind:tab
        veteranCount={veteranList.length}
      >
        {#snippet top()}
          {#if tab === 'veterans'}
            <dl class="counts">
              <div>
                <dd>{veteranList.length}</dd>
                <dt>{t('deck.count.veterans')}</dt>
              </div>
              <div>
                <dd>{veteranStats ? careerRank(veteranStats.best) : '–'}</dd>
                <dt>{t('deck.count.bestRank')}</dt>
              </div>
              <div>
                <dd>{veteranStats?.blue3 ?? 0}</dd>
                <dt>{t('deck.count.blue3')}</dt>
              </div>
            </dl>
          {:else}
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
          {/if}
          {#key tab}
            <FileDrop
              id="import-heading"
              heading={t('deck.import.heading')}
              accept=".json,application/json"
              compact
              file={TAB_FILES[tab]}
              link={{ href: UMADUMP_URL, label: t('deck.import.get') }}
              onfiles={(files) => void importFiles(tab, files)}
            >
              {#snippet actions()}
                <button type="button" class="linkish" onclick={() => (whichOpen = true)}>
                  {t('deck.import.which')}
                </button>
              {/snippet}
              {#if report && report.tab === tab}
                <div
                  class="report"
                  class:failed={report.failed}
                  role={report.failed ? 'alert' : 'status'}
                >
                  {#each report.lines as line, i (i)}
                    <p>{line}</p>
                  {/each}
                  {#if report.offer === 'which'}
                    <button type="button" class="linkish" onclick={() => (whichOpen = true)}>
                      {t('deck.import.which')}
                    </button>
                  {:else if report.offer}
                    {@const to = report.offer}
                    <button type="button" class="linkish" onclick={() => goTo(to)}>
                      {t('deck.import.goto', { tab: t(`deck.tab.${to}`) })}
                    </button>
                  {/if}
                </div>
              {/if}
            </FileDrop>
          {/key}
          {#if tab === 'veterans'}
            <p class="note">
              {t('deck.veterans.session')}
              <a href={WISHLIST_PATH}>{t('deck.veterans.poll')}</a>
            </p>
            {#if veteransNotKept}
              <p class="report failed" role="alert">{t('deck.veterans.notKept')}</p>
            {/if}
            {#if veteranList.length > 0 && pool.phase === 'ready'}
              <VeteranFilters pool={pool.pool} veterans={veteranList} bind:view={veteranView} />
            {/if}
          {:else if sync.place === 'account'}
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
        {#snippet veterans()}
          {#if veteranList.length === 0}
            <div class="empty glass">
              <h2>{t('deck.veterans.empty')}</h2>
              <p>{t('deck.veterans.emptyHint', { file: TAB_FILES.veterans })}</p>
              <p class="mobile">{t('deck.veterans.mobile')}</p>
            </div>
          {:else if pool.phase === 'ready'}
            {@const found = pool.pool}
            <VeteranGrid
              pool={found}
              veterans={showVeterans(veteranList, found, veteranView)}
              onparent={useAsParent}
              parentBlocked={(v) => {
                const setup = loadSetup(session);
                return blockText(
                  pickProblems(setup, freeParentSlot(setup), lineageOf(v), found),
                  found,
                );
              }}
            />
          {/if}
        {/snippet}
        {#snippet bottom()}
          {#if tab === 'veterans'}
            {#if veteranList.length > 0}
              <button type="button" class="clear glass" onclick={clearVeteranList}>
                {t('deck.veterans.clear')}
              </button>
            {/if}
          {:else if collection.cards.length > 0 || collection.outfits.length > 0}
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

{#if whichOpen}
  <UmaDumpFilesDialog {tab} ongoto={goTo} onclose={() => (whichOpen = false)} />
{/if}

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

  /* Veterans aren't stored: said in blue, apart from the gold of saving. */
  .note {
    margin: 0;
    padding: 10px 12px;
    color: var(--text-2);
    font-size: 0.85rem;
    line-height: 1.45;
    background: color-mix(in srgb, #4752c4 10%, var(--glass));
    border: 1px solid color-mix(in srgb, #4752c4 35%, transparent);
    border-radius: 14px;
  }

  .note a {
    display: block;
    margin-top: 4px;
    font-weight: 600;
  }

  .empty {
    max-width: 560px;
    margin: 40px auto;
    padding: 28px;
    text-align: center;
    border-radius: 24px;
  }

  .empty h2 {
    margin: 0 0 6px;
  }

  .empty p {
    margin: 0;
    color: var(--text-2);
  }

  .empty .mobile {
    margin-top: 10px;
    font-size: 0.85rem;
  }

  .linkish {
    padding: 0;
    color: var(--accent);
    font-weight: 600;
    background: none;
    border: 0;
  }

  .linkish:hover {
    text-decoration: underline;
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
