<script lang="ts" module>
  export type NavFile = { path: string; kind: string };
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { baseName, dirName } from "../lib/api";
  import { popupOpened } from "uifussel/lib/popup";
  import FileIcon from "./FileIcon.svelte";
  import FolderIcon from "./FolderIcon.svelte";

  /** The files of the current change set, grouped by folder. */
  let {
    label,
    files,
    index,
    onSelect,
    onClose,
  }: {
    label: string;
    files: NavFile[];
    index: number;
    onSelect: (index: number) => void;
    onClose: () => void;
  } = $props();

  let root = $state<HTMLDivElement>();

  onMount(() => popupOpened(() => onClose()));

  const folders = $derived.by(() => {
    const byDir = new Map<string, number[]>();
    files.forEach((f, i) => {
      const dir = dirName(f.path);
      byDir.set(dir, [...(byDir.get(dir) ?? []), i]);
    });
    return [...byDir].sort(([a], [b]) => a.localeCompare(b));
  });

  const count = (n: number) => `${n} file${n === 1 ? "" : "s"}`;
</script>

<svelte:window onmousedown={(e) => root?.contains(e.target as Node) || onClose()} onkeydown={(e) => e.key === "Escape" && onClose()} />

<div class="popup file-list-popup" bind:this={root}>
  <div class="file-list-title">
    {label} <span class="muted">{count(files.length)}</span>
  </div>
  <ul>
    {#each folders as [dir, items] (dir)}
      <li>
        {#if dir}
          <div class="file-list-folder">
            <FolderIcon open />
            <span>{dir}</span>
            <span class="muted">{count(items.length)}</span>
          </div>
        {/if}
        <ul class={dir ? "file-list-children" : undefined}>
          {#each items as i (files[i].path)}
            <li>
              <button
                class="file-list-file{i === index ? ' selected' : ''}"
                onclick={() => {
                  onSelect(i);
                  onClose();
                }}
              >
                <FileIcon path={files[i].path} />
                <span class="kind-{files[i].kind}">{baseName(files[i].path)}</span>
              </button>
            </li>
          {/each}
        </ul>
      </li>
    {/each}
  </ul>
</div>
