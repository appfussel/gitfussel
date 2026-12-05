<script lang="ts">
  import { iconSvg } from "./FileIcon.svelte";

  let { open = false }: { open?: boolean } = $props();

  const svg = $derived(iconSvg(open ? "_folder_open" : "_folder"));
</script>

<span class="file-icon folder-icon" aria-hidden="true">{@html svg}</span>
