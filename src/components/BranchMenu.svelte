<script lang="ts" module>
  import type { Branch } from "../lib/api";
  import type { MenuItem } from "uifussel/lib/contextMenu.svelte";

  const PAD = 8;
  const INDENT = 26;
  const indent = (depth: number) => `${PAD + depth * INDENT}px`;

  type TreeNode = { folders: Map<string, TreeNode>; leaves: { label: string; branch: Branch }[] };

  /** Groups branch names by their `/` segments: `feature/login` lands in folder `feature`. */
  function buildTree(items: { name: string; branch: Branch }[]): TreeNode {
    const root: TreeNode = { folders: new Map(), leaves: [] };
    for (const { name, branch } of items) {
      const parts = name.split("/");
      let node = root;
      for (const part of parts.slice(0, -1)) {
        let next = node.folders.get(part);
        if (!next) {
          next = { folders: new Map(), leaves: [] };
          node.folders.set(part, next);
        }
        node = next;
      }
      node.leaves.push({ label: parts[parts.length - 1], branch });
    }
    return root;
  }

  type Action = MenuItem;
  type Sub = { key: string; items: Action[]; top: number; left: number };
</script>

<!-- The branch button and its popover: search, branch tree by section, and per-branch actions. -->
<script lang="ts">
  import { api, shortId } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useBranchActions } from "../lib/branchActions";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useFlows } from "../lib/flows";
  import { BranchIcon, ChevronDown, ChevronRight, CommitIcon, PlusIcon, SearchIcon, TagIcon, WorktreeIcon, type IconType } from "../lib/icons";
  import { recentBranches } from "../lib/recentBranches";
  import { useRepo } from "../lib/repo.svelte";
  import { popupOpened } from "uifussel/lib/popup";
  import { shortcuts, useShortcut } from "../lib/shortcuts.svelte";
  import FolderIcon from "./FolderIcon.svelte";
  import Icon from "uifussel/components/Icon.svelte";

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run } = app;
  const { form } = dialogs;
  const flows = useFlows();
  let open = $state(false);
  let filter = $state("");
  let branches = $state<Branch[]>([]);
  let tags = $state<string[]>([]);
  let collapsed = $state<Set<string>>(new Set(["tags"]));
  let remoteOpen = $state<Record<string, boolean>>({});
  let sub = $state<Sub | null>(null);
  let root = $state<HTMLDivElement>();

  const head = $derived(repo.info?.head ?? null);
  const label = $derived(head ?? (repo.info?.headCommit ? `detached at ${shortId(repo.info.headCommit)}` : "no commits"));

  $effect(() => {
    if (!open) return;
    void repo.version;
    api.branches(id).then(
      (b) => (branches = b),
      () => (branches = []),
    );
    api.tags(id).then(
      (t) => (tags = t),
      () => (tags = []),
    );
  });

  $effect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!root?.contains(e.target as Node)) close();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (sub) sub = null;
      else close();
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    const release = popupOpened(close);
    return () => {
      release();
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  });

  useShortcut("branches", () => (open ? close() : (open = true)));
  useShortcut("newBranch", () => {
    close();
    flows.newBranch();
  });

  const close = () => {
    open = false;
    sub = null;
    filter = "";
  };

  const pick = (f: () => unknown) => () => {
    close();
    f();
  };

  const needle = $derived(filter.trim().toLowerCase());
  const matches = (name: string) => !needle || name.toLowerCase().includes(needle);
  const isOpen = (key: string) => !!needle || !collapsed.has(key);
  const toggle = (key: string) => {
    const next = new Set(collapsed);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    collapsed = next;
  };

  const local = $derived(branches.filter((b) => !b.remote && matches(b.name)));
  const remotes = $derived.by(() => {
    const groups = new Map<string, Branch[]>();
    for (const b of branches) {
      if (!b.remote) continue;
      const slash = b.name.indexOf("/");
      const remote = slash < 0 ? b.name : b.name.slice(0, slash);
      groups.set(remote, [...(groups.get(remote) ?? []), b]);
    }
    return groups;
  });
  const recent = $derived.by(() => {
    void open;
    const names = [...(head ? [head] : []), ...recentBranches(id).filter((b) => b !== head)];
    return names.map((n) => branches.find((b) => !b.remote && b.name === n)).filter((b): b is Branch => !!b && matches(b.name));
  });
  const visibleTags = $derived(tags.filter(matches));

  const actions = useBranchActions();
  const picked = (items: Action[]): Action[] => items.map((i) => (i === "separator" ? i : { ...i, run: pick(i.run) }));
  const branchActions = (b: Branch) => picked(actions.branchActions(b));
  const tagActions = (tag: string) => picked(actions.tagActions(tag));

  /** Opens a row's actions beside it; a left click on an open row closes them, a right click keeps them. */
  const openSub = (key: string, items: Action[], e: MouseEvent & { currentTarget: HTMLElement }) => {
    const right = e.type === "contextmenu";
    if (right) e.preventDefault();
    if (sub?.key === key && !right) {
      sub = null;
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const left = Math.min(rect.right + 4, window.innerWidth - 300);
    const top = Math.min(rect.top - 5, window.innerHeight - items.length * 30 - 16);
    sub = { key, items, top, left };
  };

  const newWorktree = async () => {
    const v = await form({
      title: "New worktree",
      fields: [
        { name: "path", label: "Directory", placeholder: "/home/user/projects/repo-feature" },
        { name: "commitish", label: "Branch or commit", value: head ?? "HEAD" },
        { name: "newBranch", label: "New branch (optional)" },
      ],
      confirm: "Create",
    });
    if (!v || !v.path) return;
    await run("Create worktree", () => api.addWorktree(id, String(v.path), String(v.commitish) || "HEAD", String(v.newBranch) || null));
    refresh();
  };

  const checkoutRevision = async () => {
    const v = await form({ title: "Checkout tag or revision", fields: [{ name: "rev", label: "Tag, branch or commit" }], confirm: "Checkout" });
    if (v && String(v.rev).trim()) await flows.checkout(String(v.rev).trim());
  };

  const remoteCount = $derived([...remotes.values()].flat().filter((b) => matches(b.name)).length);
</script>

{#snippet section(key: string, title: string, count: number, depth = 0, icon?: IconType)}
  {#if count > 0 || !needle}
    <button class="tree-row section" style:padding-left={indent(depth)} onclick={() => toggle(key)}>
      <span class="tree-chevron"><Icon of={isOpen(key) ? ChevronDown : ChevronRight} /></span>
      {#if icon}<span class="tree-icon"><Icon of={icon} /></span>{/if}
      <span class="ellipsis tree-name">{title}</span>
    </button>
  {/if}
{/snippet}

{#snippet branchRow(key: string, b: Branch, name: string, depth: number)}
  <button
    class="tree-row leaf{sub?.key === key ? ' active' : ''}"
    style:padding-left={indent(depth)}
    onclick={(e) => openSub(key, branchActions(b), e)}
    oncontextmenu={(e) => openSub(key, branchActions(b), e)}
    ondblclick={pick(() => !b.current && flows.checkout(b.name))}
  >
    <span class="tree-chevron"></span>
    <span class={b.current ? "tree-icon current" : "tree-icon"}>{#if b.current}<Icon of={TagIcon} filled />{:else}<Icon of={BranchIcon} />{/if}</span>
    <span class="ellipsis tree-name">{name}</span>
    {#if b.ahead > 0 || b.behind > 0}
      <span class="sync">
        {#if b.behind > 0}<span class="incoming">↓{b.behind}</span>{/if}
        {#if b.ahead > 0}<span class="outgoing">↑{b.ahead}</span>{/if}
      </span>
    {/if}
    <span class="spacer"></span>
    {#if b.upstream}<span class="ellipsis tree-meta">{b.upstream}</span>{/if}
    <Icon of={ChevronRight} />
  </button>
{/snippet}

{#snippet renderTree(node: TreeNode, keyPrefix: string, depth: number)}
  {#each [...node.folders.entries()].sort(([a], [b]) => a.localeCompare(b)) as [folder, child] (`${keyPrefix}/${folder}`)}
    {@const key = `${keyPrefix}/${folder}`}
    {@const expanded = isOpen(key)}
    <div>
      <button class="tree-row section" style:padding-left={indent(depth)} onclick={() => toggle(key)}>
        <span class="tree-chevron"><Icon of={expanded ? ChevronDown : ChevronRight} /></span>
        <span class="tree-icon">
          <FolderIcon open={expanded} />
        </span>
        <span class="ellipsis tree-name">{folder}</span>
      </button>
      {#if expanded}{@render renderTree(child, key, depth + 1)}{/if}
    </div>
  {/each}
  {#each node.leaves as leaf (`${keyPrefix}:${leaf.branch.name}`)}
    {@render branchRow(`${keyPrefix}:${leaf.branch.name}`, leaf.branch, leaf.label, depth)}
  {/each}
{/snippet}

<div class="branch-menu" bind:this={root}>
  <button class={open ? "toolbar-branch active" : "toolbar-branch"} title={shortcuts.title("Branches", "branches")} onclick={() => (open ? close() : (open = true))}>
    <Icon of={BranchIcon} />
    {label}
    <Icon of={ChevronDown} />
  </button>
  {#if open}
    <div class="popup branch-popover">
      <label class="search popover-search">
        <Icon of={SearchIcon} />
        <!-- svelte-ignore a11y_autofocus -->
        <input autofocus placeholder="Search for branches" bind:value={filter} />
      </label>
      {#if !needle}
        <button class="menu-action" onclick={pick(() => flows.newBranch())}>
          <Icon of={PlusIcon} /> New Branch…
        </button>
        <button class="menu-action" onclick={pick(newWorktree)}>
          <Icon of={WorktreeIcon} /> New Worktree…
        </button>
        <button class="menu-action" onclick={pick(checkoutRevision)}>
          <Icon of={CommitIcon} /> Checkout Tag or Revision…
        </button>
        <div class="menu-separator"></div>
      {/if}
      <div class="branch-tree">
        {@render section("recent", "Recent", recent.length)}
        {#if isOpen("recent")}
          {#each recent as b (b.name)}
            {@render branchRow(`recent:${b.name}`, b, b.name, 1)}
          {/each}
        {/if}
        {@render section("local", "Local", local.length)}
        {#if isOpen("local")}{@render renderTree(buildTree(local.map((b) => ({ name: b.name, branch: b }))), "local", 1)}{/if}
        {@render section("remote", "Remote", remoteCount)}
        {#if isOpen("remote")}
          {#each [...remotes.entries()] as [remote, list] (remote)}
            {@const shown = list.filter((b) => matches(b.name))}
            {#if !needle || shown.length > 0}
              {@const key = `remote:${remote}`}
              {@const byDefault = repo.info?.upstreamTracking?.remote === remote || remotes.size === 1}
              {@const expanded = !!needle || (remoteOpen[remote] ?? byDefault)}
              <!-- The upstream's remote starts expanded, the others collapsed. -->
              <div>
                <button class="tree-row section" style:padding-left={indent(1)} onclick={() => (remoteOpen = { ...remoteOpen, [remote]: !expanded })}>
                  <span class="tree-chevron"><Icon of={expanded ? ChevronDown : ChevronRight} /></span>
                  <span class="tree-icon">
                    <FolderIcon open={expanded} />
                  </span>
                  <span class="ellipsis tree-name">{remote}</span>
                </button>
                {#if expanded}{@render renderTree(buildTree(shown.map((b) => ({ name: b.name.slice(remote.length + 1), branch: b }))), key, 2)}{/if}
              </div>
            {/if}
          {/each}
        {/if}
        {@render section("tags", "Tags", visibleTags.length)}
        {#if isOpen("tags")}
          {#each visibleTags as tag (tag)}
            <button
              class="tree-row leaf{sub?.key === `tag:${tag}` ? ' active' : ''}"
              style:padding-left={indent(1)}
              onclick={(e) => openSub(`tag:${tag}`, tagActions(tag), e)}
              oncontextmenu={(e) => openSub(`tag:${tag}`, tagActions(tag), e)}
            >
              <span class="tree-chevron"></span>
              <span class="tree-icon">
                <Icon of={TagIcon} />
              </span>
              <span class="ellipsis tree-name">{tag}</span>
              <span class="spacer"></span>
              <Icon of={ChevronRight} />
            </button>
          {/each}
        {/if}
      </div>
    </div>
  {/if}
  {#if open && sub}
    <div class="popup branch-submenu" style:top="{sub.top}px" style:left="{sub.left}px">
      {#each sub.items as item, i (i)}
        {#if item === "separator"}
          <div class="menu-separator"></div>
        {:else}
          {@const why = typeof item.disabled === "string" ? item.disabled : null}
          <button class={item.danger ? "menu-action danger-text" : "menu-action"} disabled={!!item.disabled} title={why} onclick={item.run}>
            <span class="menu-icon">{#if item.icon}<Icon of={item.icon} />{/if}</span>
            {item.label}
            {#if why}<span class="menu-reason">{why}</span>{/if}
          </button>
        {/if}
      {/each}
    </div>
  {/if}
</div>
