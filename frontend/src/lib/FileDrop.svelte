<!--
  @component
  A drop zone for files on a frosted glass panel: drop files on it, or click it (or press Enter or
  Space on its button) to pick them. Lists the files last given, by name and size. Given `file`, it
  asks for that file by name.
-->

<script lang="ts">
  import type { Snippet } from 'svelte';

  import { t } from './i18n';

  interface Props {
    /** The heading's ID, so the page can label the section with it. */
    id: string;
    heading: string;
    /** File types the picker offers, as for `<input accept>`. */
    accept?: string;
    onfiles: (files: File[]) => void;
    /** Small, without its own panel: for a sidebar that is already glass. */
    compact?: boolean;
    /** The one file it asks for, by name. */
    file?: string;
    /** A link under the drop zone, such as where to get the files; opens in a new tab. */
    link?: { href: string; label: string };
    /** More under the drop zone, before the link, such as a help button. */
    actions?: Snippet;
    /** What the page says about the last files, under the list. */
    children?: Snippet;
  }

  let {
    id,
    heading,
    accept,
    onfiles,
    compact = false,
    file,
    link,
    actions,
    children,
  }: Props = $props();

  /** The drop text around the file's name, so the name can be drawn as a file. */
  const around = $derived(file ? t('fileDrop.dropFile', { file: '\u0000' }).split('\u0000') : []);

  let dragging = $state(false);
  let files = $state<{ name: string; size: number }[]>([]);

  function take(list: FileList | null | undefined) {
    const given = [...(list ?? [])];
    if (given.length === 0) return;
    files = given.map((f) => ({ name: f.name, size: f.size }));
    onfiles(given);
  }

  const kilobytes = (size: number) =>
    t('fileDrop.size', { size: (size / 1024).toFixed(size < 10_240 ? 1 : 0) });
</script>

<section class="uploader" class:glass={!compact} class:compact aria-labelledby={id}>
  <h2 {id}>{heading}</h2>

  <label
    class="zone"
    class:dragging
    ondragenter={(event) => {
      event.preventDefault();
      dragging = true;
    }}
    ondragover={(event) => {
      event.preventDefault();
      dragging = true;
    }}
    ondragleave={(event) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) dragging = false;
    }}
    ondrop={(event) => {
      event.preventDefault();
      dragging = false;
      take(event.dataTransfer?.files);
    }}
  >
    <svg
      class="icon"
      viewBox="0 0 48 48"
      width={compact ? 36 : 48}
      height={compact ? 36 : 48}
      fill="none"
      stroke="currentColor"
      stroke-width="2.5"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M14 34h-1a9 9 0 0 1-1.5-17.9A12 12 0 0 1 35 14a8 8 0 0 1 1 16h-2" />
      <path d="M24 40V22m-7 7 7-7 7 7" />
    </svg>
    {#if file}
      <span class="drop">
        {around[0]}
        <span class="file-name">
          <svg
            viewBox="0 0 16 16"
            width="14"
            height="14"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M4 1.5h5l3.5 3.5v9.5h-8.5zM9 1.5V5h3.5" />
          </svg>{file}
        </span>{around[1]}
      </span>
    {:else}
      <span class="drop">{t('fileDrop.drop')}</span>
    {/if}
    <span class="or">{t('fileDrop.or')}</span>
    <span class="browse">{t('fileDrop.browse')}</span>
    <input
      class="visually-hidden"
      type="file"
      {accept}
      multiple
      onchange={(event) => {
        take(event.currentTarget.files);
        event.currentTarget.value = '';
      }}
    />
  </label>

  {#if link || actions}
    <div class="link-row">
      {@render actions?.()}
      {#if link}
        <a class="link" href={link.href} target="_blank" rel="noopener noreferrer">
          {link.label}
          <svg
            viewBox="0 0 16 16"
            width="14"
            height="14"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M9 2.5h4.5V7M13.5 2.5 7 9M12 10v3.5H2.5V4H6" />
          </svg>
        </a>
      {/if}
    </div>
  {/if}

  {#if files.length > 0}
    <ul class="files">
      {#each files as file, i (i)}
        <li>
          <svg
            viewBox="0 0 16 16"
            width="16"
            height="16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M4 1.5h5l3.5 3.5v9.5h-8.5zM9 1.5V5h3.5" />
          </svg>
          <span class="name">{file.name}</span>
          <span class="size">{kilobytes(file.size)}</span>
        </li>
      {/each}
    </ul>
  {/if}

  {@render children?.()}
</section>

<style>
  /* Liquid glass: a frosted, slightly see-through panel with a bright rim, over soft colour that
     the blur picks up. */
  .uploader {
    position: relative;
    isolation: isolate;
    margin-top: 32px;
    padding: 20px;
    border-radius: 28px;
  }

  .uploader::before {
    position: absolute;
    z-index: -1;
    inset: -24px 8% auto;
    height: 75%;
    background:
      radial-gradient(closest-side at 25% 50%, rgb(212 175 55 / 30%), transparent),
      radial-gradient(closest-side at 75% 60%, rgb(71 82 196 / 22%), transparent);
    filter: blur(24px);
    content: '';
    pointer-events: none;
  }

  h2 {
    margin: 0 0 14px 6px;
    font-size: 1.25rem;
  }

  /* In a sidebar: no panel of its own, a small label, a tighter zone. */
  .uploader.compact {
    margin: 0;
    padding: 0;
  }

  .uploader.compact::before {
    content: none;
  }

  .compact h2 {
    margin: 0 0 8px;
    color: var(--muted);
    font-size: 0.7rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .compact .zone {
    padding: 18px 12px;
    font-size: 0.9rem;
  }

  .zone {
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: center;
    padding: 32px 20px;
    color: var(--text-2);
    text-align: center;
    background: var(--glass);
    border: 1.5px dashed var(--border-strong);
    border-radius: 20px;
    box-shadow: inset 0 1px 0 var(--glass-shine);
    cursor: pointer;
    transition:
      background 0.2s,
      border-color 0.2s,
      transform 0.2s;
  }

  .zone:hover,
  .zone.dragging {
    background: var(--glass-strong);
    border-color: var(--accent);
  }

  .zone.dragging {
    transform: scale(1.01);
  }

  .zone:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
  }

  .icon {
    color: var(--accent);
    transition: transform 0.2s;
  }

  .zone:hover .icon,
  .zone.dragging .icon {
    transform: translateY(-3px);
  }

  .drop {
    color: var(--text);
    font-weight: 600;
  }

  .or {
    font-size: 0.75rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .browse {
    padding: 6px 16px;
    color: var(--text);
    font-weight: 600;
    background: var(--glass-strong);
    border: 1px solid var(--glass-edge);
    border-radius: 999px;
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 2px 8px var(--glass-shadow);
  }

  .link-row {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: flex-end;
    margin-top: 12px;
  }

  /* The file asked for, as UmaDump names it. */
  .file-name {
    display: inline-flex;
    gap: 4px;
    align-items: center;
    max-width: 100%;
    padding: 1px 8px;
    overflow-wrap: anywhere;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.85em;
    background: var(--glass-strong);
    border: 1px solid var(--glass-edge);
    border-radius: 8px;
  }

  .file-name svg {
    flex: none;
    color: var(--accent);
  }

  /* The same glass as the "Browse files" pill. */
  .link {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    padding: 6px 14px;
    color: var(--text);
    font-size: 0.875rem;
    font-weight: 600;
    text-decoration: none;
    background: var(--glass-strong);
    border: 1px solid var(--glass-edge);
    border-radius: 999px;
    box-shadow:
      inset 0 1px 0 var(--glass-shine),
      0 2px 8px var(--glass-shadow);
  }

  .link svg {
    color: var(--accent);
  }

  .link:hover {
    border-color: var(--accent);
  }

  .link:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .files {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 14px 0 0;
    padding: 0;
    list-style: none;
  }

  .files li {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 8px 14px;
    background: var(--glass);
    border: 1px solid var(--glass-edge);
    border-radius: 14px;
  }

  .files svg {
    flex: none;
    color: var(--accent);
  }

  .name {
    overflow: hidden;
    font-weight: 600;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .size {
    margin-left: auto;
    color: var(--text-2);
    font-size: 0.85rem;
    white-space: nowrap;
  }
</style>
