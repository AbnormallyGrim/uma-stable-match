<!--
  @component
  A rating from 1 to 5 as five drawn faces, from a frown to a wide smile: a radio group where the
  picked face fills with its colour and its label shows underneath. Arrow keys, Home and End move
  and pick; clicking the picked face again clears it. A Svelte port of reactframe's
  emoji-rating-scale, with CSS in place of its motion library.
-->

<script lang="ts" module>
  /** One face: its label and the colour it takes when picked. */
  export interface EmojiRatingOption {
    label: string;
    color: string;
  }

  /** The library's default colours, worst first. */
  export const RATING_COLORS = ['#FF5A4E', '#FF8A3D', '#F5C443', '#8BD450', '#3FBF7F'];
</script>

<script lang="ts">
  interface Props {
    /** 1 to 5, or `null` when nothing is picked. */
    value?: number | null;
    /** Five labels and colours, worst first. */
    options: EmojiRatingOption[];
    /** Names the group for screen readers. Ignored with `labelledby`. */
    label?: string;
    /** The ID of a visible element that names the group. */
    labelledby?: string;
    /** Shown under the faces before one is picked or hovered. */
    placeholder?: string;
    size?: 'sm' | 'md' | 'lg';
    /** Show the picked or hovered label under the faces. */
    showLabel?: boolean;
    /** Clicking the picked face again clears the rating. */
    allowClear?: boolean;
    disabled?: boolean;
    onchange?: (value: number | null) => void;
  }

  let {
    value = $bindable(null),
    options,
    label,
    labelledby,
    placeholder = '',
    size = 'md',
    showLabel = true,
    allowClear = true,
    disabled = false,
    onchange,
  }: Props = $props();

  const SIZES = { sm: 30, md: 40, lg: 52 };
  // Mouths from a frown to a wide smile; the last two faces get happy arcs for eyes.
  const MOUTHS = [
    'M8 17c1.2-1.7 2.5-2.3 4-2.3s2.8.6 4 2.3',
    'M8.5 16.4c1-.9 2.2-1.3 3.5-1.3s2.5.4 3.5 1.3',
    'M8.5 15.6h7',
    'M8.5 14.8c1 .9 2.2 1.4 3.5 1.4s2.5-.5 3.5-1.4',
    'M8 14.2c1.2 1.9 2.5 2.7 4 2.7s2.8-.8 4-2.7',
  ];
  const BROWS = ['M7.5 8.2 9.8 9.2M16.5 8.2 14.2 9.2', '', '', '', ''];

  const id = $props.id();
  const px = $derived(SIZES[size]);

  let hovered = $state<number | null>(null);
  let buttons: (HTMLButtonElement | null)[] = $state([]);

  // The hovered face's index, else the picked one's.
  const shown = $derived(hovered ?? (value ? value - 1 : null));

  function pick(next: number | null) {
    if (disabled) return;
    value = next;
    onchange?.(next);
  }

  function onkeydown(event: KeyboardEvent, i: number) {
    const last = options.length - 1;
    const moves: Record<string, number> = {
      ArrowRight: Math.min(last, i + 1),
      ArrowDown: Math.min(last, i + 1),
      ArrowLeft: Math.max(0, i - 1),
      ArrowUp: Math.max(0, i - 1),
      Home: 0,
      End: last,
    };
    const to = moves[event.key];
    if (to === undefined) return;
    event.preventDefault();
    buttons[to]?.focus();
    pick(to + 1);
  }
</script>

<div class="scale" class:disabled style:--size="{px}px">
  {#if !labelledby}
    <span id="{id}-label" class="visually-hidden">{label}</span>
  {/if}
  <!-- Focus goes to the faces, one tab stop that moves between them, not to the group. -->
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div
    role="radiogroup"
    aria-labelledby={labelledby ?? `${id}-label`}
    class="faces"
    onpointerleave={() => (hovered = null)}
  >
    {#each options as option, i (option.label)}
      {@const active = value === i + 1}
      <!-- Roving tabindex: the picked face, or the first, is the one tab stop. -->
      <button
        bind:this={buttons[i]}
        type="button"
        role="radio"
        class="face"
        class:active
        class:hovered={hovered === i}
        aria-checked={active}
        aria-label={option.label}
        tabindex={(value ? active : i === 0) ? 0 : -1}
        {disabled}
        style:--color={option.color}
        onclick={() => pick(active && allowClear ? null : i + 1)}
        onkeydown={(event) => onkeydown(event, i)}
        onpointerenter={() => (hovered = i)}
      >
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <circle class="head" cx="12" cy="12" r="9.5" />
          <g class="features">
            {#if i >= 3}
              <path d="M8.3 10.4c.4-.8 1.6-.8 2 0M13.7 10.4c.4-.8 1.6-.8 2 0" />
            {:else}
              <path d="M9.3 10.6h.01M14.7 10.6h.01" stroke-width="2.4" />
            {/if}
            {#if BROWS[i]}
              <path d={BROWS[i]} />
            {/if}
            <path d={MOUTHS[i]} />
          </g>
        </svg>
      </button>
    {/each}
  </div>
  {#if showLabel}
    <div class="caption" aria-live="polite">
      {#key shown}
        <span
          class:muted={shown === null}
          style:color={shown !== null && value === shown + 1 ? options[shown]?.color : null}
        >
          {shown !== null ? options[shown]?.label : placeholder}
        </span>
      {/key}
    </div>
  {/if}
</div>

<style>
  .scale {
    display: inline-flex;
    flex-direction: column;
    gap: 10px;
    align-items: center;
  }

  .scale.disabled {
    opacity: 0.5;
  }

  .faces {
    display: flex;
    gap: calc(var(--size) * 0.3);
    align-items: center;
  }

  .face {
    width: var(--size);
    height: var(--size);
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    color: color-mix(in srgb, var(--text) 55%, transparent);
    cursor: pointer;
    transition:
      color 0.15s ease,
      transform 0.15s ease;
  }

  .face:hover:not(:disabled),
  .face:focus-visible {
    color: color-mix(in srgb, var(--text) 90%, transparent);
    background: none;
  }

  .face:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .face:disabled {
    cursor: not-allowed;
  }

  .face svg {
    display: block;
    width: 100%;
    height: 100%;
  }

  .head,
  .features {
    transition:
      fill 0.2s ease,
      stroke 0.2s ease;
  }

  .face.active .head {
    fill: var(--color);
    stroke: var(--color);
  }

  .face.active .features {
    stroke: #0a0a0a;
  }

  .face.hovered:not(.active) {
    transform: scale(1.12);
    animation: wobble 0.42s ease-out;
  }

  .face.active {
    transform: scale(1.08);
    animation: pop 0.42s ease-out;
  }

  .face:active:not(:disabled) {
    transform: scale(0.9);
  }

  .caption {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 120px;
    height: 20px;
    overflow: hidden;
  }

  .caption span {
    color: var(--text);
    font-size: 13px;
    font-weight: 500;
    animation: rise 0.18s ease-out;
  }

  .caption span.muted {
    color: var(--muted);
  }

  @keyframes pop {
    0% {
      transform: scale(1);
    }

    50% {
      transform: scale(1.28);
    }

    100% {
      transform: scale(1.08);
    }
  }

  @keyframes wobble {
    0% {
      transform: scale(1.12) rotate(0);
    }

    33% {
      transform: scale(1.12) rotate(-8deg);
    }

    66% {
      transform: scale(1.12) rotate(6deg);
    }

    100% {
      transform: scale(1.12) rotate(0);
    }
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(8px);
    }

    to {
      opacity: 1;
      transform: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .face,
    .head,
    .features {
      transition: none;
    }

    .face.active,
    .face.hovered:not(.active),
    .face:active:not(:disabled) {
      transform: none;
      animation: none;
    }

    .caption span {
      animation: none;
    }
  }
</style>
