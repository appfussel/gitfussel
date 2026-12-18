<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { onMount, untrack } from "svelte";
  import { api, baseName, type RepoHead } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { BranchIcon, CloseIcon, FolderIcon, PlusIcon } from "../lib/icons";
  import { popupOpened } from "uifussel/lib/popup";
  import { tabs, type RepoTab } from "../lib/tabs.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RepoAvatar from "./RepoAvatar.svelte";

  /** The project menu of a window tab: create, open, clone, or switch the tab to a recent repository. */
  let { tab: forTab, x, y, onClose }: { tab: RepoTab; x: number; y: number; onClose: () => void } = $props();

  // The menu outlives its prop: picking an entry closes it before a dialog or the opening finishes.
  const tab = untrack(() => forTab);

  const { run } = app;
  const { form } = dialogs;
  let heads = $state<Record<string, RepoHead>>({});
  let root = $state<HTMLDivElement>();

  const recent = $derived((app.settings.recentRepos ?? []).filter((p) => p !== tab.repo?.root).slice(0, 15));

  onMount(() => popupOpened(() => onClose()));

  onMount(() => {
    untrack(() => api.repoHeads(recent)).then((list) => (heads = Object.fromEntries(list.map((h) => [h.path, h]))), () => {});
  });

  const pick = (f: () => void) => () => {
    onClose();
    f();
  };

  const openRepo = async () => {
    const dir = await open({ directory: true, title: "Open Git repository" });
    if (typeof dir === "string") tabs.open(dir, tab);
  };

  const cloneRepo = async () => {
    const values = await form({
      title: "Clone repository",
      fields: [
        { name: "url", label: "URL", placeholder: "https://github.com/user/repo.git" },
        { name: "dest", label: "Directory", placeholder: "/home/user/projects/repo" },
      ],
      confirm: "Clone",
    });
    if (!values || !values.url || !values.dest) return;
    tabs.opened(await run(`Clone ${values.url}`, () => api.cloneRepo(String(values.url), String(values.dest))), tab);
  };

  const initRepo = async () => {
    const dir = await open({ directory: true, title: "Create Git repository in" });
    if (typeof dir !== "string") return;
    tabs.opened(await run("Create repository", () => api.initRepo(dir)), tab);
  };
</script>

<svelte:window
  onmousedown={(e) => root?.contains(e.target as Node) || (e.target as Element).closest(".window-tab-icon") || onClose()}
  onkeydown={(e) => e.key === "Escape" && onClose()}
  onblur={onClose}
  onresize={onClose}
/>

{#snippet repoEntry(name: string, path: string, branch: string | null, current: boolean, missing: boolean, onClick: () => void)}
  {@const color = app.styleOf(path)?.color}
  <button
    class="repo-entry{current ? ' current' : ''}{missing ? ' missing' : ''}"
    class:tinted={!!color}
    style:--project-color={color || null}
    onclick={onClick}
    disabled={missing}
  >
    <RepoAvatar {name} {path} />
    <span class="repo-entry-text">
      <span class="repo-entry-name">{name}</span>
      <span class="repo-entry-path ellipsis-start" title={path}><bdi>{missing ? `${path} (not found)` : path}</bdi></span>
      {#if branch}
        <span class="repo-entry-branch">
          <Icon of={BranchIcon} size={14} />
          <span class="ellipsis-start" title={branch}><bdi>{branch}</bdi></span>
        </span>
      {/if}
    </span>
  </button>
{/snippet}

<div class="popup repo-popover" bind:this={root} style:left="{x}px" style:top="{y}px">
  <button class="menu-action" onclick={pick(initRepo)}>
    <Icon of={PlusIcon} /> New Repository…
  </button>
  <button class="menu-action" onclick={pick(openRepo)}>
    <Icon of={FolderIcon} /> Open…
  </button>
  <button class="menu-action" onclick={pick(cloneRepo)}>
    <Icon of={BranchIcon} /> Clone Repository…
  </button>
  <div class="menu-separator"></div>
  <button class="menu-action" onclick={pick(() => tabs.close(tab))}>
    <Icon of={CloseIcon} /> Close Tab
  </button>
  {#if tab.repo}
    <div class="menu-separator"></div>
    <div class="menu-section">Open in this tab</div>
    {@render repoEntry(tab.repo.name, tab.repo.root, tab.state?.info?.head ?? null, true, false, onClose)}
  {/if}
  {#if recent.length > 0}
    <div class="menu-separator"></div>
    <div class="menu-section">Recent Repositories</div>
    <div class="recent-entries">
      {#each recent as path (path)}
        {@render repoEntry(baseName(path), path, heads[path]?.branch ?? null, false, heads[path] ? !heads[path].exists : false, pick(() => tabs.open(path, tab)))}
      {/each}
    </div>
  {/if}
</div>
