<!--
  @component
  A club's description as inline text, with its Discord invites as links that open in a new tab.
-->

<script lang="ts">
  import { discordLinks } from './links';

  interface Props {
    text: string;
  }

  let { text }: Props = $props();

  const parts = $derived(discordLinks(text));
</script>

{#each parts as part, i (i)}{#if part.href}<a
      href={part.href}
      target="_blank"
      rel="noopener noreferrer"
    >
      {part.text}
    </a>{:else}{part.text}{/if}{/each}
