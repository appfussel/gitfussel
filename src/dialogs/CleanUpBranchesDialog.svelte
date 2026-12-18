<script lang="ts" module>
  export type CleanUpStatus = "merged" | "gone" | "stale";
  export type CleanUpCandidate = { name: string; statuses: CleanUpStatus[]; lastCommitMs: number };
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import { formatTime } from "../lib/api";

  /** Picks local or remote branches to delete by their status; resolves to their names, or null. */
  let {
    candidates,
    base,
    staleDays,
    remote = false,
    onClose,
  }: { candidates: CleanUpCandidate[]; base: string; staleDays: number; remote?: boolean; onClose: (names: string[] | null) => void } = $props();

  const GROUPS = $derived(
    [
      { status: "merged" as const, hint: `Every commit is already in ${base}` },
      { status: "gone" as const, hint: "Its upstream was deleted, usually after a pull request was merged" },
      { status: "stale" as const, hint: `No commit for more than ${staleDays} days, may hold unmerged work` },
    ].filter((g) => !remote || g.status !== "gone"),
  );

  let groups = $state<Record<CleanUpStatus, boolean>>({ merged: true, gone: false, stale: false });
  /** Branches unticked one by one. */
  let skipped = $state<Set<string>>(new Set());

  const count = (status: CleanUpStatus) => candidates.filter((c) => c.statuses.includes(status)).length;
  const ticked = $derived(GROUPS.filter((g) => groups[g.status]).map((g) => g.status));
  /** Branches with every ticked status, e.g. merged and stale. */
  const listed = $derived(ticked.length ? candidates.filter((c) => ticked.every((s) => c.statuses.includes(s))) : []);
  const chosen = $derived(listed.filter((c) => !skipped.has(c.name)));
  const unmerged = $derived(chosen.filter((c) => !c.statuses.includes("merged")).length);

  // Merged is the safe default; without merged branches start with the next group that has some.
  untrack(() => {
    if (count("merged") === 0) groups = { merged: false, gone: count("gone") > 0, stale: count("gone") === 0 && count("stale") > 0 };
  });

  const toggleBranch = (name: string) => {
    const next = new Set(skipped);
    if (next.has(name)) next.delete(name);
    else next.add(name);
    skipped = next;
  };
</script>

<Modal title={remote ? "Clean up remote branches" : "Clean up branches"} onClose={() => onClose(null)}>
  <div class="cleanup">
    {#if remote}
      <p class="dialog-text">Deletes the branches on their remote, for everyone who works with it. This cannot be undone from here; local branches stay.</p>
    {:else}
      <p class="dialog-text">Deletes local branches only; their branches on the remotes stay. Right after, the notification can restore them.</p>
    {/if}

    <div class="cleanup-groups">
      {#each GROUPS as g (g.status)}
        {@const n = count(g.status)}
        <label class="choice cleanup-group" class:on={groups[g.status]} class:empty={n === 0} title={g.hint}>
          <input type="checkbox" checked={groups[g.status]} disabled={n === 0} onchange={(e) => (groups = { ...groups, [g.status]: e.currentTarget.checked })} />
          <span class="cleanup-group-text">
            <span class="ref-chip {g.status}">{g.status === "merged" ? `merged into ${base}` : g.status}</span>
            <span class="cleanup-group-hint">{g.hint}</span>
          </span>
          <span class="cleanup-count">{n}</span>
        </label>
      {/each}
    </div>

    {#if ticked.length > 1}
      <p class="cleanup-group-hint">Only branches that are all of the ticked kinds.</p>
    {/if}

    {#if ticked.length === 0}
      <p class="cleanup-empty">Tick at least one kind</p>
    {:else if listed.length === 0}
      <p class="cleanup-empty">No branch is {ticked.map((t) => (t === "merged" ? `merged into ${base}` : t)).join(" and ")}</p>
    {:else}
      <ul class="cleanup-list">
        {#each listed as c (c.name)}
          <li>
            <label>
              <input type="checkbox" checked={!skipped.has(c.name)} onchange={() => toggleBranch(c.name)} />
              <span class="ellipsis cleanup-name">{c.name}</span>
              {#each c.statuses as s (s)}<span class="ref-chip {s}">{s}</span>{/each}
              <span class="cleanup-time">{formatTime(c.lastCommitMs)}</span>
            </label>
          </li>
        {/each}
      </ul>
    {/if}

    {#if unmerged > 0}
      <p class="cleanup-warning">
        {unmerged === 1 ? "1 branch is" : `${unmerged} branches are`} not merged into {base};
        {remote ? "nobody can fetch their commits any more." : "their commits are only kept by the reflog."}
      </p>
    {/if}
  </div>
  {#snippet footer()}
    <span class="spacer"></span>
    <button onclick={() => onClose(null)}>Cancel</button>
    <button class="danger" disabled={chosen.length === 0} onclick={() => onClose(chosen.map((c) => c.name))}>
      Delete {chosen.length} {chosen.length === 1 ? "branch" : "branches"}{remote ? " on the remote" : ""}
    </button>
  {/snippet}
</Modal>
