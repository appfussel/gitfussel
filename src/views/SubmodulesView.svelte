<script lang="ts" module>
  import type { Submodule } from "../lib/api";

  /** What a submodule's checkout needs, worst first. */
  export function stateOf(s: Submodule): { text: string; kind: "skipped" | "missing" | "moved" | "ok"; why: string } {
    if (!s.current && s.skipped) return { text: "skipped", kind: "skipped", why: "update = none or not active: updates leave it out" };
    if (!s.current) return { text: "not initialized", kind: "missing", why: "Not cloned yet; Update clones it" };
    if (s.current !== s.recorded) return { text: "other commit", kind: "moved", why: "Its checkout is not the commit this repository records" };
    return { text: "up to date", kind: "ok", why: "Its checkout is the commit this repository records" };
  }
</script>

<script lang="ts">
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { api, baseName, shortId } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { BranchIcon, CommitIcon, CopyIcon, OpenTabIcon, PlusIcon, RefreshIcon, RemoteIcon, SubmoduleIcon, UpdateIcon } from "../lib/icons";
  import { inRepo, openItems } from "../lib/open";
  import { usePalette } from "../lib/palette.svelte";
  import { Picks } from "../lib/picks.svelte";
  import { useRepo } from "../lib/repo.svelte";

  let { onOpen }: { onOpen: (path: string) => void } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  let submodules = $state.raw<Submodule[]>([]);
  let selected = $state<string | null>(null);
  let loaded = $state(false);

  $effect(() => {
    void repo.version;
    api.submodules(id).then(
      (list) => {
        if (JSON.stringify(list) !== JSON.stringify(submodules)) submodules = list;
        loaded = true;
        if (!list.some((s) => s.path === selected)) selected = list[0]?.path ?? null;
      },
      () => ((submodules = []), (loaded = true)),
    );
  });

  const picks = new Picks();
  const order = $derived(submodules.map((s) => s.path));
  const current = $derived(submodules.find((s) => s.path === selected) ?? null);
  const picked = $derived(picks.of(order, selected).flatMap((p) => submodules.filter((s) => s.path === p)));
  const absolute = (s: Submodule) => inRepo(repo.repo.root, s.path);
  const names = (list: Submodule[]) => (list.length === 1 ? list[0].path : `${list.length} submodules`);

  const update = async (list: Submodule[], remote: boolean) => {
    if (!list.length) return;
    const what = names(list);
    const done = await run(remote ? `Update ${what} to their remote branch` : `Update ${what}`, () =>
      api.updateSubmodules(id, list.map((s) => s.path), remote).then(() => true),
    );
    refresh();
    if (done) notify("success", remote ? `Checked out the latest commit of the tracked branch in ${what}; commit the change to record it` : `Updated ${what}`);
  };

  const add = async () => {
    const v = await dialogs.form({
      title: "Add submodule",
      fields: [
        { name: "url", label: "URL", placeholder: "https://github.com/user/library.git" },
        { name: "path", label: "Folder", placeholder: "libs/library" },
        { name: "branch", label: "Branch to track (optional)" },
      ],
      confirm: "Add",
    });
    if (!v || !String(v.url).trim()) return;
    const url = String(v.url).trim();
    // Like git: the repository's name when no folder is given.
    const path = String(v.path).trim() || baseName(url.replace(/\/+$/, "")).replace(/\.git$/, "");
    const done = await run(`Add submodule ${path}`, () => api.addSubmodule(id, url, path, String(v.branch).trim() || null).then(() => true));
    refresh();
    if (done) {
      selected = path.replace(/\/+$/, "");
      notify("success", `Added ${path}; commit it in Changes together with .gitmodules`);
    }
  };

  const sync = async () => {
    if (await run("Sync submodule URLs", () => api.syncSubmodules(id).then(() => true))) notify("success", "Copied the URLs from .gitmodules");
    refresh();
  };

  usePalette(() => [
    { label: "Add submodule…", group: "Submodules", icon: PlusIcon, run: add },
    ...(submodules.length
      ? [
          { label: "Update all submodules", group: "Submodules", icon: UpdateIcon, run: () => update(submodules, false) },
          { label: "Update all submodules to their remote branch", group: "Submodules", icon: RemoteIcon, run: () => update(submodules, true) },
          { label: "Sync submodule URLs", group: "Submodules", icon: RefreshIcon, run: sync },
        ]
      : []),
  ]);

  const select = (step: number) => {
    const at = order.indexOf(selected ?? "");
    const next = order[Math.min(order.length - 1, Math.max(0, at + step))];
    if (next) {
      picks.clear(next);
      selected = next;
    }
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") select(e.key === "ArrowDown" ? 1 : -1);
    else if (e.key === "Enter" && current?.current) onOpen(absolute(current));
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") picks.all(order);
    else return;
    e.preventDefault();
  };

  const menu = (e: MouseEvent, s: Submodule) => {
    if (picks.keys.size > 1 && picks.keys.has(s.path)) {
      contextMenu.open(e, [
        { label: `Update ${picked.length} submodules`, icon: UpdateIcon, run: () => update(picked, false) },
        { label: "Update to their remote branch", icon: RemoteIcon, run: () => update(picked, true) },
      ]);
      return;
    }
    picks.clear(s.path);
    selected = s.path;
    const missing = !s.current && "Not initialized";
    contextMenu.open(e, [
      { label: s.current ? "Update" : "Initialize", icon: UpdateIcon, run: () => update([s], false) },
      { label: "Update to remote branch", icon: RemoteIcon, run: () => update([s], true) },
      "separator",
      { label: "Open in New Tab", icon: OpenTabIcon, disabled: missing, run: () => onOpen(absolute(s)) },
      ...openItems(absolute(s), missing),
      "separator",
      { label: "Copy Path", icon: CopyIcon, run: () => navigator.clipboard.writeText(s.path) },
      { label: "Copy URL", icon: CopyIcon, disabled: !s.url && "No URL", run: () => s.url && navigator.clipboard.writeText(s.url) },
    ]);
  };
</script>

<Split id="submodules.list" dir="row" initial={420} min={260}>
  {#snippet first()}
    <aside class="entry-pane">
      <div class="bar">
        <RefreshButton onclick={refresh} />
        <button class="icon" title="Add Submodule…" onclick={add}><Icon of={PlusIcon} /></button>
        <button class="icon" title="Update: check out the recorded commit, clone if needed" disabled={!picked.length} onclick={() => update(picked, false)}>
          <Icon of={UpdateIcon} />
        </button>
        <button class="icon" title="Update to remote branch: fetch and check out the tip of the tracked branch" disabled={!picked.length} onclick={() => update(picked, true)}>
          <Icon of={RemoteIcon} />
        </button>
        <button class="icon" title="Open in New Tab (Enter)" disabled={!current?.current} onclick={() => current && onOpen(absolute(current))}>
          <Icon of={OpenTabIcon} />
        </button>
        <span class="spacer"></span>
        <button class="small" title="Copy the URLs in .gitmodules to the submodules' configs" disabled={!submodules.length} onclick={sync}>Sync URLs</button>
        <button class="small" disabled={!submodules.length} onclick={() => update(submodules, false)}>Update all</button>
      </div>
      {#if loaded && submodules.length === 0}
        <EmptyState icon={SubmoduleIcon} title="No submodules" text="A submodule is another repository checked out in a folder of this one, pinned to a commit.">
          <button class="primary" onclick={add}>Add Submodule…</button>
        </EmptyState>
      {:else}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="list entry-list" tabindex="0" role="listbox" aria-label="Submodules" onkeydown={onKeyDown}>
          {#each submodules as s (s.path)}
            {@const st = stateOf(s)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li
              class="entry-row{picks.shows(s.path, selected) ? ' selected' : ''}"
              role="option"
              aria-selected={picks.shows(s.path, selected)}
              title={s.url ?? s.path}
              onmousedown={(e) => e.shiftKey && e.preventDefault()}
              onclick={(e) => picks.click(e, s.path, order, selected) && (selected = s.path)}
              ondblclick={() => s.current && onOpen(absolute(s))}
              oncontextmenu={(e) => menu(e, s)}
            >
              <span class="entry-icon submodule"><Icon of={SubmoduleIcon} /></span>
              <span class="ellipsis entry-text">{baseName(s.path)}</span>
              <span class="entry-time">
                <span class="ref-chip submodule-{st.kind}" title={st.why}>{st.text}</span>
                {#if s.changes}<span class="ref-chip submodule-changes" title="Files changed inside its checkout">{s.changes} changed</span>{/if}
              </span>
              <span class="entry-meta">
                {#if s.checkedOutBranch}
                  <span class="ellipsis entry-branch"><Icon of={BranchIcon} size={12} />{s.checkedOutBranch}</span>
                {:else if s.current}
                  <span class="ellipsis entry-branch"><Icon of={CommitIcon} size={12} />detached at <span class="entry-ref">{shortId(s.current)}</span></span>
                {/if}
                <span class="ellipsis entry-path">{s.path}</span>
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  {/snippet}
  {#snippet second()}
    {#if current}
      {@const st = stateOf(current)}
      <div class="submodule-details">
        <header class="submodule-head">
          <Icon of={SubmoduleIcon} size={20} />
          <div>
            <h3>{baseName(current.path)}</h3>
            <span class="muted">{current.path}</span>
          </div>
          <span class="ref-chip submodule-{st.kind}" title={st.why}>{st.text}</span>
        </header>
        <dl class="submodule-facts">
          <dt>URL</dt>
          <dd>{current.url ?? "—"}</dd>
          <dt>Tracks</dt>
          <dd>{current.branch === "." ? "the branch checked out here" : (current.branch ?? "the remote's default branch")}</dd>
          <dt>Recorded</dt>
          <dd><span class="entry-ref">{shortId(current.recorded)}</span> <span class="muted">the commit this repository points at</span></dd>
          <dt>Checked out</dt>
          <dd>
            {#if current.current}
              <span class="entry-ref">{shortId(current.current)}</span>
              {current.checkedOutBranch ? `on ${current.checkedOutBranch}` : "(detached)"}
            {:else}
              <span class="muted">not initialized</span>
            {/if}
          </dd>
          <dt>Local changes</dt>
          <dd>{current.current ? (current.changes ? `${current.changes} file${current.changes === 1 ? "" : "s"}` : "none") : "—"}</dd>
        </dl>
        {#if st.kind === "moved"}
          <p class="submodule-hint">
            The checkout is on another commit than the recorded one. Update to go back to the recorded commit, or commit the submodule in Changes to record the new one.
          </p>
        {/if}
        <div class="submodule-actions">
          <button class="with-icon" onclick={() => update([current], false)}><Icon of={UpdateIcon} />{current.current ? "Update" : "Initialize"}</button>
          <button class="with-icon" onclick={() => update([current], true)}><Icon of={RemoteIcon} />Update to remote branch</button>
          <button class="with-icon" disabled={!current.current} onclick={() => onOpen(absolute(current))}><Icon of={OpenTabIcon} />Open in New Tab</button>
        </div>
      </div>
    {:else}
      <EmptyState icon={SubmoduleIcon} title="Select a submodule" />
    {/if}
  {/snippet}
</Split>
