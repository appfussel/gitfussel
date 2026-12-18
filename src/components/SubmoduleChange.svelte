<script lang="ts">
  import FileDiff, { type DiffSource, type FileNav } from "./FileDiff.svelte";
  import FileIcon from "./FileIcon.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import { api, baseName, dirName, errorMessage, formatTime, shortId, type Commit, type FileStatus, type SubmoduleChange } from "../lib/api";
  import { ArrowLeftIcon, OpenTabIcon, SubmoduleIcon } from "../lib/icons";
  import { inRepo } from "../lib/open";
  import { useRepo } from "../lib/repo.svelte";
  import { tabs } from "../lib/tabs.svelte";

  let { path }: { path: string } = $props();

  const repo = useRepo();
  let change = $state.raw<SubmoduleChange | null>(null);
  let error = $state<string | null>(null);
  /** The file inside the submodule whose diff is shown, by its path in the submodule. */
  let file = $state<string | null>(null);

  $effect(() => {
    repo.version;
    const at = path;
    let alive = true;
    api.submoduleChange(repo.id, at).then(
      (c) => {
        if (!alive) return;
        change = c;
        error = null;
        if (file && !c.files.some((f) => f.relPath === file)) file = null;
      },
      (e) => alive && (error = errorMessage(e)),
    );
    return () => {
      alive = false;
    };
  });

  $effect(() => {
    path;
    file = null;
  });

  const kindOf = (f: FileStatus) => f.unstaged ?? f.staged ?? "modified";
  const files = $derived(change?.files ?? []);

  const source = $derived.by((): DiffSource | null => {
    const f = files.find((x) => x.relPath === file);
    if (!f) return null;
    return { kind: "submodule", submodule: path, path: f.relPath, oldPath: f.renamedFrom ?? f.relPath, untracked: f.unstaged === "untracked" };
  });

  const nav = $derived.by((): FileNav | undefined => {
    if (!file) return undefined;
    return {
      label: `Changed in ${path}`,
      files: files.map((f) => ({ path: f.relPath, kind: kindOf(f) })),
      index: files.findIndex((f) => f.relPath === file),
      onSelect: (i) => files[i] && (file = files[i].relPath),
    };
  });

  /** One line on how the checkout relates to what HEAD records. */
  const moved = $derived.by(() => {
    if (!change) return "";
    const { head, current, added, removed } = change;
    if (!current) return "Not initialized";
    if (!head) return "Added since the last commit";
    if (head === current) return "On the commit HEAD records";
    const n = (count: number) => `${count === 100 ? "100+" : count} commit${count === 1 ? "" : "s"}`;
    if (added.length && removed.length) return `On another line: ${n(added.length)} new, ${n(removed.length)} dropped`;
    if (added.length) return `${n(added.length)} ahead of HEAD`;
    if (removed.length) return `${n(removed.length)} behind HEAD`;
    return "On another commit, not in this checkout";
  });

  const open = () => tabs.open(inRepo(repo.repo.root, path), "new");
</script>

{#snippet commitRow(c: Commit)}
  <li>
    <code>{c.shortId}</code>
    <span class="ellipsis commit-preview-summary">{c.summary}</span>
    <span class="muted small-text">{c.author}, {formatTime(c.timeMs)}</span>
  </li>
{/snippet}

<div class="pane submodule-change">
  {#if source}
    <div class="submodule-crumbs">
      <button class="link with-icon" onclick={() => (file = null)}><Icon of={ArrowLeftIcon} size={14} /> {path}</button>
      <span class="muted">/</span>
      <span>{source.path}</span>
    </div>
    <FileDiff {source} {nav} />
  {:else}
    <header class="panel-header">
      <Icon of={SubmoduleIcon} />
      <span class="path">{path}</span>
      <span class="muted small-text">Submodule</span>
      <span class="spacer"></span>
      <button class="small with-icon" disabled={!change?.current} onclick={open}><Icon of={OpenTabIcon} size={14} /> Open in New Tab</button>
    </header>
    {#if error}
      <p class="error-text submodule-error">{error}</p>
    {:else if change}
      <div class="pane submodule-body">
        <section class="push-section">
          <div class="push-section-head"><h3>Pointer</h3></div>
          <div class="submodule-move">
            {#if change.head}
              <span class="submodule-commit before"><code>{shortId(change.head)}</code></span>
            {/if}
            {#if change.head && change.current && change.head !== change.current}
              <span class="muted">→</span>
              <span class="submodule-commit after"><code>{shortId(change.current)}</code></span>
            {:else if !change.head && change.current}
              <span class="submodule-commit after"><code>{shortId(change.current)}</code></span>
            {/if}
            <span class="muted">{moved}</span>
          </div>
          <p class="muted small-text">
            This repository stores only which commit {path} is on.
            {change.current && change.head !== change.current
              ? `Committing it here moves that pointer to ${shortId(change.current)}; no files of the submodule are committed.`
              : "The pointer has not moved, so there is nothing to commit here."}
          </p>
        </section>

        {#if change.added.length}
          <section class="push-section">
            <div class="push-section-head"><h3>New commits</h3><span class="push-count">{change.added.length}</span></div>
            <ul class="list commit-preview">{#each change.added as c (c.id)}{@render commitRow(c)}{/each}</ul>
          </section>
        {/if}
        {#if change.removed.length}
          <section class="push-section">
            <div class="push-section-head"><h3>Dropped commits</h3><span class="push-count">{change.removed.length}</span></div>
            <ul class="list commit-preview">{#each change.removed as c (c.id)}{@render commitRow(c)}{/each}</ul>
          </section>
        {/if}

        <section class="push-section">
          <div class="push-section-head"><h3>Changed inside</h3><span class="push-count">{files.length}</span></div>
          {#if files.length}
            <ul class="list commit-preview submodule-files">
              {#each files as f (f.relPath)}
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
                <li class="file-row" onclick={() => (file = f.relPath)}>
                  <FileIcon path={f.relPath} />
                  <span class="file-name kind-{kindOf(f)}">{baseName(f.relPath)}</span>
                  <span class="ellipsis file-dir">{dirName(f.relPath)}</span>
                </li>
              {/each}
            </ul>
            <p class="muted small-text">These belong to the submodule's own repository. Commit them there: open it in a new tab.</p>
          {:else}
            <p class="muted small-text">No files changed inside.</p>
          {/if}
        </section>
      </div>
    {/if}
  {/if}
</div>
