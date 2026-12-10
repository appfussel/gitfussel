<script lang="ts">
  import EmptyState from "../components/EmptyState.svelte";
  import Icon from "../components/Icon.svelte";
  import Split from "../components/Split.svelte";
  import { api, formatTime, type Branch, type Remote } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useBranchActions } from "../lib/branchActions";
  import { contextMenu, type MenuItem } from "../lib/contextMenu.svelte";
  import { dialogs } from "../lib/dialogs.svelte";
  import { BranchIcon, CopyIcon, EditIcon, FetchIcon, LogIcon, PlusIcon, RefreshIcon, RemoteIcon, TrashIcon } from "../lib/icons";
  import { useRepo } from "../lib/repo.svelte";

  let { onShowLog }: { onShowLog: (commit: string) => void } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { form, confirm } = dialogs;
  const { branchActions } = useBranchActions();
  let remotes = $state<Remote[]>([]);
  let branches = $state<Branch[]>([]);
  let selected = $state<string | null>(null);

  $effect(() => {
    repo.version;
    api.remotes(id).then((r) => (remotes = r), () => (remotes = []));
    api.branches(id).then((b) => (branches = b), () => (branches = []));
  });

  $effect(() => {
    if (!selected || !remotes.some((r) => r.name === selected)) selected = remotes[0]?.name ?? null;
  });

  const current = $derived(remotes.find((r) => r.name === selected) ?? null);
  const branchesOf = (name: string) => branches.filter((b) => b.remote && b.name.startsWith(`${name}/`) && !b.name.endsWith("/HEAD"));
  const shown = $derived(current ? branchesOf(current.name).sort((a, b) => (b.lastCommitMs ?? 0) - (a.lastCommitMs ?? 0)) : []);
  /** Local branches that track each remote branch. */
  const trackedBy = $derived(
    branches.reduce<Record<string, Branch[]>>((map, b) => {
      if (!b.remote && b.upstream) (map[b.upstream] ??= []).push(b);
      return map;
    }, {}),
  );

  const add = async () => {
    const v = await form({
      title: "Add remote",
      fields: [
        { name: "name", label: "Name", value: remotes.length ? "" : "origin" },
        { name: "url", label: "URL" },
      ],
      confirm: "Add",
    });
    if (!v || !v.name || !v.url) return;
    await run(`Add remote ${v.name}`, () => api.editRemote(id, { op: "add", name: String(v.name), url: String(v.url) }));
    selected = String(v.name);
    refresh();
  };

  const edit = async (r: Remote) => {
    const v = await form({
      title: `Edit ${r.name}`,
      fields: [
        { name: "name", label: "Name", value: r.name },
        { name: "url", label: "URL", value: r.url },
      ],
      confirm: "Save",
    });
    if (!v || !v.name || !v.url) return;
    await run(`Edit remote ${r.name}`, () => api.editRemote(id, { op: "edit", name: r.name, new_name: String(v.name), url: String(v.url) }));
    selected = String(v.name);
    refresh();
  };

  const remove = async (r: Remote) => {
    if (!(await confirm("Remove remote", `Remove ${r.name} and its remote-tracking branches?`, "Remove", true))) return;
    await run(`Remove remote ${r.name}`, () => api.editRemote(id, { op: "remove", name: r.name }));
    refresh();
  };

  const fetch = async (r: Remote) => {
    const report = await run(`Fetch ${r.name}`, () => api.fetch(id, r.name));
    refresh();
    const failed = report?.remotes.find((x) => x.error);
    if (failed) notify("error", `${failed.remote}: ${failed.error?.message}`);
    else if (report) notify("success", `Fetched ${r.name}`);
  };

  const copy = (text: string) => navigator.clipboard.writeText(text);

  const select = (step: number) => {
    const at = remotes.findIndex((r) => r.name === selected);
    const next = remotes[Math.min(remotes.length - 1, Math.max(0, at + step))];
    if (next) selected = next.name;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") select(e.key === "ArrowDown" ? 1 : -1);
    else if (e.key === "Delete" && current) remove(current);
    else if (e.key === "F2" && current) edit(current);
    else return;
    e.preventDefault();
  };

  const remoteMenu = (e: MouseEvent, r: Remote) => {
    selected = r.name;
    contextMenu.open(e, [
      { label: "Fetch", icon: FetchIcon, run: () => fetch(r) },
      { label: "Edit…", icon: EditIcon, run: () => edit(r) },
      { label: "Copy URL", icon: CopyIcon, run: () => copy(r.url) },
      "separator",
      { label: "Remove…", icon: TrashIcon, danger: true, run: () => remove(r) },
    ]);
  };

  const branchMenu = (e: MouseEvent, b: Branch) => {
    const extra: MenuItem[] = [{ label: "Show in Log", icon: LogIcon, disabled: !b.commit && "Commit not known", run: () => b.commit && onShowLog(b.commit) }, "separator"];
    contextMenu.open(e, [...extra, ...branchActions(b)]);
  };
</script>

<Split id="remotes.list" dir="row" initial={360} min={240}>
  {#snippet first()}
    <aside class="entry-pane">
      <div class="changes-toolbar">
        <button class="icon" title="Refresh" onclick={refresh}><Icon of={RefreshIcon} /></button>
        <button class="icon" title="Add Remote…" onclick={add}><Icon of={PlusIcon} /></button>
        <button class="icon" title="Fetch" disabled={!current || !!app.busy} onclick={() => current && fetch(current)}><Icon of={FetchIcon} /></button>
        <button class="icon" title="Edit… (F2)" disabled={!current} onclick={() => current && edit(current)}><Icon of={EditIcon} /></button>
        <button class="icon" title="Remove… (Delete)" disabled={!current} onclick={() => current && remove(current)}><Icon of={TrashIcon} /></button>
      </div>
      {#if remotes.length === 0}
        <EmptyState icon={RemoteIcon} title="No remotes" text="Add one to fetch from and push to another repository.">
          <button class="primary" onclick={add}>Add Remote…</button>
        </EmptyState>
      {:else}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="list entry-list" tabindex="0" role="listbox" aria-label="Remotes" onkeydown={onKeyDown}>
          {#each remotes as r (r.name)}
            {@const count = branchesOf(r.name).length}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li
              class="entry-row{selected === r.name ? ' selected' : ''}"
              role="option"
              aria-selected={selected === r.name}
              onclick={() => (selected = r.name)}
              ondblclick={() => edit(r)}
              oncontextmenu={(e) => remoteMenu(e, r)}
            >
              <span class="entry-icon remote"><Icon of={RemoteIcon} /></span>
              <span class="entry-text">{r.name}</span>
              <span class="entry-time">{count} {count === 1 ? "branch" : "branches"}</span>
              <span class="entry-meta"><span class="entry-path" title={r.url}>{r.url}</span></span>
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  {/snippet}
  {#snippet second()}
    {#if current}
      <section class="remote-detail">
        <header class="remote-head">
          <h2><Icon of={RemoteIcon} /> {current.name}</h2>
          <button class="with-icon" onclick={() => fetch(current!)} disabled={!!app.busy}><Icon of={FetchIcon} /> Fetch</button>
        </header>
        <dl class="remote-urls">
          <dt>URL</dt>
          <dd>
            <span class="remote-url">{current.url}</span>
            <button class="icon" title="Copy URL" onclick={() => copy(current!.url)}><Icon of={CopyIcon} /></button>
          </dd>
          {#if current.resolvedUrl}
            <dt>Resolves to</dt>
            <dd><span class="remote-url">{current.resolvedUrl}</span></dd>
          {/if}
        </dl>
        <h3 class="remote-section">Branches <span class="muted">{shown.length}</span></h3>
        {#if shown.length === 0}
          <EmptyState icon={FetchIcon} title="Nothing fetched from {current.name} yet" />
        {:else}
          <ul class="list entry-list">
            {#each shown as b (b.name)}
              {@const local = trackedBy[b.name] ?? []}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
              <li class="entry-row" ondblclick={() => b.commit && onShowLog(b.commit)} oncontextmenu={(e) => branchMenu(e, b)}>
                <span class="entry-icon"><Icon of={BranchIcon} /></span>
                <span class="entry-text">{b.name.slice(current.name.length + 1)}</span>
                <span class="entry-time">{b.lastCommitMs ? formatTime(b.lastCommitMs) : ""}</span>
                {#if local.length > 0}
                  <span class="entry-meta">
                    {#each local as l (l.name)}
                      <span class="entry-branch">
                        tracked by {l.name}
                        {#if l.ahead > 0}<span class="outgoing">↑{l.ahead}</span>{/if}
                        {#if l.behind > 0}<span class="incoming">↓{l.behind}</span>{/if}
                      </span>
                    {/each}
                  </span>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {:else}
      <EmptyState icon={RemoteIcon} title="Select a remote" />
    {/if}
  {/snippet}
</Split>
