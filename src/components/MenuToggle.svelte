<script lang="ts">
  import type { Snippet } from "svelte";
  import { CheckIcon } from "../lib/icons";
  import Icon from "uifussel/components/Icon.svelte";

  let { checked, onClick, shortcut, children }: { checked: boolean; onClick: () => void; shortcut?: string; children: Snippet } = $props();
</script>

<li>
  <button onclick={onClick}>
    <span class="menu-check">{#if checked}<Icon of={CheckIcon} />{/if}</span>
    {@render children()}
    {#if shortcut}<span class="menu-shortcut">{shortcut}</span>{/if}
  </button>
</li>
