<script lang="ts">
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { api, baseName, formatTime, logQuery, shortId, type Commit, type Worktree } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { BranchIcon, CommitIcon, CopyIcon, LogIcon, OpenFolderIcon, OpenTabIcon, PlusIcon, TrashIcon, WorktreeIcon } from "../lib/icons";
  import { openItems } from "../lib/open";
  import { useRepo } from "../lib/repo.svelte";
  import CommitDetails from "./log/CommitDetails.svelte";

  let {
    onOpen,
    onSwitch,
    onShowLog,
  }: { onOpen: (path: string) => void; onSwitch: (path: string) => void; onShowLog: (commit: string) => void } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run } = app;
  const { form, confirm } = dialogs;
  let worktrees = $state<Worktree[]>([]);
  /** The commit each worktree has checked out, by path. */
  let commits = $state<Record<string, Commit | null>>({});
  let selected = $state<string | null>(null);

  $effect(() => {
    repo.version;
    api.worktrees(id).then(
      (list) => {
        worktrees = list;
        loadCommits(list);
      },
      () => (worktrees = []),
    );
  });

  async function loadCommits(list: Worktree[]) {
    const found: Record<string, Commit | null> = {};
    await Promise.all(
      list.map(async (w) => {
        const log = w.head ? await api.log(id, logQuery({ branch: w.head, limit: 1 })).catch(() => []) : [];
        found[w.path] = log[0] ?? null;
      }),
    );
    commits = found;
  }

  $effect(() => {
    if (!selected || !worktrees.some((w) => w.path === selected)) selected = worktrees.find((w) => w.path !== repo.repo.root)?.path ?? worktrees[0]?.path ?? null;
  });

  const current = $derived(worktrees.find((w) => w.path === selected) ?? null);
  const isHere = (w: Worktree) => w.path === repo.repo.root;

  const add = async () => {
    const v = await form({
      title: "New worktree",
      fields: [
        { name: "path", label: "Directory", placeholder: "/home/user/projects/repo-feature" },
        { name: "commitish", label: "Branch or commit", value: "HEAD" },
        { name: "newBranch", label: "New branch (optional)" },
      ],
      confirm: "Create",
    });
    if (!v || !v.path) return;
    await run("Create worktree", () => api.addWorktree(id, String(v.path), String(v.commitish) || "HEAD", String(v.newBranch) || null));
    selected = String(v.path);
    refresh();
  };

  const remove = async (w: Worktree) => {
    if (w.main) return;
    const v = await form({
      title: "Remove worktree",
      text: `Remove the worktree at ${w.path}?`,
      fields: [{ name: "force", label: "Force (discard its local changes)", type: "checkbox" }],
      confirm: "Remove",
      danger: true,
    });
    if (!v) return;
    if (v.force && !(await confirm("Force removal", "Local changes in that worktree will be lost.", "Remove", true))) return;
    await run("Remove worktree", () => api.removeWorktree(id, w.path, Boolean(v.force)));
    refresh();
  };

  const select = (step: number) => {
    const at = worktrees.findIndex((w) => w.path === selected);
    const next = worktrees[Math.min(worktrees.length - 1, Math.max(0, at + step))];
    if (next) selected = next.path;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") select(e.key === "ArrowDown" ? 1 : -1);
    else if (e.key === "Enter" && current && !isHere(current)) onOpen(current.path);
    else if (e.key === "Delete" && current) remove(current);
    else return;
    e.preventDefault();
  };

  const menu = (e: MouseEvent, w: Worktree) => {
    selected = w.path;
    const commit = commits[w.path];
    contextMenu.open(e, [
      { label: "Open in New Tab", icon: OpenTabIcon, disabled: isHere(w) && "Open here", run: () => onOpen(w.path) },
      { label: "Open in This Tab", icon: OpenFolderIcon, disabled: isHere(w) && "Open here", run: () => onSwitch(w.path) },
      { label: "Show in Log", icon: LogIcon, disabled: !commit && "Commit not known", run: () => commit && onShowLog(commit.id) },
      "separator",
      ...openItems(w.path),
      { label: "Copy Path", icon: CopyIcon, run: () => navigator.clipboard.writeText(w.path) },
      "separator",
      { label: "Remove…", icon: TrashIcon, danger: true, disabled: w.main && "Main worktree", run: () => remove(w) },
    ]);
  };
</script>

<Split id="worktrees.list" dir="row" initial={360} min={240}>
  {#snippet first()}
    <aside class="entry-pane">
      <div class="bar">
        <RefreshButton onclick={refresh} />
        <button class="icon" title="New Worktree…" onclick={add}><Icon of={PlusIcon} /></button>
        <button class="icon" title="Open in New Tab (Enter)" disabled={!current || isHere(current)} onclick={() => current && onOpen(current.path)}>
          <Icon of={OpenTabIcon} />
        </button>
        <button class="icon" title="Remove… (Delete)" disabled={!current || current.main} onclick={() => current && remove(current)}><Icon of={TrashIcon} /></button>
      </div>
      {#if worktrees.length <= 1}
        <EmptyState icon={WorktreeIcon} title="No other worktrees" text="A worktree checks out another branch in its own folder, next to this one.">
          <button class="primary" onclick={add}>New Worktree…</button>
        </EmptyState>
      {/if}
      {#if worktrees.length > 0}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="list entry-list" tabindex="0" role="listbox" aria-label="Worktrees" onkeydown={onKeyDown}>
          {#each worktrees as w (w.path)}
            {@const c = commits[w.path]}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li
              class="entry-row{selected === w.path ? ' selected' : ''}"
              role="option"
              aria-selected={selected === w.path}
              title={w.path}
              onclick={() => (selected = w.path)}
              ondblclick={() => !isHere(w) && onOpen(w.path)}
              oncontextmenu={(e) => menu(e, w)}
            >
              <span class="entry-icon worktree"><Icon of={WorktreeIcon} /></span>
              <span class="ellipsis entry-text">{baseName(w.path)}</span>
              <span class="entry-time">
                {#if isHere(w)}<span class="tag">this tab</span>{/if}
                {#if w.main}<span class="tag">main</span>{/if}
                {#if w.locked}<span class="tag warn">locked</span>{/if}
                {#if w.prunable}<span class="tag warn">prunable</span>{/if}
                {#if !isHere(w) && !w.main && !w.locked && !w.prunable && c}{formatTime(c.timeMs)}{/if}
              </span>
              <span class="entry-meta">
                {#if w.branch}
                  <span class="ellipsis entry-branch"><Icon of={BranchIcon} size={12} />{w.branch}</span>
                {:else if w.head}
                  <span class="ellipsis entry-branch"><Icon of={CommitIcon} size={12} />detached at <span class="entry-ref">{shortId(w.head)}</span></span>
                {/if}
                <span class="ellipsis entry-path">{w.path}</span>
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  {/snippet}
  {#snippet second()}
    {@const commit = current ? commits[current.path] : null}
    {#if commit}
      {#key commit.id}<CommitDetails {commit} />{/key}
    {:else if !current}
      <EmptyState icon={WorktreeIcon} title="Select a worktree" />
    {/if}
  {/snippet}
</Split>
