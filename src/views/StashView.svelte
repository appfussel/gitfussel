<script lang="ts">
  import FileDiff, { changedFilesNav } from "../components/FileDiff.svelte";
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import FileIcon from "../components/FileIcon.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { api, baseName, dirName, formatTime, type ChangedFile, type Stash } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { ApplyStashIcon, BranchIcon, CopyIcon, PopStashIcon, StashIcon, TrashIcon } from "../lib/icons";
  import { Picks } from "../lib/picks.svelte";
  import { useRepo } from "../lib/repo.svelte";

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { confirm } = dialogs;
  let stashes = $state<Stash[]>([]);
  let selected = $state<Stash | null>(null);
  let files = $state<ChangedFile[]>([]);
  /** Full stash messages by stash commit; the stash list only has them on one line. */
  let messages = $state<Record<string, string>>({});
  let file = $state<ChangedFile | null>(null);
  let reinstateIndex = $state(false);

  $effect(() => {
    repo.version;
    api.stashes(id).then(
      (list) => {
        stashes = list;
        loadMessages(list);
        // Keep the selection on the same stash; its index moves when others are added or dropped.
        selected = list.find((s) => s.id === selected?.id) ?? list[0] ?? null;
      },
      () => (stashes = []),
    );
  });

  async function loadMessages(list: Stash[]) {
    const found: Record<string, string> = {};
    await Promise.all(
      list.map(async (s) => {
        const details = await api.logDetails(id, s.id).catch(() => null);
        if (details) found[s.id] = details.message.trim();
      }),
    );
    messages = found;
  }

  /** `On main: message` or `WIP on main: 1a2b3c4 subject`, split into the branch, the first line and the rest. */
  const describe = (s: Stash) => {
    const full = messages[s.id] ?? s.message;
    const match = /^(?:WIP on|On) ([^:]+): (.*)$/s.exec(full);
    const text = match ? match[2] : full;
    const [title, ...rest] = text.split("\n");
    return { branch: match ? match[1] : null, text, title, body: rest.join("\n").trim() };
  };

  $effect(() => {
    file = null;
    if (!selected?.base) {
      files = [];
      return;
    }
    api.diffRevisions(id, selected.base, selected.id).then((f) => (files = f), () => (files = []));
  });

  const apply = async (s: Stash, pop: boolean) => {
    const result = await run(`${pop ? "Pop" : "Apply"} stash@{${s.index}}`, () => api.stashApply(id, s, pop, reinstateIndex));
    refresh();
    if (result?.outcome.kind === "conflicts") notify("error", "The stash was applied with conflicts");
    else if (result) notify("success", `${pop ? "Popped" : "Applied"} stash@{${s.index}}`);
  };

  const picks = new Picks();
  const order = $derived(stashes.map((s) => s.id));
  const picked = $derived(picks.of(order, selected?.id ?? null).flatMap((k) => stashes.filter((s) => s.id === k)));

  const drop = async (list: Stash[]) => {
    if (!list.length) return;
    const [s] = list;
    const text = list.length === 1 ? `Drop stash@{${s.index}} "${s.message}"?` : `Drop ${list.length} stashes?`;
    if (!(await confirm(list.length === 1 ? "Drop stash" : "Drop stashes", `${text} This cannot be undone.`, "Drop", true))) return;
    // The highest index first, so the indexes of the others stay the same.
    const sorted = [...list].sort((a, b) => b.index - a.index);
    await run(list.length === 1 ? `Drop stash@{${s.index}}` : `Drop ${list.length} stashes`, async () => {
      for (const x of sorted) await api.stashDrop(id, x);
    });
    picks.clear();
    refresh();
  };

  const select = (step: number) => {
    const at = stashes.findIndex((s) => s.id === selected?.id);
    const next = stashes[Math.min(stashes.length - 1, Math.max(0, at + step))];
    if (next) {
      picks.clear(next.id);
      selected = next;
    }
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") select(e.key === "ArrowDown" ? 1 : -1);
    else if (e.key === "Delete" && picked.length) drop(picked);
    else return;
    e.preventDefault();
  };

  const menu = (e: MouseEvent, s: Stash) => {
    if (picks.keys.size > 1 && picks.keys.has(s.id)) {
      contextMenu.open(e, [{ label: `Drop ${picked.length} stashes…`, icon: TrashIcon, danger: true, run: () => drop(picked) }]);
      return;
    }
    picks.clear(s.id);
    selected = s;
    contextMenu.open(e, [
      { label: "Apply", icon: ApplyStashIcon, run: () => apply(s, false) },
      { label: "Pop", icon: PopStashIcon, run: () => apply(s, true) },
      "separator",
      { label: "Copy Message", icon: CopyIcon, run: () => navigator.clipboard.writeText(describe(s).text) },
      "separator",
      { label: "Drop…", icon: TrashIcon, danger: true, run: () => drop([s]) },
    ]);
  };
</script>

<Split id="stash.list" dir="row" initial={360} min={240}>
  {#snippet first()}
    <aside class="entry-pane">
      <div class="bar">
        <RefreshButton onclick={refresh} />
        <button class="icon" title="Apply" disabled={!selected} onclick={() => selected && apply(selected, false)}><Icon of={ApplyStashIcon} /></button>
        <button class="icon" title="Pop" disabled={!selected} onclick={() => selected && apply(selected, true)}><Icon of={PopStashIcon} /></button>
        <button class="icon" title="Drop… (Delete)" disabled={!picked.length} onclick={() => drop(picked)}><Icon of={TrashIcon} /></button>
        <span class="spacer"></span>
        <label class="check small-text" title="Also restore what was staged when the stash was made">
          <input type="checkbox" bind:checked={reinstateIndex} />
          Restore index
        </label>
      </div>
      {#if stashes.length === 0}
        <EmptyState icon={StashIcon} title="No stashes" text="Stash local changes from the toolbar or from a file's menu in Changes." />
      {:else}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="list entry-list" tabindex="0" role="listbox" aria-label="Stashes" onkeydown={onKeyDown}>
          {#each stashes as s (s.id)}
            {@const d = describe(s)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li
              class="entry-row{picks.shows(s.id, selected?.id ?? null) ? ' selected' : ''}"
              role="option"
              aria-selected={picks.shows(s.id, selected?.id ?? null)}
              onmousedown={(e) => e.shiftKey && e.preventDefault()}
              onclick={(e) => picks.click(e, s.id, order, selected?.id ?? null) && (selected = s)}
              oncontextmenu={(e) => menu(e, s)}
            >
              <span class="entry-icon stash"><Icon of={StashIcon} /></span>
              <span class="ellipsis entry-text" title={d.text}>{d.title}</span>
              <span class="entry-time">{formatTime(s.timeMs)}</span>
              <span class="entry-meta">
                <span class="entry-ref">stash@{`{${s.index}}`}</span>
                {#if d.branch}<span class="ellipsis entry-branch"><Icon of={BranchIcon} size={12} />{d.branch}</span>{/if}
                {#if s.untracked}<span class="tag">unversioned files</span>{/if}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  {/snippet}
  {#snippet second()}
    {#if selected}
      {@const stash = selected}
      {@const d = describe(stash)}
      <Split id="stash.files" dir="column" initial={160} min={60}>
        {#snippet first()}
          {#if d.body}
            <div class="stash-message">
              <strong>{d.title}</strong>
              <p>{d.body}</p>
            </div>
          {/if}
          <ul class="list files">
            {#each files as f (f.path)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
              <li class="file-row{file?.path === f.path ? ' selected' : ''}" onclick={() => (file = f)}>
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
                before: file.kind === "added" ? null : stash.base,
                after: file.kind === "deleted" ? null : stash.id,
              }}
              nav={changedFilesNav("Changes", files, file, (f: ChangedFile) => (file = f))}
            />
          {:else}
            <EmptyState title="Select a file" />
          {/if}
        {/snippet}
      </Split>
    {:else}
      <EmptyState icon={StashIcon} title="Select a stash" />
    {/if}
  {/snippet}
</Split>
