<script lang="ts">
  import FileIcon from "../components/FileIcon.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import type { PatchFile } from "../lib/api";

  /** The files a patch touches, before it is applied. */
  let { file, files, close }: { file: string; files: PatchFile[]; close: (go: boolean) => void } = $props();
</script>

<Modal title={`Apply ${file}`} onClose={() => close(false)} wide>
  {#snippet footer()}
    <button onclick={() => close(false)}>Cancel</button>
    <button class="primary" onclick={() => close(true)}>Apply</button>
  {/snippet}
  <ul class="list">
    {#each files as f (f.path)}
      <li class="file-row">
        <FileIcon path={f.path} />
        <span class="file-name kind-{f.kind}">{f.path}</span>
        <span class="muted small-text">
          +{f.added} −{f.removed}{f.binary ? " binary" : ""}
        </span>
        <span class="spacer"></span>
        {#if !f.applies}<span class="tag warn">3-way merge</span>{/if}
      </li>
    {/each}
  </ul>
</Modal>
