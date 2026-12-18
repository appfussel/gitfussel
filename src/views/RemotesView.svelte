<script lang="ts">
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { api, formatTime, logQuery, type Branch, type Commit, type Remote } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useBranchActions } from "../lib/branchActions";
  import { contextMenu, type MenuItem } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { BranchIcon, ChevronDown, CopyIcon, EditIcon, FetchIcon, LogIcon, PlusIcon, RemoteIcon, SearchIcon, StarIcon, TrashIcon } from "../lib/icons";
  import { stored } from "uifussel/lib/stored.svelte";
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
  let filter = $state("");
  /** The tip commit of each branch of the shown remote. */
  let tips = $state<Record<string, Commit | null>>({});

  $effect(() => {
    const list = shown;
    const found: Record<string, Commit | null> = {};
    Promise.all(list.map(async (b) => (found[b.name] = (await api.log(id, logQuery({ branch: b.name, limit: 1 })).catch(() => []))[0] ?? null))).then(() => {
      if (list === shown) tips = found;
    });
  });

  /** The Base section, in this order, when they exist; the same as in Branches. */
  const BASE = ["main", "master", "develop"];
  const BASE_KEY = "\0base";
  const OTHER = "\0other";
  // Shared with Branches and the branch tree in the log.
  const favorites = stored<string[]>(`log.favorites:${id}`, ["main", "master"]);
  const collapsed = stored<string[]>(`remotes.collapsed:${id}`, []);
  const toggleSection = (key: string) =>
    (collapsed.value = collapsed.value.includes(key) ? collapsed.value.filter((k) => k !== key) : [...collapsed.value, key]);

  /** Base, then one section per folder (`feature/…`), then the rest; newest first inside each. */
  const sections = $derived.by(() => {
    if (!current) return [];
    const prefix = `${current.name}/`;
    const groups = new Map<string, { short: string; branch: Branch }[]>();
    const totals = new Map<string, number>();
    for (const b of shown) {
      const short = b.name.slice(prefix.length);
      const slash = short.indexOf("/");
      const key = BASE.includes(short) ? BASE_KEY : slash > 0 ? short.slice(0, slash) : OTHER;
      totals.set(key, (totals.get(key) ?? 0) + 1);
      if (!groups.has(key)) groups.set(key, []);
      if (short.toLowerCase().includes(filter.toLowerCase())) groups.get(key)!.push({ short, branch: b });
    }
    const folders = [...groups.keys()].filter((k) => !k.startsWith("\0")).sort((a, b) => a.localeCompare(b));
    return [BASE_KEY, ...folders, OTHER]
      .filter((key) => groups.has(key))
      .map((key) => ({
        key,
        total: totals.get(key) ?? 0,
        title: key === BASE_KEY ? "Base" : key === OTHER ? "Other" : key,
        folder: key.startsWith("\0") ? "" : `${key}/`,
        rows: key === BASE_KEY ? groups.get(key)!.sort((a, b) => BASE.indexOf(a.short) - BASE.indexOf(b.short)) : groups.get(key)!,
      }));
  });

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
      <div class="bar">
        <RefreshButton onclick={refresh} />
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
              <span class="ellipsis entry-text">{r.name}</span>
              <span class="entry-time">{count} {count === 1 ? "branch" : "branches"}</span>
              <span class="entry-meta"><span class="ellipsis entry-path" title={r.url}>{r.url}</span></span>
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
            <span class="ellipsis remote-url">{current.url}</span>
            <button class="icon" title="Copy URL" onclick={() => copy(current!.url)}><Icon of={CopyIcon} /></button>
          </dd>
          {#if current.resolvedUrl}
            <dt>Resolves to</dt>
            <dd><span class="ellipsis remote-url">{current.resolvedUrl}</span></dd>
          {/if}
        </dl>
        <div class="remote-section">
          <h3>Branches <span class="muted">{shown.length}</span></h3>
          {#if shown.length > 0}
            <label class="search-box remote-branch-search">
              <Icon of={SearchIcon} />
              <input placeholder="Filter branches" bind:value={filter} onkeydown={(e) => e.key === "Escape" && (filter = "")} />
            </label>
          {/if}
        </div>
        {#if shown.length === 0}
          <EmptyState icon={FetchIcon} title="Nothing fetched from {current.name} yet" />
        {:else}
          <ul class="list entry-list">
            {#each sections as section (section.key)}
              {@const closed = collapsed.value.includes(section.key)}
              <li class="branch-section">
                <button class:closed onclick={() => toggleSection(section.key)}>
                  <Icon of={ChevronDown} size={14} />
                  {section.title}
                  <span class="branch-section-count">{filter ? `${section.rows.length} / ${section.total}` : section.total}</span>
                </button>
              </li>
              {#each closed ? [] : section.rows as { short, branch: b } (b.name)}
                {@const local = trackedBy[b.name] ?? []}
                {@const tip = tips[b.name]}
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                <li class="entry-row" ondblclick={() => b.commit && onShowLog(b.commit)} oncontextmenu={(e) => branchMenu(e, b)}>
                  {#if favorites.value.includes(short) || favorites.value.includes(b.name)}
                    <span class="entry-icon favorite" title="Favourite"><Icon of={StarIcon} filled /></span>
                  {:else}
                    <span class="entry-icon branch"><Icon of={BranchIcon} /></span>
                  {/if}
                  <span class="ellipsis entry-text" title={short}>{section.folder && short.startsWith(section.folder) ? short.slice(section.folder.length) : short}</span>
                  <span class="entry-time">{b.lastCommitMs ? formatTime(b.lastCommitMs) : ""}</span>
                  <span class="entry-meta">
                    {#if tip}
                      <span class="entry-author">{tip.author}</span>
                      <span class="ellipsis entry-branch" title={tip.summary}>{tip.summary}</span>
                    {/if}
                  </span>
                  {#if local.length > 0}
                    <span class="ref-where">
                      {#each local as l (l.name)}
                        <span class="ref-chip local" title="Tracked by the local branch {l.name}">{l.name === short ? "local" : l.name}</span>
                      {/each}
                      <span class="branch-counts">
                        {#each local.filter((l) => l.ahead || l.behind) as l (l.name)}
                          <span title="{l.name} is ahead of and behind {b.name}"><span class="outgoing">↑{l.ahead}</span> <span class="incoming">↓{l.behind}</span></span>
                        {/each}
                      </span>
                    </span>
                  {/if}
                </li>
              {/each}
            {/each}
          </ul>
        {/if}
      </section>
    {:else}
      <EmptyState icon={RemoteIcon} title="Select a remote" />
    {/if}
  {/snippet}
</Split>
