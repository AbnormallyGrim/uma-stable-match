<!--
  @component
  "Which file?": how to find the UmaDump file a collection tab takes, and a table of UmaDump's
  files with what each holds and the tab it goes on, so a player can jump to the right tab.
-->

<script lang="ts">
  import { t } from './i18n';
  import Modal from './Modal.svelte';
  import { TAB_FILES, type CollectionTab } from './umadump';

  interface Props {
    /** The tab the dialog was opened from. */
    tab: CollectionTab;
    /** Called to switch to another tab; the dialog closes. */
    ongoto: (tab: CollectionTab) => void;
    onclose: () => void;
  }

  let { tab, ongoto, onclose }: Props = $props();

  const TABS = Object.keys(TAB_FILES) as CollectionTab[];
  /** Files UmaDump saves that no tab takes. */
  const UNUSED = [
    { name: 'event_data.json', holds: 'deck.which.holds.events' },
    { name: '…', holds: 'deck.which.holds.other' },
  ] as const;

  /** The last step around the file's name, so the name can be drawn as code. */
  const step3 = $derived(t('deck.which.step3', { file: '\u0000' }).split('\u0000'));
</script>

<Modal id="which-file" title={t('deck.which.title')} wide {onclose}>
  <p class="intro">{t('deck.which.intro')}</p>
  <ol class="steps">
    <li>{t('deck.which.step1')}</li>
    <li>{t('deck.which.step2')}</li>
    <li>
      {step3[0]}<code>{TAB_FILES[tab]}</code>{step3[1]}
    </li>
  </ol>
  <div class="scroll">
    <table>
      <thead>
        <tr>
          <th scope="col">{t('deck.which.file')}</th>
          <th scope="col">{t('deck.which.holds')}</th>
          <th scope="col">{t('deck.which.goesOn')}</th>
        </tr>
      </thead>
      <tbody>
        {#each TABS as each (each)}
          <tr class:here={each === tab}>
            <td><code>{TAB_FILES[each]}</code></td>
            <td>{t(`deck.which.holds.${each}`)}</td>
            <td>
              {#if each === tab}
                <span class="here-pill">{t('deck.which.here')}</span>
              {:else}
                <button type="button" class="linkish" onclick={() => ongoto(each)}>
                  {t('deck.import.goto', { tab: t(`deck.tab.${each}`) })}
                </button>
              {/if}
            </td>
          </tr>
        {/each}
        {#each UNUSED as file (file.name)}
          <tr class="unused">
            <td><code>{file.name}</code></td>
            <td>{t(file.holds)}</td>
            <td>{t('deck.which.unused')}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  <p class="local">
    {t(tab === 'veterans' ? 'deck.which.local.veterans' : 'deck.which.local.collection')}
  </p>
</Modal>

<style>
  .intro {
    margin: 0 0 12px;
    color: var(--text-2);
  }

  .steps {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0 0 16px;
    padding-left: 1.4em;
  }

  code {
    padding: 1px 6px;
    font-size: 0.85em;
    overflow-wrap: anywhere;
    background: var(--glass-strong);
    border: 1px solid var(--glass-edge);
    border-radius: 6px;
  }

  .scroll {
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
  }

  th {
    padding: 6px 10px;
    color: var(--muted);
    font-size: 0.7rem;
    letter-spacing: 0.08em;
    text-align: left;
    text-transform: uppercase;
  }

  td {
    padding: 8px 10px;
    border-top: 1px solid var(--glass-edge);
  }

  tr.here td {
    background: rgb(212 175 55 / 10%);
  }

  tr.unused td {
    color: var(--muted);
  }

  .here-pill {
    padding: 2px 10px;
    color: var(--on-accent);
    font-size: 0.8rem;
    font-weight: 700;
    white-space: nowrap;
    background: var(--accent);
    border-radius: 999px;
  }

  .linkish {
    padding: 0;
    color: var(--accent);
    font-weight: 600;
    white-space: nowrap;
    background: none;
    border: 0;
  }

  .linkish:hover {
    text-decoration: underline;
  }

  .local {
    margin: 14px 0 0;
    color: var(--text-2);
    font-size: 0.85rem;
  }
</style>
