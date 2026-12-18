<script lang="ts" module>
  import type { Branch } from "../../lib/api";

  type Node = { folders: Map<string, Node>; leaves: { label: string; branch: Branch }[] };

  function buildTree(items: { name: string; branch: Branch }[]): Node {
    const root: Node = { folders: new Map(), leaves: [] };
    for (const { name, branch } of items) {
      const parts = name.split("/");
      let node = root;
      for (const part of parts.slice(0, -1)) {
        let next = node.folders.get(part);
        if (!next) node.folders.set(part, (next = { folders: new Map(), leaves: [] }));
        node = next;
      }
      node.leaves.push({ label: parts[parts.length - 1], branch });
    }
    return root;
  }

  const indent = (depth: number) => `padding-left: ${6 + depth * 18}px`;
</script>

<script lang="ts">
  import FolderIcon from "../../components/FolderIcon.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import { api } from "../../lib/api";
  import { app } from "../../lib/app.svelte";
  import { useBranchActions } from "../../lib/branchActions";
  import { contextMenu, type MenuItem } from "uifussel/lib/contextMenu.svelte";
  import { useFlows } from "../../lib/flows";
  import {
    BranchIcon,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    ExpandAllIcon,
    FetchIcon,
    FoldIcon,
    PlusIcon,
    SearchIcon,
    StarIcon,
    TagIcon,
    TrashIcon,
    UpdateIcon,
    CompareIcon,
  } from "../../lib/icons";
  import { useRepo } from "../../lib/repo.svelte";
  import { stored } from "uifussel/lib/stored.svelte";

  /** The Log's branch tree: HEAD, local and remote branches and tags; a click filters the log. */
  let {
    branches,
    tags,
    filter,
    onFilter,
    onHide,
  }: {
    branches: Branch[];
    tags: string[];
    /** The branch the log is filtered by, `HEAD`, or null for all. */
    filter: string | null;
    onFilter: (branch: string | null) => void;
    onHide: () => void;
  } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const flows = useFlows();
  const actions = useBranchActions();
  let search = $state("");
  const collapsed = stored<string[]>(`log.branches.collapsed:${id}`, ["tags"]);
  const favorites = stored<string[]>(`log.favorites:${id}`, ["main", "master"]);
  let selected = $state<string[]>([]);

  const needle = $derived(search.trim().toLowerCase());
  const matches = (name: string) => !needle || name.toLowerCase().includes(needle);
  const isOpen = (key: string) => !!needle || !collapsed.value.includes(key);
  const toggle = (key: string) => (collapsed.value = collapsed.value.includes(key) ? collapsed.value.filter((k) => k !== key) : [...collapsed.value, key]);
  const isFavorite = (b: Branch) => favorites.value.includes(b.name);

  const local = $derived(branches.filter((b) => !b.remote && matches(b.name)));
  const remotes = $derived.by(() => {
    const groups = new Map<string, Branch[]>();
    for (const b of branches) {
      if (!b.remote || !matches(b.name)) continue;
      const slash = b.name.indexOf("/");
      const remote = slash < 0 ? b.name : b.name.slice(0, slash);
      groups.set(remote, [...(groups.get(remote) ?? []), b]);
    }
    return groups;
  });
  const shownTags = $derived(tags.filter(matches));

  const selectedBranches = $derived(branches.filter((b) => selected.includes(b.name)));
  const selectedBranch = $derived(selectedBranches.length === 1 ? selectedBranches[0] : null);
  // Update Selected works on local branches that track something.
  const updatable = $derived(selectedBranches.filter((b) => !b.remote && b.upstream).map((b) => b.name));

  // Every folder key of the tree, for Expand All / Collapse All.
  const allKeys = $derived.by(() => {
    const keys = ["local", "remote", "tags"];
    const walk = (node: Node, prefix: string) =>
      node.folders.forEach((child, name) => {
        keys.push(`${prefix}/${name}`);
        walk(child, `${prefix}/${name}`);
      });
    walk(buildTree(branches.filter((b) => !b.remote).map((b) => ({ name: b.name, branch: b }))), "local");
    const byRemote = new Map<string, Branch[]>();
    for (const b of branches.filter((b) => b.remote)) {
      const remote = b.name.split("/")[0];
      byRemote.set(remote, [...(byRemote.get(remote) ?? []), b]);
    }
    byRemote.forEach((list, remote) => {
      keys.push(`remote:${remote}`);
      walk(buildTree(list.map((b) => ({ name: b.name.slice(remote.length + 1), branch: b }))), `remote:${remote}`);
    });
    return keys;
  });

  const fetchAll = async () => {
    const report = await run("Fetch", () => api.fetch(id, null));
    refresh();
    if (report) {
      const failed = report.remotes.filter((r) => r.error);
      if (failed.length) notify("error", failed.map((r) => `${r.remote}: ${r.error?.message}`).join("\n"));
      else notify("success", "Fetched all remotes");
    }
  };

  const toggleFavorite = () => {
    if (!selectedBranch) return;
    const name = selectedBranch.name;
    favorites.value = favorites.value.includes(name) ? favorites.value.filter((f) => f !== name) : [...favorites.value, name];
  };

  const sortedLeaves = (node: Node) =>
    [...node.leaves].sort((a, b) => Number(isFavorite(b.branch)) - Number(isFavorite(a.branch)) || a.label.localeCompare(b.label));
  const sortedFolders = (node: Node) => [...node.folders.entries()].sort(([a], [b]) => a.localeCompare(b));

  const onBranchClick = (e: MouseEvent, b: Branch) => {
    if (e.ctrlKey || e.metaKey) {
      selected = selected.includes(b.name) ? selected.filter((n) => n !== b.name) : [...selected, b.name];
      return;
    }
    selected = [b.name];
    onFilter(b.name);
  };

  const onBranchMenu = (e: MouseEvent, b: Branch) => {
    const multi = selected.includes(b.name) && selected.length > 1;
    if (!multi) selected = [b.name];
    const names = multi ? branches.filter((x) => selected.includes(x.name) && !x.remote && x.upstream).map((x) => x.name) : [];
    const items: MenuItem[] = [
      ...(multi ? [{ label: `Update Selected (${names.length})`, run: () => actions.updateBranches(names), disabled: names.length === 0 && "None has an upstream" }, "separator" as const] : []),
      ...actions.branchActions(b),
      "separator",
      {
        label: isFavorite(b) ? "Unmark as Favorite" : "Mark as Favorite",
        run: () => (favorites.value = isFavorite(b) ? favorites.value.filter((f) => f !== b.name) : [...favorites.value, b.name]),
      },
    ];
    contextMenu.open(e, items);
  };
</script>

{#snippet folderRow(key: string, name: string, depth: number)}
  {@const expanded = isOpen(key)}
  <button class="tree-row section" style={indent(depth)} onclick={() => toggle(key)}>
    <span class="tree-chevron"><Icon of={expanded ? ChevronDown : ChevronRight} /></span>
    <span class="tree-icon">
      <FolderIcon open={expanded} />
    </span>
    <span class="ellipsis tree-name">{name}</span>
  </button>
{/snippet}

{#snippet branchRow(b: Branch, label: string, depth: number)}
  <button
    class="tree-row leaf{selected.includes(b.name) ? ' selected' : ''}{filter === b.name ? ' filtered' : ''}"
    style={indent(depth)}
    title={b.upstream ? `${b.name} → ${b.upstream}` : b.name}
    onclick={(e) => onBranchClick(e, b)}
    ondblclick={() => onFilter(b.name)}
    oncontextmenu={(e) => onBranchMenu(e, b)}
  >
    <span class="tree-chevron"></span>
    {#if b.current}
      <span class="tree-icon current" title="Current branch">
        <Icon of={TagIcon} />
      </span>
    {:else if isFavorite(b)}
      <span class="tree-icon favorite">
        <Icon of={StarIcon} filled />
      </span>
    {:else}
      <span class="tree-icon">
        <Icon of={BranchIcon} />
      </span>
    {/if}
    <span class="ellipsis tree-name">{label}</span>
    {#if b.behind > 0}
      <span class="tree-sync incoming" title="{b.behind} incoming">↙{b.behind}</span>
    {/if}
    {#if b.ahead > 0}
      <span class="tree-sync outgoing" title="{b.ahead} outgoing">↗{b.ahead}</span>
    {/if}
  </button>
{/snippet}

{#snippet renderTree(node: Node, prefix: string, depth: number)}
  {#each sortedLeaves(node) as l (l.branch.name)}
    {@render branchRow(l.branch, l.label, depth)}
  {/each}
  {#each sortedFolders(node) as [name, child] (name)}
    {@const key = `${prefix}/${name}`}
    {@render folderRow(key, name, depth)}
    {#if isOpen(key)}{@render renderTree(child, key, depth + 1)}{/if}
  {/each}
{/snippet}

{#snippet section(key: string, title: string)}
  <button class="tree-row section" style={indent(0)} onclick={() => toggle(key)}>
    <span class="tree-chevron"><Icon of={isOpen(key) ? ChevronDown : ChevronRight} /></span>
    <span class="ellipsis tree-name">{title}</span>
  </button>
{/snippet}

<div class="log-branches">
  <div class="bar side-toolbar">
    <button class="icon" title="Hide Branches" onclick={onHide}>
      <Icon of={ChevronLeft} size={14} />
    </button>
    <button class="icon" title="New Branch from '{selectedBranch?.name ?? repo.info?.head ?? 'HEAD'}'…" onclick={() => flows.newBranch(selectedBranch?.name)}>
      <Icon of={PlusIcon} />
    </button>
    <button class="icon" title="Update Selected" disabled={!updatable.length || !!app.busy} onclick={() => actions.updateBranches(updatable)}>
      <Icon of={UpdateIcon} />
    </button>
    <button class="icon" title="Delete Branch" disabled={!selectedBranch || selectedBranch.current} onclick={() => selectedBranch && actions.deleteBranch(selectedBranch)}>
      <Icon of={TrashIcon} />
    </button>
    <button
      class="icon"
      title="Compare with '{repo.info?.head ?? 'HEAD'}'"
      disabled={!selectedBranch || selectedBranch.current}
      onclick={() => selectedBranch && actions.compareWithCurrent(selectedBranch.name)}
    >
      <Icon of={CompareIcon} />
    </button>
    <button class="icon" title="Fetch" disabled={!!app.busy} onclick={fetchAll}>
      <Icon of={FetchIcon} />
    </button>
    <button class="icon{selectedBranch && isFavorite(selectedBranch) ? ' active' : ''}" title="Mark/Unmark as Favorite" disabled={!selectedBranch} onclick={toggleFavorite}>
      <Icon of={StarIcon} />
    </button>
    <span class="bar-separator"></span>
    <button class="icon" title="Expand All" onclick={() => (collapsed.value = [])}>
      <Icon of={ExpandAllIcon} />
    </button>
    <button class="icon" title="Collapse All" onclick={() => (collapsed.value = allKeys)}>
      <Icon of={FoldIcon} />
    </button>
  </div>
  <div class="log-branches-main">
    <label class="search-box log-branches-search">
      <Icon of={SearchIcon} />
      <input placeholder="Branch or tag" bind:value={search} onkeydown={(e) => e.key === "Escape" && (search = "")} />
    </label>
    <div class="branch-tree">
      {#if !needle}
        <button class="tree-row leaf{filter === 'HEAD' ? ' filtered selected' : ''}" style={indent(0)} onclick={() => onFilter("HEAD")}>
          <span class="tree-chevron"></span>
          <span class="ellipsis tree-name">HEAD (Current Branch)</span>
        </button>
      {/if}
      {#if local.length > 0 || !needle}{@render section("local", "Local")}{/if}
      {#if isOpen("local")}{@render renderTree(buildTree(local.map((b) => ({ name: b.name, branch: b }))), "local", 1)}{/if}
      {#if remotes.size > 0 || !needle}{@render section("remote", "Remote")}{/if}
      {#if isOpen("remote")}
        {#each [...remotes.entries()] as [remote, list] (remote)}
          <div>
            {@render folderRow(`remote:${remote}`, remote, 1)}
            {#if isOpen(`remote:${remote}`)}
              {@render renderTree(buildTree(list.map((b) => ({ name: b.name.slice(remote.length + 1), branch: b }))), `remote:${remote}`, 2)}
            {/if}
          </div>
        {/each}
      {/if}
      {#if shownTags.length > 0}{@render section("tags", "Tags")}{/if}
      {#if isOpen("tags")}
        {#each shownTags as tag (`tag:${tag}`)}
          <button
            class="tree-row leaf{filter === tag ? ' filtered selected' : ''}"
            style={indent(1)}
            onclick={() => onFilter(tag)}
            oncontextmenu={(e) => contextMenu.open(e, actions.tagActions(tag))}
          >
            <span class="tree-chevron"></span>
            <span class="tree-icon">
              <Icon of={TagIcon} />
            </span>
            <span class="ellipsis tree-name">{tag}</span>
          </button>
        {/each}
      {/if}
    </div>
  </div>
</div>
