<script lang="ts">
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { api, formatTime, logQuery, type Commit, type Remote, type RemoteTag } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useBranchActions } from "../lib/branchActions";
  import { contextMenu, unless, type MenuItem } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { CopyIcon, FetchIcon, LogIcon, PlusIcon, PushIcon, RefreshIcon, RemoteIcon, SearchIcon, TagIcon, TrashIcon } from "../lib/icons";
  import { Picks } from "../lib/picks.svelte";
  import { remoteTags } from "../lib/remoteTags.svelte";
  import { useRepo } from "../lib/repo.svelte";
  import CommitDetails from "./log/CommitDetails.svelte";
  import TagPushDialog from "../dialogs/TagPushDialog.svelte";

  let { onShowLog }: { onShowLog: (commit: string) => void } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { form, confirm } = dialogs;
  const { tagActions, deleteTags } = useBranchActions();
  let tags = $state<string[]>([]);
  /** The commit each tag points at; null when it is not in this repository, missing while it loads. */
  let commits = $state<Record<string, Commit | null>>({});
  let remotes = $state<Remote[]>([]);
  let filter = $state("");
  /** Filter chips: a tag must have the "has" ones and lack the "not" ones. LOCAL is the local one. */
  let chips = $state<Record<string, "has" | "not">>({});
  const LOCAL = "\0local";
  let selected = $state<string | null>(null);

  $effect(() => {
    repo.version;
    api.tags(id).then(
      (list) => (tags = list),
      () => (tags = []),
    );
    api.remotes(id).then((r) => (remotes = r), () => (remotes = []));
  });

  // Shows what is known at once; asks the remotes only when that is old. Refresh always asks.
  remoteTags.open(id);
  const onRemote = $derived(remoteTags.of(id));

  /** Tag name → remote name → the tag there. */
  const remoteByTag = $derived.by(() => {
    const found: Record<string, Record<string, RemoteTag>> = {};
    for (const [remote, list] of Object.entries(onRemote?.byRemote ?? {})) {
      for (const t of list) (found[t.name] ??= {})[remote] = t;
    }
    return found;
  });
  const local = $derived(new Set(tags));
  const all = $derived([...new Set([...tags, ...Object.keys(remoteByTag)])]);

  let loading = 0;
  $effect(() => {
    loadCommits(all);
  });

  async function loadCommits(list: string[]) {
    const token = ++loading;
    const found: Record<string, Commit | null> = {};
    await Promise.all(
      list.map(async (tag) => {
        // A tag only on a remote is looked up by its commit, which may not be fetched.
        const rev = local.has(tag) ? tag : Object.values(remoteByTag[tag] ?? {})[0]?.commit;
        const log = rev ? await api.log(id, logQuery({ branch: rev, limit: 1 })).catch(() => []) : [];
        found[tag] = log[0] ?? null;
      }),
    );
    if (token === loading) commits = found;
  }

  // Newest first; tags whose commit is not known go last, by name.
  const visible = $derived(
    all
      .filter((t) => t.toLowerCase().includes(filter.toLowerCase()))
      .filter((t) => Object.entries(chips).every(([key, want]) => hasChip(t, key) === (want === "has")))
      .sort((a, b) => (commits[b]?.timeMs ?? 0) - (commits[a]?.timeMs ?? 0) || a.localeCompare(b)),
  );

  function hasChip(tag: string, key: string) {
    return key === LOCAL ? local.has(tag) : !!remoteByTag[tag]?.[key];
  }

  /** Off → only tags with it → only tags without it → off. */
  const toggleChip = (key: string) => {
    const { [key]: now, ...rest } = chips;
    chips = now === "not" ? rest : { ...rest, [key]: now === "has" ? "not" : "has" };
  };

  $effect(() => {
    if (!selected || !visible.includes(selected)) selected = visible[0] ?? null;
  });

  const picks = new Picks();
  const picked = $derived(picks.of(visible, selected));
  const pickedLocal = $derived(picked.filter((t) => local.has(t)));
  const pickedRemote = $derived(picked.filter((t) => remoteByTag[t]));

  /** Where a tag is: the remotes that have it, and whether they point at the same commit as the local one. */
  const where = (tag: string) => {
    const commit = local.has(tag) ? commits[tag]?.id : undefined;
    return Object.entries(remoteByTag[tag] ?? {}).map(([remote, t]) => ({ remote, differs: !!commit && t.commit !== commit }));
  };

  const reload = () => {
    refresh();
    remoteTags.load(id);
  };

  const create = async () => {
    const v = await form({
      title: "New tag",
      fields: [
        { name: "name", label: "Name" },
        { name: "commit", label: "Commit", value: repo.info?.headCommit ?? "HEAD" },
        { name: "message", label: "Message (annotated tag)", type: "textarea" },
      ],
      confirm: "Create",
    });
    if (!v || !v.name) return;
    await run(`Create tag ${v.name}`, () => api.createTag(id, String(v.name), String(v.commit) || "HEAD", String(v.message) || null));
    selected = String(v.name);
    refresh();
  };

  const tagCount = (names: string[]) => (names.length === 1 ? "1 tag" : `${names.length} tags`);
  const label = (names: string[]) => (names.length === 1 ? names[0] : `${names.length} tags`);
  const remotesLabel = () => (remotes.length === 1 ? remotes[0].name : "the remotes");

  const remove = async (names: string[]) => {
    picks.clear();
    await deleteTags(names);
  };

  /** Deletes tags on every remote where they still point at what was listed. */
  const removeOnRemotes = async (names: string[]) => {
    if (!names.length) return;
    const text = names.length === 1 ? `Delete tag ${names[0]} on ${remotesLabel()}?` : `Delete ${names.length} tags on ${remotesLabel()}?`;
    if (!(await confirm("Delete on remote", `${text} Clones that already fetched ${names.length === 1 ? "it keep it" : "them keep them"}.`, "Delete", true))) return;
    const ok = await run(`Delete ${label(names)} on ${remotesLabel()}`, async () => {
      for (const name of names) {
        const target = Object.values(remoteByTag[name] ?? {})[0]?.target;
        if (!target) continue;
        await api.deleteTagOnRemotes(id, { name, target });
        remoteTags.deleted(id, { name, target });
      }
      return true;
    });
    picks.clear();
    if (!ok) remoteTags.load(id);
    if (ok) notify("success", `Deleted ${label(names)} on ${remotesLabel()}`);
  };

  const push = async (names: string[]) => {
    if (!names.length) return;
    const result = await dialogs.show(TagPushDialog, (close: (result: { picked: string[]; force: boolean } | null) => void) => ({
      id,
      names,
      commits,
      remotes,
      onRemote: remoteByTag,
      onClose: close,
    }));
    if (!result?.picked.length) return;
    const { picked, force } = result;
    const to = picked.length === 1 ? picked[0] : `${picked.length} remotes`;
    const ok = await run(`${force ? "Force push" : "Push"} ${label(names)} to ${to}`, async () => {
      for (const remote of picked) for (const name of names) remoteTags.pushed(id, remote, await api.pushTag(id, name, remote, force));
      return true;
    });
    if (ok) notify("success", `Pushed ${label(names)} to ${to}`);
  };

  const select = (step: number) => {
    const next = visible[Math.min(visible.length - 1, Math.max(0, visible.indexOf(selected ?? "") + step))];
    if (next) {
      picks.clear(next);
      selected = next;
    }
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") select(e.key === "ArrowDown" ? 1 : -1);
    else if (e.key === "Delete" && pickedLocal.length) remove(pickedLocal);
    else return;
    e.preventDefault();
  };

  const remoteDelete = (names: string[]): MenuItem => ({
    label: names.length > 1 ? `Delete ${names.length} tags on ${remotesLabel()}…` : `Delete on ${remotes.length === 1 ? "Remote" : "Remotes"}…`,
    icon: RemoteIcon,
    danger: true,
    run: () => removeOnRemotes(names),
  });

  const menu = (e: MouseEvent, tag: string) => {
    if (picks.keys.size > 1 && picks.keys.has(tag)) {
      const names = picked;
      const locals = pickedLocal;
      const onRemotes = pickedRemote;
      contextMenu.open(e, [
        { label: `Push ${tagCount(locals)}…`, icon: PushIcon, disabled: unless([remotes.length === 0, "No remote"], [!locals.length, "None is local"]), run: () => push(locals) },
        { label: "Copy Names", icon: CopyIcon, run: () => navigator.clipboard.writeText(names.join("\n")) },
        "separator",
        ...(onRemotes.length ? [remoteDelete(onRemotes)] : []),
        { label: `Delete ${tagCount(locals)}`, icon: TrashIcon, danger: true, disabled: !locals.length && "None is local", run: () => remove(locals) },
      ]);
      return;
    }
    picks.clear(tag);
    selected = tag;
    const commit = commits[tag];
    const show: MenuItem = { label: "Show in Log", icon: LogIcon, disabled: !commit && "Not fetched", run: () => commit && onShowLog(commit.id) };
    const copy: MenuItem = { label: "Copy Name", icon: CopyIcon, run: () => navigator.clipboard.writeText(tag) };
    if (!local.has(tag)) {
      contextMenu.open(e, [show, copy, "separator", remoteDelete([tag])]);
      return;
    }
    // The shared tag actions end with Delete; Push and the log go before it.
    const actions = tagActions(tag);
    const extra: MenuItem[] = [
      { label: "Push…", icon: PushIcon, disabled: remotes.length === 0 && "No remote", run: () => push([tag]) },
      show,
      copy,
      "separator",
      ...(remoteByTag[tag] ? [remoteDelete([tag])] : []),
    ];
    contextMenu.open(e, [...actions.slice(0, -1), ...extra, actions[actions.length - 1]]);
  };
</script>

<Split id="tags.list" dir="row" initial={360} min={240}>
  {#snippet first()}
    <aside class="entry-pane">
      <div class="bar">
        <button class="icon" title={onRemote?.loading ? "Checking remotes…" : "Refresh"} onclick={reload}>
          {#if onRemote?.loading}<span class="spinner small"></span>{:else}<Icon of={RefreshIcon} />{/if}
        </button>
        <button class="icon" title="New Tag…" onclick={create}><Icon of={PlusIcon} /></button>
        <button class="icon" title="Push…" disabled={!pickedLocal.length || remotes.length === 0} onclick={() => push(pickedLocal)}><Icon of={PushIcon} /></button>
        <button class="icon" title="Delete (Delete)" disabled={!pickedLocal.length} onclick={() => remove(pickedLocal)}><Icon of={TrashIcon} /></button>
      </div>
      <label class="search-box log-branches-search">
        <Icon of={SearchIcon} />
        <input placeholder="Filter tags" bind:value={filter} onkeydown={(e) => e.key === "Escape" && (filter = "")} />
      </label>
      {#if remotes.length}
        <div class="ref-filter">
          {#each [[LOCAL, "local"], ...remotes.map((r) => [r.name, r.name])] as [key, text] (key)}
            {@const want = chips[key]}
            {@const error = key === LOCAL ? undefined : onRemote?.errors[key]}
            <button
              class="ref-chip{key === LOCAL ? ' local' : ''}{want ? ` ${want}` : ''}{error ? ' unreachable' : ''}"
              title={error ? `Could not reach ${text}; showing what was known before\n${error}` : want === "has" ? `Only tags ${key === LOCAL ? "you have locally" : `on ${text}`}; click again for the opposite` : want === "not" ? `Only tags ${key === LOCAL ? "you do not have locally" : `not on ${text}`}; click again to stop filtering` : `Show only tags ${key === LOCAL ? "you have locally" : `on ${text}`}`}
              onclick={() => toggleChip(key)}
            >{text}</button>
          {/each}
          {#if Object.keys(chips).length}
            <button class="link ref-filter-clear" onclick={() => (chips = {})}>Clear</button>
          {/if}
        </div>
      {/if}
      {#if all.length === 0}
        <EmptyState icon={TagIcon} title="No tags" text="Create one with New Tag, or from a commit's menu in the log." />
      {:else if visible.length === 0}
        <EmptyState icon={SearchIcon} title={filter ? `No tag matches “${filter}”` : "No tag matches the filter"} />
      {:else}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="list entry-list" tabindex="0" role="listbox" aria-label="Tags" onkeydown={onKeyDown}>
          {#each visible as t (t)}
            {@const c = commits[t]}
            {@const at = where(t)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li
              class="entry-row{picks.shows(t, selected) ? ' selected' : ''}{local.has(t) ? '' : ' remote-only'}"
              role="option"
              aria-selected={picks.shows(t, selected)}
              onmousedown={(e) => e.shiftKey && e.preventDefault()}
              onclick={(e) => picks.click(e, t, visible, selected) && (selected = t)}
              ondblclick={() => c && onShowLog(c.id)}
              oncontextmenu={(e) => menu(e, t)}
            >
              <span class="entry-icon tag-icon"><Icon of={TagIcon} /></span>
              <span class="ellipsis entry-text" title={t}>{t}</span>
              <span class="entry-time">{c ? formatTime(c.timeMs) : ""}</span>
              <span class="entry-meta">
                {#if c}
                  <span class="entry-ref">{c.shortId}</span>
                  <span class="ellipsis entry-branch" title={c.summary}>{c.summary}</span>
                {:else if !local.has(t)}
                  <span>Not fetched</span>
                {/if}
              </span>
              {#if remotes.length}
                <span class="ref-where">
                  {#if local.has(t)}<span class="ref-chip local">local</span>{/if}
                  {#each at as w (w.remote)}
                    <span class="ref-chip{w.differs ? ' differs' : ''}" title={w.differs ? `Points at another commit on ${w.remote} than here` : null}>{w.remote}{#if w.differs}&nbsp;≠{/if}</span>
                  {/each}
                </span>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  {/snippet}
  {#snippet second()}
    {@const commit = selected ? commits[selected] : null}
    {#if commit}
      {#key commit.id}<CommitDetails {commit} />{/key}
    {:else if !selected}
      <EmptyState icon={TagIcon} title="Select a tag" />
    {:else if !local.has(selected)}
      <EmptyState icon={FetchIcon} title="Not in this repository yet" text="Fetch to get the commit of this tag." />
    {/if}
  {/snippet}
</Split>
