<script lang="ts">
  import FileDiff, { changedFilesNav } from "../components/FileDiff.svelte";
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import FileIcon from "../components/FileIcon.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { CheckIcon } from "../lib/icons";
  import { baseName, dirName, type ChangedFile } from "../lib/api";

  let { files, from, to }: { files: ChangedFile[] | null; from: string; to: string } = $props();

  let file = $state.raw<ChangedFile | null>(null);
  $effect(() => {
    if (files?.length) file = files[0];
  });
</script>

{#if !files}
  <EmptyState title="Loading…" />
{:else if files.length === 0}
  <EmptyState icon={CheckIcon} title="No differences" />
{:else}
  <Split id="compare.files" dir="row" initial={320} min={200}>
    {#snippet first()}
      <ul class="list files compare-files">
        {#each files as f (f.path)}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <li class="file-row{file?.path === f.path ? ' selected' : ''}" onclick={() => (file = f)} title={f.oldPath ? `${f.oldPath} → ${f.path}` : f.path}>
            <FileIcon path={f.path} />
            <span class="file-name kind-{f.kind}">{baseName(f.path)}</span>
            <span class="ellipsis file-dir">{dirName(f.path)}</span>
          </li>
        {/each}
      </ul>
    {/snippet}
    {#snippet second()}
      {#if file}
        <FileDiff
          source={{
            kind: "revision",
            path: file.path,
            oldPath: file.oldPath ?? file.path,
            before: file.kind === "added" ? null : from,
            after: file.kind === "deleted" ? null : to,
          }}
          nav={changedFilesNav("Files", files, file, (f) => (file = f))}
        />
      {:else}
        <EmptyState title="Select a file" />
      {/if}
    {/snippet}
  </Split>
{/if}
