<script lang="ts" module>
  import type { ReflogEntry } from "../lib/api";
  import {
    CherryPickIcon,
    CommitIcon,
    LogIcon,
    MergeIcon,
    PullIcon,
    RebaseIcon,
    ResetIcon,
    BranchIcon,
    EditIcon,
    RevertIcon,
  } from "../lib/icons";

  const LIMIT = 1000;

  /** Icon and color class by the first word of the action. */
  function look(e: ReflogEntry) {
    const word = e.action.split(/[ (]/)[0];
    if (e.action === "commit (amend)") return { icon: EditIcon, kind: "amend" };
    switch (word) {
      case "commit":
        return { icon: CommitIcon, kind: "commit" };
      case "checkout":
        return { icon: BranchIcon, kind: "checkout" };
      case "reset":
        return { icon: ResetIcon, kind: "reset" };
      case "rebase":
        return { icon: RebaseIcon, kind: "rebase" };
      case "merge":
        return { icon: MergeIcon, kind: "merge" };
      case "pull":
        return { icon: PullIcon, kind: "merge" };
      case "cherry-pick":
        return { icon: CherryPickIcon, kind: "pick" };
      case "revert":
        return { icon: RevertIcon, kind: "pick" };
      default:
        return { icon: LogIcon, kind: "other" };
    }
  }

  /**
   * Where HEAD was before the latest step, when that step changed the branch rather than only
   * moving HEAD to another one. A rebase counts as one step from its start.
   */
  function undoTarget(entries: ReflogEntry[]): { target: ReflogEntry; what: string } | null {
    const [last] = entries;
    if (!last || last.action.startsWith("checkout")) return null;
    if (last.action.startsWith("rebase")) {
      const start = entries.findIndex((e) => e.action.startsWith("rebase") && e.action.includes("start"));
      const target = start >= 0 ? entries[start + 1] : undefined;
      return target ? { target, what: "rebase" } : null;
    }
    return entries[1] ? { target: entries[1], what: last.action } : null;
  }
</script>

<script lang="ts">
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import Split from "uifussel/components/Split.svelte";
  import CommitDetails from "./log/CommitDetails.svelte";
  import { api, errorMessage, formatTime, logQuery, shortId, type Commit } from "../lib/api";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import { useFlows } from "../lib/flows";
  import { CopyIcon, HistoryIcon, NewBranchIcon, SearchIcon, UndoIcon } from "../lib/icons";
  import { useRepo } from "../lib/repo.svelte";

  let { onShowLog }: { onShowLog: (commit: string) => void } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const flows = useFlows();
  let entries = $state.raw<ReflogEntry[]>([]);
  let error = $state<string | null>(null);
  let selected = $state<string | null>(null);
  let filter = $state("");
  let lostOnly = $state(false);
  let commit = $state<Commit | null>(null);
  let missing = $state(false);

  $effect(() => {
    void repo.version;
    api.reflog(id, null, LIMIT).then(
      (list) => {
        // Unchanged after a refresh: keep the list, so the rows do not flash.
        if (JSON.stringify(list) !== JSON.stringify(entries)) entries = list;
        error = null;
        if (!list.some((e) => e.selector === selected)) selected = list[0]?.selector ?? null;
      },
      (e) => {
        entries = [];
        error = errorMessage(e);
      },
    );
  });

  const shown = $derived.by(() => {
    const words = filter.toLowerCase().trim();
    return entries.filter(
      (e) =>
        (!lostOnly || e.lost) &&
        (!words || `${e.action} ${e.message} ${e.commit}`.toLowerCase().includes(words)),
    );
  });
  const entry = $derived(entries.find((e) => e.selector === selected) ?? null);
  const undo = $derived.by(() => {
    const u = undoTarget(entries);
    return u && u.target.commit !== repo.info?.headCommit ? u : null;
  });
  const lostCount = $derived(new Set(entries.filter((e) => e.lost).map((e) => e.commit)).size);

  $effect(() => {
    const hash = entry?.commit;
    if (commit?.id === hash) return;
    commit = null;
    missing = false;
    if (!hash) return;
    api.log(id, logQuery({ branch: hash, limit: 1 })).then(
      (list) => {
        if (entry?.commit !== hash) return;
        commit = list[0] ?? null;
        missing = !list[0];
      },
      () => (missing = true),
    );
  });

  const restore = (e: ReflogEntry) => flows.reset(e.commit, e.selector, "keep");

  const select = (step: number) => {
    const at = shown.findIndex((e) => e.selector === selected);
    const next = shown[Math.min(shown.length - 1, Math.max(0, at + step))];
    if (next) selected = next.selector;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") select(e.key === "ArrowDown" ? 1 : -1);
    else return;
    e.preventDefault();
  };

  const menu = (ev: MouseEvent, e: ReflogEntry) => {
    selected = e.selector;
    const current = e.commit === repo.info?.headCommit;
    contextMenu.open(ev, [
      { label: "Reset current branch to here…", icon: ResetIcon, disabled: current && "HEAD is already here", run: () => restore(e) },
      { label: "New branch…", icon: NewBranchIcon, run: () => flows.newBranch(e.commit) },
      { label: "Checkout revision", icon: CommitIcon, disabled: current && "HEAD is already here", run: () => flows.checkout(e.commit) },
      {
        label: "Cherry-pick",
        icon: CherryPickIcon,
        disabled: !e.lost && "Already on a branch",
        run: () => flows.operate(`Cherry-pick ${shortId(e.commit)}`, () => api.cherryPick(id, [e.commit])),
      },
      "separator",
      { label: "Show in Log", icon: LogIcon, disabled: e.lost && "No branch reaches this commit", run: () => onShowLog(e.commit) },
      { label: "Copy revision number", icon: CopyIcon, run: () => navigator.clipboard.writeText(e.commit) },
    ]);
  };
</script>

<Split id="reflog.list" dir="row" initial={480} min={300}>
  {#snippet first()}
    <aside class="entry-pane">
      <div class="bar">
        <RefreshButton onclick={refresh} />
        <button
          class="icon"
          title={entry ? `Reset current branch to ${entry.selector}…` : "Reset current branch to here…"}
          disabled={!entry || entry.commit === repo.info?.headCommit}
          onclick={() => entry && restore(entry)}
        >
          <Icon of={ResetIcon} />
        </button>
        <button class="icon" title="New branch here…" disabled={!entry} onclick={() => entry && flows.newBranch(entry.commit)}>
          <Icon of={NewBranchIcon} />
        </button>
        <span class="spacer"></span>
        <label class="check small-text" title="Commits that no branch, tag or remote branch reaches any more">
          <input type="checkbox" bind:checked={lostOnly} />
          Lost commits{lostCount ? ` (${lostCount})` : ""}
        </label>
      </div>
      {#if undo}
        <div class="reflog-undo">
          <Icon of={UndoIcon} />
          <span class="ellipsis reflog-undo-text">
            Last step: <strong>{undo.what}</strong>. Before it, HEAD was at <span class="entry-ref">{shortId(undo.target.commit)}</span>.
          </span>
          <button onclick={() => restore(undo.target)}>Undo…</button>
        </div>
      {/if}
      <label class="search-box log-branches-search">
        <Icon of={SearchIcon} />
        <input placeholder="Filter" bind:value={filter} onkeydown={(e) => e.key === "Escape" && (filter = "")} />
      </label>
      {#if error}
        <p class="error-text">{error}</p>
      {:else if shown.length === 0}
        <EmptyState icon={HistoryIcon} title={entries.length ? "No entry matches" : "No reflog yet"} text="Every commit, checkout, reset, rebase or merge adds an entry here." />
      {:else}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="list entry-list" tabindex="0" role="listbox" aria-label="Reflog" onkeydown={onKeyDown}>
          {#each shown as e (e.selector)}
            {@const l = look(e)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li
              class="entry-row{e.selector === selected ? ' selected' : ''}{e.lost ? ' lost' : ''}"
              role="option"
              aria-selected={e.selector === selected}
              onclick={() => (selected = e.selector)}
              oncontextmenu={(ev) => menu(ev, e)}
            >
              <span class="entry-icon reflog-{l.kind}"><Icon of={l.icon} /></span>
              <span class="ellipsis entry-text" title={e.message}>{e.message || e.action}</span>
              <span class="entry-time">{formatTime(e.timeMs)}</span>
              <span class="entry-meta">
                <span class="reflog-action reflog-{l.kind}">{e.action}</span>
                <span class="entry-ref">{shortId(e.commit)}</span>
                <span class="entry-ref">{e.selector}</span>
                {#if e.commit === repo.info?.headCommit}<span class="ref-chip current">HEAD</span>{/if}
                {#if e.lost}<span class="ref-chip gone" title="No branch, tag or remote branch reaches this commit; only the reflog keeps it">lost</span>{/if}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  {/snippet}
  {#snippet second()}
    {#if commit}
      {#key commit.id}<CommitDetails {commit} />{/key}
    {:else if missing}
      <EmptyState icon={HistoryIcon} title="The commit is gone" text="Git cleaned it up: it was no longer reachable and old enough." />
    {:else if !entry}
      <EmptyState icon={HistoryIcon} title="Select an entry" />
    {/if}
  {/snippet}
</Split>
