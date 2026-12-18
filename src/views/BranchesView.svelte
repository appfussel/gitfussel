<script lang="ts" module>
  /** A branch without commits for this long counts as stale. */
  const STALE_DAYS = 30;
  /** Counts stop here; more shows as `99+`. */
  const COUNT_LIMIT = 100;

  type Status = "merged" | "gone" | "stale";
  type Counts = { ahead: number; behind: number };
</script>

<script lang="ts">
  import Dropdown from "uifussel/components/Dropdown.svelte";
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { api, formatTime, logQuery, type Branch, type Commit, type Remote } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useBranchActions } from "../lib/branchActions";
  import { contextMenu, unless } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useFlows } from "../lib/flows";
  import { BranchIcon, ChevronDown, CleanUpIcon, RemoteIcon, CopyIcon, LogIcon, NewBranchIcon, SearchIcon, StarIcon, TrashIcon } from "../lib/icons";
  import { Picks } from "../lib/picks.svelte";
  import { useRepo } from "../lib/repo.svelte";
  import { stored } from "uifussel/lib/stored.svelte";
  import CleanUpBranchesDialog, { type CleanUpCandidate } from "../dialogs/CleanUpBranchesDialog.svelte";
  import CommitDetails from "./log/CommitDetails.svelte";

  let { onShowLog }: { onShowLog: (commit: string) => void } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { confirm, form } = dialogs;
  const flows = useFlows();
  const { branchActions } = useBranchActions();

  let branches = $state<Branch[]>([]);
  let remotes = $state<Remote[]>([]);
  /** Local branches whose upstream is configured but no longer exists on the remote. */
  let gone = $state<Set<string>>(new Set());
  /** Local branches that never had a commit of their own: created, maybe reset, nothing more. */
  let fresh = $state<Set<string>>(new Set());
  /** Tip commit of each row, for its author and message. */
  let tips = $state<Record<string, Commit | null>>({});
  /** Commits ahead of and behind the compared branch, per row. */
  let counts = $state<Record<string, Counts>>({});
  /** Commits of the selected branch that the compared branch does not have, and the other way round. */
  let unique = $state<Commit[]>([]);
  let missing = $state<Commit[]>([]);
  let side = $state<"ahead" | "behind">("ahead");
  /** The commit shown below the list. */
  let shown = $state<string | null>(null);
  let filter = $state("");
  let chips = $state<Record<string, "has" | "not">>({});
  let selected = $state<string | null>(null);
  const compare = stored<string>(`branches.compare:${id}`, "");

  $effect(() => {
    repo.version;
    api.branches(id).then(
      (list) => (branches = list),
      () => (branches = []),
    );
    api.remotes(id).then((r) => (remotes = r), () => (remotes = []));
  });

  /** One row per branch name: the local branch and the remote branches of the same name. */
  type Row = { name: string; local: Branch | null; onRemotes: Record<string, Branch> };
  const rows = $derived.by(() => {
    const byName = new Map<string, Row>();
    const row = (name: string) => byName.get(name) ?? byName.set(name, { name, local: null, onRemotes: {} }).get(name)!;
    for (const b of branches) if (!b.remote) row(b.name).local = b;
    for (const b of branches) {
      if (!b.remote) continue;
      const remote = remotes.find((r) => b.name.startsWith(`${r.name}/`))?.name;
      if (!remote) continue;
      row(b.name.slice(remote.length + 1)).onRemotes[remote] = b;
    }
    return [...byName.values()];
  });

  const ref = (row: Row) => (row.local ? row.name : Object.values(row.onRemotes)[0]?.name ?? row.name);
  const lastCommit = (row: Row) => row.local?.lastCommitMs ?? Math.max(0, ...Object.values(row.onRemotes).map((b) => b.lastCommitMs ?? 0));

  /** The branch the others are compared with: chosen, else the first protected one, else main or master. */
  const base = $derived.by(() => {
    const names = new Set(rows.filter((r) => r.local).map((r) => r.name));
    const wanted = [compare.value, ...app.protectedIn(repo.repo.root), "main", "master"];
    return wanted.find((n) => n && names.has(n)) ?? repo.info?.head ?? null;
  });
  const localNames = $derived(rows.filter((r) => r.local).map((r) => r.name));

  /** Ahead and behind of the selected local branch against each of its copies on the remotes. */
  let byRemote = $state<Record<string, Counts>>({});
  $effect(() => {
    const row = selected ? byName.get(selected) : null;
    byRemote = {};
    if (!row?.local) return;
    const count = async (range: string) => (await api.log(id, logQuery({ range, limit: COUNT_LIMIT })).catch(() => [])).length;
    Promise.all(
      Object.values(row.onRemotes).map(async (b) => [b.name, { ahead: await count(`${b.name}..${row.name}`), behind: await count(`${row.name}..${b.name}`) }] as const),
    ).then((list) => {
      if (selected === row.name) byRemote = Object.fromEntries(list);
    });
  });

  let loading = 0;
  $effect(() => {
    load(rows, base);
  });

  async function load(list: Row[], against: string | null) {
    const token = ++loading;
    const found: Record<string, Commit | null> = {};
    const numbers: Record<string, Counts> = {};
    const missing = new Set<string>();
    const unworked = new Set<string>();
    const count = async (range: string) => (await api.log(id, logQuery({ range, limit: COUNT_LIMIT })).catch(() => [])).length;
    await Promise.all(
      list.map(async (row) => {
        const tip = ref(row);
        const [log, ahead, behind, merge] = await Promise.all([
          api.log(id, logQuery({ branch: tip, limit: 1 })).catch(() => []),
          against && row.name !== against ? count(`${against}..${tip}`) : 0,
          against && row.name !== against ? count(`${tip}..${against}`) : 0,
          row.local && !row.local.upstream ? api.configValue(id, `branch.${row.name}.merge`).catch(() => null) : null,
        ]);
        found[row.name] = log[0] ?? null;
        numbers[row.name] = { ahead, behind };
        if (merge) missing.add(row.name);
        if (row.local && against && row.name !== against && ahead === 0 && (await neverWorkedOn(row.name))) unworked.add(row.name);
      }),
    );
    if (token !== loading) return;
    tips = found;
    counts = numbers;
    gone = missing;
    fresh = unworked;
  }

  /**
   * Whether the branch's reflog only shows it being created or moved, so "nothing ahead" means it
   * never had commits, not that they were merged. A branch made from a remote one counts as worked on.
   */
  async function neverWorkedOn(name: string): Promise<boolean> {
    const entries = await api.reflog(id, `refs/heads/${name}`, 50).catch(() => []);
    if (!entries.length) return false;
    const fromRemote = (message: string) => {
      const from = message.replace(/^Created from /, "");
      return from.startsWith("refs/remotes/") || remotes.some((r) => from.startsWith(`${r.name}/`));
    };
    return entries.every((e) => (e.action.toLowerCase() === "branch" && !fromRemote(e.message)) || e.action === "reset");
  }

  const statuses = (row: Row): Status[] => {
    const out: Status[] = [];
    if (base && row.name !== base && counts[row.name]?.ahead === 0 && !fresh.has(row.name)) out.push("merged");
    if (gone.has(row.name)) out.push("gone");
    const last = lastCommit(row);
    if (last && Date.now() - last > STALE_DAYS * 86_400_000) out.push("stale");
    return out;
  };

  const STATUS_TITLE = $derived<Record<Status, string>>({
    merged: `Every commit of this branch is already in ${base}`,
    gone: "Its upstream was deleted on the remote",
    stale: `No commit for more than ${STALE_DAYS} days`,
  });
  const statusText = (s: Status) => (s === "merged" ? `merged into ${base}` : s);

  /** Chip keys: `\0local`, a remote name, or `\0` and a status. */
  const LOCAL = "\0local";
  const hasChip = (row: Row, key: string) =>
    key === LOCAL ? !!row.local : key.startsWith("\0") ? statuses(row).includes(key.slice(1) as Status) : !!row.onRemotes[key];

  /** Off → only rows with it → only rows without it → off. */
  const toggleChip = (key: string) => {
    const { [key]: now, ...rest } = chips;
    chips = now === "not" ? rest : { ...rest, [key]: now === "has" ? "not" : "has" };
  };

  const filterChips = $derived<[string, string, string][]>([
    [LOCAL, "local", "local"],
    ...remotes.map((r): [string, string, string] => [r.name, r.name, ""]),
    ...(["merged", "gone", "stale"] as const).map((s): [string, string, string] => [`\0${s}`, statusText(s), s]),
  ]);

  /** The Base section, in this order, when they exist. */
  const BASE = ["main", "master", "develop"];

  // Shared with the branch tree in the log.
  const favorites = stored<string[]>(`log.favorites:${id}`, ["main", "master"]);
  const isFavorite = (row: Row) => favorites.value.includes(row.name) || Object.values(row.onRemotes).some((b) => favorites.value.includes(b.name));
  const toggleFavorite = (row: Row) => {
    const names = new Set([row.name, ...Object.values(row.onRemotes).map((b) => b.name)]);
    favorites.value = isFavorite(row) ? favorites.value.filter((f) => !names.has(f)) : [...favorites.value, row.local ? row.name : ref(row)];
  };

  const FAVORITES = "\0favorites";
  const BASE_KEY = "\0base";
  const OTHER = "\0other";
  const collapsed = stored<string[]>(`branches.collapsed:${id}`, []);
  const toggleSection = (key: string) =>
    (collapsed.value = collapsed.value.includes(key) ? collapsed.value.filter((k) => k !== key) : [...collapsed.value, key]);

  const filtering = $derived(!!filter || Object.keys(chips).length > 0);
  const matches = (r: Row) =>
    r.name.toLowerCase().includes(filter.toLowerCase()) && Object.entries(chips).every(([key, want]) => hasChip(r, key) === (want === "has"));

  /**
   * Favourites, then main and develop, then one section per folder (`feature/…`), then the rest.
   * Sections come from all branches, so the filter only empties them; `total` counts the unfiltered ones.
   */
  const sections = $derived.by(() => {
    const groups = new Map<string, Row[]>();
    const totals = new Map<string, number>();
    for (const r of rows) {
      const slash = r.name.indexOf("/");
      const key = BASE.includes(r.name) ? BASE_KEY : isFavorite(r) ? FAVORITES : slash > 0 ? r.name.slice(0, slash) : OTHER;
      totals.set(key, (totals.get(key) ?? 0) + 1);
      if (!groups.has(key)) groups.set(key, []);
      if (matches(r)) groups.get(key)!.push(r);
    }
    const folders = [...groups.keys()].filter((k) => !k.startsWith("\0")).sort((a, b) => a.localeCompare(b));
    const newest = (a: Row, b: Row) => Number(!!b.local?.current) - Number(!!a.local?.current) || lastCommit(b) - lastCommit(a) || a.name.localeCompare(b.name);
    return [FAVORITES, BASE_KEY, ...folders, OTHER]
      .filter((key) => groups.has(key))
      .map((key) => ({
        key,
        total: totals.get(key) ?? 0,
        title: key === FAVORITES ? "Favourites" : key === BASE_KEY ? "Base" : key === OTHER ? "Other" : key,
        // Inside a folder the name goes without it.
        folder: key.startsWith("\0") ? "" : `${key}/`,
        names: groups
          .get(key)!
          .sort(key === BASE_KEY ? (a, b) => BASE.indexOf(a.name) - BASE.indexOf(b.name) : newest)
          .map((r) => r.name),
      }));
  });
  const visible = $derived(sections.flatMap((s) => (collapsed.value.includes(s.key) ? [] : s.names)));
  const byName = $derived(new Map(rows.map((r) => [r.name, r])));

  $effect(() => {
    if (!selected || !visible.includes(selected)) selected = visible[0] ?? null;
  });

  const picks = new Picks();
  const picked = $derived(picks.of(visible, selected).flatMap((n) => byName.get(n) ?? []));

  $effect(() => {
    const row = selected ? byName.get(selected) : null;
    const against = base;
    if (!row || !against || row.name === against) {
      unique = [];
      missing = [];
      return;
    }
    const tip = ref(row);
    Promise.all([
      api.log(id, logQuery({ range: `${against}..${tip}`, limit: COUNT_LIMIT })).catch(() => []),
      api.log(id, logQuery({ range: `${tip}..${against}`, limit: COUNT_LIMIT })).catch(() => []),
    ]).then(([a, b]) => {
      unique = a;
      missing = b;
      side = a.length || !b.length ? "ahead" : "behind";
      shown = (a[0] ?? b[0])?.id ?? null;
    });
  });

  const listed = $derived(side === "ahead" ? unique : missing);
  const shownCommit = $derived(listed.find((c) => c.id === shown) ?? (selected ? tips[selected] : null) ?? null);

  const initials = (name: string) =>
    name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0].toUpperCase())
      .join("");
  const AVATAR_COLORS = ["blue", "mauve", "peach", "green", "teal", "pink", "yellow", "sapphire"];
  /** The same color for the same author everywhere. */
  const avatarColor = (name: string) => `var(--ctp-${AVATAR_COLORS[[...name].reduce((h, ch) => (h * 31 + ch.charCodeAt(0)) >>> 0, 7) % AVATAR_COLORS.length]})`;

  const number = (n: number) => (n >= COUNT_LIMIT ? `${COUNT_LIMIT - 1}+` : String(n));
  /** Ahead and behind in words, e.g. "3 to push, 2 to pull"; `none` when both are 0. */
  const plain = (ahead: number, behind: number, up: string, down: string, none: string) =>
    [ahead && `${number(ahead)} ${up}`, behind && `${number(behind)} ${down}`].filter(Boolean).join(", ") || none;

  /** Why the rows cannot be deleted, or false. */
  const cannotDelete = (list: Row[]) =>
    unless(
      [list.some((r) => r.local?.current), "Current branch"],
      [list.some((r) => flows.isProtected(r.name)), "Protected branch"],
    );

  /** Deletes the rows' local branches and, when asked, their branches on the remotes. */
  const remove = async (list: Row[]) => {
    if (!list.length || cannotDelete(list)) return;
    const onRemotes = list.flatMap((r) => Object.values(r.onRemotes));
    const locals = list.flatMap((r) => (r.local ? [r.local] : []));
    const what = list.length === 1 ? `branch ${list[0].name}` : `${list.length} branches`;
    const unmerged = list.filter((r) => !statuses(r).includes("merged")).length;
    const warning = unmerged ? ` ${unmerged === 1 && list.length === 1 ? "It is" : `${unmerged} are`} not merged into ${base}.` : "";
    let alsoRemote = !locals.length;
    if (locals.length && onRemotes.length) {
      const v = await form({
        title: `Delete ${what}`,
        text: `Delete ${what}?${warning}`,
        fields: [{ name: "remote", label: `Also delete ${onRemotes.length === 1 ? onRemotes[0].name : `${onRemotes.length} branches on the remotes`}`, type: "checkbox", value: false }],
        confirm: "Delete",
        danger: true,
      });
      if (!v) return;
      alsoRemote = !!v.remote;
    } else if (!(await confirm(`Delete ${what}`, `Delete ${locals.length ? what : `${what} on the remote`}?${warning}`, "Delete", true))) {
      return;
    }
    const deleted = await run(`Delete ${what}`, async () => {
      const done = [];
      for (const b of locals) done.push(await api.deleteBranch(id, b.name));
      if (alsoRemote) for (const b of onRemotes) await api.deleteRemoteBranch(id, b.name);
      return done;
    });
    picks.clear();
    refresh();
    if (deleted && !deleted.length) notify("success", `Deleted ${what} on the remote`);
    if (!deleted?.length) return;
    notify("info", `Deleted ${what}${alsoRemote && onRemotes.length ? " (remote branches cannot be restored)" : ""}`, {
      label: "Restore",
      run: async () => {
        await run(`Restore ${what}`, async () => {
          for (const d of deleted) await api.restoreBranch(id, d);
        });
        refresh();
      },
    });
  };

  /** Local branches that may go: with a status, not checked out, not compared with and not protected. */
  const cleanable = $derived<CleanUpCandidate[]>(
    rows
      .filter((r) => r.local && !r.local.current && r.name !== base && !flows.isProtected(r.name))
      .map((r) => ({ name: r.name, statuses: statuses(r), lastCommitMs: lastCommit(r) }))
      .filter((c) => c.statuses.length > 0),
  );

  const cleanUp = async () => {
    if (!base) return;
    const names = await dialogs.show(CleanUpBranchesDialog, (close: (names: string[] | null) => void) => ({
      candidates: cleanable,
      base: base!,
      staleDays: STALE_DAYS,
      onClose: close,
    }));
    if (!names?.length) return;
    const what = names.length === 1 ? `branch ${names[0]}` : `${names.length} branches`;
    const deleted = await run(`Delete ${what}`, async () => {
      const done = [];
      for (const name of names) done.push(await api.deleteBranch(id, name));
      return done;
    });
    picks.clear();
    refresh();
    if (!deleted?.length) return;
    notify("info", `Deleted ${what}`, {
      label: "Restore",
      run: async () => {
        await run(`Restore ${what}`, async () => {
          for (const d of deleted) await api.restoreBranch(id, d);
        });
        refresh();
      },
    });
  };

  /** Remote branches that may go: merged into the compared branch on their remote, or stale. */
  const remoteCleanUp = async () => {
    if (!base) return;
    const against = base;
    const names = new Set(branches.map((b) => b.name));
    const targetOf = (remote: string) => (names.has(`${remote}/${against}`) ? `${remote}/${against}` : against);
    const list = rows
      .filter((r) => r.name !== against && r.name !== "HEAD")
      .flatMap((r) => Object.entries(r.onRemotes))
      .filter(([, b]) => !flows.isProtected(b.name) && b.name !== repo.info?.upstream);
    const candidates = await run("Check remote branches", () =>
      Promise.all(
        list.map(async ([remote, b]): Promise<CleanUpCandidate> => {
          const ahead = (await api.log(id, logQuery({ range: `${targetOf(remote)}..${b.name}`, limit: 1 })).catch(() => [null])).length;
          const last = b.lastCommitMs ?? 0;
          const statuses: CleanUpCandidate["statuses"] = [];
          if (ahead === 0) statuses.push("merged");
          if (last && Date.now() - last > STALE_DAYS * 86_400_000) statuses.push("stale");
          return { name: b.name, statuses, lastCommitMs: last };
        }),
      ),
    );
    const found = (candidates ?? []).filter((c) => c.statuses.length);
    if (!found.length) {
      if (candidates) notify("info", "No merged or stale branches on the remotes");
      return;
    }
    const targets = [...new Set(list.map(([remote]) => targetOf(remote)))];
    const chosen = await dialogs.show(CleanUpBranchesDialog, (close: (names: string[] | null) => void) => ({
      candidates: found,
      base: targets.length === 1 ? targets[0] : `${against} on each remote`,
      staleDays: STALE_DAYS,
      remote: true,
      onClose: close,
    }));
    if (!chosen?.length) return;
    const what = chosen.length === 1 ? `branch ${chosen[0]}` : `${chosen.length} branches`;
    const done = await run(`Delete ${what} on the remote`, async () => {
      for (const name of chosen) await api.deleteRemoteBranch(id, name);
      return true;
    });
    refresh();
    if (done) notify("success", `Deleted ${what} on the remote`);
  };

  const cleanUpMenu = (e: MouseEvent) =>
    contextMenu.open(e, [
      { label: "Local Branches…", icon: BranchIcon, disabled: !cleanable.length && "No merged, gone or stale branches", run: cleanUp },
      { label: "Remote Branches…", icon: RemoteIcon, disabled: !remotes.length && "No remotes", run: remoteCleanUp },
    ]);

  const select = (step: number) => {
    const next = visible[Math.min(visible.length - 1, Math.max(0, visible.indexOf(selected ?? "") + step))];
    if (next) {
      picks.clear(next);
      selected = next;
    }
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") select(e.key === "ArrowDown" ? 1 : -1);
    else if (e.key === "Delete" && picked.length) remove(picked);
    else if (e.key === "a" && (e.ctrlKey || e.metaKey)) picks.all(visible);
    else return;
    e.preventDefault();
  };

  const menu = (e: MouseEvent, name: string) => {
    if (picks.keys.size > 1 && picks.keys.has(name)) {
      const list = picked;
      contextMenu.open(e, [
        { label: "Copy Names", icon: CopyIcon, run: () => navigator.clipboard.writeText(list.map((r) => r.name).join("\n")) },
        "separator",
        { label: `Delete ${list.length} branches…`, icon: TrashIcon, danger: true, disabled: cannotDelete(list), run: () => remove(list) },
      ]);
      return;
    }
    picks.clear(name);
    selected = name;
    const row = byName.get(name);
    if (!row) return;
    const tip = tips[name];
    const branch = row.local ?? Object.values(row.onRemotes)[0];
    // The shared branch actions end with Delete; ours deletes local and remote together.
    const actions = branchActions(branch).slice(0, -1);
    contextMenu.open(e, [
      ...actions,
      "separator",
      { label: isFavorite(row) ? "Unmark as Favourite" : "Mark as Favourite", icon: StarIcon, run: () => toggleFavorite(row) },
      { label: `Compare others with '${name}'`, icon: BranchIcon, disabled: unless([!row.local, "Only local branches"], [name === base, "Already compared with"]), run: () => (compare.value = name) },
      { label: "Show in Log", icon: LogIcon, disabled: !tip && "Commit not known", run: () => tip && onShowLog(tip.id) },
      { label: "Copy Name", icon: CopyIcon, run: () => navigator.clipboard.writeText(name) },
      "separator",
      { label: "Delete…", icon: TrashIcon, danger: true, disabled: cannotDelete([row]), run: () => remove([row]) },
    ]);
  };
</script>

<Split id="branches.list" dir="row" initial={420} min={280}>
  {#snippet first()}
    <aside class="entry-pane">
      <div class="bar">
        <RefreshButton onclick={refresh} />
        <button class="icon" title="New Branch…" onclick={() => flows.newBranch(repo.info?.head ?? "HEAD")}><Icon of={NewBranchIcon} /></button>
        <button class="icon" title={cannotDelete(picked) ? `Delete\n${cannotDelete(picked)}` : "Delete… (Delete)"} disabled={!picked.length || !!cannotDelete(picked)} onclick={() => remove(picked)}>
          <Icon of={TrashIcon} />
        </button>
        <button class="icon" title="Clean up branches…" disabled={!cleanable.length && !remotes.length} onclick={cleanUpMenu}>
          <Icon of={CleanUpIcon} />
        </button>
        <span class="spacer"></span>
        <div class="branches-compare" title="Merged, ahead and behind are counted against this branch">
          Compare with
          <Dropdown value={base ?? ""} options={localNames} onChange={(name) => (compare.value = name)} label="Compare with" />
        </div>
      </div>
      <label class="search-box log-branches-search">
        <Icon of={SearchIcon} />
        <input placeholder="Filter branches" bind:value={filter} onkeydown={(e) => e.key === "Escape" && (filter = "")} />
      </label>
      <div class="ref-filter">
        {#each filterChips as [key, text, kind] (key)}
          {@const want = chips[key]}
          <button
            class="ref-chip{kind ? ` ${kind}` : ''}{want ? ` ${want}` : ''}"
            title={want === "has" ? "Click again for the opposite" : want === "not" ? "Click again to stop filtering" : `Show only ${text} branches`}
            onclick={() => toggleChip(key)}
          >{text}</button>
        {/each}
        {#if Object.keys(chips).length}
          <button class="link ref-filter-clear" onclick={() => (chips = {})}>Clear</button>
        {/if}
      </div>
      {#if rows.length === 0}
        <EmptyState icon={BranchIcon} title="No branches" />
      {:else}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="list entry-list" tabindex="0" role="listbox" aria-label="Branches" onkeydown={onKeyDown}>
          {#each sections as section (section.key)}
            {@const closed = collapsed.value.includes(section.key)}
            <li class="branch-section" role="presentation">
              <button class:closed onclick={() => toggleSection(section.key)}>
                <Icon of={ChevronDown} size={14} />
                {section.title}
                <span class="branch-section-count">{filtering ? `${section.names.length} / ${section.total}` : section.total}</span>
              </button>
            </li>
          {#each closed ? [] : section.names as name (name)}
            {@const row = byName.get(name)!}
            {@const tip = tips[name]}
            {@const n = counts[name]}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li
              class="entry-row{picks.shows(name, selected) ? ' selected' : ''}{row.local ? '' : ' remote-only'}{row.local?.current ? ' current' : ''}"
              role="option"
              aria-selected={picks.shows(name, selected)}
              onmousedown={(e) => e.shiftKey && e.preventDefault()}
              onclick={(e) => picks.click(e, name, visible, selected) && (selected = name)}
              ondblclick={() => row.local && !row.local.current && flows.checkout(name)}
              oncontextmenu={(e) => menu(e, name)}
            >
              {#if isFavorite(row)}
                <span class="entry-icon favorite" title="Favourite"><Icon of={StarIcon} filled /></span>
              {:else}
                <span class="entry-icon branch"><Icon of={BranchIcon} /></span>
              {/if}
              <span class="ellipsis entry-text" title={name}>{section.folder && name.startsWith(section.folder) ? name.slice(section.folder.length) : name}</span>
              <span class="entry-time">{formatTime(lastCommit(row))}</span>
              <span class="entry-meta">
                {#if tip}
                  <span class="entry-author">{tip.author}</span>
                  <span class="ellipsis entry-branch" title={tip.summary}>{tip.summary}</span>
                {/if}
              </span>
              <span class="ref-where">
                {#if row.local}<span class="ref-chip local">local</span>{/if}
                {#each Object.keys(row.onRemotes) as remote (remote)}<span class="ref-chip">{remote}</span>{/each}
                {#each statuses(row) as s (s)}<span class="ref-chip {s}" title={STATUS_TITLE[s]}>{statusText(s)}</span>{/each}
                <span class="branch-counts">
                  {#if row.local && (row.local.ahead || row.local.behind)}
                    <span title="Ahead of and behind {row.local.upstream}"><span class="outgoing">↑{row.local.ahead}</span> <span class="incoming">↓{row.local.behind}</span></span>
                  {/if}
                  {#if n && base && name !== base && (n.ahead || n.behind)}
                    <span title="Commits {base} does not have, and commits it has that this branch does not">{base} <span class="outgoing">↑{number(n.ahead)}</span> <span class="incoming">↓{number(n.behind)}</span></span>
                  {/if}
                </span>
              </span>
            </li>
          {/each}
          {/each}
        </ul>
      {/if}
    </aside>
  {/snippet}
  {#snippet second()}
    {@const row = selected ? byName.get(selected) : null}
    {#if !row}
      <EmptyState icon={BranchIcon} title="Select a branch" />
    {:else}
      {@const tip = tips[row.name]}
      {@const n = counts[row.name]}
      {@const compared = !!base && row.name !== base}
      <Split id="branches.details" dir="column" initial={320} min={160}>
        {#snippet first()}
          <div class="branch-details">
            <header class="branch-head">
              <span class="branch-head-icon"><Icon of={BranchIcon} size={18} /></span>
              <div class="branch-head-text">
                <h3 title={row.name}>{row.name}</h3>
                <div class="ref-where">
                  {#if row.local?.current}<span class="ref-chip current">current</span>{/if}
                  {#if row.local}<span class="ref-chip local">local</span>{/if}
                  {#each Object.keys(row.onRemotes) as remote (remote)}<span class="ref-chip">{remote}</span>{/each}
                  {#each statuses(row) as s (s)}<span class="ref-chip {s}" title={STATUS_TITLE[s]}>{statusText(s)}</span>{/each}
                </div>
              </div>
              <div class="branch-head-actions">
                {#if !row.local?.current}
                  <button class="with-icon" onclick={() => flows.checkout(row.local ? row.name : ref(row))}><Icon of={BranchIcon} /> Checkout</button>
                {/if}
                <button class="icon{isFavorite(row) ? ' favorite' : ''}" title={isFavorite(row) ? "Unmark as Favourite" : "Mark as Favourite"} onclick={() => toggleFavorite(row)}>
                  <Icon of={StarIcon} filled={isFavorite(row)} />
                </button>
                <button class="icon" title="Show in Log" disabled={!tip} onclick={() => tip && onShowLog(tip.id)}><Icon of={LogIcon} /></button>
                <button class="icon" title={cannotDelete([row]) ? `Delete\n${cannotDelete([row])}` : "Delete…"} disabled={!!cannotDelete([row])} onclick={() => remove([row])}>
                  <Icon of={TrashIcon} />
                </button>
              </div>
            </header>

            <div class="branch-stats">
              {#if compared}
                <div class="branch-stat">
                  <span class="branch-stat-head">Compared with {base}</span>
                  {#if n}
                    <strong><span class="outgoing">↑{number(n.ahead)}</span> <span class="incoming">↓{number(n.behind)}</span></strong>
                    <span>{plain(n.ahead, n.behind, `not in ${base} yet`, `new in ${base}`, `same as ${base}`)}</span>
                  {:else}
                    <strong>…</strong>
                  {/if}
                </div>
              {/if}
              {#if row.local}
                {#each Object.entries(row.onRemotes) as [remote, b] (remote)}
                  {@const c = b.name === row.local.upstream ? row.local : byRemote[b.name]}
                  <div class="branch-stat" title={b.name}>
                    <span class="branch-stat-head">Compared with {remote}</span>
                    {#if c}
                      <strong><span class="outgoing">↑{number(c.ahead)}</span> <span class="incoming">↓{number(c.behind)}</span></strong>
                      <span>{plain(c.ahead, c.behind, "to push", "to pull", "nothing to push or pull")}</span>
                    {:else}
                      <strong>…</strong>
                    {/if}
                  </div>
                {/each}
              {/if}
              {#if gone.has(row.name)}
                <div class="branch-stat warn">
                  <span class="branch-stat-head">Upstream</span>
                  <strong>gone</strong>
                  <span>deleted on the remote</span>
                </div>
              {:else if row.local && !Object.keys(row.onRemotes).length}
                <div class="branch-stat">
                  <span class="branch-stat-head">Remote</span>
                  <strong>—</strong>
                  <span>not pushed</span>
                </div>
              {:else if !row.local}
                <div class="branch-stat">
                  <span class="branch-stat-head">Remote</span>
                  <strong>remote</strong>
                  <span>not checked out</span>
                </div>
              {/if}
              <div class="branch-stat">
                <span class="branch-stat-head">Last commit</span>
                <strong>{formatTime(lastCommit(row))}</strong>
                {#if tip}<span>by {tip.author}</span>{/if}
              </div>
            </div>

            {#if compared}
              <div class="branch-commits-head">
                <div class="segmented">
                  <button class:active={side === "ahead"} onclick={() => ((side = "ahead"), (shown = unique[0]?.id ?? null))}>
                    Only here <span class="badge">{number(unique.length)}</span>
                  </button>
                  <button class:active={side === "behind"} onclick={() => ((side = "behind"), (shown = missing[0]?.id ?? null))}>
                    Only in {base} <span class="badge">{number(missing.length)}</span>
                  </button>
                </div>
              </div>
              {#if listed.length === 0}
                <p class="branch-commits-empty">{side === "ahead" ? `Every commit is in ${base}` : `Up to date with ${base}`}</p>
              {:else}
                <ul class="branch-commits" class:behind={side === "behind"}>
                  {#each listed as c (c.id)}
                    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
                    <li class:selected={c.id === shownCommit?.id} onclick={() => (shown = c.id)} ondblclick={() => onShowLog(c.id)} title="Double-click to show it in the log">
                      <span class="branch-dot"></span>
                      <span class="branch-avatar" style:background={avatarColor(c.author)} title={c.author}>{initials(c.author)}</span>
                      <span class="ellipsis branch-commit-summary">{c.summary}</span>
                      <span class="entry-ref">{c.shortId}</span>
                      <span class="entry-time">{formatTime(c.timeMs)}</span>
                    </li>
                  {/each}
                </ul>
              {/if}
            {/if}
          </div>
        {/snippet}
        {#snippet second()}
          {#if shownCommit}
            {#key shownCommit.id}<CommitDetails commit={shownCommit} />{/key}
          {:else}
            <EmptyState title="No commit" />
          {/if}
        {/snippet}
      </Split>
    {/if}
  {/snippet}
</Split>
