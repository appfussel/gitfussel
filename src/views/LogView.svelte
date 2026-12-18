<script lang="ts" module>
  import type { Commit } from "../lib/api";
  import type { FilterOption } from "./log/FilterButton.svelte";

  const PAGE = 300;
  const DAY = 24 * 60 * 60 * 1000;
  const DATES: (FilterOption & { ms: number })[] = [
    { value: "1", label: "Last 24 hours", ms: DAY },
    { value: "7", label: "Last 7 days", ms: 7 * DAY },
    { value: "30", label: "Last 30 days", ms: 30 * DAY },
    { value: "365", label: "Last year", ms: 365 * DAY },
  ];

  type Columns = { author: boolean; date: boolean; hash: boolean };

  type Label = { key: string; text: string; title: string; kind: "head" | "local" | "remote" | "tag" };

  /** Ref labels of a commit; a remote branch with a local namesake here shows once. */
  function labels(c: Commit, head: string | null, remoteNames: Set<string>): Label[] {
    const refs = c.refs.filter((r) => r !== "HEAD");
    const local = new Set(refs.filter((r) => !r.startsWith("tag: ") && !remoteNames.has(r)));
    const out: Label[] = [];
    for (const r of refs) {
      if (r.startsWith("tag: ")) {
        const name = r.slice(5);
        out.push({ key: r, text: name, title: `Tag ${name}`, kind: "tag" });
      } else if (remoteNames.has(r)) {
        const short = r.slice(r.indexOf("/") + 1);
        if (local.has(short)) continue;
        const text = short.includes("/") ? `../${short.slice(short.lastIndexOf("/") + 1)}` : r;
        out.push({ key: r, text, title: r, kind: "remote" });
      } else {
        out.push({ key: r, text: r, title: r, kind: r === head ? "head" : "local" });
      }
    }
    if (c.refs.includes("HEAD") && !out.some((l) => l.kind === "head")) out.unshift({ key: "HEAD", text: "HEAD", title: "HEAD", kind: "head" });
    const rank = { head: 0, local: 1, remote: 2, tag: 3 };
    return out.sort((a, b) => rank[a.kind] - rank[b.kind]);
  }
</script>

<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import GraphCell from "../components/GraphCell.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import MenuLabel from "../components/MenuLabel.svelte";
  import MenuToggle from "../components/MenuToggle.svelte";
  import Split from "uifussel/components/Split.svelte";
  import ViewMenu from "../components/ViewMenu.svelte";
  import RebaseEditor from "../dialogs/RebaseEditor.svelte";
  import { api, errorMessage, logQuery, type Branch, type LogOrder, type RebaseEntry } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu, unless, type MenuItem } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { fixupTarget } from "../lib/autosquash";
  import { useFlows } from "../lib/flows";
  import { layoutGraph } from "../lib/graph";
  import {
    ChevronRight,
    CherryPickIcon,
    CommitIcon,
    CopyIcon,
    EditIcon,
    EyeIcon,
    InteractiveRebaseIcon,
    NewBranchIcon,
    PatchIcon,
    ResetIcon,
    RevertIcon,
    SortIcon,
    SquashIcon,
    FixupIcon,
    BadIcon,
    BisectIcon,
    GoodIcon,
    SkipIcon,
    TagIcon,
    UndoIcon,
  } from "../lib/icons";
  import { useRepo } from "../lib/repo.svelte";
  import { stored } from "uifussel/lib/stored.svelte";
  import BranchesPanel from "./log/BranchesPanel.svelte";
  import CommitDetails from "./log/CommitDetails.svelte";
  import FilterButton from "./log/FilterButton.svelte";
  import TextFilter from "./log/TextFilter.svelte";
  import { formatLogTime } from "./log/time";

  let { focus }: { focus?: string | null } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { form, confirm } = dialogs;
  const flows = useFlows();

  let text = $state("");
  let query = $state("");
  const regex = stored("log.filter.regex", false);
  const matchCase = stored("log.filter.matchCase", false);
  const inChanges = stored("log.filter.inChanges", false);
  let branch = $state<string | null>(null);
  let author = $state<string | null>(null);
  let date = $state<string | null>(null);
  let path = $state<string | null>(null);
  const order = stored<LogOrder>("log.order", "topo");
  const firstParent = stored("log.firstParent", false);
  const noMerges = stored("log.noMerges", false);
  const columns = stored<Columns>("log.columns", { author: true, date: true, hash: false });
  const highlightMine = stored("log.highlightMine", true);
  const showBranches = stored("log.showBranches", true);
  let menuOpen = $state<"graph" | "view" | null>(null);

  let branches = $state<Branch[]>([]);
  let tags = $state<string[]>([]);
  let users = $state<string[]>([]);
  let me = $state<{ name: string; email: string } | null>(null);
  /** `Name <email>` of the Git config user, as the log lists users. */
  const configIdentity = $derived(me ? [me.name, me.email && `<${me.email}>`].filter(Boolean).join(" ") : null);
  /** The user's other identities, marked with "This is me" in the User filter. */
  const identities = $derived(app.settings.myIdentities ?? []);
  const setIdentities = (list: string[]) => app.saveSettings({ ...app.settings, myIdentities: list });
  const ALL_OF_ME = "\0all-of-me";
  let commits = $state<Commit[]>([]);
  let more = $state(false);
  let error = $state<string | null>(null);
  const initialFocus = () => focus ?? null;
  let selected = $state<string | null>(initialFocus());
  let table = $state<HTMLTableElement>();

  $effect(() => {
    const value = text;
    const t = setTimeout(() => (query = value), 300);
    return () => clearTimeout(t);
  });

  $effect(() => {
    void repo.version;
    api.branches(id).then((b) => (branches = b), () => {});
    api.tags(id).then((t) => (tags = t), () => {});
    api.logUsers(id).then((u) => (users = u), () => {});
  });

  $effect(() => {
    Promise.all([api.configValue(id, "user.name"), api.configValue(id, "user.email")]).then(
      ([name, email]) => (me = name || email ? { name: name ?? "", email: email ?? "" } : null),
      () => (me = null),
    );
  });

  const sinceMs = $derived.by(() => {
    // Recomputed when the log reloads, so "last 24 hours" moves along.
    void repo.version;
    const preset = DATES.find((d) => d.value === date);
    return preset ? Date.now() - preset.ms : null;
  });

  const baseQuery = $derived({
    ...logQuery({
      text: inChanges.value ? null : query || null,
      branch,
      author: author === "me" ? (me?.email ?? me?.name ?? null) : null,
      path: path ? `${id}/${path}` : null,
      limit: PAGE,
    }),
    content: inChanges.value ? query || null : null,
    textRegex: regex.value,
    textMatchCase: matchCase.value,
    order: order.value,
    firstParent: firstParent.value,
    noMerges: noMerges.value,
    sinceMs,
    // A picked user matches by name or email, as listed; "All of me" matches every identity of the user.
    authors: author === "me" || !author ? [] : author === ALL_OF_ME ? [...(configIdentity ? [configIdentity] : []), ...identities] : [author],
    authorsExact: true,
  });

  $effect(() => {
    const q = baseQuery;
    void repo.version;
    let alive = true;
    error = null;
    api.log(id, q).then(
      (c) => {
        if (!alive) return;
        commits = c;
        more = c.length === PAGE;
        selected = selected && c.some((x) => x.id === selected) ? selected : (c[0]?.id ?? null);
      },
      (e) => alive && (error = errorMessage(e)),
    );
    return () => {
      alive = false;
    };
  });

  $effect(() => {
    if (focus) selected = focus;
  });

  const loadMore = async () => {
    const next = await api.log(id, { ...baseQuery, skip: commits.length });
    commits = [...commits, ...next];
    more = next.length === PAGE;
  };

  const graph = $derived(layoutGraph(commits));
  const maxLanes = $derived(Math.min(Math.max(1, ...graph.map((g) => g.width)), 12));
  const commit = $derived(commits.find((c) => c.id === selected) ?? null);
  const headCommit = $derived(repo.info?.headCommit);

  const act = async (label: string, f: () => Promise<unknown>) => {
    await run(label, f);
    refresh();
  };

  /** Commits picked with Ctrl or Shift; empty while only `selected` is. */
  let picked = $state.raw<Set<string>>(new Set());
  let anchor: string | null = null;

  // Ctrl+click adds or removes a commit, Shift+click picks every commit from the last one clicked.
  const clickRow = (ev: MouseEvent, c: Commit) => {
    const from = anchor ?? selected;
    if (ev.shiftKey && from) {
      const a = commits.findIndex((x) => x.id === from);
      const b = commits.findIndex((x) => x.id === c.id);
      if (a >= 0 && b >= 0) {
        picked = new Set(commits.slice(Math.min(a, b), Math.max(a, b) + 1).map((x) => x.id));
        selected = c.id;
        return;
      }
    }
    anchor = c.id;
    if (ev.ctrlKey || ev.metaKey) {
      const next = new Set(picked.size ? picked : selected ? [selected] : []);
      if (next.has(c.id)) next.delete(c.id);
      else next.add(c.id);
      picked = next;
      if (next.has(c.id)) selected = c.id;
    } else {
      picked = new Set();
      selected = c.id;
    }
  };

  /** What works on several commits at once; the picked commits in log order, newest first. */
  /** Saves the changes of `list` (newest first, as the log shows them) as one patch file. */
  const createPatch = async (list: Commit[]) => {
    const name = list.length === 1 ? `${list[0].shortId}-${list[0].summary.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40)}` : `${list.length}-commits`;
    const dest = await save({ title: "Create patch", defaultPath: `${name}.patch`, filters: [{ name: "Patch", extensions: ["patch", "diff"] }] });
    if (!dest) return;
    const label = list.length === 1 ? list[0].shortId : `${list.length} commits`;
    const ok = await run(`Create patch of ${label}`, () => api.exportCommitsPatch(id, [...list].reverse().map((c) => c.id), dest).then(() => true));
    if (ok) notify("success", `Patch of ${label} saved to ${dest}`);
  };

  /** Melds `list` (newest first, all on the current branch) into one commit at the place of the oldest. */
  const squash = async (list: Commit[]) => {
    const oldest = list[list.length - 1];
    const base = oldest.parents[0] ?? null;
    const range = await run("Load commits", () => api.log(id, base ? logQuery({ range: `${base}..HEAD`, limit: 1000 }) : logQuery({ branch: "HEAD", limit: 1000 })));
    if (!range) return;
    if (range.some((c) => c.parents.length > 1)) {
      notify("error", "Cannot squash across merge commits");
      return;
    }
    const ids = new Set(list.map((c) => c.id));
    const oldestFirst = [...range].reverse();
    const group = oldestFirst.filter((c) => ids.has(c.id));
    if (group.length !== list.length) {
      notify("error", "Only commits of the current branch can be squashed");
      return;
    }
    const label = `Squash ${group.length} commits`;
    const v = await form({
      title: label,
      fields: [{ name: "message", label: "Message", type: "textarea", value: group.map((c) => c.message.trim()).join("\n\n") }],
      confirm: "Squash",
    });
    const message = v && String(v.message).trim();
    if (!message) return;
    // The group goes where its oldest commit was; commits in between follow it.
    const entries: RebaseEntry[] = [];
    for (const c of oldestFirst) {
      if (c.id === group[0].id) {
        group.forEach((g, i) =>
          entries.push({ commit: g.id, action: i === 0 ? "pick" : "squash", message: i === group.length - 1 ? message : null }),
        );
      } else if (!ids.has(c.id)) {
        entries.push({ commit: c.id, action: "pick", message: null });
      }
    }
    const ok = await flows.operate(label, () => api.interactiveRebase(id, base, entries).then(() => true));
    picked = new Set();
    if (ok) notify("success", `Squashed ${group.length} commits`);
  };

  /** Where to apply fixups from: before the commit a fixup names, else before `c`. */
  const fixupBase = (c: Commit) => {
    const target = fixupTarget(c.summary);
    const at = commits.indexOf(c);
    const named = target ? commits.slice(at + 1).find((x) => x.summary === target.subject || x.id.startsWith(target.subject)) : null;
    return (named ?? c).parents[0] ?? null;
  };

  /** Why history at these commits cannot be rewritten, or false. */
  const cannotRewrite = (list: Commit[]) =>
    unless(
      [!repo.info?.head, "Detached HEAD"],
      [list.some((c) => c.onCurrentBranch === false), list.length > 1 ? "Not all on this branch" : "Not on this branch"],
      [flows.isProtected(repo.info?.head), `${repo.info?.head} is protected`],
    );

  /** The commits the running bisect marked, and the first bad one once found. */
  const bisectMarks = $derived.by(() => {
    const b = repo.bisect;
    const marks = new Map<string, { kind: string; text: string; title: string; icon: typeof BadIcon }>();
    if (!b) return marks;
    for (const g of b.good) marks.set(g, { kind: "good", text: "good", title: "Bisect: marked good", icon: GoodIcon });
    for (const s of b.skipped) marks.set(s, { kind: "skip", text: "skipped", title: "Bisect: skipped", icon: SkipIcon });
    if (b.bad) marks.set(b.bad, { kind: "bad", text: "bad", title: "Bisect: marked bad", icon: BadIcon });
    if (b.firstBad) marks.set(b.firstBad, { kind: "bad", text: "first bad", title: "Bisect: the first bad commit", icon: BisectIcon });
    return marks;
  });

  /** Bisect marks wait for another Git operation to finish. */
  const bisectBlocked = $derived(!!repo.info?.operation && repo.info.operation !== "bisect" && `Finish the ${repo.info.operation} first`);

  const multiItems = (list: Commit[]): MenuItem[] => {
    const oldestFirst = [...list].reverse().map((c) => c.id);
    return [
      ...(list.length === 2
        ? [
            {
              label: "Bisect between these",
              icon: BisectIcon,
              disabled: unless([!!repo.info?.operation, repo.info?.operation === "bisect" ? "Already bisecting" : `Finish the ${repo.info?.operation} first`]),
              run: () => flows.bisectStart(list[0].id, [list[1].id]),
            },
            "separator" as const,
          ]
        : []),
      { label: `Squash ${list.length} commits…`, icon: SquashIcon, disabled: cannotRewrite(list), run: () => squash(list) },
      "separator",
      {
        label: `Cherry-pick ${list.length} commits`,
        icon: CherryPickIcon,
        disabled: list.some((c) => c.onCurrentBranch === true) && "Some are on this branch",
        run: () => flows.operate(`Cherry-pick ${list.length} commits`, () => api.cherryPick(id, oldestFirst)),
      },
      { label: `Revert ${list.length} commits`, icon: RevertIcon, run: () => flows.operate(`Revert ${list.length} commits`, () => api.revert(id, list.map((c) => c.id))) },
      "separator",
      { label: `Create patch of ${list.length} commits…`, icon: PatchIcon, run: () => createPatch(list) },
      { label: "Copy revision numbers", icon: CopyIcon, run: () => navigator.clipboard.writeText(list.map((c) => c.id).join("\n")) },
    ];
  };

  const rowMenu = (e: MouseEvent, c: Commit) => {
    if (picked.size > 1 && picked.has(c.id)) {
      contextMenu.open(e, multiItems(commits.filter((x) => picked.has(x.id))));
      return;
    }
    picked = new Set();
    selected = c.id;
    anchor = c.id;
    contextMenu.open(e, items(c));
  };

  const items = (c: Commit): MenuItem[] => {
    const isHead = c.id === headCommit;
    return [
      { label: "Checkout revision", icon: CommitIcon, run: () => flows.checkout(c.id) },
      { label: "New branch…", icon: NewBranchIcon, run: () => flows.newBranch(c.id) },
      {
        label: "New tag…",
        icon: TagIcon,
        run: async () => {
          const v = await form({
            title: `New tag on ${c.shortId}`,
            fields: [
              { name: "name", label: "Name" },
              { name: "message", label: "Message (annotated tag)", type: "textarea" },
            ],
            confirm: "Create",
          });
          if (v && v.name) await act(`Create tag ${v.name}`, () => api.createTag(id, String(v.name), c.id, String(v.message) || null));
        },
      },
      "separator",
      {
        label: "Cherry-pick",
        icon: CherryPickIcon,
        run: () => flows.operate(`Cherry-pick ${c.shortId}`, () => api.cherryPick(id, [c.id])),
        disabled: c.onCurrentBranch === true && "Already on this branch",
      },
      { label: "Revert commit", icon: RevertIcon, run: () => flows.operate(`Revert ${c.shortId}`, () => api.revert(id, [c.id])) },
      {
        label: "Reset current branch to here…",
        icon: ResetIcon,
        run: () => flows.reset(c.id, c.shortId),
      },
      "separator",
      { label: "Bisect: mark as bad", icon: BadIcon, disabled: bisectBlocked, run: () => flows.bisectMark("bad", c.id) },
      { label: "Bisect: mark as good", icon: GoodIcon, disabled: bisectBlocked, run: () => flows.bisectMark("good", c.id) },
      ...(repo.bisect ? [{ label: "Bisect: skip", icon: SkipIcon, run: () => flows.bisectMark("skip", c.id) }] : []),
      "separator",
      {
        label: "Edit commit message…",
        icon: EditIcon,
        disabled: cannotRewrite([c]),
        run: async () => {
          const v = await form({ title: `Reword ${c.shortId}`, fields: [{ name: "message", label: "Message", type: "textarea", value: c.message }], confirm: "Reword" });
          if (!v || !String(v.message).trim()) return;
          const change = await run(`Reword ${c.shortId}`, () => api.reword(id, c.id, String(v.message)));
          refresh();
          if (change) notify("success", "Commit message changed");
        },
      },
      {
        label: "Squash with previous commit…",
        icon: SquashIcon,
        disabled: cannotRewrite([c]) || unless([c.parents.length === 0, "First commit"], [c.parents.length > 1, "Merge commit"]),
        run: () => {
          const parent = commits.find((x) => x.id === c.parents[0]);
          if (parent) squash([c, parent]);
          else notify("error", "The previous commit is not loaded");
        },
      },
      {
        label: "Create fixup commit",
        icon: FixupIcon,
        disabled: unless(
          [!repo.status.some((f) => f.unstaged !== "ignored"), "No local changes to commit"],
          [!repo.info?.head, "Detached HEAD"],
          [c.onCurrentBranch === false, "Not on this branch"],
        ),
        run: () => {
          repo.fixupFor = c;
          repo.commands.get("changes")?.();
        },
      },
      {
        label: fixupTarget(c.summary) ? "Apply this fixup commit" : "Apply fixup commits from here",
        icon: SquashIcon,
        disabled: cannotRewrite([c]),
        run: () => flows.applyFixups(fixupBase(c)),
      },
      {
        label: "Interactively rebase from here…",
        icon: InteractiveRebaseIcon,
        disabled: cannotRewrite([c]),
        run: () => dialogs.show(RebaseEditor, (close) => ({ base: c.parents[0] ?? null, onClose: () => close() })).then(refresh),
      },
      {
        label: "Undo commit",
        icon: UndoIcon,
        disabled: !isHead && "Only the latest commit",
        run: async () => {
          if (await confirm("Undo commit", `Undo ${c.shortId}? Its changes stay in the working tree.`, "Undo")) {
            await act(`Undo ${c.shortId}`, () => api.undoCommit(id, c.id));
          }
        },
      },
      "separator",
      { label: "Create patch…", icon: PatchIcon, run: () => createPatch([c]) },
      { label: "Copy revision number", icon: CopyIcon, run: () => navigator.clipboard.writeText(c.id) },
    ];
  };

  const branchOptions: FilterOption[] = $derived([
    { value: "HEAD", label: "HEAD" },
    ...branches.filter((b) => !b.remote).map((b) => ({ value: b.name, label: b.name, group: "Local" })),
    ...branches.filter((b) => b.remote).map((b) => ({ value: b.name, label: b.name, group: "Remote" })),
    ...tags.map((t) => ({ value: t, label: t, group: "Tags" })),
  ]);
  const userOptions: FilterOption[] = $derived.by(() => {
    const mine: FilterOption[] = [
      ...(identities.length && (me || identities.length > 1) ? [{ value: ALL_OF_ME, label: "All of me", group: "me" }] : []),
      ...(me && configIdentity ? [{ value: "me", label: configIdentity, group: "me" }] : []),
      ...identities.map((u) => ({ value: u, label: u, group: "me", action: { label: "Not me", run: () => setIdentities(identities.filter((i) => i !== u)) } })),
    ];
    if (mine.length) mine[mine.length - 1] = { ...mine[mine.length - 1], divider: true };
    const others = users
      .filter((u) => u !== configIdentity && !identities.includes(u))
      .map((u) => ({ value: u, label: u, action: { label: "This is me", run: () => setIdentities([...identities, u]) } }));
    return [...mine, ...others];
  });
  const remoteNames = $derived(new Set(branches.filter((b) => b.remote).map((b) => b.name)));
  /** Emails of all the user's identities, for highlighting their commits. */
  const myEmails = $derived(
    new Set([me?.email, ...identities.map((i) => /<([^>]*)>/.exec(i)?.[1])].filter((e): e is string => !!e).map((e) => e.toLowerCase())),
  );
  const isMine = (c: Commit) => highlightMine.value && !!me && (myEmails.has(c.email.toLowerCase()) || (!me.email && c.author === me.name));
  const cherryPickable = $derived(commit && commit.onCurrentBranch !== true);

  $effect(() => {
    void selected;
    table?.querySelector("tr.selected")?.scrollIntoView({ block: "nearest" });
  });

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const i = commits.findIndex((c) => c.id === selected);
    const next = commits[Math.max(0, Math.min(commits.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))];
    if (next) {
      picked = new Set();
      anchor = next.id;
      selected = next.id;
    }
  };
</script>

{#snippet commitRows()}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <table class="commits" tabindex="-1" bind:this={table} onkeydown={onKeyDown}>
    <colgroup>
      <col class="col-graph" style:width="{Math.max(maxLanes, 1) * 14 + 12}px" />
      <col />
      {#if columns.value.author}<col class="col-author" />{/if}
      {#if columns.value.date}<col class="col-date" />{/if}
      {#if columns.value.hash}<col class="col-hash" />{/if}
    </colgroup>
    <tbody>
      {#each commits as c, i (c.id)}
        {@const merge = c.parents.length > 1}
        {@const refs = labels(c, repo.info?.head ?? null, remoteNames)}
        {@const otherCommitter = !!c.committer && (c.committer !== c.author || c.committerEmail !== c.email)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <tr
          class="{(picked.size ? picked.has(c.id) : c.id === selected) ? 'selected' : ''}{merge ? ' merge' : ''}"
          onmousedown={(e) => e.shiftKey && e.preventDefault()}
          onclick={(e) => clickRow(e, c)}
          oncontextmenu={(e) => rowMenu(e, c)}
        >
          <td class="graph-cell">{#if graph[i]}<GraphCell row={graph[i]} maxWidth={maxLanes} />{/if}</td>
          <td class="subject">
            <span class="subject-line">
              <span class="subject-text{c.id === headCommit ? ' head-subject' : ''}" title={c.summary}>
                {c.summary}
              </span>
              {#if bisectMarks.has(c.id)}
                {@const m = bisectMarks.get(c.id)!}
                <span class="ref ref-bisect ref-bisect-{m.kind}" title={m.title}><Icon of={m.icon} size={12} /><span class="ref-text">{m.text}</span></span>
              {/if}
              {#if refs.length > 0}
                <span class="refs">
                  {#each refs.slice(0, 2) as r (r.key)}
                    <span class="ref ref-{r.kind}" title={r.title}>
                      <Icon of={TagIcon} size={12} />
                      <span class="ref-text">{r.text}</span>
                    </span>
                  {/each}
                  {#if refs.length > 2}
                    <span class="ref ref-more" title={refs.slice(2).map((r) => r.title).join("\n")}>
                      +{refs.length - 2}
                    </span>
                  {/if}
                </span>
              {/if}
            </span>
          </td>
          {#if columns.value.author}
            <td class="author{isMine(c) ? ' mine' : ''}" title="{c.author} <{c.email}>{otherCommitter ? `\ncommitted by ${c.committer} <${c.committerEmail}>` : ''}">
              {c.author}{otherCommitter ? "*" : ""}
            </td>
          {/if}
          {#if columns.value.date}<td class="date">{formatLogTime(c.timeMs)}</td>{/if}
          {#if columns.value.hash}<td class="hash">{c.shortId}</td>{/if}
        </tr>
      {/each}
    </tbody>
  </table>
{/snippet}

{#snippet center()}
  <div class="pane log-center">
    <div class="bar">
      <TextFilter
        value={text}
        onChange={(v) => (text = v)}
        regex={regex.value}
        onRegex={(on) => (regex.value = on)}
        matchCase={matchCase.value}
        onMatchCase={(on) => (matchCase.value = on)}
        inChanges={inChanges.value}
        onInChanges={(on) => (inChanges.value = on)}
      />
      <FilterButton label="Branch" value={branch} options={branchOptions} onChange={(v) => (branch = v)} />
      <FilterButton label="User" value={author} display={author === ALL_OF_ME ? "All of me" : author?.replace(/ <.*>$/, "")} options={userOptions} onChange={(v) => (author = v)} />
      <FilterButton
        label="Date"
        value={date}
        display={DATES.find((d) => d.value === date)?.label}
        options={DATES}
        onChange={(v) => (date = v)}
        searchable={false}
      />
      <FilterButton label="Paths" value={path} options={[]} onChange={(v) => (path = v)} custom="Path relative to the repository, Enter to apply" />
      <span class="view-options">
        <button class="icon with-arrow{menuOpen === 'graph' ? ' active' : ''}" title="Graph Options" onclick={() => (menuOpen = menuOpen === "graph" ? null : "graph")}>
          <Icon of={SortIcon} />
        </button>
        {#if menuOpen === "graph"}
          <ViewMenu onClose={() => (menuOpen = null)}>
            <MenuLabel>Sort</MenuLabel>
            <MenuToggle checked={order.value === "topo"} onClick={() => (order.value = "topo")}>Topologically</MenuToggle>
            <MenuToggle checked={order.value === "date"} onClick={() => (order.value = "date")}>By Date</MenuToggle>
            <MenuToggle checked={order.value === "standard"} onClick={() => (order.value = "standard")}>Standard</MenuToggle>
            <MenuLabel>Show</MenuLabel>
            <MenuToggle checked={firstParent.value} onClick={() => (firstParent.value = !firstParent.value)}>Only First Parent</MenuToggle>
            <MenuToggle checked={noMerges.value} onClick={() => (noMerges.value = !noMerges.value)}>No Merge Commits</MenuToggle>
          </ViewMenu>
        {/if}
      </span>
      <span class="spacer"></span>
      <RefreshButton onclick={refresh} />
      <button
        class="icon"
        title="Cherry-Pick"
        disabled={!cherryPickable}
        onclick={() => commit && flows.operate(`Cherry-pick ${commit.shortId}`, () => api.cherryPick(id, [commit.id]))}
      >
        <Icon of={CherryPickIcon} />
      </button>
      <span class="view-options">
        <button class="icon with-arrow{menuOpen === 'view' ? ' active' : ''}" title="View Options" onclick={() => (menuOpen = menuOpen === "view" ? null : "view")}>
          <Icon of={EyeIcon} />
        </button>
        {#if menuOpen === "view"}
          <ViewMenu align="right" onClose={() => (menuOpen = null)}>
            <MenuLabel>Show Columns</MenuLabel>
            <MenuToggle checked={columns.value.author} onClick={() => (columns.value = { ...columns.value, author: !columns.value.author })}>Author</MenuToggle>
            <MenuToggle checked={columns.value.date} onClick={() => (columns.value = { ...columns.value, date: !columns.value.date })}>Date</MenuToggle>
            <MenuToggle checked={columns.value.hash} onClick={() => (columns.value = { ...columns.value, hash: !columns.value.hash })}>Hash</MenuToggle>
            <MenuLabel>Highlight</MenuLabel>
            <MenuToggle checked={highlightMine.value} onClick={() => (highlightMine.value = !highlightMine.value)}>My Commits</MenuToggle>
          </ViewMenu>
        {/if}
      </span>
    </div>
    <div class="commit-list">
      {#if error}<p class="error-text">{error}</p>{/if}
      {@render commitRows()}
      {#if more}
        <button class="load-more" onclick={loadMore}>Load more</button>
      {/if}
    </div>
  </div>
{/snippet}

{#snippet main()}
  <Split id="log.details" dir="row" initial={420} min={260} sizeSecond>
    {#snippet first()}
      {@render center()}
    {/snippet}
    {#snippet second()}
      <div class="pane commit-details">
        {#if commit}<CommitDetails {commit} search={baseQuery.content ? baseQuery : null} />{:else}<EmptyState icon={CommitIcon} title="Select a commit" />{/if}
      </div>
    {/snippet}
  </Split>
{/snippet}

<div class="log-view">
  {#if showBranches.value}
    <Split id="log.branches" dir="row" initial={300} min={180}>
      {#snippet first()}
        <BranchesPanel {branches} {tags} filter={branch} onFilter={(b) => (branch = b)} onHide={() => (showBranches.value = false)} />
      {/snippet}
      {#snippet second()}
        {@render main()}
      {/snippet}
    </Split>
  {:else}
    <div class="bar side-toolbar">
      <button class="icon" title="Show Branches" onclick={() => (showBranches.value = true)}>
        <Icon of={ChevronRight} size={14} />
      </button>
    </div>
    {@render main()}
  {/if}
</div>
